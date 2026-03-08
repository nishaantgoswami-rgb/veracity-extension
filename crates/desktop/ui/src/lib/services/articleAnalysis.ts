// Article Analysis Service
// Provides unified interface for analyzing articles (topic detection, credibility scoring, etc.)

import type {
  FeedItem,
  Article,
  EvidenceChainInfo,
  CommunityNoteMatchInfo,
  ExtractedFact,
  ArticleAnalysisResult,
} from '../types';
import {
  scrapeArticle,
  defluffArticle,
  traceProvenance,
  findCommunityNotes,
  extractFacts,
  quickProvenanceScore,
  quickEmotionalScore,
  saveArticle,
} from '../api';

// Re-export clustering functions for convenience
export { clusterFeedItems, groupByTopics } from './clustering';

/**
 * Result of a full article analysis
 */
export interface FullArticleAnalysis {
  /** The scraped article content */
  scrapedContent: {
    title: string;
    text: string;
    html?: string;
    byline?: string;
    links: string[];
  } | null;
  /** Provenance trace results */
  provenance: EvidenceChainInfo | null;
  /** Community notes information */
  communityNotes: CommunityNoteMatchInfo | null;
  /** LLM analysis results */
  llmAnalysis: ArticleAnalysisResult | null;
  /** Extracted factual claims */
  facts: ExtractedFact[];
  /** Whether the scrape failed (bot protection, etc.) */
  scrapeFailed: boolean;
}

/**
 * Analysis options for analyzeArticle
 */
export interface AnalyzeArticleOptions {
  /** Whether to run LLM analysis (defluff) */
  runLlmAnalysis?: boolean;
  /** Whether to trace provenance */
  runProvenance?: boolean;
  /** Whether to check community notes */
  runCommunityNotes?: boolean;
  /** Whether to extract facts */
  runFactExtraction?: boolean;
  /** Whether to save the article to database */
  saveToDatabase?: boolean;
  /** Signal to abort the analysis */
  signal?: AbortSignal;
}

/**
 * Default analysis options
 */
const DEFAULT_OPTIONS: AnalyzeArticleOptions = {
  runLlmAnalysis: true,
  runProvenance: true,
  runCommunityNotes: true,
  runFactExtraction: true,
  saveToDatabase: true,
};

/**
 * Analyze a feed item comprehensively
 *
 * @param item - The feed item to analyze
 * @param options - Analysis options
 * @returns Full analysis results
 */
export async function analyzeArticle(
  item: FeedItem,
  options: AnalyzeArticleOptions = DEFAULT_OPTIONS
): Promise<FullArticleAnalysis> {
  const opts = { ...DEFAULT_OPTIONS, ...options };
  const signal = opts.signal;
  const result: FullArticleAnalysis = {
    scrapedContent: null,
    provenance: null,
    communityNotes: null,
    llmAnalysis: null,
    facts: [],
    scrapeFailed: false,
  };

  // Check if already aborted before starting
  if (signal?.aborted) {
    throw new DOMException('Analysis aborted', 'AbortError');
  }

  // Scrape the article
  try {
    const scraped = await scrapeArticle(item.link, signal);
    result.scrapedContent = {
      title: scraped.title,
      text: scraped.text || '',
      html: scraped.html || undefined,
      byline: scraped.byline || undefined,
      links: scraped.links,
    };

    // Check for bot protection / scraping failure
    if (!scraped.text || scraped.text.length < 10 || isBotProtectionPage(scraped.title, scraped.text)) {
      result.scrapeFailed = true;
    }
  } catch (err) {
    // Check if this was an abort
    if (err instanceof DOMException && err.name === 'AbortError') {
      throw err;
    }
    console.error('Scraping failed:', err);
    result.scrapeFailed = true;
  }

  // Check if aborted after scraping
  if (signal?.aborted) {
    throw new DOMException('Analysis aborted', 'AbortError');
  }

  // Run provenance tracing
  if (opts.runProvenance && result.scrapedContent && !result.scrapeFailed) {
    try {
      result.provenance = await traceProvenance(
        item.link,
        result.scrapedContent.title,
        result.scrapedContent.links,
        undefined,
        signal
      );
    } catch (err) {
      if (err instanceof DOMException && err.name === 'AbortError') {
        throw err;
      }
      console.error('Provenance tracing failed:', err);
    }
  }

  // Check if aborted after provenance
  if (signal?.aborted) {
    throw new DOMException('Analysis aborted', 'AbortError');
  }

  // Check community notes (URL-based, works even if scrape failed)
  if (opts.runCommunityNotes) {
    try {
      result.communityNotes = await findCommunityNotes(item.link, signal);
    } catch (err) {
      if (err instanceof DOMException && err.name === 'AbortError') {
        throw err;
      }
      console.error('Community notes lookup failed:', err);
    }
  }

  // Check if aborted after community notes
  if (signal?.aborted) {
    throw new DOMException('Analysis aborted', 'AbortError');
  }

  // Run LLM analysis
  if (opts.runLlmAnalysis && result.scrapedContent && !result.scrapeFailed) {
    try {
      result.llmAnalysis = await defluffArticle(result.scrapedContent.text, signal);
    } catch (err) {
      if (err instanceof DOMException && err.name === 'AbortError') {
        throw err;
      }
      console.error('LLM analysis failed:', err);
    }
  }

  // Check if aborted after LLM analysis
  if (signal?.aborted) {
    throw new DOMException('Analysis aborted', 'AbortError');
  }

  // Extract facts
  if (opts.runFactExtraction && result.scrapedContent && !result.scrapeFailed) {
    try {
      result.facts = await extractFacts(result.scrapedContent.text, signal);
    } catch (err) {
      if (err instanceof DOMException && err.name === 'AbortError') {
        throw err;
      }
      console.error('Fact extraction failed:', err);
    }
  }

  // Check if aborted after fact extraction
  if (signal?.aborted) {
    throw new DOMException('Analysis aborted', 'AbortError');
  }

  // Save to database
  if (opts.saveToDatabase && result.scrapedContent) {
    try {
      await saveArticle({
        url: item.link,
        title: result.scrapedContent.title,
        text: result.llmAnalysis?.llm_analysis?.cleaned || result.scrapedContent.text,
        rawText: result.scrapedContent.html || result.scrapedContent.text,
        author: result.scrapedContent.byline || null,
        publishedAt: item.published || null,
        emotionalScore: result.llmAnalysis?.llm_analysis?.emotional_score || 0,
        provenanceScore: result.provenance?.credibility_score || 50,
        sourceFeed: item.source_feed || null,
      }, signal);
    } catch (err) {
      if (err instanceof DOMException && err.name === 'AbortError') {
        throw err;
      }
      console.warn('Failed to save article:', err);
    }
  }

  return result;
}

