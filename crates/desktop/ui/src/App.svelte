<script lang="ts">
  import { onMount } from 'svelte';
  import { isTauri } from './lib/stores/auth';
  import Sidebar from './lib/components/Sidebar.svelte';
  import ArticleList from './lib/components/ArticleList.svelte';
  import ArticleDetail from './lib/components/ArticleDetail.svelte';
  import FeedDiscovery from './lib/components/FeedDiscovery.svelte';
  import ResearchWorkspace from './lib/components/ResearchWorkspace.svelte';
  import WorkspaceLibrary from './lib/components/WorkspaceLibrary.svelte';
  import ExportsView from './lib/components/ExportsView.svelte';
  
  import LoginModal from './lib/components/LoginModal.svelte';
  import SettingsModal from './lib/components/SettingsModal.svelte';
  import { auth, handleOAuthCallback, setupDeepLinkListener } from './lib/stores/auth';



  // Window controls - only in Tauri mode
  let isMaximized = $state(false);
  let appWindow: any = null;

  async function minimizeWindow() {
    if (appWindow) await appWindow.minimize();
  }

  async function toggleMaximize() {
    if (appWindow) {
      await appWindow.toggleMaximize();
      isMaximized = await appWindow.isMaximized();
    }
  }

  async function closeWindow() {
    if (appWindow) await appWindow.close();
  }

  // Check maximize state on mount
  onMount(async () => {
    if (isTauri()) {
      const { getCurrentWindow } = await import('@tauri-apps/api/window');
      appWindow = getCurrentWindow();
      isMaximized = await appWindow.isMaximized();
      // Listen for maximize changes
      await appWindow.onResized(async () => {
        isMaximized = await appWindow.isMaximized();
      });
    }
    
    // Load font size preference
    const savedFontSize = localStorage.getItem('veracity_font_size');
    if (savedFontSize === 'small' || savedFontSize === 'medium' || savedFontSize === 'large') {
      document.documentElement.setAttribute('data-font-size', savedFontSize);
    }
  });
  import { 
    scrapeArticle, 
    fetchSubscriptionArticles,
    getSubscriptions, 
    addSubscription, 
    removeSubscription,
    getTopics,
    unfollowTopic,
    defluffArticle,
    checkOllamaStatus,
    traceProvenance,
    findCommunityNotes,
    generateHeuristicLabel,
    getRecentArticles,
    saveArticle,
    extractFacts,
    getReadArticleIds,
    markArticleRead,
    getLlmSettings,
  } from './lib/api';
  import type {
    Article,
    Subscription,
    Topic,
    FeedItem,
    ExtractedFact,
    DefluffedContent,
    ArticleAnalysisResult,
    CatalogEntry,
    OllamaStatus,
    EvidenceChainInfo,
    CommunityNoteMatchInfo,
    NarrativeClusterInfo,
    ResearchMode,
  } from './lib/types';

  // ============================================================================
  // State
  // ============================================================================

  // Subscriptions
  let subscriptions: Subscription[] = $state([]);
  let selectedSubscriptionId: string | null = $state(null);

  // Topics
  let topics: Topic[] = $state([]);

  // Articles
  let articles: Article[] = $state([]);
  let feedItems: FeedItem[] = $state([]);
  let selectedArticle: Article | null = $state(null);

  // Analysis results
  let extractedFacts: ExtractedFact[] = $state([]);
  let defluffedContent: ArticleAnalysisResult | null = $state(null);
  let evidenceChain: EvidenceChainInfo | null = $state(null);
  let communityNotes: CommunityNoteMatchInfo | null = $state(null);

  // Narrative clustering state
  let narrativeClusters: NarrativeClusterInfo[] = $state([]);
  let selectedClusterId: number | null = $state(null);

  // UI state
  let isLoadingArticles = $state(false);
  let isLoadingAnalysis = $state(false);
  let showFeedDiscovery = $state(false);
  let showLoginModal = $state(false);
  let showSettingsModal = $state(false);
  let showMobileMenu = $state(false);
  
  // View navigation state
  let currentView: 'feed' | 'research' | 'library' | 'sources' | 'discover' | 'exports' = $state('feed');
  let researchMode: ResearchMode = $state('research');
  
  function switchToFeed() {
    currentView = 'feed';
  }
  
  function switchToResearch() {
    currentView = 'research';
  }
  
  function handleResearchModeChange(mode: ResearchMode) {
    researchMode = mode;
  }
  
  // Notification system
  type NotificationType = 'error' | 'warning' | 'info' | 'success';
  interface Notification {
    id: string;
    type: NotificationType;
    message: string;
    action?: { label: string; handler: () => void };
    autoDismiss?: boolean;
  }
  let notifications: Notification[] = $state([]);
  
  function showNotification(
    type: NotificationType, 
    message: string, 
    options?: { action?: Notification['action']; autoDismiss?: boolean }
  ) {
    const id = crypto.randomUUID();
    const notification: Notification = {
      id,
      type,
      message,
      action: options?.action,
      autoDismiss: options?.autoDismiss ?? (type !== 'error'),
    };
    notifications = [...notifications, notification];
    
    // Auto-dismiss non-error notifications after 5 seconds
    if (notification.autoDismiss) {
      setTimeout(() => dismissNotification(id), 5000);
    }
  }
  
  function dismissNotification(id: string) {
    notifications = notifications.filter(n => n.id !== id);
  }
  
  // Legacy error message (for backward compatibility during transition)
  let errorMessage: string | null = $state(null);
  $effect(() => {
    if (errorMessage) {
      showNotification('error', errorMessage);
      errorMessage = null;
    }
  });
  
  // Read state tracking
  let readArticleIds: Set<string> = $state(new Set());
  
  // Ollama status
  let ollamaStatus: OllamaStatus | null = $state(null);
  
  // Sidebar collapse state
  let sidebarCollapsed = $state(false);
  
  function toggleSidebar() {
    sidebarCollapsed = !sidebarCollapsed;
  }
  
  // Keyboard shortcut for sidebar toggle (Ctrl+B / Cmd+B)
  onMount(() => {
    function handleKeydown(e: KeyboardEvent) {
      // Use e.code for more reliable detection across keyboard layouts
      if ((e.ctrlKey || e.metaKey) && e.code === 'KeyB') {
        e.preventDefault();
        e.stopPropagation();
        toggleSidebar();
      }
    }
    
    // Use capture phase to intercept before other handlers
    window.addEventListener('keydown', handleKeydown, true);
    return () => window.removeEventListener('keydown', handleKeydown, true);
  });
  
  // Today view state
  let todayArticles: Article[] = $state([]);
  let todayFeedItems: FeedItem[] = $state([]);
  let isLoadingToday = $state(false);
  let todayLastLoaded: Date | null = $state(null);

  // Derived: feed items filtered by selected cluster
  const filteredFeedItems = $derived.by(() => {
    if (selectedClusterId === null || narrativeClusters.length === 0) {
      return feedItems;
    }
    const cluster = narrativeClusters.find(c => c.id === selectedClusterId);
    if (!cluster) return feedItems;
    
    // Filter to articles in the selected cluster (by index mapping)
    return feedItems.filter((_, idx) => cluster.article_ids.includes(String(idx)));
  });

  // Derived: set of subscribed feed URLs for quick lookup
  const subscribedFeedUrls = $derived(new Set(subscriptions.map(s => s.feed_url)));

  // Derived: set of followed topic names for quick lookup
  const followedTopicNames = $derived(new Set(topics.map(t => t.name.toLowerCase())));

  // ============================================================================
  // Persistence (SQLite via Tauri)
  // ============================================================================

  // Load subscriptions, check Ollama, and init auth on mount
  onMount(async () => {
    // Set up deep-link listener for desktop OAuth callbacks (production mode)
    if (isTauri()) {
      await setupDeepLinkListener();
    }
    
    // Check for OIDC callback (dev mode uses WebView redirect)
    if (window.location.pathname === '/auth/callback') {
      const success = await handleOAuthCallback();
      // Redirect to home after callback
      window.history.replaceState({}, '', '/');
      if (success) {
        showNotification('success', 'Successfully signed in!');
      }
    }
    
    // Initialize auth state
    await auth.init();
    
    // Load read state from database
    await loadReadState();
    
    await loadSubscriptions();
    await loadTopics();
    await checkOllama();
    
    // Load Today view after subscriptions are available
    await loadTodayView();
  });
  
  async function checkOllama() {
    try {
      // First get the configured provider - default to openai for cloud-first experience
      let configuredProvider = 'openai';
      try {
        const settings = await getLlmSettings();
        configuredProvider = settings.provider;
      } catch (e) {
        console.warn('Could not get LLM settings, defaulting to openai');
      }
      
      ollamaStatus = await checkOllamaStatus();
      console.log('checkOllamaStatus result:', ollamaStatus);
      
      const isOllama = configuredProvider === 'ollama';
      const providerDisplayName = isOllama ? 'Ollama' : configuredProvider;
      
      if (!ollamaStatus.available) {
        if (isOllama) {
          showNotification('warning', 'Ollama is not running. AI analysis features are disabled.', {
            action: {
              label: 'Settings',
              handler: () => { showSettingsModal = true; }
            },
            autoDismiss: false,
          });
        } else {
          showNotification('warning', `${providerDisplayName} is not available. Check your API key and settings.`, {
            action: {
              label: 'Settings',
              handler: () => { showSettingsModal = true; }
            },
            autoDismiss: false,
          });
        }
      } else if (!ollamaStatus.has_default_model) {
        if (isOllama) {
          showNotification('warning', 'No AI model installed. Run: ollama pull qwen2.5-coder:7b', {
            action: {
              label: 'Settings',
              handler: () => { showSettingsModal = true; }
            },
            autoDismiss: false,
          });
        } else {
          // For non-Ollama providers, models come from the API - this shouldn't normally happen
          showNotification('warning', `No models available from ${providerDisplayName}. Check your API key.`, {
            action: {
              label: 'Settings',
              handler: () => { showSettingsModal = true; }
            },
            autoDismiss: false,
          });
        }
      }
    } catch {
      ollamaStatus = null;
      // Silent failure - LLM check is non-critical
      console.warn('Could not check LLM status');
    }
  }

  async function loadSubscriptions() {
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
   * Load the "Today" view with recent articles from all subscriptions.
   * Fetches both stored articles from DB and fresh items from feeds.
   */
  async function loadTodayView() {
    // Skip if already loaded recently (within 5 minutes)
    if (todayLastLoaded && (Date.now() - todayLastLoaded.getTime()) < 5 * 60 * 1000) {
      console.log('Today view cached, skipping reload');
      return;
    }

    isLoadingToday = true;
    errorMessage = null;

    try {
      // Load stored articles from database
      const storedArticles = await getRecentArticles(100);
      todayArticles = storedArticles;
      console.log('Loaded stored articles for Today:', storedArticles.length);

      // Also fetch fresh items from all active subscriptions (in parallel)
      const activeSubscriptions = subscriptions.filter(s => s.is_active);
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
      clusterFeedItems(todayFeedItems);
    } catch (err) {
      console.error('Failed to load Today view:', err);
      showNotification('error', 'Failed to load Today view. Check your connection.', {
        action: {
          label: 'Retry',
          handler: () => { todayLastLoaded = null; loadTodayView(); },
        },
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
  // Narrative Clustering
  // ============================================================================

  /**
   * Perform heuristic clustering on feed items.
   * Groups articles by topic similarity based on title keywords.
   */
  async function clusterFeedItems(items: FeedItem[]) {
    if (items.length < 3) {
      narrativeClusters = [];
      return;
    }

    try {
      // Simple keyword-based grouping using title analysis
      // Group by dominant topic words
      const clusters = await groupByTopics(items);
      narrativeClusters = clusters;
      console.log('Narrative clustering complete:', clusters.length, 'clusters');
    } catch (err) {
      console.error('Clustering failed:', err);
      narrativeClusters = [];
    }
  }

  /**
   * Simple topic-based grouping using common words in titles.
   */
  async function groupByTopics(items: FeedItem[]): Promise<NarrativeClusterInfo[]> {
    // Extract keywords from titles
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

    // Count word frequency across all titles
    const wordCounts: Map<string, number> = new Map();
    const wordToArticles: Map<string, number[]> = new Map();

    items.forEach((item, idx) => {
      const words = item.title
        .toLowerCase()
        .replace(/[^a-z0-9\s]/g, '')
        .split(/\s+/)
        .filter(w => w.length > 2 && !stopWords.has(w));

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
      .filter(([_, count]) => count >= 2 && count <= items.length * 0.6)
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

      if (clusters.length >= 5) break; // Max 5 clusters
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

  function handleClusterSelect(clusterId: number) {
    selectedClusterId = clusterId;
    selectedArticle = null; // Clear article detail when filtering
  }

  function handleClearClusterFilter() {
    selectedClusterId = null;
  }

  // ============================================================================
  // Handlers
  // ============================================================================

  async function handleSubscriptionSelect(id: string) {
    // Close feed discovery if open
    showFeedDiscovery = false;
    
    selectedSubscriptionId = id;
    selectedArticle = null;
    extractedFacts = [];
    defluffedContent = null;
    evidenceChain = null;
    communityNotes = null;
    articles = [];
    feedItems = [];
    errorMessage = null;
    // Reset narrative clustering state
    narrativeClusters = [];
    selectedClusterId = null;

    const sub = subscriptions.find(s => s.id === id);
    if (!sub) return;

    // Automatically fetch feed items when subscription is selected
    isLoadingArticles = true;

    try {
      // Use appropriate fetcher based on subscription type
      const subscriptionType = sub.subscription_type || 'rss';
      const items = await fetchSubscriptionArticles(sub.feed_url, subscriptionType);
      feedItems = items;
      
      // Trigger narrative clustering after feed loads
      clusterFeedItems(items);
    } catch (err) {
      console.error('Failed to fetch feed:', err);
      const errorMsg = err instanceof Error ? err.message : String(err);
      const isNetworkError = errorMsg.includes('network') || errorMsg.includes('fetch') || errorMsg.includes('timeout');
      
      showNotification('error', 
        isNetworkError 
          ? `Network error loading "${sub.name}". Check your connection.`
          : `Failed to load "${sub.name}": ${errorMsg}`,
        {
          action: {
            label: 'Retry',
            handler: () => handleSubscriptionSelect(id),
          },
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

  /**
   * Strip HTML tags from text and decode HTML entities.
   */
  function stripHtml(html: string): string {
    // Create a temporary element to decode HTML entities
    const doc = new DOMParser().parseFromString(html, 'text/html');
    // Get text content (strips all HTML tags)
    let text = doc.body.textContent || '';
    // Clean up whitespace
    text = text.replace(/\s+/g, ' ').trim();
    return text;
  }

  /**
   * Detect if scraped content is a bot protection page (Cloudflare, etc.)
   */
  function isBotProtectionPage(title: string, text: string): boolean {
    const botProtectionIndicators = [
      'just a moment',
      'checking your browser',
      'please wait',
      'cloudflare',
      'access denied',
      'please verify',
      'captcha',
      'human verification',
      'ddos protection',
    ];
    
    const lowerTitle = title.toLowerCase();
    const lowerText = text.toLowerCase().slice(0, 500); // Check first 500 chars
    
    // Check title for bot protection phrases
    if (botProtectionIndicators.some(phrase => lowerTitle.includes(phrase))) {
      return true;
    }
    
    // Check if text is suspiciously short and contains bot protection keywords
    if (text.length < 200 && botProtectionIndicators.some(phrase => lowerText.includes(phrase))) {
      return true;
    }
    
    return false;
  }

  async function handleFeedItemSelect(item: FeedItem) {
    console.log('Selected feed item:', item.title);
    isLoadingAnalysis = true;
    errorMessage = null;
    evidenceChain = null;
    communityNotes = null;

    // Mark as read
    const itemId = item.id || item.link;
    readArticleIds = new Set([...readArticleIds, itemId]);
    // Persist read state to database
    saveReadState(itemId);

    try {
      // Scrape the article using real Tauri command
      console.log('Scraping article:', item.link);
      const scraped = await scrapeArticle(item.link);
      console.log('Scraped content:', { title: scraped.title, textLength: scraped.text?.length, htmlLength: scraped.html?.length });
      
      // Detect bot protection pages (Cloudflare, etc.) and fall back to RSS summary
      let articleText = scraped.text || '';
      let articleTitle = scraped.title || item.title;
      let scrapingFailed = false;
      
      if (!articleText || articleText.length < 10) {
        console.warn('Scraped text is empty or too short, using RSS summary');
        scrapingFailed = true;
        articleTitle = item.title;
        // Strip HTML from RSS summary since feeds often contain HTML content
        const cleanSummary = item.summary ? stripHtml(item.summary) : '';
        articleText = cleanSummary 
          ? `[Content unavailable. Showing RSS summary]\n\n${cleanSummary}`
          : '[Content unavailable - could not fetch article content.]';
      } else if (isBotProtectionPage(scraped.title, scraped.text)) {
        console.warn('Bot protection detected, falling back to RSS summary');
        scrapingFailed = true;
        articleTitle = item.title;
        // Strip HTML from RSS summary since feeds often contain HTML content
        const cleanSummary = item.summary ? stripHtml(item.summary) : '';
        articleText = cleanSummary 
          ? `[Content blocked by site protection. Showing RSS summary]\n\n${cleanSummary}`
          : '[Content unavailable - this site uses bot protection that prevents scraping. Try opening the article directly in your browser.]';
      }
      
      // Convert to Article format (initial state before analysis)
      selectedArticle = {
        id: crypto.randomUUID(),
        url: item.link,
        title: articleTitle,
        text: articleText,
        raw_text: scrapingFailed ? articleText : (scraped.html || scraped.text),
        author: scraped.byline || (item.authors?.join(', ') ?? null),
        published_at: item.published || null,
        fetched_at: new Date().toISOString(),
        emotional_score: 0, // Will be set by defluffer
        provenance_score: 50, // Default until analyzed
        source_feed: item.source_feed,
      };

      // Skip analysis features if scraping failed (bot protection detected)
      if (scrapingFailed) {
        console.log('Skipping analysis - content was blocked by bot protection');
        defluffedContent = {
          original: articleText,
          cleaned: articleText,
          removed_phrases: [],
          fallacies: [],
          emotional_score: 0,
        };
        // Still check Community Notes - URL-based, doesn't need scraped content
        try {
          communityNotes = await findCommunityNotes(item.link);
        } catch {
          // Ignore errors
        }
      } else {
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
            defluffedContent = await defluffArticle(articleText);
            
            // Update article with LLM analysis results if available
            if (defluffedContent.llm_analysis) {
              selectedArticle = {
                ...selectedArticle,
                text: defluffedContent.llm_analysis.cleaned,
                emotional_score: defluffedContent.llm_analysis.emotional_score,
              };
              
              console.log('Defluff complete:', {
                emotional_score: defluffedContent.llm_analysis.emotional_score,
                removed_phrases: defluffedContent.llm_analysis.removed_phrases.length,
                fallacies: defluffedContent.llm_analysis.fallacies.length,
              });
            } else {
              // Use extracted cleaned text if no LLM analysis
              selectedArticle = {
                ...selectedArticle,
                text: defluffedContent.extracted?.cleaned_text || articleText,
              };
            }
          } catch (analysisErr) {
            console.error('Analysis failed:', analysisErr);
            // Show scraped content without analysis
            defluffedContent = {
              extracted: defluffedContent?.extracted || null,
              llm_analysis: {
                original: articleText,
                cleaned: articleText,
                removed_phrases: [],
                fallacies: [],
                emotional_score: 0,
              },
              extraction_error: null,
              llm_available: false,
            };
            // Don't show error toast for analysis failure, just log it
          }
        } else {
          // No Ollama - show raw content with extracted data if available
          defluffedContent = {
            extracted: defluffedContent?.extracted || null,
            llm_analysis: {
              original: articleText,
              cleaned: articleText,
              removed_phrases: [],
              fallacies: [],
              emotional_score: 0,
            },
            extraction_error: null,
            llm_available: false,
          };
        }
      }

      // Extract factual claims from the article
      try {
        console.log('Extracting facts...');
        extractedFacts = await extractFacts(articleText);
        console.log('Fact extraction complete:', {
          fact_count: extractedFacts.length,
          hearsay_count: extractedFacts.filter(f => f.is_hearsay).length,
        });
      } catch (factErr) {
        console.error('Fact extraction failed:', factErr);
        extractedFacts = [];
        // Non-critical - continue without facts
      }
      
      // Save article to database for caching and Today view
      try {
        await saveArticle({
          url: selectedArticle.url,
          title: selectedArticle.title,
          text: selectedArticle.text,
          rawText: selectedArticle.raw_text || null,
          author: selectedArticle.author || null,
          publishedAt: selectedArticle.published_at || null,
          emotionalScore: selectedArticle.emotional_score || 0,
          provenanceScore: selectedArticle.provenance_score || 50,
          sourceFeed: selectedArticle.source_feed || null,
        });
        console.log('Article saved to database');
      } catch (saveErr) {
        console.warn('Failed to save article:', saveErr);
        // Non-critical - continue without saving
      }
    } catch (err) {
      console.error('Failed to scrape article:', err);
      const errorMsg = err instanceof Error ? err.message : String(err);
      const isNetworkError = errorMsg.includes('network') || errorMsg.includes('fetch') || errorMsg.includes('timeout');
      
      showNotification('error',
        isNetworkError
          ? 'Network error loading article. Check your connection.'
          : `Failed to load article: ${errorMsg}`,
        {
          action: {
            label: 'Retry',
            handler: () => handleFeedItemSelect(item),
          },
        }
      );
    } finally {
      isLoadingAnalysis = false;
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
  }

  async function handleSubscribeFromCatalog(entry: CatalogEntry) {
    // Check if already subscribed
    if (subscriptions.some(s => s.feed_url === entry.feed_url)) {
      showNotification('info', `Already subscribed to ${entry.name}`);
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
      showNotification('success', `Subscribed to ${entry.name}`);
      
      // Auto-select the new subscription
      handleSubscriptionSelect(newSub.id);
    } catch (err) {
      console.error('Failed to add subscription:', err);
      showNotification('error', `Failed to subscribe: ${err instanceof Error ? err.message : String(err)}`);
    }
  }

  async function handleSubscribeFromUrl(websiteUrl: string, name: string, feedUrl?: string) {
    const url = feedUrl || websiteUrl;
    
    // Check if already subscribed
    if (subscriptions.some(s => s.feed_url === url)) {
      showNotification('info', `Already subscribed to ${name}`);
      return;
    }

    try {
      const newSub = await addSubscription(
        url,
        name,
        'independent', // Default type for web-discovered sources
        []
      );

      subscriptions = [...subscriptions, newSub];
      showFeedDiscovery = false;
      showNotification('success', `Subscribed to ${name}`);
      handleSubscriptionSelect(newSub.id);
    } catch (err) {
      console.error('Failed to add subscription:', err);
      showNotification('error', `Failed to subscribe: ${err instanceof Error ? err.message : String(err)}`);
    }
  }

  function handleFollowTopic(topic: Topic) {
    // Add to topics list (already saved in DB by SearchPage)
    topics = [...topics, topic];
    showNotification('success', `Following topic: ${topic.name}`);
  }

  async function handleUnfollowTopic(id: string) {
    try {
      await unfollowTopic(id);
      topics = topics.filter(t => t.id !== id);
    } catch (err) {
      console.error('Failed to unfollow topic:', err);
      showNotification('error', `Failed to unfollow: ${err instanceof Error ? err.message : String(err)}`);
    }
  }

  function handleCloseArticle() {
    selectedArticle = null;
    extractedFacts = [];
    defluffedContent = null;
    evidenceChain = null;
    communityNotes = null;
  }

  async function handleUnsubscribe(id: string) {
    const sub = subscriptions.find(s => s.id === id);
    try {
      await removeSubscription(id);
      subscriptions = subscriptions.filter(s => s.id !== id);
      
      // If we were viewing this subscription, clear the selection
      if (selectedSubscriptionId === id) {
        selectedSubscriptionId = null;
        feedItems = [];
        selectedArticle = null;
      }
      
      if (sub) {
        showNotification('success', `Unsubscribed from ${sub.name}`);
      }
    } catch (err) {
      console.error('Failed to remove subscription:', err);
      showNotification('error', `Failed to unsubscribe: ${err instanceof Error ? err.message : String(err)}`);
    }
  }
</script>

<!-- Custom Title Bar -->
<header class="titlebar" data-tauri-drag-region>
  <div class="titlebar-left" data-tauri-drag-region>
    <span class="titlebar-title" data-tauri-drag-region>VERACITY</span>
  </div>
  <div class="titlebar-controls">
    <button class="titlebar-btn minimize" onclick={minimizeWindow} aria-label="Minimize">
      <svg width="12" height="12" viewBox="0 0 12 12">
        <rect y="5" width="12" height="2" fill="currentColor"/>
      </svg>
    </button>
    <button class="titlebar-btn maximize" onclick={toggleMaximize} aria-label={isMaximized ? "Restore" : "Maximize"}>
      {#if isMaximized}
        <svg width="12" height="12" viewBox="0 0 12 12">
          <path d="M2 4h6v6H2zM4 2h6v6" stroke="currentColor" stroke-width="1.5" fill="none"/>
        </svg>
      {:else}
        <svg width="12" height="12" viewBox="0 0 12 12">
          <rect x="1" y="1" width="10" height="10" stroke="currentColor" stroke-width="1.5" fill="none"/>
        </svg>
      {/if}
    </button>
    <button class="titlebar-btn close" onclick={closeWindow} aria-label="Close">
      <svg width="12" height="12" viewBox="0 0 12 12">
        <path d="M1 1l10 10M11 1L1 11" stroke="currentColor" stroke-width="1.5"/>
      </svg>
    </button>
  </div>
</header>

<div class="app">
  <Sidebar
    {subscriptions}
    {topics}
    selectedId={selectedSubscriptionId}
    collapsed={sidebarCollapsed}
    isAddingFeed={showFeedDiscovery}
    currentView={currentView}
    onSelect={handleSubscriptionSelect}
    onAddFeed={handleAddFeed}
    onUnsubscribe={handleUnsubscribe}
    onUnfollowTopic={handleUnfollowTopic}
    onShowLogin={() => (showLoginModal = true)}
    onShowSettings={() => (showSettingsModal = true)}
    onToggleCollapse={toggleSidebar}
    onSwitchView={(view) => { currentView = view; }}
  />

  <main class="main-content">
    {#if currentView === 'research'}
      <ResearchWorkspace 
        mode={researchMode} 
        onModeChange={handleResearchModeChange}
      />
    {:else if currentView === 'library'}
      <WorkspaceLibrary onSelect={(workspace) => { currentView = 'research'; }} />
    {:else if currentView === 'sources'}
      <!-- Sources List View -->
      <header class="content-header">
        <div class="header-left">
          <h1 class="content-title">Sources</h1>
          <span class="article-count">{subscriptions.length} subscriptions</span>
        </div>
      </header>
      <div class="article-area sources-area">
        <div class="sources-list">
          {#each subscriptions as sub (sub.id)}
            <button class="source-item" onclick={() => handleSubscriptionSelect(sub.id)}>
              <div class="source-info">
                <span class="source-name">{sub.name}</span>
                <span class="source-url">{sub.feed_url}</span>
              </div>
              <span class="source-type" class:inactive={!sub.is_active}>
                {sub.is_active ? 'Active' : 'Inactive'}
              </span>
            </button>
          {/each}
          {#if subscriptions.length === 0}
            <div class="empty-state">
              <p>No subscriptions yet</p>
              <button class="add-source-btn" onclick={() => currentView = 'discover'}>
                Discover sources
              </button>
            </div>
          {/if}
        </div>
      </div>
    {:else if currentView === 'discover'}
      <!-- Discover New Sources -->
      <header class="content-header">
        <div class="header-left">
          <h1 class="content-title">Discover</h1>
        </div>
      </header>
      <div class="article-area">
        <FeedDiscovery
          onSubscribe={handleSubscribeFromCatalog}
          onSubscribeUrl={handleSubscribeFromUrl}
          {subscribedFeedUrls}
        />
      </div>
    {:else if currentView === 'exports'}
      <!-- Exports View -->
      <ExportsView />
    {:else if showFeedDiscovery}
      <!-- Add Sources Page -->
      <header class="content-header">
        <div class="header-left">
          <h1 class="content-title">Add Sources</h1>
        </div>
      </header>
      <div class="article-area">
        <FeedDiscovery
          onSubscribe={handleSubscribeFromCatalog}
          onSubscribeUrl={handleSubscribeFromUrl}
          {subscribedFeedUrls}
        />
      </div>
    {:else}
      <!-- Today / Feed View -->
      <!-- Content Header (hidden when viewing article - ArticleDetail has its own) -->
      {#if !selectedArticle}
        <header class="content-header">
          <div class="header-left">
            {#if selectedSubscriptionId}
              {@const selectedSub = subscriptions.find(s => s.id === selectedSubscriptionId)}
              <h1 class="content-title">{selectedSub?.name || 'Articles'}</h1>
            {:else}
              <h1 class="content-title">Today</h1>
            {/if}
          </div>
          <div class="header-right">
            <button class="icon-button" onclick={handleRefresh} disabled={isLoadingArticles || isLoadingToday} title="Refresh">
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
          <ArticleDetail
            article={selectedArticle}
            facts={extractedFacts}
            {defluffedContent}
            {evidenceChain}
            {communityNotes}
            isLoading={isLoadingAnalysis}
            onClose={handleCloseArticle}
          />
        {:else}
          <ArticleList
            articles={selectedSubscriptionId ? articles : todayArticles}
            feedItems={selectedSubscriptionId ? filteredFeedItems : todayFeedItems}
            selectedId={null}
            onSelect={handleArticleSelect}
            onFeedItemSelect={handleFeedItemSelect}
            isLoading={selectedSubscriptionId ? isLoadingArticles : isLoadingToday}
            {readArticleIds}
          />
        {/if}
      </div>
    {/if}
  </main>
</div>

<!-- Login Modal -->
{#if showLoginModal}
  <LoginModal onClose={() => (showLoginModal = false)} />
{/if}

<!-- Settings Modal -->
{#if showSettingsModal || currentView === 'settings'}
  <SettingsModal onClose={() => { showSettingsModal = false; currentView = 'feed'; }} />
{/if}

<!-- Mobile Menu Overlay -->
{#if showMobileMenu}
  <!-- svelte-ignore a11y_click_events_have_key_events a11y_no_static_element_interactions a11y_no_noninteractive_element_interactions -->
  <div class="mobile-menu-overlay" role="button" tabindex="-1" onclick={() => showMobileMenu = false}>
    <aside class="mobile-menu" onclick={(e) => e.stopPropagation()}>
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
        
        {#if subscriptions.length > 0}
          <div class="mobile-menu-divider"></div>
          <p class="mobile-menu-label">Feeds</p>
          {#each subscriptions as sub}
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
{#if notifications.length > 0}
  <div class="notification-container">
    {#each notifications as notification (notification.id)}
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
    background: #141414;
    border-bottom: 1px solid #2d2d2d;
    padding: 0 12px;
    user-select: none;
    -webkit-app-region: drag;
    flex-shrink: 0;
  }

  .titlebar-left {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .titlebar-title {
    font-size: 12px;
    font-weight: 700;
    letter-spacing: 0.1em;
    color: var(--accent-primary);
    text-shadow: 0 0 20px rgba(88, 166, 255, 0.4);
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
    background: rgba(255, 255, 255, 0.08);
    color: var(--text-primary);
  }

  .titlebar-btn.close:hover {
    background: #e81123;
    color: white;
  }

  .app {
    display: flex;
    height: calc(100% - 38px);
    overflow: hidden;
  }

  /* Main content area (everything except left sidebar) */
  .main-content {
    flex: 1;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    background: #1a1a1a;
    min-width: 0;
  }

  /* Content header with source name, search, and controls */
  .content-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 24px;
    background: #1a1a1a;
    border-bottom: 1px solid #2d2d2d;
    height: 56px;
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
    font-size: 1.25rem;
    font-weight: 600;
    color: var(--text-primary);
    margin: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .article-count {
    font-size: 0.8rem;
    color: var(--text-tertiary);
    background: var(--bg-tertiary);
    padding: 2px 8px;
    border-radius: 12px;
    flex-shrink: 0;
  }

  .subtitle {
    font-size: 0.875rem;
    color: var(--text-secondary);
  }

  .header-right {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-shrink: 0;
  }

  /* Topic filter dropdown */
  .topic-filter {
    position: relative;
  }

  .topic-select {
    appearance: none;
    background: var(--glass-bg-light);
    border: 1px solid var(--glass-border);
    border-radius: 8px;
    padding: 6px 32px 6px 12px;
    color: var(--text-primary);
    font-size: 0.875rem;
    cursor: pointer;
    min-width: 140px;
    background-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='12' height='12' viewBox='0 0 24 24' fill='none' stroke='%238b949e' stroke-width='2'%3E%3Cpath d='M6 9l6 6 6-6'/%3E%3C/svg%3E");
    background-repeat: no-repeat;
    background-position: right 10px center;
    transition: border-color 0.2s;
  }

  .topic-select:hover {
    border-color: var(--glass-border-hover);
  }

  .topic-select:focus {
    outline: none;
    border-color: var(--accent-color);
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

  /* Search Results Overlay */
  .search-results-overlay {
    position: absolute;
    top: 56px;
    left: 0;
    right: 0;
    bottom: 0;
    background: rgba(0, 0, 0, 0.5);
    z-index: 50;
    display: flex;
    justify-content: center;
    padding-top: 20px;
  }

  .search-results-panel {
    width: 600px;
    max-height: 70vh;
    background: var(--glass-bg);
    backdrop-filter: blur(var(--blur-heavy));
    -webkit-backdrop-filter: blur(var(--blur-heavy));
    border: 1px solid var(--glass-border);
    border-radius: var(--border-radius-lg);
    box-shadow: var(--shadow-lg), var(--shadow-glow);
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .search-results-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 12px 16px;
    border-bottom: 1px solid var(--glass-border-light);
    background: linear-gradient(180deg, rgba(255,255,255,0.03) 0%, transparent 100%);
  }

  .results-count {
    font-size: 0.875rem;
    color: var(--text-secondary);
  }

  .close-btn {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 24px;
    height: 24px;
    padding: 0;
    background: transparent;
    border: none;
    border-radius: 50%;
    cursor: pointer;
    color: var(--text-tertiary);
    transition: all 0.2s;
  }

  .close-btn:hover {
    color: var(--text-primary);
    background: var(--bg-secondary);
  }

  .close-btn svg {
    width: 16px;
    height: 16px;
  }

  .search-results-list {
    overflow-y: auto;
    flex: 1;
  }

  .search-result-item {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 4px;
    width: 100%;
    padding: 12px 16px;
    background: transparent;
    border: none;
    border-bottom: 1px solid var(--glass-border-light);
    cursor: pointer;
    text-align: left;
    transition: all 0.15s ease;
  }

  .search-result-item:hover {
    background: linear-gradient(90deg, rgba(88, 166, 255, 0.08) 0%, transparent 100%);
  }

  .search-result-item:last-child {
    border-bottom: none;
  }

  .result-title {
    font-size: 0.9rem;
    color: var(--text-primary);
    line-height: 1.4;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }

  .result-meta {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 0.75rem;
    color: var(--text-tertiary);
  }

  .result-source {
    padding: 2px 6px;
    background: var(--bg-tertiary);
    border-radius: 4px;
  }

  .no-results {
    padding: 32px;
    text-align: center;
    color: var(--text-secondary);
    font-size: 0.9rem;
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
    box-shadow: 0 4px 12px rgba(0, 0, 0, 0.3);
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
    background-color: rgba(248, 81, 73, 0.95);
    color: white;
    border-left: 3px solid #f85149;
  }

  .notification-warning {
    background-color: rgba(210, 153, 34, 0.95);
    color: white;
    border-left: 3px solid #d29922;
  }

  .notification-success {
    background-color: rgba(46, 160, 67, 0.95);
    color: white;
    border-left: 3px solid #2ea043;
  }

  .notification-info {
    background-color: rgba(88, 166, 255, 0.95);
    color: white;
    border-left: 3px solid #58a6ff;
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
    background-color: rgba(255, 255, 255, 0.2);
    border: none;
    border-radius: 4px;
    color: white;
    font-size: 0.8rem;
    font-weight: 500;
    cursor: pointer;
    transition: background-color 0.15s;
  }

  .notification-action:hover {
    background-color: rgba(255, 255, 255, 0.3);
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
    color: rgba(255, 255, 255, 0.7);
    cursor: pointer;
    transition: all 0.15s;
  }

  .notification-dismiss:hover {
    background-color: rgba(255, 255, 255, 0.1);
    color: white;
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
    background: rgba(0, 0, 0, 0.6);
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
    background: rgba(88, 166, 255, 0.15);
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

  .sources-list {
    display: flex;
    flex-direction: column;
    gap: 8px;
    max-width: 800px;
  }

  .source-item {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 16px;
    background: var(--glass-bg);
    border: 1px solid var(--glass-border);
    border-radius: var(--border-radius);
    cursor: pointer;
    transition: all 0.15s ease;
    text-align: left;
    width: 100%;
  }

  .source-item:hover {
    background: var(--bg-secondary);
    border-color: var(--glass-border-hover);
  }

  .source-info {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
    flex: 1;
  }

  .source-name {
    font-size: 1rem;
    font-weight: 500;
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
    padding: 4px 8px;
    border-radius: 4px;
    background: rgba(46, 160, 67, 0.15);
    color: #2ea043;
    flex-shrink: 0;
  }

  .source-type.inactive {
    background: rgba(248, 81, 73, 0.15);
    color: #f85149;
  }

  .sources-list .empty-state {
    text-align: center;
    padding: 48px 24px;
    color: var(--text-secondary);
  }

  .add-source-btn {
    margin-top: 16px;
    padding: 10px 20px;
    background: var(--accent-color);
    border: none;
    border-radius: 8px;
    color: white;
    font-size: 0.9rem;
    cursor: pointer;
    transition: all 0.15s ease;
  }

  .add-source-btn:hover {
    background: var(--accent-color-hover);
  }

</style>
