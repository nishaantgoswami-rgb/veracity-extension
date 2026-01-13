<script lang="ts">
  import { onMount } from 'svelte';
  import Sidebar from './lib/components/Sidebar.svelte';
  import ArticleList from './lib/components/ArticleList.svelte';
  import ArticleDetail from './lib/components/ArticleDetail.svelte';
  import FeedDiscovery from './lib/components/FeedDiscovery.svelte';
  import { 
    scrapeArticle, 
    fetchFeed, 
    getSubscriptions, 
    addSubscription, 
    removeSubscription,
    defluffArticle,
    checkOllamaStatus,
    traceProvenance,
    findCommunityNotes,
  } from './lib/api';
  import type {
    Article,
    Subscription,
    FeedItem,
    Claim,
    DefluffedContent,
    CatalogEntry,
    OllamaStatus,
    EvidenceChainInfo,
    CommunityNoteMatchInfo,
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
  let evidenceChain: EvidenceChainInfo | null = $state(null);
  let communityNotes: CommunityNoteMatchInfo | null = $state(null);

  // UI state
  let isLoadingSubscriptions = $state(false);
  let isLoadingArticles = $state(false);
  let isLoadingAnalysis = $state(false);
  let showFeedDiscovery = $state(false);
  let errorMessage: string | null = $state(null);
  
  // Ollama status
  let ollamaStatus: OllamaStatus | null = $state(null);

  // ============================================================================
  // Persistence (SQLite via Tauri)
  // ============================================================================

  // Load subscriptions and check Ollama on mount
  onMount(async () => {
    await loadSubscriptions();
    await checkOllama();
  });
  
  async function checkOllama() {
    try {
      ollamaStatus = await checkOllamaStatus();
      if (!ollamaStatus.available) {
        console.warn('Ollama is not running - analysis features disabled');
      } else if (!ollamaStatus.has_default_model) {
        console.warn('Default model not installed. Run: ollama pull qwen2.5-coder:7b');
      }
    } catch {
      ollamaStatus = null;
      console.warn('Could not check Ollama status');
    }
  }

  async function loadSubscriptions() {
    isLoadingSubscriptions = true;
    try {
      subscriptions = await getSubscriptions();
      console.log('Loaded subscriptions from database:', subscriptions.length);
    } catch (err) {
      console.error('Failed to load subscriptions:', err);
      // Fallback to localStorage for offline/startup race condition
      const saved = localStorage.getItem('veracity_subscriptions');
      if (saved) {
        try {
          subscriptions = JSON.parse(saved);
        } catch {
          subscriptions = [];
        }
      }
    } finally {
      isLoadingSubscriptions = false;
    }
  }

  // ============================================================================
  // Handlers
  // ============================================================================

  async function handleSubscriptionSelect(id: string) {
    selectedSubscriptionId = id;
    selectedArticle = null;
    claims = [];
    defluffedContent = null;
    evidenceChain = null;
    communityNotes = null;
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
    evidenceChain = null;
    communityNotes = null;
  }

  async function handleFeedItemSelect(item: FeedItem) {
    console.log('Selected feed item:', item.title);
    isLoadingAnalysis = true;
    errorMessage = null;
    evidenceChain = null;
    communityNotes = null;

    try {
      // Scrape the article using real Tauri command
      const scraped = await scrapeArticle(item.link);
      
      // Convert to Article format (initial state before analysis)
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

      // Run provenance tracing to find primary sources
      try {
        console.log('Tracing provenance...', { links: scraped.links.length });
        evidenceChain = await traceProvenance(
          item.link,
          scraped.title || item.title,
          scraped.links
        );
        
        // Update article with provenance score
        selectedArticle = {
          ...selectedArticle,
          provenance_score: evidenceChain.credibility_score,
        };
        
        console.log('Provenance trace complete:', {
          score: evidenceChain.credibility_score,
          nodes: evidenceChain.nodes.length,
          has_primary: evidenceChain.has_primary_source,
        });
      } catch (provErr) {
        console.error('Provenance tracing failed:', provErr);
        // Continue without provenance - not critical
      }

      // Check for Community Notes
      try {
        console.log('Checking for Community Notes...');
        communityNotes = await findCommunityNotes(item.link);
        
        if (communityNotes.has_notes) {
          console.log('Community Notes found:', {
            count: communityNotes.note_count,
            exact_match: communityNotes.exact_match,
          });
        }
      } catch (cnErr) {
        console.error('Community Notes search failed:', cnErr);
        // Continue without notes - not critical
      }

      // Run LLM analysis if Ollama is available
      if (ollamaStatus?.available) {
        try {
          console.log('Starting defluff analysis...');
          defluffedContent = await defluffArticle(scraped.text);
          
          // Update article with analysis results
          selectedArticle = {
            ...selectedArticle,
            text: defluffedContent.cleaned,
            emotional_score: defluffedContent.emotional_score,
          };
          
          console.log('Defluff complete:', {
            emotional_score: defluffedContent.emotional_score,
            removed_phrases: defluffedContent.removed_phrases.length,
            fallacies: defluffedContent.fallacies.length,
          });
        } catch (analysisErr) {
          console.error('Analysis failed:', analysisErr);
          // Show scraped content without analysis
          defluffedContent = {
            original: scraped.text,
            cleaned: scraped.text,
            removed_phrases: [],
            fallacies: [],
            emotional_score: 0,
          };
          // Don't show error toast for analysis failure, just log it
        }
      } else {
        // No Ollama - show raw content
        defluffedContent = {
          original: scraped.text,
          cleaned: scraped.text,
          removed_phrases: [],
          fallacies: [],
          emotional_score: 0,
        };
      }

      claims = []; // Will be populated by fact extractor (future task)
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

  async function handleSubscribeFromCatalog(entry: CatalogEntry) {
    // Check if already subscribed
    if (subscriptions.some(s => s.feed_url === entry.feed_url)) {
      errorMessage = `Already subscribed to ${entry.name}`;
      return;
    }

    try {
      // Map catalog category to source type
      const sourceType = entry.category === 'mainstream' ? 'msm' : 
                         entry.category === 'newsletter' ? 'substack' :
                         entry.category === 'government' ? 'government' : 'independent';

      // Save to database via Tauri
      const newSub = await addSubscription(
        entry.feed_url,
        entry.name,
        sourceType,
        entry.tags
      );

      subscriptions = [...subscriptions, newSub];
      showFeedDiscovery = false;
      
      // Auto-select the new subscription
      handleSubscriptionSelect(newSub.id);
    } catch (err) {
      console.error('Failed to add subscription:', err);
      errorMessage = `Failed to subscribe: ${err instanceof Error ? err.message : String(err)}`;
    }
  }

  function handleCloseArticle() {
    selectedArticle = null;
    claims = [];
    defluffedContent = null;
    evidenceChain = null;
    communityNotes = null;
  }

  async function handleUnsubscribe(id: string) {
    try {
      await removeSubscription(id);
      subscriptions = subscriptions.filter(s => s.id !== id);
      
      // If we were viewing this subscription, clear the selection
      if (selectedSubscriptionId === id) {
        selectedSubscriptionId = null;
        feedItems = [];
        selectedArticle = null;
      }
      
      console.log('Removed subscription:', id);
    } catch (err) {
      console.error('Failed to remove subscription:', err);
      errorMessage = `Failed to unsubscribe: ${err instanceof Error ? err.message : String(err)}`;
    }
  }
</script>

<div class="app">
  <Sidebar
    {subscriptions}
    selectedId={selectedSubscriptionId}
    onSelect={handleSubscriptionSelect}
    onAddFeed={handleAddFeed}
    onRefresh={handleRefresh}
    onUnsubscribe={handleUnsubscribe}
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
      {evidenceChain}
      {communityNotes}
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
