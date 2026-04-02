import type { FeedItem, NarrativeClusterInfo } from "../types";

export interface ClusteringOptions {
  maxClusters?: number;  // default: 8
  minClusterSize?: number;  // default: 2
}

// Complete stop word set as specified
const STOP_WORDS = new Set([
  "the","a","an","is","are","was","were","be","been","being",
  "have","has","had","do","does","did","will","would","could",
  "should","may","might","shall","can","need","dare","ought","used",
  "to","of","in","on","at","by","for","with","about","against",
  "between","into","through","during","before","after","above","below",
  "from","up","down","out","off","over","under","again","then","once",
  "and","but","or","nor","so","yet","both","either","neither","not",
  "no","this","that","these","those","it","its","i","we","you","he",
  "she","they","them","their","what","which","who","how","when","where",
  "why","all","each","few","more","most","other","some","such","only",
  "own","same","than","too","very","just","now"
]);

function tokenize(text: string): string[] {
  return text
    .toLowerCase()
    .split(/\W+/)  // split on non-word characters
    .filter(w => w.length >= 4 && !STOP_WORDS.has(w));
}

export function clusterFeedItems(
  items: FeedItem[],
  options: ClusteringOptions = {}
): NarrativeClusterInfo[] {
  const { maxClusters = 8, minClusterSize = 2 } = options;

  if (items.length === 0) return [];

  // Step 1: Tokenize title + summary for each item
  const itemTokenSets = items.map(item => {
    const text = [item.title ?? "", item.summary ?? ""].join(" ");
    return new Set(tokenize(text));
  });

  // Step 2: Count global word frequency
  const freq = new Map<string, number>();
  for (const tokens of itemTokenSets) {
    for (const token of tokens) {
      freq.set(token, (freq.get(token) ?? 0) + 1);
    }
  }

  if (freq.size === 0) return [];

  // Step 3: Take top N keywords by frequency
  const topKeywords = [...freq.entries()]
    .sort((a, b) => b[1] - a[1])
    .slice(0, Math.min(maxClusters, 8))
    .map(([word]) => word);

  if (topKeywords.length === 0) return [];

  // Step 4: Assign each item to best-matching keyword cluster
  const clusters = new Map<string, number[]>();  // keyword -> item indices
  const unassigned: number[] = [];

  for (let i = 0; i < items.length; i++) {
    const tokens = itemTokenSets[i];
    let bestKeyword = "";
    let bestCount = 0;

    for (const kw of topKeywords) {
      const count = tokens.has(kw) ? 1 : 0;
      if (count > bestCount) {
        bestCount = count;
        bestKeyword = kw;
      }
    }

    if (bestKeyword) {
      const existing = clusters.get(bestKeyword) ?? [];
      clusters.set(bestKeyword, [...existing, i]);
    } else {
      unassigned.push(i);
    }
  }

  // Step 5: Build result, filtering clusters smaller than minClusterSize
  const result: NarrativeClusterInfo[] = [];

  for (const [keyword, indices] of clusters) {
    if (indices.length < minClusterSize) {
      unassigned.push(...indices);
      continue;
    }

    // Get representative titles (up to 3)
    const representativeTitles = indices
      .slice(0, 3)
      .map(i => items[i].title);

    // Get article IDs
    const articleIds = indices.map(i => items[i].id || items[i].link);

    result.push({
      id: result.length + 1,
      label: keyword.charAt(0).toUpperCase() + keyword.slice(1),
      description: null,
      article_count: indices.length,
      article_ids: articleIds,
      representative_titles: representativeTitles,
      percentage: Math.round((indices.length / items.length) * 100),
    });
  }

  // Step 6: Add "Other" cluster if there are unassigned items >= minClusterSize
  if (unassigned.length >= minClusterSize) {
    const representativeTitles = unassigned
      .slice(0, 3)
      .map(i => items[i].title);
    const articleIds = unassigned.map(i => items[i].id || items[i].link);

    result.push({
      id: result.length + 1,
      label: "Other",
      description: null,
      article_count: unassigned.length,
      article_ids: articleIds,
      representative_titles: representativeTitles,
      percentage: Math.round((unassigned.length / items.length) * 100),
    });
  }

  // Step 7: Sort by article_count descending
  return result.sort((a, b) => b.article_count - a.article_count);
}
