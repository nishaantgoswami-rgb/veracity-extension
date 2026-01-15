<script lang="ts">
  import type { Article, FeedItem } from '../types';
  import { getProvenanceColor } from '../types';

  interface Props {
    articles: Article[];
    feedItems: FeedItem[];
    selectedId: string | null;
    onSelect: (article: Article) => void;
    onFeedItemSelect: (item: FeedItem) => void;
    isLoading: boolean;
    readArticleIds: Set<string>;
  }

  let { 
    articles, 
    feedItems, 
    selectedId, 
    onSelect, 
    onFeedItemSelect, 
    isLoading,
    readArticleIds = new Set(),
  }: Props = $props();

  function isRead(id: string): boolean {
    return readArticleIds.has(id);
  }

  // Combine articles and feed items, prioritizing stored articles
  let displayItems = $derived.by(() => {
    // Map of URL -> Article for quick lookup
    const articleMap = new Map(articles.map((a) => [a.url, a]));

    // Start with all articles
    const items: Array<{ type: 'article'; data: Article } | { type: 'feedItem'; data: FeedItem }> =
      articles.map((a) => ({ type: 'article' as const, data: a }));

    // Add feed items that don't have a corresponding article
    for (const item of feedItems) {
      if (!articleMap.has(item.link)) {
        items.push({ type: 'feedItem' as const, data: item });
      }
    }

    // Sort by date (newest first)
    return items.sort((a, b) => {
      const dateA =
        a.type === 'article' ? a.data.published_at || a.data.fetched_at : a.data.published;
      const dateB =
        b.type === 'article' ? b.data.published_at || b.data.fetched_at : b.data.published;
      if (!dateA) return 1;
      if (!dateB) return -1;
      return new Date(dateB).getTime() - new Date(dateA).getTime();
    });
  });

  function formatDate(dateStr: string | null): string {
    if (!dateStr) return '';
    const date = new Date(dateStr);
    const now = new Date();
    const diffMs = now.getTime() - date.getTime();
    const diffHours = Math.floor(diffMs / (1000 * 60 * 60));

    if (diffHours < 1) return 'Just now';
    if (diffHours < 24) return `${diffHours}h ago`;
    if (diffHours < 48) return 'Yesterday';
    return date.toLocaleDateString(undefined, { month: 'short', day: 'numeric' });
  }

</script>

