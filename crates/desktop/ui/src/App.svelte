<script lang="ts">
  import Sidebar from './lib/components/Sidebar.svelte';
  import ArticleList from './lib/components/ArticleList.svelte';
  import ArticleDetail from './lib/components/ArticleDetail.svelte';
  import FeedDiscovery from './lib/components/FeedDiscovery.svelte';
  import { scrapeArticle, fetchFeed } from './lib/api';
  import type {
    Article,
    Subscription,
    FeedItem,
    Claim,
    DefluffedContent,
    CatalogEntry,
  } from './lib/types';

  // ============================================================================
  // State
  // ============================================================================

  // Subscriptions
  let subscriptions: Subscription[] = $state([]);
  let selectedSubscriptionId: string | null = $state(null);

  // Articles
  let articles: Article[] = $state([]);
  let feedItems: FeedItem[] = $state([]);
  let selectedArticle: Article | null = $state(null);

  // Analysis results
  let claims: Claim[] = $state([]);
  let defluffedContent: DefluffedContent | null = $state(null);

  // UI state
  let isLoadingSubscriptions = $state(false);
  let isLoadingArticles = $state(false);
  let isLoadingAnalysis = $state(false);
  let showFeedDiscovery = $state(false);
  let errorMessage: string | null = $state(null);

  // ============================================================================
  // Persistence (localStorage for now, SQLite later)
  // ============================================================================

  // Load subscriptions from localStorage on mount
  $effect(() => {
    const saved = localStorage.getItem('veracity_subscriptions');
    if (saved) {
      try {
        subscriptions = JSON.parse(saved);
      } catch {
        subscriptions = [];
      }
    }
  });

  // Save subscriptions when they change
  function saveSubscriptions() {
    localStorage.setItem('veracity_subscriptions', JSON.stringify(subscriptions));
  }

  // ============================================================================
  // Handlers
  // ============================================================================

  async function handleSubscriptionSelect(id: string) {
    selectedSubscriptionId = id;
    selectedArticle = null;
    claims = [];
    defluffedContent = null;
    articles = [];
    feedItems = [];
    errorMessage = null;

    const sub = subscriptions.find(s => s.id === id);
    if (!sub) return;

    // Automatically fetch feed items when subscription is selected
    isLoadingArticles = true;

    try {
      const items = await fetchFeed(sub.feed_url);
      feedItems = items;
    } catch (err) {
      console.error('Failed to fetch feed:', err);
      errorMessage = `Failed to fetch feed: ${err instanceof Error ? err.message : String(err)}`;
    } finally {
      isLoadingArticles = false;
    }
  }

  function handleArticleSelect(article: Article) {
    // For already-loaded articles, just display them
    selectedArticle = article;
    
    // Show existing analysis if available
    defluffedContent = {
      original: article.raw_text || article.text,
      cleaned: article.text,
      removed_phrases: [],
      fallacies: [],
      emotional_score: article.emotional_score || 0,
    };
    claims = [];
  }

  async function handleFeedItemSelect(item: FeedItem) {
    console.log('Selected feed item:', item.title);
    isLoadingAnalysis = true;
    errorMessage = null;

    try {
      // Scrape the article using real Tauri command
      const scraped = await scrapeArticle(item.link);
      
      // Convert to Article format
      selectedArticle = {
        id: crypto.randomUUID(),
        url: item.link,
        title: scraped.title || item.title,
        text: scraped.text,
        raw_text: scraped.html || scraped.text,
        author: scraped.byline || (item.authors?.join(', ') ?? null),
        published_at: item.published || null,
        fetched_at: new Date().toISOString(),
        emotional_score: 0, // Will be set by defluffer
        provenance_score: 50, // Default until analyzed
        source_feed: item.source_feed,
      };

      // TODO: Call defluffer and fact extractor
      // For now, show the scraped content
      defluffedContent = {
        original: scraped.text,
        cleaned: scraped.text, // Will be different after defluffing
        removed_phrases: [],
        fallacies: [],
        emotional_score: 0,
      };

      claims = []; // Will be populated by fact extractor
    } catch (err) {
      console.error('Failed to scrape article:', err);
      errorMessage = `Failed to scrape article: ${err instanceof Error ? err.message : String(err)}`;
    } finally {
      isLoadingAnalysis = false;
    }
  }

  async function handleRefresh() {
    if (!selectedSubscriptionId) return;
    // Re-fetch the currently selected subscription
    await handleSubscriptionSelect(selectedSubscriptionId);
  }

  function handleAddFeed() {
    showFeedDiscovery = true;
  }

  function handleSubscribeFromCatalog(entry: CatalogEntry) {
    // Check if already subscribed
    if (subscriptions.some(s => s.feed_url === entry.feed_url)) {
      errorMessage = `Already subscribed to ${entry.name}`;
      return;
    }

    const newSub: Subscription = {
      id: crypto.randomUUID(),
      feed_url: entry.feed_url,
      name: entry.name,
      source_type: entry.category === 'mainstream' ? 'msm' : 
                   entry.category === 'newsletter' ? 'substack' :
                   entry.category === 'government' ? 'government' : 'independent',
      journalist_name: null,
      tags: entry.tags,
      is_active: true,
      last_fetched: null,
      created_at: new Date().toISOString(),
    };

    subscriptions = [...subscriptions, newSub];
    saveSubscriptions();
    showFeedDiscovery = false;
    
    // Auto-select the new subscription
    handleSubscriptionSelect(newSub.id);
  }

  function handleCloseArticle() {
    selectedArticle = null;
    claims = [];
    defluffedContent = null;
  }
