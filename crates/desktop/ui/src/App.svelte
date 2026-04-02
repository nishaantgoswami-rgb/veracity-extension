<script lang="ts">
  import { onMount } from 'svelte';
  import { get } from 'svelte/store';
  import { isTauri } from './lib/stores/auth';
  import {
    notificationStore,
    showError,
    showInfo,
    showSuccess,
    dismissNotification,
  } from './lib/stores/notifications';
  import { subscriptions, subscriptionsStore } from './lib/stores/subscriptions';
  import { windowStore, isMaximized } from './lib/stores/window';
  import {
    analyzeArticle,
  } from './lib/services/articleAnalysis';
  import { clusterFeedItems } from './lib/services/clustering';
  import InvestigationWorkspace from './lib/components/InvestigationWorkspace.svelte';
  import { auth, handleOAuthCallback, setupDeepLinkListener } from './lib/stores/auth';

  import {
    fetchSubscriptionArticles,
    getArticles,
    getTopics,
    unfollowTopic,
    checkOllamaStatus,
    getRecentArticles,
    getReadArticleIds,
    markArticleRead,
    getLlmSettings,
    getMonitorCount,
  } from './lib/api';
  import type {
    Article,
    Topic,
    FeedItem,
    ExtractedFact,
    OllamaStatus,
    EvidenceChainInfo,
    CommunityNoteMatchInfo,
    NarrativeClusterInfo,
  } from './lib/types';

  const loadSidebar = () => import('./lib/components/Sidebar.svelte');
  const loadArticleList = () => import('./lib/components/ArticleList.svelte');
  const loadArticleDetail = () => import('./lib/components/ArticleDetail.svelte');
  const loadFeedDiscovery = () => import('./lib/components/FeedDiscovery.svelte');
  const loadWorkspaceLibrary = () => import('./lib/components/WorkspaceLibrary.svelte');
  const loadWorkspaceDetail = () => import('./lib/components/WorkspaceDetail.svelte');
  const loadMonitorPage = () => import('./lib/components/MonitorPage.svelte');
  const loadExportsView = () => import('./lib/components/ExportsView.svelte');
  const loadLoginModal = () => import('./lib/components/LoginModal.svelte');
  const loadSettingsModal = () => import('./lib/components/SettingsModal.svelte');

  // ============================================================================
  // State
  // ============================================================================

  // Subscriptions (use store)
  let selectedSubscriptionId: string | null = $state(null);

  // Topics
  let topics: Topic[] = $state([]);

  // Articles
  let articles: Article[] = $state([]);
  let feedItems: FeedItem[] = $state([]);
  let selectedArticle: Article | null = $state(null);

  // Analysis results
  let extractedFacts: ExtractedFact[] = $state([]);
  let defluffedContent: any = $state(null);
  let evidenceChain: EvidenceChainInfo | null = $state(null);
  let communityNotes: CommunityNoteMatchInfo | null = $state(null);

  // Analysis progress tracking
  let analysisAbortController: AbortController | null = $state(null);
  let currentAnalysisProgress = $state<{stage: string; stageLabel: string; percent: number} | null>(null);

  // Narrative clustering state
  let narrativeClusters: NarrativeClusterInfo[] = $state([]);
  let selectedClusterId: number | null = $state(null);

  // UI state
  let isLoadingArticles = $state(false);
  let isLoadingAnalysis = $state(false);
  let showFeedDiscovery = $state(false);
  let showLoginModal = $state(false);
  let showMobileMenu = $state(false);

  // View navigation state
  let currentView: 'feed' | 'research' | 'library' | 'workspace_detail' | 'sources' | 'discover' | 'exports' | 'settings' | 'monitor' = $state('research');
  let selectedWorkspaceId: string | null = $state(null);

  // Read state tracking
  let readArticleIds: Set<string> = $state(new Set());
  
  // LLM status
  let llmStatus: OllamaStatus | null = $state(null);
  
  // Sidebar collapse state — auto-collapse on web
  let sidebarCollapsed = $state(!isTauri());

  // Monitor update count for sidebar badge
  let monitorUpdateCount = $state(0);
  
  function toggleSidebar() {
    sidebarCollapsed = !sidebarCollapsed;
  }

  // Today view state
  let todayArticles: Article[] = $state([]);
  let todayFeedItems: FeedItem[] = $state([]);
  let isLoadingToday = $state(false);
  let todayLastLoaded: Date | null = $state(null);

  function filterItemsBySelectedCluster(items: FeedItem[]): FeedItem[] {
    if (selectedClusterId === null || narrativeClusters.length === 0) {
      return items;
    }

    const cluster = narrativeClusters.find((candidate) => candidate.id === selectedClusterId);
    if (!cluster) {
      return items;
    }

    const clusterArticleIds = new Set(cluster.article_ids);
    return items.filter((item) => clusterArticleIds.has(item.id || item.link));
  }

  // Derived: feed items filtered by selected cluster
  const filteredFeedItems = $derived.by(() => filterItemsBySelectedCluster(feedItems));
  const filteredTodayFeedItems = $derived.by(() => filterItemsBySelectedCluster(todayFeedItems));

  // Derived: set of subscribed feed URLs for quick lookup
  const subscribedFeedUrls = $derived(new Set($subscriptions.map(s => s.feed_url)));
  const selectedSubscription = $derived($subscriptions.find((sub) => sub.id === selectedSubscriptionId) ?? null);
  const activeSubscriptionCount = $derived($subscriptions.filter((sub) => sub.is_active).length);
  const inactiveSubscriptionCount = $derived($subscriptions.filter((sub) => !sub.is_active).length);

  function getMergedItemCount(storedArticles: Article[], freshItems: FeedItem[]): number {
    const storedUrls = new Set(storedArticles.map((article) => article.url));
    let count = storedArticles.length;

    for (const item of freshItems) {
      if (!storedUrls.has(item.link)) {
        count += 1;
      }
    }

    return count;
  }

  const currentDeskItemCount = $derived(
    selectedSubscriptionId
      ? getMergedItemCount(articles, filteredFeedItems)
      : getMergedItemCount(todayArticles, todayFeedItems)
  );
  const currentDeskTitle = $derived.by(() => {
    if (selectedSubscription) {
      return selectedSubscription.name;
    }

    return 'Live Research Desk';
  });
  const currentDeskDescription = $derived.by(() => {
    if (selectedSubscription) {
      return `Fresh material and saved analysis from ${selectedSubscription.name}.`;
    }

    return 'A unified stream of incoming material across your monitored sources.';
  });
  const sourceTypeBreakdown = $derived.by(() => {
    const counts = new Map<string, number>();

    for (const sub of $subscriptions) {
      const key = sub.source_type || 'other';
      counts.set(key, (counts.get(key) ?? 0) + 1);
    }

    return Array.from(counts.entries()).sort((a, b) => b[1] - a[1]);
  });

  // ============================================================================
  // Persistence (SQLite via Tauri)
  // ============================================================================

  // Consolidated onMount - keyboard shortcuts, window init, and initialization
  onMount(() => {
    let cleanupWindow: (() => void) | undefined;

    // Keyboard shortcut for sidebar toggle (Ctrl+B / Cmd+B)
    function handleKeydown(e: KeyboardEvent) {
      if ((e.ctrlKey || e.metaKey) && e.code === 'KeyB') {
        e.preventDefault();
        e.stopPropagation();
        toggleSidebar();
      }
    }
    window.addEventListener('keydown', handleKeydown, true);

    void (async () => {
      cleanupWindow = await windowStore.init();

      if (isTauri()) {
        await setupDeepLinkListener();
      }

      if (window.location.pathname === '/auth/callback') {
        const success = await handleOAuthCallback();
        window.history.replaceState({}, '', '/');
        if (success) {
          showSuccess('Successfully signed in!');
        }
      }

      await auth.init();

      if (get(auth).user) {
        await loadInitialData();
      } else {
        showLoginModal = true;
      }

      const savedFontSize = localStorage.getItem('veracity_font_size');
      if (savedFontSize === 'small' || savedFontSize === 'medium' || savedFontSize === 'large') {
        document.documentElement.setAttribute('data-font-size', savedFontSize);
        const zoomMap: Record<string, string> = { small: '0.88', medium: '1', large: '1.15' };
        (document.body.style as any).zoom = zoomMap[savedFontSize] ?? '1';
      }

      const savedFontFamily = localStorage.getItem('veracity_font_family');
      if (savedFontFamily) {
        const fontMap: Record<string, string> = {
          'system': "-apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif",
          'inter': "'Inter', sans-serif",
          'dm-sans': "'DM Sans', sans-serif",
          'geist': "'Geist', sans-serif",
          'source-sans': "'Source Sans 3', sans-serif",
          'nunito-sans': "'Nunito Sans', sans-serif",
          'ibm-plex': "'IBM Plex Sans', sans-serif",
        };
        if (fontMap[savedFontFamily]) {
          document.documentElement.style.setProperty('--font-sans', fontMap[savedFontFamily]);
        }
      }

      // Initial monitor count fetch
      try { monitorUpdateCount = await getMonitorCount(); } catch { /* silent */ }
    })();

    // Poll monitor count every 60 seconds
    const monitorPollId = setInterval(async () => {
      try { monitorUpdateCount = await getMonitorCount(); } catch { /* silent */ }
    }, 60_000);

    return () => {
      window.removeEventListener('keydown', handleKeydown, true);
      cleanupWindow?.();
      clearInterval(monitorPollId);
    };
  });
  
  async function loadInitialData() {
    await loadReadState();
    await subscriptionsStore.load();
    await loadTopics();
    await checkLlm();
    await loadTodayView();
  }

  async function checkLlm() {
    try {
      // First get the configured provider - default to openai for cloud-first experience
      let configuredProvider = 'openai';
      try {
        const settings = await getLlmSettings();
        configuredProvider = settings.provider;
      } catch (e) {
        console.warn('Could not get LLM settings, defaulting to openai');
      }
      
      llmStatus = await checkOllamaStatus();
      console.log('LLM Status:', llmStatus);
      
      const isOllama = configuredProvider === 'ollama';

      // Log when LLM is not available (cloud provider or otherwise)
      if (!isOllama && llmStatus && !llmStatus.available) {
        // Cloud provider configured but failed (likely missing API key or models)
        console.log(`Cloud provider ${configuredProvider} not available:`, llmStatus);
        // We don't show a persistent notification here because the user might still be setting it up
        // and cloud providers usually show errors in the Settings modal during testing.
      }
    } catch {
      llmStatus = null;
      // Silent failure - LLM check is non-critical
      console.warn('Could not check LLM status');
    }
  }

  async function loadTopics() {
    try {
      topics = await getTopics();
      console.log('Loaded topics from database:', topics.length);
    } catch (err) {
      console.error('Failed to load topics:', err);
      topics = [];
    }
  }

  /**
   * Load the "Today" view with recent articles from all $subscriptions.
   * Fetches both stored articles from DB and fresh items from feeds.
   */
  async function loadTodayView() {
    // Skip if already loaded recently (within 5 minutes)
    if (todayLastLoaded && (Date.now() - todayLastLoaded.getTime()) < 5 * 60 * 1000) {
      console.log('Today view cached, skipping reload');
      return;
    }

    isLoadingToday = true;

    try {
      // Load stored articles from database
      const storedArticles = await getRecentArticles(100);
      todayArticles = storedArticles;
      console.log('Loaded stored articles for Today:', storedArticles.length);

      // Also fetch fresh items from all active $subscriptions (in parallel)
      const activeSubscriptions = $subscriptions.filter(s => s.is_active);
      const freshItemsPromises = activeSubscriptions.map(async (sub) => {
        try {
          const items = await fetchSubscriptionArticles(sub.feed_url, sub.subscription_type || 'rss');
          return items;
        } catch (err) {
          console.warn(`Failed to fetch ${sub.name}:`, err);
          return [];
        }
      });

      const allFreshItems = await Promise.all(freshItemsPromises);
      const combinedItems = allFreshItems.flat();
      
      // Sort by date (newest first)
      combinedItems.sort((a, b) => {
        const dateA = a.published ? new Date(a.published).getTime() : 0;
        const dateB = b.published ? new Date(b.published).getTime() : 0;
        return dateB - dateA;
      });

      // Limit to most recent 100 items
      todayFeedItems = combinedItems.slice(0, 100);
      console.log('Loaded fresh feed items for Today:', todayFeedItems.length);

      todayLastLoaded = new Date();

      // Trigger narrative clustering on combined items
      narrativeClusters = clusterFeedItems(todayFeedItems);
    } catch (err) {
      console.error('Failed to load Today view:', err);
      showError('Failed to load Today view. Check your connection.', {
        label: 'Retry',
        handler: () => { todayLastLoaded = null; loadTodayView(); },
      });
    } finally {
      isLoadingToday = false;
    }
  }

  // ============================================================================
  // Read State Persistence (SQLite)
  // ============================================================================

  async function loadReadState() {
    try {
      const ids = await getReadArticleIds();
      readArticleIds = new Set(ids);
      console.log(`Loaded ${ids.length} read article IDs from database`);
    } catch (err) {
      console.error('Failed to load read state from database:', err);
      readArticleIds = new Set();
    }
  }

  async function saveReadState(articleId: string) {
    try {
      await markArticleRead(articleId);
    } catch (err) {
      console.error('Failed to save read state to database:', err);
    }
  }

  // ============================================================================
  // Handlers
  // ============================================================================

  async function handleSubscriptionSelect(id: string) {
    // Close feed discovery if open
    showFeedDiscovery = false;
    currentView = 'feed';
    
    selectedSubscriptionId = id;
    selectedArticle = null;
    extractedFacts = [];
    defluffedContent = null;
    evidenceChain = null;
    communityNotes = null;
    articles = [];
    feedItems = [];
    // Reset narrative clustering state
    narrativeClusters = [];
    selectedClusterId = null;

    const sub = $subscriptions.find(s => s.id === id);
    if (!sub) {
      if (!id) {
        await loadTodayView();
      }
      return;
    }

    // Automatically fetch feed items when subscription is selected
    isLoadingArticles = true;

    try {
      const subscriptionType = sub.subscription_type || 'rss';
      const [storedArticlesResult, freshItemsResult] = await Promise.allSettled([
        getArticles(sub.feed_url, 100),
        fetchSubscriptionArticles(sub.feed_url, subscriptionType),
      ]);

      articles = storedArticlesResult.status === 'fulfilled' ? storedArticlesResult.value : [];
      feedItems = freshItemsResult.status === 'fulfilled' ? freshItemsResult.value : [];
      narrativeClusters = clusterFeedItems(feedItems);

      if (storedArticlesResult.status === 'rejected' && freshItemsResult.status === 'rejected') {
        throw freshItemsResult.reason ?? storedArticlesResult.reason;
      }

      if (storedArticlesResult.status === 'rejected') {
        console.warn('Failed to load saved articles for subscription:', storedArticlesResult.reason);
        showInfo(`Loaded fresh material for "${sub.name}", but saved analysis could not be loaded.`);
      }

      if (freshItemsResult.status === 'rejected') {
        console.warn('Failed to refresh feed items for subscription:', freshItemsResult.reason);
        showInfo(`Loaded saved analysis for "${sub.name}", but fresh material could not be refreshed.`);
      }
    } catch (err) {
      console.error('Failed to fetch feed:', err);
      const errorMsg = err instanceof Error ? err.message : String(err);
      const isNetworkError = errorMsg.includes('network') || errorMsg.includes('fetch') || errorMsg.includes('timeout');
      
      showError(
        isNetworkError
          ? `Network error loading "${sub.name}". Check your connection.`
          : `Failed to load "${sub.name}": ${errorMsg}`,
        {
          label: 'Retry',
          handler: () => handleSubscriptionSelect(id),
        }
      );
    } finally {
      isLoadingArticles = false;
    }
  }

  function handleArticleSelect(article: Article) {
    // For already-loaded articles, just display them
    selectedArticle = article;
    
    // Show existing analysis if available - create full ArticleAnalysisResult structure
    defluffedContent = {
      extracted: {
        canonical_url: article.url,
        original_url: article.url,
        title: article.title,
        byline: article.author,
        publish_date: article.published_at,
        cleaned_text: article.text,
        source_classification: { category: 'Unknown', confidence: 0 },
        source_confidence: 0,
        weak_signals: [],
        weak_signals_score: 0,
        html: null,
        links: [],
        word_count: article.text.split(/\s+/).length,
        is_substantive: true,
        is_aggregator: false,
      },
      llm_analysis: {
        original: article.raw_text || article.text,
        cleaned: article.text,
        removed_phrases: [],
        fallacies: [],
        emotional_score: article.emotional_score || 0,
      },
      extraction_error: null,
      llm_available: false,
    };
    extractedFacts = [];
    evidenceChain = null;
    communityNotes = null;
  }

  function createPreviewArticle(item: FeedItem): Article {
    return {
      id: item.id || crypto.randomUUID(),
      url: item.link,
      title: item.title,
      text: item.summary ?? '',
      raw_text: item.summary ?? null,
      author: item.authors[0] ?? null,
      published_at: item.published,
      fetched_at: new Date().toISOString(),
      emotional_score: 0,
      provenance_score: 0,
      source_feed: item.source_feed ?? null,
    };
  }

  async function handleFeedItemSelect(item: FeedItem) {
    // Cancel any in-flight analysis
    analysisAbortController?.abort();
    const abortController = new AbortController();
    analysisAbortController = abortController;
    isLoadingAnalysis = true;
    currentAnalysisProgress = {
      stage: 'scraping',
      stageLabel: 'Fetching article content...',
      percent: 0,
    };
    selectedArticle = createPreviewArticle(item);
    extractedFacts = [];
    defluffedContent = null;
    evidenceChain = null;
    communityNotes = null;

    // Mark as read
    const itemId = item.id || item.link;
    readArticleIds = new Set([...readArticleIds, itemId]);
    // Persist read state to database
    saveReadState(itemId);

    try {
      const result = await analyzeArticle(item, {
        llmAvailable: llmStatus?.available ?? false,
        signal: abortController.signal,
        onProgress: (p) => { currentAnalysisProgress = p; },
      });
      selectedArticle = result.article;
      evidenceChain = result.evidenceChain;
      communityNotes = result.communityNotes;
      defluffedContent = result.defluffed;
      extractedFacts = result.facts;
    } catch (err) {
      if (err instanceof DOMException && err.name === "AbortError") return;
      showError("Failed to analyze article. Please try again.", {
        label: "Retry",
        handler: () => handleFeedItemSelect(item),
      });
    } finally {
      if (analysisAbortController === abortController) {
        isLoadingAnalysis = false;
        analysisAbortController = null;
      }
    }
  }

  async function handleRefresh() {
    if (selectedSubscriptionId) {
      // Re-fetch the currently selected subscription
      await handleSubscriptionSelect(selectedSubscriptionId);
    } else {
      // Refresh Today view - force reload by clearing cache timestamp
      todayLastLoaded = null;
      await loadTodayView();
    }
  }

  function handleAddFeed() {
    showFeedDiscovery = true;
    currentView = 'discover';
  }

  async function handleSubscribeFromCatalog(entry: any) {
    // Check if already subscribed
    if ($subscriptions.some(s => s.feed_url === entry.feed_url)) {
      showInfo(`Already subscribed to ${entry.name}`);
      return;
    }

    try {
      await subscriptionsStore.addFromCatalog(entry.name, entry.feed_url, entry.category);
      showFeedDiscovery = false;
      showSuccess(`Subscribed to ${entry.name}`);

      // Auto-select the new subscription - find it in store
      const newSub = $subscriptions.find(s => s.feed_url === entry.feed_url);
      if (newSub) {
        handleSubscriptionSelect(newSub.id);
      }
    } catch (err) {
      console.error('Failed to add subscription:', err);
      showError(`Failed to subscribe: ${err instanceof Error ? err.message : String(err)}`);
    }
  }

  async function handleSubscribeFromUrl(websiteUrl: string, name: string, feedUrl?: string) {
    const url = feedUrl || websiteUrl;

    // Check if already subscribed
    if ($subscriptions.some(s => s.feed_url === url)) {
      showInfo(`Already subscribed to ${name}`);
      return;
    }

    try {
      await subscriptionsStore.add(url, name);
      showFeedDiscovery = false;
      showSuccess(`Subscribed to ${name}`);
      // Auto-select the new subscription
      const newSub = $subscriptions.find(s => s.feed_url === url);
      if (newSub) {
        handleSubscriptionSelect(newSub.id);
      }
    } catch (err) {
      console.error('Failed to add subscription:', err);
      showError(`Failed to subscribe: ${err instanceof Error ? err.message : String(err)}`);
    }
  }

  async function handleUnfollowTopic(id: string) {
    try {
      await unfollowTopic(id);
      topics = topics.filter(t => t.id !== id);
    } catch (err) {
      console.error('Failed to unfollow topic:', err);
      showError(`Failed to unfollow: ${err instanceof Error ? err.message : String(err)}`);
    }
  }

  function handleCloseArticle() {
    analysisAbortController?.abort();
    analysisAbortController = null;
    isLoadingAnalysis = false;
    currentAnalysisProgress = null;
    selectedArticle = null;
    extractedFacts = [];
    defluffedContent = null;
    evidenceChain = null;
    communityNotes = null;
  }

  async function handleUnsubscribe(id: string) {
    const sub = $subscriptions.find(s => s.id === id);
    try {
      await subscriptionsStore.remove(id);

      // If we were viewing this subscription, clear the selection
      if (selectedSubscriptionId === id) {
        selectedSubscriptionId = null;
        feedItems = [];
        selectedArticle = null;
      }

      if (sub) {
        showSuccess(`Unsubscribed from ${sub.name}`);
      }
    } catch (err) {
      console.error('Failed to remove subscription:', err);
      showError(`Failed to unsubscribe: ${err instanceof Error ? err.message : String(err)}`);
    }
  }
