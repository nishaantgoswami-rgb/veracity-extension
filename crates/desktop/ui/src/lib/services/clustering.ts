import type { FeedItem, NarrativeClusterInfo } from '../types';
import { generateHeuristicLabel } from '../api';

/**
 * Maximum number of clusters to generate
 */
const MAX_CLUSTERS = 5;

/**
 * Minimum number of articles required for clustering
 */
const MIN_ITEMS_FOR_CLUSTERING = 3;

/**
 * Minimum occurrences for a topic word
 */
const MIN_WORD_OCCURRENCES = 2;

/**
 * Maximum fraction of articles a topic word can appear in
 */
const MAX_WORD_FREQUENCY_FRACTION = 0.6;

/**
 * Common stop words to filter out when analyzing titles
 */
const STOP_WORDS = new Set([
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

/**
 * Perform heuristic clustering on feed items.
 * Groups articles by topic similarity based on title keywords.
 *
 * @param items - Array of feed items to cluster
 * @returns Array of narrative clusters
 */
export async function clusterFeedItems(items: FeedItem[]): Promise<NarrativeClusterInfo[]> {
  if (items.length < MIN_ITEMS_FOR_CLUSTERING) {
    return [];
  }

  try {
    // Simple keyword-based grouping using title analysis
    // Group by dominant topic words
    const clusters = await groupByTopics(items);
    console.log('Narrative clustering complete:', clusters.length, 'clusters');
    return clusters;
  } catch (err) {
    console.error('Clustering failed:', err);
    return [];
  }
}

/**
 * Simple topic-based grouping using common words in titles.
 *
 * @param items - Array of feed items to group
 * @returns Array of narrative clusters
 */
export async function groupByTopics(items: FeedItem[]): Promise<NarrativeClusterInfo[]> {
  // Extract keywords from titles
  // Count word frequency across all titles
  const wordCounts: Map<string, number> = new Map();
  const wordToArticles: Map<string, number[]> = new Map();

  items.forEach((item, idx) => {
    const words = item.title
      .toLowerCase()
      .replace(/[^a-z0-9\s]/g, '')
      .split(/\s+/)
      .filter(w => w.length > 2 && !STOP_WORDS.has(w));

    const uniqueWords = new Set(words);
    uniqueWords.forEach(word => {
      wordCounts.set(word, (wordCounts.get(word) || 0) + 1);
      const articles = wordToArticles.get(word) || [];
      articles.push(idx);
      wordToArticles.set(word, articles);
    });
  });

  // Find topic keywords (appear in 2+ articles but not too common)
  const topicWords = [...wordCounts.entries()]
    .filter(([_, count]) => count >= MIN_WORD_OCCURRENCES && count <= items.length * MAX_WORD_FREQUENCY_FRACTION)
    .sort((a, b) => b[1] - a[1])
    .slice(0, 10)
    .map(([word]) => word);

  if (topicWords.length === 0) {
    // No clear topics - return single "General News" cluster
    return [{
      id: 0,
      label: 'General News',
      description: null,
      article_count: items.length,
      article_ids: items.map((_, i) => String(i)),
      representative_titles: items.slice(0, 3).map(i => i.title),
      percentage: 100,
    }];
  }

  // Assign articles to clusters based on dominant topic word
  const assigned = new Set<number>();
  const clusters: NarrativeClusterInfo[] = [];

  for (const topic of topicWords) {
    const articleIndices = (wordToArticles.get(topic) || [])
      .filter(idx => !assigned.has(idx));

    if (articleIndices.length >= 2) {
      articleIndices.forEach(idx => assigned.add(idx));

      const titles = articleIndices.map(idx => items[idx].title);
      const label = await generateHeuristicLabel(titles);

      clusters.push({
        id: clusters.length,
        label,
        description: null,
        article_count: articleIndices.length,
        article_ids: articleIndices.map(String),
        representative_titles: titles.slice(0, 3),
        percentage: (articleIndices.length / items.length) * 100,
      });
    }

    if (clusters.length >= MAX_CLUSTERS) break; // Max 5 clusters
  }

  // Add "Other" cluster for unassigned articles
  const unassigned = items
    .map((_, idx) => idx)
    .filter(idx => !assigned.has(idx));

  if (unassigned.length > 0) {
    clusters.push({
      id: clusters.length,
      label: 'Other Topics',
      description: null,
      article_count: unassigned.length,
      article_ids: unassigned.map(String),
      representative_titles: unassigned.slice(0, 3).map(idx => items[idx].title),
      percentage: (unassigned.length / items.length) * 100,
    });
  }

  return clusters;
}