/**
 * Check if a page appears to have bot protection
 */
function isBotProtectionPage(title: string, text: string): boolean {
  const botProtectionPatterns = [
    'access denied',
    'blocked',
    'captcha',
    'cloudflare',
    'bot detection',
    'please wait',
    'checking your browser',
  ];

  const lowerTitle = title.toLowerCase();
  const lowerText = text.toLowerCase().slice(0, 500);

  return botProtectionPatterns.some(
    pattern => lowerTitle.includes(pattern) || lowerText.includes(pattern)
  );
}

/**
 * Get a quick credibility score for an article URL
 * Faster than full provenance trace
 *
 * @param url - Article URL
 * @param links - Links found in the article
 * @returns Credibility score (0-100)
 */
export async function getQuickCredibilityScore(
  url: string,
  links: string[] = []
): Promise<number> {
  try {
    return await quickProvenanceScore(url, links);
  } catch (err) {
    console.error('Quick credibility score failed:', err);
    return 50; // Default score on error
  }
}

/**
 * Get a quick emotional score for text
 * Faster than full LLM analysis
 *
 * @param text - Text to analyze
 * @returns Emotional score (-10 to 10)
 */
export async function getQuickEmotionalScore(text: string): Promise<number> {
  try {
    return await quickEmotionalScore(text);
  } catch (err) {
    console.error('Quick emotional score failed:', err);
    return 0; // Neutral on error
  }
}

/**
 * Convert analysis results to an Article object
 */
export function analysisToArticle(
  item: FeedItem,
  analysis: FullArticleAnalysis
): Article {
  return {
    id: crypto.randomUUID(),
    url: item.link,
    title: analysis.scrapedContent?.title || item.title,
    text: analysis.llmAnalysis?.llm_analysis?.cleaned || analysis.scrapedContent?.text || '',
    raw_text: analysis.scrapedContent?.html || analysis.scrapedContent?.text || '',
    author: analysis.scrapedContent?.byline || null,
    published_at: item.published || null,
    fetched_at: new Date().toISOString(),
    emotional_score: analysis.llmAnalysis?.llm_analysis?.emotional_score || 0,
    provenance_score: analysis.provenance?.credibility_score || 50,
    source_feed: item.source_feed,
  };
}

/**
 * Detect topics in a set of articles and return them with scores
 *
 * @param items - Feed items to analyze
 * @returns Map of topic names to their relevance scores
 */
export function detectTopics(items: FeedItem[]): Map<string, number> {
  const stopWords = new Set([
    'the', 'a', 'an', 'is', 'are', 'was', 'were', 'be', 'been', 'being',
    'have', 'has', 'had', 'do', 'does', 'did', 'will', 'would', 'could',
    'should', 'may', 'might', 'must', 'can', 'to', 'of', 'in', 'for',
    'on', 'with', 'at', 'by', 'from', 'as', 'into', 'through', 'during',
    'before', 'after', 'above', 'below', 'between', 'under', 'again',
    'further', 'then', 'once', 'here', 'there', 'when', 'where', 'why',
    'how', 'all', 'each', 'few', 'more', 'most', 'other', 'some', 'such',
    'no', 'nor', 'not', 'only', 'own', 'same', 'so', 'than', 'too', 'very',
    's', 't', 'just', 'don', 'now', 'and', 'but', 'or', 'if', 'because',
    'while', 'about', 'against', 'this', 'that', 'these', 'those', 'new',
    'says', 'said', 'report', 'reports', 'news', 'latest', 'us', 'uk',
  ]);

  const wordCounts = new Map<string, number>();

  for (const item of items) {
    const words = item.title
      .toLowerCase()
      .replace(/[^a-z0-9\s]/g, '')
      .split(/\s+/)
      .filter(w => w.length > 2 && !stopWords.has(w));

    const uniqueWords = new Set(words);
    for (const word of uniqueWords) {
      wordCounts.set(word, (wordCounts.get(word) || 0) + 1);
    }
  }

  // Calculate relevance scores (normalized by article count)
  const topicScores = new Map<string, number>();
  const maxCount = Math.max(...wordCounts.values());

  for (const [word, count] of wordCounts) {
    // Only include words appearing in at least 2 articles
    if (count >= 2) {
      // Normalize score to 0-100
      const score = Math.round((count / maxCount) * 100);
      topicScores.set(word, score);
    }
  }

  return topicScores;
}
