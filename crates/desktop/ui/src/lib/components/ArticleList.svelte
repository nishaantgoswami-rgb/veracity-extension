<script lang="ts">
  import type { Article, FeedItem } from '../types';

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
    const articleMap = new Map(articles.map((a) => [a.url, a]));
    const items: Array<{ type: 'article'; data: Article } | { type: 'feedItem'; data: FeedItem }> =
      articles.map((a) => ({ type: 'article' as const, data: a }));

    for (const item of feedItems) {
      if (!articleMap.has(item.link)) {
        items.push({ type: 'feedItem' as const, data: item });
      }
    }

    return items.sort((a, b) => {
      const dateA = a.type === 'article' ? a.data.published_at || a.data.fetched_at : a.data.published;
      const dateB = b.type === 'article' ? b.data.published_at || b.data.fetched_at : b.data.published;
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
    const diffDays = Math.floor(diffHours / 24);

    if (diffHours < 1) return 'Just now';
    if (diffHours < 24) return `${diffHours}h`;
    if (diffDays < 7) return `${diffDays}d`;
    return date.toLocaleDateString(undefined, { month: 'short', day: 'numeric' });
  }

  function getSourceName(item: FeedItem): string {
    if (item.source_feed) {
      try {
        const url = new URL(item.source_feed);
        return url.hostname.replace('www.', '');
      } catch {
        return item.source_feed;
      }
    }
    return '';
  }
</script>

<section class="article-list">
  {#if isLoading}
    <div class="loading-state">
      <div class="spinner"></div>
      <p>Loading articles...</p>
    </div>
  {:else if displayItems.length === 0}
    <div class="empty-state">
      <svg width="48" height="48" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5">
        <path d="M19 20H5a2 2 0 01-2-2V6a2 2 0 012-2h10a2 2 0 012 2v1m2 13a2 2 0 01-2-2V7m2 13a2 2 0 002-2V9a2 2 0 00-2-2h-2m-4-3H9M7 16h6M7 12h10"/>
      </svg>
      <h3>No articles yet</h3>
      <p>Add some feeds to get started</p>
    </div>
  {:else}
    <div class="list-scroll">
      {#each displayItems as item (item.type === 'article' ? item.data.id : item.data.link)}
        {@const isArticle = item.type === 'article'}
        {@const data = item.data}
        {@const itemId = isArticle ? data.id : (data as FeedItem).id || (data as FeedItem).link}
        {@const itemRead = isRead(itemId)}
        
        <button
          class="article-row"
          class:unread={!itemRead}
          class:selected={selectedId === itemId}
          onclick={() => isArticle ? onSelect(data as Article) : onFeedItemSelect(data as FeedItem)}
        >
          {#if !itemRead}
            <span class="unread-dot"></span>
          {/if}
          
          <div class="article-content">
            <div class="article-meta">
              {#if !isArticle && getSourceName(data as FeedItem)}
                <span class="source-name">{getSourceName(data as FeedItem)}</span>
                <span class="meta-sep">·</span>
              {/if}
              <span class="article-time">{formatDate(isArticle ? (data as Article).published_at : (data as FeedItem).published)}</span>
            </div>
            
            <h3 class="article-title">{data.title}</h3>
            
            {#if isArticle && (data as Article).author}
              <p class="article-author">{(data as Article).author}</p>
            {:else if !isArticle && (data as FeedItem).authors?.length > 0}
              <p class="article-author">{(data as FeedItem).authors.join(', ')}</p>
            {/if}
          </div>
        </button>
      {/each}
    </div>
  {/if}
</section>

<style>
  .article-list {
    height: 100%;
    display: flex;
    flex-direction: column;
    background: var(--bg-primary);
  }

  .loading-state,
  .empty-state {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 16px;
    color: var(--text-muted);
    padding: 48px 24px;
    text-align: center;
  }

  .empty-state svg {
    opacity: 0.4;
  }

  .empty-state h3 {
    font-size: 18px;
    font-weight: 600;
    color: var(--text-secondary);
    margin: 0;
  }

  .empty-state p {
    font-size: 14px;
    margin: 0;
  }

  .list-scroll {
    flex: 1;
    overflow-y: auto;
    overflow-x: hidden;
  }

  .article-row {
    display: flex;
    align-items: flex-start;
    gap: 12px;
    width: 100%;
    padding: 16px 20px;
    background: transparent;
    border: none;
    border-bottom: 1px solid rgba(255, 255, 255, 0.06);
    text-align: left;
    cursor: pointer;
    transition: background 0.15s ease;
  }

  .article-row:hover {
    background: rgba(255, 255, 255, 0.03);
  }

  .article-row.selected {
    background: rgba(88, 166, 255, 0.08);
  }

  .article-row:not(.unread) {
    opacity: 0.6;
  }

  .article-row:not(.unread):hover {
    opacity: 0.85;
  }

  .unread-dot {
    flex-shrink: 0;
    width: 8px;
    height: 8px;
    margin-top: 8px;
    background: var(--accent-primary);
    border-radius: 50%;
  }

  .article-content {
    flex: 1;
    min-width: 0;
  }

  .article-meta {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-bottom: 6px;
    font-size: 13px;
    color: var(--text-muted);
  }

  .source-name {
    color: var(--accent-primary);
    font-weight: 500;
  }

  .meta-sep {
    opacity: 0.5;
  }

  .article-time {
    color: var(--text-muted);
  }

  .article-title {
    font-size: 16px;
    font-weight: 500;
    line-height: 1.4;
    color: var(--text-primary);
    margin: 0 0 4px 0;
    
    /* Clamp to 3 lines */
    display: -webkit-box;
    -webkit-line-clamp: 3;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }

  .article-author {
    font-size: 13px;
    color: var(--text-muted);
    margin: 0;
    
    /* Clamp to 1 line */
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
</style>