</script>

{#if isTauri()}
<!-- Custom Title Bar (Tauri desktop only) -->
<header class="titlebar" data-tauri-drag-region>
  <div class="titlebar-left" data-tauri-drag-region>
    <div class="titlebar-brand" data-tauri-drag-region>
      <span class="titlebar-title" data-tauri-drag-region>VERACITY</span>
      <span class="titlebar-subtitle" data-tauri-drag-region>Evidence-first research engine</span>
    </div>
    <div class="titlebar-status" data-tauri-drag-region>
      <span class="titlebar-pill" data-tauri-drag-region>{activeSubscriptionCount} active sources</span>
      <span class="titlebar-pill muted" data-tauri-drag-region>{topics.length} tracked topics</span>
    </div>
  </div>
  <div class="titlebar-controls">
    <button class="titlebar-btn minimize" onclick={() => windowStore.minimize()} aria-label="Minimize">
      <svg width="12" height="12" viewBox="0 0 12 12">
        <rect y="5" width="12" height="2" fill="currentColor"/>
      </svg>
    </button>
    <button class="titlebar-btn maximize" onclick={() => windowStore.maximize()} aria-label={$isMaximized ? "Restore" : "Maximize"}>
      {#if $isMaximized}
        <svg width="12" height="12" viewBox="0 0 12 12">
          <path d="M2 4h6v6H2zM4 2h6v6" stroke="currentColor" stroke-width="1.5" fill="none"/>
        </svg>
      {:else}
        <svg width="12" height="12" viewBox="0 0 12 12">
          <rect x="1" y="1" width="10" height="10" stroke="currentColor" stroke-width="1.5" fill="none"/>
        </svg>
      {/if}
    </button>
    <button class="titlebar-btn close" onclick={() => windowStore.close()} aria-label="Close">
      <svg width="12" height="12" viewBox="0 0 12 12">
        <path d="M1 1l10 10M11 1L1 11" stroke="currentColor" stroke-width="1.5"/>
      </svg>
    </button>
  </div>
</header>
{/if}

<div class="app">
  {#if currentView !== 'research'}
    {#await loadSidebar() then module}
      {@const SidebarComponent = module.default}
      <SidebarComponent
        subscriptions={$subscriptions}
        {topics}
        selectedId={selectedSubscriptionId}
        collapsed={sidebarCollapsed}
        currentView={currentView}
        {monitorUpdateCount}
        onSelect={handleSubscriptionSelect}
        onUnsubscribe={handleUnsubscribe}
        onUnfollowTopic={handleUnfollowTopic}
        onShowLogin={() => (showLoginModal = true)}
        onToggleCollapse={toggleSidebar}
        onSwitchView={(view) => { currentView = view; }}
      />
    {/await}
  {/if}

  <main class="main-content">
    {#if currentView === 'research'}
      <InvestigationWorkspace onSwitchView={(view) => { currentView = view; }} />
    {:else if currentView === 'library'}
      {#await loadWorkspaceLibrary() then module}
        {@const WorkspaceLibraryComponent = module.default}
        <WorkspaceLibraryComponent onSelect={(ws) => { selectedWorkspaceId = ws.id; currentView = 'workspace_detail'; }} />
      {/await}
    {:else if currentView === 'workspace_detail' && selectedWorkspaceId}
      {#await loadWorkspaceDetail() then module}
        {@const WorkspaceDetailComponent = module.default}
        <WorkspaceDetailComponent
          workspaceId={selectedWorkspaceId}
          onBack={() => { currentView = 'library'; selectedWorkspaceId = null; }}
        />
      {/await}
    {:else if currentView === 'monitor'}
      {#await loadMonitorPage() then module}
        {@const MonitorPageComponent = module.default}
        <MonitorPageComponent
          onNavigateToWorkspace={(wsId) => { selectedWorkspaceId = wsId; currentView = 'workspace_detail'; }}
        />
      {/await}
    {:else if currentView === 'sources'}
      <header class="content-header">
        <div class="header-left">
          <div class="header-copy">
            <p class="header-kicker">Sourcebook</p>
            <h1 class="content-title">Source Registry</h1>
            <p class="content-subtitle">Manage the source network behind the monitor: inspect what is active, what is stale, and which source types dominate your intake.</p>
          </div>
        </div>
        <div class="header-right">
          <span class="article-count">{$subscriptions.length} sources</span>
          <button class="add-source-btn secondary" onclick={() => currentView = 'discover'}>
            Scout sources
          </button>
        </div>
      </header>
      <div class="article-area sources-area">
        <section class="sourcebook-overview">
          <div class="sourcebook-metric">
            <span class="sourcebook-value">{activeSubscriptionCount}</span>
            <span class="sourcebook-label">active</span>
          </div>
          <div class="sourcebook-metric">
            <span class="sourcebook-value">{inactiveSubscriptionCount}</span>
            <span class="sourcebook-label">inactive</span>
          </div>
          <div class="sourcebook-breakdown">
            <span class="sourcebook-label">mix</span>
            <div class="sourcebook-tags">
              {#each sourceTypeBreakdown.slice(0, 4) as [type, count]}
                <span class="sourcebook-tag">{type} {count}</span>
              {/each}
            </div>
          </div>
        </section>

        <div class="sources-list">
          {#each $subscriptions as sub (sub.id)}
            <article class="source-item">
              <div class="source-info">
                <div class="source-meta-row">
                  <span class="source-badge">{sub.source_type || 'other'}</span>
                  <span class="source-type" class:inactive={!sub.is_active}>
                    {sub.is_active ? 'Active' : 'Inactive'}
                  </span>
                </div>
                <span class="source-name">{sub.name}</span>
                <span class="source-url">{sub.feed_url}</span>
              </div>
              <div class="source-actions">
                <button class="source-action" onclick={() => handleSubscriptionSelect(sub.id)}>
                  Open monitor
                </button>
              </div>
            </article>
          {/each}
          {#if $subscriptions.length === 0}
            <div class="empty-state">
              <p>No sources connected yet</p>
              <button class="add-source-btn" onclick={() => currentView = 'discover'}>
                Scout sources
              </button>
            </div>
          {/if}
        </div>
      </div>
    {:else if currentView === 'discover'}
      <header class="content-header">
        <div class="header-left">
          <div class="header-copy">
            <p class="header-kicker">Scout</p>
            <h1 class="content-title">Find New Research Inputs</h1>
            <p class="content-subtitle">Bring in niche publications, independent analysts, official sources, and any site worth monitoring.</p>
          </div>
        </div>
      </header>
      <div class="article-area">
        {#await loadFeedDiscovery() then module}
          {@const FeedDiscoveryComponent = module.default}
          <FeedDiscoveryComponent
            onSubscribe={handleSubscribeFromCatalog}
            onSubscribeUrl={handleSubscribeFromUrl}
            {subscribedFeedUrls}
          />
        {/await}
      </div>
    {:else if currentView === 'exports'}
      {#await loadExportsView() then module}
        {@const ExportsViewComponent = module.default}
        <ExportsViewComponent />
      {/await}
    {:else if currentView === 'settings'}
      {#await loadSettingsModal() then module}
        {@const SettingsModalComponent = module.default}
        <SettingsModalComponent />
      {/await}
    {:else if showFeedDiscovery}
      <header class="content-header">
        <div class="header-left">
          <div class="header-copy">
            <p class="header-kicker">Scout</p>
            <h1 class="content-title">Add Sources</h1>
            <p class="content-subtitle">Seed the engine with new publications, feeds, and websites to monitor.</p>
          </div>
        </div>
      </header>
      <div class="article-area">
        {#await loadFeedDiscovery() then module}
          {@const FeedDiscoveryComponent = module.default}
          <FeedDiscoveryComponent
            onSubscribe={handleSubscribeFromCatalog}
            onSubscribeUrl={handleSubscribeFromUrl}
            {subscribedFeedUrls}
          />
        {/await}
      </div>
    {:else}
      {#if !selectedArticle}
        <header class="content-header">
          <div class="header-left">
            <div class="header-copy">
              <p class="header-kicker">Monitor</p>
              <h1 class="content-title">{currentDeskTitle}</h1>
              <p class="content-subtitle">{currentDeskDescription}</p>
            </div>
          </div>
          <div class="header-right">
            <span class="article-count">{currentDeskItemCount} items</span>
            {#if narrativeClusters.length > 0}
              <span class="article-count muted">{narrativeClusters.length} narrative clusters</span>
            {/if}
            <button class="icon-button" onclick={handleRefresh} disabled={isLoadingArticles || isLoadingToday} aria-label="Refresh">
              <svg width="18" height="18" viewBox="0 0 16 16" fill="currentColor" class:spinning={isLoadingArticles || isLoadingToday}>
                <path d="M8 3a5 5 0 1 0 4.546 2.914.5.5 0 0 1 .908-.417A6 6 0 1 1 8 2v1z" />
                <path d="M8 4.466V.534a.25.25 0 0 1 .41-.192l2.36 1.966c.12.1.12.284 0 .384L8.41 4.658A.25.25 0 0 1 8 4.466z" />
              </svg>
            </button>
          </div>
        </header>
      {/if}

      <!-- Article Area - shows either list OR detail (full width) -->
      <div class="article-area">
        {#if selectedArticle}
          {#await loadArticleDetail() then module}
            {@const ArticleDetailComponent = module.default}
            <ArticleDetailComponent
              article={selectedArticle}
              facts={extractedFacts}
              {defluffedContent}
              {evidenceChain}
              {communityNotes}
              isLoading={isLoadingAnalysis}
              analysisProgress={currentAnalysisProgress}
              onClose={handleCloseArticle}
            />
          {/await}
        {:else}
          {#await loadArticleList() then module}
            {@const ArticleListComponent = module.default}
            <ArticleListComponent
              articles={selectedSubscriptionId ? articles : todayArticles}
              feedItems={selectedSubscriptionId ? filteredFeedItems : filteredTodayFeedItems}
              selectedId={null}
              heading={currentDeskTitle}
              description={currentDeskDescription}
              subscriptions={$subscriptions}
              onSelect={handleArticleSelect}
              onFeedItemSelect={handleFeedItemSelect}
              isLoading={selectedSubscriptionId ? isLoadingArticles : isLoadingToday}
              {readArticleIds}
              onSwitchView={(view) => { currentView = view; }}
            />
          {/await}
        {/if}
      </div>
    {/if}
  </main>
</div>

<!-- Login Modal -->
{#if showLoginModal}
  {#await loadLoginModal() then module}
    {@const LoginModalComponent = module.default}
    <LoginModalComponent onClose={() => { showLoginModal = false; void loadInitialData(); }} />
  {/await}
{/if}


<!-- Mobile Menu Overlay -->
{#if showMobileMenu}
  <!-- svelte-ignore a11y_click_events_have_key_events a11y_no_static_element_interactions a11y_no_noninteractive_element_interactions -->
  <div class="mobile-menu-overlay" role="button" tabindex="-1" onclick={(e) => { if (e.target === e.currentTarget) showMobileMenu = false; }}>
    <aside class="mobile-menu">
      <header class="mobile-menu-header">
        <h2>Menu</h2>
        <button class="close-menu" aria-label="Close menu" onclick={() => showMobileMenu = false}>
          <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
            <path d="M18 6L6 18M6 6l12 12"/>
          </svg>
        </button>
      </header>
      
      <nav class="mobile-menu-nav">
        <button 
          class="mobile-nav-item" 
          class:active={!selectedSubscriptionId}
          onclick={() => { handleSubscriptionSelect(''); showMobileMenu = false; }}
        >
          <svg width="18" height="18" viewBox="0 0 16 16" fill="currentColor">
            <path d="M4 .5a.5.5 0 0 0-1 0V1H2a2 2 0 0 0-2 2v1h16V3a2 2 0 0 0-2-2h-1V.5a.5.5 0 0 0-1 0V1H4V.5zM16 14V5H0v9a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2z"/>
          </svg>
          Today
        </button>
        <button 
          class="mobile-nav-item"
          onclick={() => { showMobileMenu = false; handleAddFeed(); }}
        >
          <svg width="18" height="18" viewBox="0 0 16 16" fill="currentColor">
            <path d="M8 2a.5.5 0 0 1 .5.5v5h5a.5.5 0 0 1 0 1h-5v5a.5.5 0 0 1-1 0v-5h-5a.5.5 0 0 1 0-1h5v-5A.5.5 0 0 1 8 2z"/>
          </svg>
          Add Feed
        </button>
        
        {#if $subscriptions.length > 0}
          <div class="mobile-menu-divider"></div>
          <p class="mobile-menu-label">Feeds</p>
          {#each $subscriptions as sub}
            <button 
              class="mobile-nav-item"
              class:active={selectedSubscriptionId === sub.id}
              onclick={() => { handleSubscriptionSelect(sub.id); showMobileMenu = false; }}
            >
              {sub.name}
            </button>
          {/each}
        {/if}
      </nav>
      

    </aside>
  </div>
{/if}

<!-- Notifications -->
{#if $notificationStore.length > 0}
  <div class="notification-container" aria-live="polite" aria-label="Notifications" role="status">
    {#each $notificationStore as notification (notification.id)}
      <div class="notification notification-{notification.type}" role="alert">
        <div class="notification-icon">
          {#if notification.type === 'error'}
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
              <circle cx="12" cy="12" r="10"/>
              <path d="M15 9l-6 6M9 9l6 6"/>
            </svg>
          {:else if notification.type === 'warning'}
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
              <path d="M10.29 3.86L1.82 18a2 2 0 0 0 1.71 3h16.94a2 2 0 0 0 1.71-3L13.71 3.86a2 2 0 0 0-3.42 0z"/>
              <path d="M12 9v4M12 17h.01"/>
            </svg>
          {:else if notification.type === 'success'}
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
              <circle cx="12" cy="12" r="10"/>
              <path d="M9 12l2 2 4-4"/>
            </svg>
          {:else}
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
              <circle cx="12" cy="12" r="10"/>
              <path d="M12 16v-4M12 8h.01"/>
            </svg>
          {/if}
        </div>
        <span class="notification-message">{notification.message}</span>
        <div class="notification-actions">
          {#if notification.action}
            <button class="notification-action" onclick={notification.action.handler}>
              {notification.action.label}
            </button>
          {/if}
          <button class="notification-dismiss" onclick={() => dismissNotification(notification.id)} aria-label="Dismiss">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
              <path d="M18 6L6 18M6 6l12 12"/>
            </svg>
          </button>
        </div>
      </div>
    {/each}
  </div>
{/if}

<style>

  /* Custom Title Bar */
  .titlebar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    height: 38px;
    background: var(--bg-input);
    border-bottom: 1px solid var(--bg-elevated);
    padding: 0 12px;
    user-select: none;
    -webkit-app-region: drag;
    flex-shrink: 0;
  }

  .titlebar-left {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
  }

  .titlebar-brand {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .titlebar-subtitle {
    font-size: 10px;
    letter-spacing: 0.04em;
    color: var(--text-tertiary);
  }

  .titlebar-status {
    display: flex;
    gap: 8px;
    min-width: 0;
  }

  .titlebar-pill {
    padding: 4px 8px;
    border-radius: 999px;
    background: var(--glass-border-glow);
    color: var(--text-secondary);
    font-size: 11px;
    white-space: nowrap;
  }

  .titlebar-pill.muted {
    background: var(--glass-border-light);
    color: var(--text-secondary);
  }

  .titlebar-title {
    font-size: 12px;
    font-weight: 700;
    letter-spacing: 0.1em;
    color: var(--accent-primary);
    text-shadow: 0 0 20px color-mix(in srgb, var(--accent-primary) 40%, transparent);
  }

  .titlebar-controls {
    display: flex;
    align-items: center;
    gap: 4px;
    -webkit-app-region: no-drag;
  }

  .titlebar-btn {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 36px;
    height: 28px;
    background: transparent;
    border: none;
    border-radius: 4px;
    color: var(--text-secondary);
    cursor: pointer;
    transition: all 0.15s ease;
    padding: 0;
  }

  .titlebar-btn:hover {
    background: var(--glass-border);
    color: var(--text-primary);
  }

  .titlebar-btn.close:hover {
    background: var(--accent-danger);
    color: var(--text-inverse);
  }

  .app {
    display: flex;
    height: 100%;
    overflow: hidden;
  }

  :global(body.tauri) .app {
    height: calc(100% - 38px);
  }

  /* Main content area (everything except left sidebar) */
  .main-content {
    flex: 1;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    background: var(--bg-primary);
    min-width: 0;
  }

  /* Content header with source name, search, and controls */
  .content-header {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: 24px;
    padding: 22px 24px 18px;
    background: var(--glass-bg-dark);
    border-bottom: 1px solid var(--border-color-muted);
    flex-shrink: 0;
  }

  .header-left {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
    flex: 1;
    overflow: hidden;
  }

  .content-title {
    font-size: 1.55rem;
    font-family: var(--font-serif, Georgia, serif);
    font-weight: 600;
    color: var(--text-primary);
    margin: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .article-count {
    font-size: 0.76rem;
    color: var(--text-secondary);
    background: var(--glass-border-glow);
    padding: 8px 12px;
    border-radius: 999px;
    flex-shrink: 0;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }

  .article-count.muted {
    color: var(--text-secondary);
    background: var(--glass-border-light);
  }

  .header-right {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-shrink: 0;
  }

  .header-copy {
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
  }

  .header-kicker {
    margin: 0;
    font-size: 0.72rem;
    text-transform: uppercase;
    letter-spacing: 0.14em;
    color: var(--text-tertiary);
  }

  .content-subtitle {
    margin: 0;
    font-size: 0.92rem;
    line-height: 1.55;
    color: var(--text-secondary);
    max-width: 72ch;
  }

  /* Icon button in header */
  .icon-button {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 32px;
    height: 32px;
    padding: 0;
    background: var(--glass-bg-light);
    border: 1px solid var(--glass-border);
    border-radius: 8px;
    cursor: pointer;
    color: var(--text-secondary);
    transition: all 0.2s;
  }

  .icon-button:hover:not(:disabled) {
    background: var(--bg-secondary);
    color: var(--text-primary);
    border-color: var(--glass-border-hover);
  }

  .icon-button:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }

  /* Article area - full width for either list or detail */
  .article-area {
    flex: 1;
    display: flex;
    overflow: hidden;
  }

  /* Both list and detail take full width */
  .article-area :global(.article-list),
  .article-area :global(.article-detail) {
    flex: 1;
    width: 100%;
  }

  /* Notification System */
  .notification-container {
    position: fixed;
    bottom: var(--spacing-lg);
    right: var(--spacing-lg);
    display: flex;
    flex-direction: column;
    gap: var(--spacing-sm);
    z-index: 200;
    max-width: 420px;
  }

  .notification {
    display: flex;
    align-items: flex-start;
    gap: var(--spacing-sm);
    padding: var(--spacing-md);
    border-radius: var(--border-radius);
    box-shadow: var(--shadow-sm);
    animation: slideIn 0.2s ease-out;
  }

  @keyframes slideIn {
    from {
      opacity: 0;
      transform: translateX(20px);
    }
    to {
      opacity: 1;
      transform: translateX(0);
    }
  }

  .notification-error {
    background-color: color-mix(in srgb, var(--accent-danger) 95%, transparent);
    color: var(--text-inverse);
    border-left: 3px solid var(--accent-danger);
  }

  .notification-warning {
    background-color: color-mix(in srgb, var(--accent-warning) 95%, transparent);
    color: var(--text-inverse);
    border-left: 3px solid var(--accent-warning);
  }

  .notification-success {
    background-color: color-mix(in srgb, var(--accent-success) 95%, transparent);
    color: var(--text-inverse);
    border-left: 3px solid var(--accent-success);
  }

  .notification-info {
    background-color: color-mix(in srgb, var(--accent-primary) 95%, transparent);
    color: var(--text-inverse);
    border-left: 3px solid var(--accent-primary);
  }

  .notification-icon {
    flex-shrink: 0;
    width: 20px;
    height: 20px;
  }

  .notification-icon svg {
    width: 100%;
    height: 100%;
  }

  .notification-message {
    flex: 1;
    font-size: 0.875rem;
    line-height: 1.4;
  }

  .notification-actions {
    display: flex;
    align-items: center;
    gap: var(--spacing-xs);
    flex-shrink: 0;
  }

  .notification-action {
    padding: 4px 10px;
    background-color: var(--glass-border-hover);
    border: none;
    border-radius: 4px;
    color: var(--text-inverse);
    font-size: 0.8rem;
    font-weight: 500;
    cursor: pointer;
    transition: background-color 0.15s;
  }

  .notification-action:hover {
    background-color: var(--border-focus);
  }

  .notification-dismiss {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 24px;
    height: 24px;
    padding: 0;
    background: transparent;
    border: none;
    border-radius: 50%;
    color: var(--text-secondary);
    cursor: pointer;
    transition: all 0.15s;
  }

  .notification-dismiss:hover {
    background-color: var(--glass-border);
    color: var(--text-inverse);
  }

  .notification-dismiss svg {
    width: 14px;
    height: 14px;
  }

  /* Menu button - hidden on wide screens, shown on narrow */
  .menu-button {
    display: none !important;
    visibility: hidden;
  }

  @media (max-width: 900px) {
    .titlebar-status {
      display: none;
    }

    .content-header {
      align-items: flex-start;
      flex-direction: column;
      padding: 18px 16px 16px;
    }

    .menu-button {
      display: flex !important;
      visibility: visible;
      align-items: center;
      justify-content: center;
      width: 36px;
      height: 36px;
      background: transparent;
      border: none;
      border-radius: 8px;
      color: var(--text-secondary);
      cursor: pointer;
      transition: all 0.15s;
      flex-shrink: 0;
    }

    .menu-button:hover {
      background: var(--bg-tertiary);
      color: var(--text-primary);
    }
  }

  /* Mobile Menu Overlay */
  .mobile-menu-overlay {
    position: fixed;
    inset: 0;
    background: var(--overlay-bg);
    backdrop-filter: blur(4px);
    z-index: 100;
    animation: fadeIn 0.15s ease;
  }

  @keyframes fadeIn {
    from { opacity: 0; }
    to { opacity: 1; }
  }

  .mobile-menu {
    position: absolute;
    left: 0;
    top: 0;
    bottom: 0;
    width: 280px;
    max-width: 80vw;
    background: var(--bg-primary);
    border-right: 1px solid var(--glass-border);
    display: flex;
    flex-direction: column;
    animation: slideIn 0.2s ease;
  }

  @keyframes slideIn {
    from { transform: translateX(-100%); }
    to { transform: translateX(0); }
  }

  .mobile-menu-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 16px 20px;
    border-bottom: 1px solid var(--glass-border);
  }

  .mobile-menu-header h2 {
    font-size: 18px;
    font-weight: 600;
    margin: 0;
  }

  .close-menu {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 32px;
    height: 32px;
    background: transparent;
    border: none;
    border-radius: 8px;
    color: var(--text-secondary);
    cursor: pointer;
  }

  .close-menu:hover {
    background: var(--bg-tertiary);
    color: var(--text-primary);
  }

  .mobile-menu-nav {
    flex: 1;
    overflow-y: auto;
    padding: 12px;
  }

  .mobile-nav-item {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    padding: 12px 16px;
    background: transparent;
    border: none;
    border-radius: 8px;
    color: var(--text-secondary);
    font-size: 15px;
    text-align: left;
    cursor: pointer;
    transition: all 0.15s;
  }

  .mobile-nav-item:hover {
    background: var(--bg-tertiary);
    color: var(--text-primary);
  }

  .mobile-nav-item.active {
    background: color-mix(in srgb, var(--accent-primary) 15%, transparent);
    color: var(--accent-primary);
  }

  .mobile-menu-divider {
    height: 1px;
    background: var(--glass-border);
    margin: 12px 0;
  }

  .mobile-menu-label {
    font-size: 12px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--text-muted);
    padding: 8px 16px;
    margin: 0;
  }

  /* Spinning animation for refresh button */
  .spinning {
    animation: spin 1s linear infinite;
  }

  @keyframes spin {
    from { transform: rotate(0deg); }
    to { transform: rotate(360deg); }
  }

  /* Sources View */
  .sources-area {
    padding: 16px 24px;
    overflow-y: auto;
  }

  .sourcebook-overview {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 12px;
    max-width: 980px;
    margin-bottom: 18px;
  }

  .sourcebook-metric,
  .sourcebook-breakdown {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 18px;
    border-radius: 18px;
    border: 1px solid var(--border-color-muted);
    background: var(--glass-bg-dark);
  }

  .sourcebook-value {
    font-size: 1.5rem;
    font-weight: 700;
    color: var(--text-primary);
  }

  .sourcebook-label {
    font-size: 0.72rem;
    letter-spacing: 0.12em;
    text-transform: uppercase;
    color: var(--text-tertiary);
  }

  .sourcebook-tags {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  .sourcebook-tag,
  .source-badge {
    padding: 5px 9px;
    border-radius: 999px;
    background: var(--glass-border);
    color: var(--text-secondary);
    font-size: 0.72rem;
    text-transform: uppercase;
    letter-spacing: 0.08em;
  }

  .sources-list {
    display: flex;
    flex-direction: column;
    gap: 12px;
    max-width: 980px;
  }

  .source-item {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 20px;
    padding: 20px;
    background: var(--glass-bg-dark);
    border: 1px solid var(--border-color-muted);
    border-radius: 18px;
    transition: all 0.15s ease;
    text-align: left;
    width: 100%;
  }

  .source-item:hover {
    background: var(--glass-bg);
    border-color: var(--glass-border-hover);
  }

  .source-meta-row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }

  .source-info {
    display: flex;
    flex-direction: column;
    gap: 10px;
    min-width: 0;
    flex: 1;
  }

  .source-name {
    font-size: 1.08rem;
    font-weight: 600;
    color: var(--text-primary);
  }

  .source-url {
    font-size: 0.8rem;
    color: var(--text-tertiary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .source-type {
    font-size: 0.75rem;
    padding: 5px 9px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--accent-success) 15%, transparent);
    color: var(--accent-success);
    flex-shrink: 0;
  }

  .source-type.inactive {
    background: color-mix(in srgb, var(--accent-danger) 15%, transparent);
    color: var(--accent-danger);
  }

  .sources-list .empty-state {
    text-align: center;
    padding: 48px 24px;
    color: var(--text-secondary);
  }

  .source-actions {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-shrink: 0;
  }

  .source-action {
    padding: 10px 14px;
    border: 1px solid var(--border-color);
    border-radius: 12px;
    background: var(--glass-border-light);
    color: var(--text-primary);
    cursor: pointer;
  }

  .add-source-btn {
    padding: 10px 20px;
    background: var(--accent-primary);
    border: none;
    border-radius: 8px;
    color: var(--text-inverse);
    font-size: 0.9rem;
    cursor: pointer;
    transition: all 0.15s ease;
  }

  .add-source-btn:hover {
    background: var(--accent-primary-hover);
  }

  .add-source-btn.secondary {
    margin-top: 0;
    background: var(--glass-border-light);
    border: 1px solid var(--border-color-muted);
    color: var(--text-primary);
  }

  @media (max-width: 900px) {
    .sourcebook-overview {
      grid-template-columns: 1fr;
    }

    .source-item {
      flex-direction: column;
      align-items: stretch;
    }

    .source-actions {
      justify-content: flex-start;
    }
  }

</style>
