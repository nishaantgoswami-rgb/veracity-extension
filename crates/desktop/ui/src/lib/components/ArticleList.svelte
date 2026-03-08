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
        return '';
      }
    }
    return '';
  }

  function getSummary(item: FeedItem): string {
    if (item.summary) {
      // Strip HTML and limit length
      const text = item.summary.replace(/<[^>]*>/g, '').trim();
      return text.length > 150 ? text.slice(0, 150) + '...' : text;
    }
    return '';
  }
</script>

<section class="article-list">
  {#if isLoading}
    <div class="loading-state" role="status" aria-live="polite" aria-label="Loading articles">
      <div class="spinner"></div>
      <p>Loading...</p>
    </div>
  {:else if displayItems.length === 0}
    <div class="empty-state" role="status">
      <p>No articles yet</p>
    </div>
  {:else}
    <div class="list-scroll">
      {#each displayItems as item (item.type === 'article' ? item.data.id : item.data.link)}
        {@const isArticle = item.type === 'article'}
        {@const data = item.data}
        {@const itemId = isArticle ? data.id : (data as FeedItem).id || (data as FeedItem).link}
        {@const itemRead = isRead(itemId)}
        {@const feedItem = isArticle ? null : data as FeedItem}
        {@const article = isArticle ? data as Article : null}
        
        <button
          class="article-card"
          class:read={itemRead}
          class:has-image={feedItem?.image_url}
          onclick={() => isArticle ? onSelect(data as Article) : onFeedItemSelect(data as FeedItem)}
        >
          <div class="article-content">
            <h3 class="title">{data.title}</h3>
            
            <div class="meta">
              {#if feedItem && getSourceName(feedItem)}
                <span class="source">{getSourceName(feedItem)}</span>
              {/if}
              <span class="time">{formatDate(isArticle ? article?.published_at : feedItem?.published)}</span>
              {#if feedItem?.authors?.length}
                <span class="author">{feedItem.authors[0]}</span>
              {:else if article?.author}
                <span class="author">{article.author}</span>
              {/if}
            </div>

            {#if feedItem && getSummary(feedItem)}
              <p class="summary">{getSummary(feedItem)}</p>
            {/if}
          </div>

          {#if feedItem?.image_url}
            <div class="article-image">
              <img src={feedItem.image_url} alt="" loading="lazy" />
            </div>
          {/if}
        </button>
      {/each}
    </div>
  {/if}
</section>

<style>
  .article-list {
    height: 100%;
    background: #161b22;
    /* Prevent text compression on narrow viewports */
    -webkit-text-size-adjust: 100%;
    text-size-adjust: 100%;
  }

  .loading-state,
  .empty-state {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    height: 100%;
    color: #8b949e;
    gap: 12px;
  }

  .list-scroll {
    height: 100%;
    overflow-y: auto;
    padding: 16px 24px;
  }

  .article-card {
    display: flex;
    gap: 24px;
    width: 100%;
    margin-bottom: 20px;
    padding: 32px 28px;
    background: rgba(255, 255, 255, 0.015);
    border: none;
    border-radius: 8px;
    text-align: left;
    cursor: pointer;
    transition: background 0.15s;
  }

  .article-card:hover {
    background: rgba(255, 255, 255, 0.05);
  }

  .article-card.read {
    opacity: 0.5;
  }

  .article-card.read:hover {
    opacity: 0.7;
  }

  .article-content {
    flex: 1;
    min-width: 0;
  }

  .article-image {
    flex-shrink: 0;
    width: 140px;
    height: 100px;
    border-radius: 8px;
    overflow: hidden;
    background: rgba(255, 255, 255, 0.05);
  }

  .article-image img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .title {
    font-size: var(--font-size-lg, 16px);
    font-weight: 600;
    line-height: 1.9;
    letter-spacing: 0.02em;
    color: #e6edf3;
    margin: 0 0 20px 0;
  }

  .article-card.read .title {
    font-weight: 500;
    color: #a0a0a0;
  }

  .meta {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 20px;
    font-size: var(--font-size-sm, 13px);
    line-height: 1.6;
    letter-spacing: 0.01em;
    color: #7d8590;
    margin-bottom: 20px;
  }

  .source {
    color: #58a6ff;
  }

  .time, .author {
    color: #7d8590;
  }

  .summary {
    font-size: var(--font-size-md, 14px);
    font-weight: 400;
    line-height: 2;
    letter-spacing: 0.025em;
    color: #9198a1;
    margin: 0;
  }

  /* Responsive - narrow screens: only adjust padding, not fonts */
  @media (max-width: 900px) {
    .list-scroll {
      padding: 12px 16px;
    }

    .article-card {
      padding: 20px 16px;
      margin-bottom: 12px;
    }

    .article-image {
      width: 80px;
      height: 60px;
    }
  }

  /* Very narrow - hide image, single column */
  @media (max-width: 600px) {
    .article-card {
      flex-direction: column;
      gap: 16px;
    }

    .article-image {
      width: 100%;
      height: 150px;
      order: -1;
    }
  }
</style>
