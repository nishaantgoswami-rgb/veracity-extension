import {
  scrapeArticle,
  traceProvenance,
  findCommunityNotes,
  defluffArticle,
  extractFacts,
  saveArticle,
} from "../api";
import type { FeedItem, Article, EvidenceChainInfo, DefluffedContent, ExtractedFact, CommunityNoteMatchInfo, SaveArticleInput, ScrapedContent } from "../types";

export type AnalysisStage =
  | "scraping"
  | "provenance"
  | "community-notes"
  | "defluffing"
  | "extracting-facts"
  | "saving"
  | "complete"
  | "failed";

export interface AnalysisProgress {
  stage: AnalysisStage;
  stageLabel: string;
  percent: number;
}

export interface AnalysisResult {
  article: Article;
  evidenceChain: EvidenceChainInfo | null;
  communityNotes: CommunityNoteMatchInfo | null;
  defluffed: DefluffedContent | null;
  facts: ExtractedFact[];
}

export interface AnalysisOptions {
  llmAvailable: boolean;
  signal?: AbortSignal;
  onProgress?: (progress: AnalysisProgress) => void;
}

// Exact strings from Cloudflare challenge pages
const BOT_PROTECTION_MARKERS = [
  "cf-browser-verification",
  "challenge-platform",
  "captcha",
  "Access denied",
  "Enable JavaScript",
  "Just a moment",
  "DDoS protection",
];

function isBotProtected(content: string): boolean {
  const lower = content.toLowerCase();
  return BOT_PROTECTION_MARKERS.some((marker) =>
    lower.includes(marker.toLowerCase())
  );
}

function progress(
  onProgress: AnalysisOptions["onProgress"],
  stage: AnalysisStage,
  label: string,
  percent: number
) {
  onProgress?.({ stage, stageLabel: label, percent });
}

export async function analyzeArticle(
  item: FeedItem,
  options: AnalysisOptions
): Promise<AnalysisResult> {
  const { llmAvailable, signal, onProgress } = options;
  const url = item.link ?? "";

  // Stage 1: Scraping — FATAL if it fails
  progress(onProgress, "scraping", "Fetching article content...", 0);
  if (signal?.aborted) throw new DOMException("Aborted", "AbortError");

  let articleText: string;
  let scrapedContent: ScrapedContent;
  try {
    const scraped = await scrapeArticle(url, signal);
    scrapedContent = scraped;
    // Bot protection check — fall back to RSS summary
    if (isBotProtected(scraped.text ?? "")) {
      articleText = item.summary ?? "";
    } else {
      articleText = scraped.text ?? item.summary ?? "";
    }
  } catch (err) {
    // Scraping is FATAL — propagate
    throw err;
  }

  if (signal?.aborted) throw new DOMException("Aborted", "AbortError");

  // Stage 2: Provenance — NON-FATAL
  progress(onProgress, "provenance", "Tracing primary sources...", 25);
  let evidenceChain: EvidenceChainInfo | null = null;
  try {
    evidenceChain = await traceProvenance(
      url,
      scrapedContent.title,
      scrapedContent.links,
      undefined,
      signal
    );
  } catch (err) {
    console.error("Provenance tracing failed (non-fatal):", err);
  }

  if (signal?.aborted) throw new DOMException("Aborted", "AbortError");

  // Stage 3: Community Notes — NON-FATAL
  progress(onProgress, "community-notes", "Checking community notes...", 45);
  let communityNotes: CommunityNoteMatchInfo | null = null;
  try {
    communityNotes = await findCommunityNotes(url, signal);
  } catch (err) {
    console.error("Community notes failed (non-fatal):", err);
  }

  if (signal?.aborted) throw new DOMException("Aborted", "AbortError");

  // Stage 4: Defluff — NON-FATAL, only if LLM available
  let defluffed: DefluffedContent | null = null;
  if (llmAvailable) {
    progress(onProgress, "defluffing", "Analyzing language...", 60);
    try {
      const result = await defluffArticle(articleText, signal);
      defluffed = result.llm_analysis;
    } catch (err) {
      console.error("Defluffing failed (non-fatal):", err);
    }
    if (signal?.aborted) throw new DOMException("Aborted", "AbortError");
  }

  // Stage 5: Extract Facts — NON-FATAL, only if LLM available
  let facts: ExtractedFact[] = [];
  if (llmAvailable) {
    progress(onProgress, "extracting-facts", "Extracting facts...", 80);
    try {
      facts = await extractFacts(articleText, signal);
    } catch (err) {
      console.error("Fact extraction failed (non-fatal):", err);
    }
    if (signal?.aborted) throw new DOMException("Aborted", "AbortError");
  }

  // Stage 6: Save — NON-FATAL
  progress(onProgress, "saving", "Saving...", 90);
  let savedArticle: Article;
  try {
    const saveInput: SaveArticleInput = {
      url: url,
      title: scrapedContent.title,
      text: defluffed?.cleaned ?? articleText,
      rawText: scrapedContent.html ?? articleText,
      author: scrapedContent.byline ?? null,
      publishedAt: scrapedContent.published ?? item.published ?? null,
      emotionalScore: defluffed?.emotional_score ?? 0,
      provenanceScore: evidenceChain?.credibility_score ?? 50,
      sourceFeed: item.source_feed ?? null,
    };
    savedArticle = await saveArticle(saveInput, signal);
  } catch (err) {
    console.error("Save failed (non-fatal):", err);
    // Construct a minimal Article object for return value when save fails
    savedArticle = {
      id: crypto.randomUUID(),
      url: url,
      title: scrapedContent.title,
      text: defluffed?.cleaned ?? articleText,
      raw_text: scrapedContent.html ?? articleText,
      author: scrapedContent.byline ?? null,
      published_at: scrapedContent.published ?? item.published ?? null,
      fetched_at: new Date().toISOString(),
      emotional_score: defluffed?.emotional_score ?? 0,
      provenance_score: evidenceChain?.credibility_score ?? 50,
      source_feed: item.source_feed ?? null,
    };
  }

  progress(onProgress, "complete", "Complete", 100);

  return {
    article: savedArticle,
    evidenceChain,
    communityNotes,
    defluffed,
    facts,
  };
}