</script>

<div class="app">
  <Sidebar
    {subscriptions}
    selectedId={selectedSubscriptionId}
    onSelect={handleSubscriptionSelect}
    onAddFeed={handleAddFeed}
    onRefresh={handleRefresh}
    isLoading={isLoadingSubscriptions}
  />

  <main class="main-content">
    <ArticleList
      {articles}
      {feedItems}
      selectedId={selectedArticle?.id ?? null}
      onSelect={handleArticleSelect}
      onFeedItemSelect={handleFeedItemSelect}
      isLoading={isLoadingArticles}
    />

    <ArticleDetail
      article={selectedArticle}
      {claims}
      {defluffedContent}
      isLoading={isLoadingAnalysis}
      onClose={handleCloseArticle}
    />
  </main>
</div>

<!-- Feed Discovery -->
{#if showFeedDiscovery}
  <FeedDiscovery
    onSubscribe={handleSubscribeFromCatalog}
    onClose={() => (showFeedDiscovery = false)}
  />
{/if}

<!-- Error Toast -->
{#if errorMessage}
  <div class="error-toast" role="alert">
    <span>{errorMessage}</span>
    <button onclick={() => (errorMessage = null)}>Dismiss</button>
  </div>
{/if}

<style>
  .app {
    display: flex;
    height: 100%;
    overflow: hidden;
  }

  .main-content {
    flex: 1;
    display: flex;
    overflow: hidden;
  }

  /* Error Toast */
  .error-toast {
    position: fixed;
    bottom: var(--spacing-lg);
    right: var(--spacing-lg);
    display: flex;
    align-items: center;
    gap: var(--spacing-md);
    padding: var(--spacing-md);
    background-color: rgba(248, 81, 73, 0.9);
    color: white;
    border-radius: var(--border-radius);
    box-shadow: 0 4px 12px rgba(0, 0, 0, 0.3);
    z-index: 200;
  }

  .error-toast button {
    padding: var(--spacing-xs) var(--spacing-sm);
    background-color: rgba(255, 255, 255, 0.2);
    color: white;
  }

  .error-toast button:hover {
    background-color: rgba(255, 255, 255, 0.3);
  }
</style>