<section class="article-list">
  <header class="list-header">
    <h2>Articles</h2>
    <span class="article-count text-secondary">{displayItems.length} items</span>
  </header>

  <div class="list-content">
    {#if isLoading}
      <div class="loading-state">
        <span class="spinner"></span>
        <p class="text-secondary">Loading articles...</p>
      </div>
    {:else if displayItems.length === 0}
      <div class="empty-state">
        <h3>No articles</h3>
        <p class="text-secondary">Select a subscription to view articles</p>
      </div>
    {:else}
      <ul class="articles">
        {#each displayItems as item (item.type === 'article' ? item.data.id : item.data.link)}
          {#if item.type === 'article'}
            {@const article = item.data}
            <li>
              <button
                class="article-item"
                class:selected={selectedId === article.id}
                class:read={isRead(article.id)}
                onclick={() => onSelect(article)}
              >
                <div class="article-header">
                  <span class="article-date">{formatDate(article.published_at)}</span>
                  <span
                    class="provenance-badge {getProvenanceColor(article.provenance_score)}"
                    title="Provenance score: {article.provenance_score}%"
                  >
                    {article.provenance_score}%
                  </span>
                </div>
                <h3 class="article-title">{article.title}</h3>
                {#if article.author}
                  <p class="article-author text-muted">{article.author}</p>
                {/if}
              </button>
            </li>
          {:else}
            {@const feedItem = item.data}
            {@const itemId = feedItem.id || feedItem.link}
            <li>
              <button
                class="article-item"
                class:read={isRead(itemId)}
                onclick={() => onFeedItemSelect(feedItem)}
              >
                <div class="article-header">
                  <span class="article-date">{formatDate(feedItem.published)}</span>
                  {#if !isRead(itemId)}
                    <span class="unprocessed-badge">New</span>
                  {/if}
                </div>
                <h3 class="article-title">{feedItem.title}</h3>
                {#if feedItem.authors.length > 0}
                  <p class="article-author text-muted">{feedItem.authors.join(', ')}</p>
                {/if}
              </button>
            </li>
          {/if}
        {/each}
      </ul>

      <!-- Feed Info -->
      <div class="feed-info">
        <span class="feed-info-text">
          Showing all {displayItems.length} items from feed
        </span>
      </div>
    {/if}
  </div>
</section>

<style>
  .article-list {
    width: 350px;
    height: 100%;
    display: flex;
    flex-direction: column;
    background: linear-gradient(180deg, var(--glass-bg-dark) 0%, rgba(8, 11, 16, 0.95) 100%);
    backdrop-filter: blur(12px) saturate(150%);
    -webkit-backdrop-filter: blur(12px) saturate(150%);
    border-right: 1px solid var(--glass-border);
    box-shadow: inset -1px 0 0 rgba(255, 255, 255, 0.02);
  }

  .list-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: var(--spacing-md);
    border-bottom: 1px solid var(--glass-border-light);
    background: linear-gradient(180deg, rgba(255,255,255,0.03) 0%, transparent 100%);
  }

  .list-header h2 {
    font-size: var(--font-size-md);
  }

  .article-count {
    font-size: var(--font-size-sm);
  }

  .list-content {
    flex: 1;
    overflow-y: auto;
  }

  .loading-state {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    padding: var(--spacing-xl);
    gap: var(--spacing-md);
  }

  .articles {
    list-style: none;
  }

  .article-item {
    display: block;
    width: 100%;
    padding: var(--spacing-md);
    background: transparent;
    border-radius: 0;
    border-bottom: 1px solid var(--glass-border-light);
    text-align: left;
    transition: all 0.15s ease;
  }

  .article-item:hover {
    background: linear-gradient(90deg, rgba(255,255,255,0.03) 0%, transparent 100%);
  }

  .article-item.selected {
    background: linear-gradient(90deg, rgba(88, 166, 255, 0.15) 0%, rgba(88, 166, 255, 0.03) 100%);
    border-left: 2px solid var(--accent-primary);
    box-shadow: inset 0 0 30px rgba(88, 166, 255, 0.08);
  }

  .article-item.unprocessed {
    opacity: 0.85;
  }

  .article-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: var(--spacing-xs);
  }

  .article-date {
    font-size: var(--font-size-xs);
    color: var(--text-muted);
  }

  .provenance-badge {
    font-size: var(--font-size-xs);
    font-weight: 600;
  }

  .unprocessed-badge {
    font-size: var(--font-size-xs);
    padding: 1px 6px;
    border-radius: 8px;
    background-color: rgba(88, 166, 255, 0.2);
    color: var(--accent-primary);
  }

  .article-title {
    font-size: var(--font-size-md);
    font-weight: 500;
    line-height: 1.3;
    margin-bottom: var(--spacing-xs);
    color: var(--text-primary);
  }

  .article-author {
    font-size: var(--font-size-xs);
    margin-bottom: var(--spacing-xs);
  }

  .article-excerpt {
    font-size: var(--font-size-sm);
    line-height: 1.4;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }

  /* Read state */
  .article-item.read {
    opacity: 0.7;
  }

  .article-item.read .article-title {
    color: var(--text-secondary);
  }

  .article-item.read:hover {
    opacity: 1;
  }

  /* Feed info */
  .feed-info {
    padding: var(--spacing-md);
    text-align: center;
    border-top: 1px solid var(--border-color-muted);
  }

  .feed-info-text {
    font-size: var(--font-size-xs);
    color: var(--text-muted);
  }
</style>
