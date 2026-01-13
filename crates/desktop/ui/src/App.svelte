<script lang="ts">
  import Sidebar from './lib/components/Sidebar.svelte';
  import ArticleList from './lib/components/ArticleList.svelte';
  import ArticleDetail from './lib/components/ArticleDetail.svelte';
  import { scrapeArticle, fetchFeed } from './lib/api';
  import type {
    Article,
    Subscription,
    FeedItem,
    Claim,
    DefluffedContent,
    SourceType,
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
  let showAddFeedModal = $state(false);
  let error: string | null = $state(null);

  // Add feed form
  let newFeedUrl = $state('');
  let newFeedName = $state('');
  let newFeedType: SourceType = $state('independent');

  // ============================================================================
  // Mock Data (for development without backend)
  // ============================================================================

  // Initialize with mock data for development
  $effect(() => {
    // Load mock subscriptions on mount
    subscriptions = [
      {
        id: '1',
        feed_url: 'https://propublica.org/feeds/propublica/main',
        name: 'ProPublica',
        source_type: 'independent',
        journalist_name: null,
        tags: ['investigative'],
        is_active: true,
        last_fetched: new Date().toISOString(),
        created_at: new Date().toISOString(),
      },
      {
        id: '2',
        feed_url: 'https://example.substack.com/feed',
        name: 'Independent Analysis',
        source_type: 'substack',
        journalist_name: 'Jane Doe',
        tags: ['politics', 'analysis'],
        is_active: true,
        last_fetched: new Date(Date.now() - 86400000).toISOString(),
        created_at: new Date().toISOString(),
      },
      {
        id: '3',
        feed_url: 'https://feeds.reuters.com/reuters/topNews',
        name: 'Reuters',
        source_type: 'msm',
        journalist_name: null,
        tags: ['news'],
        is_active: true,
        last_fetched: new Date().toISOString(),
        created_at: new Date().toISOString(),
      },
    ];
  });

  // ============================================================================
  // Handlers
  // ============================================================================

  function handleSubscriptionSelect(id: string) {
    selectedSubscriptionId = id;
    selectedArticle = null;
    claims = [];
    defluffedContent = null;

    // Load mock articles for the selected subscription
    isLoadingArticles = true;

    // Simulate API call
    setTimeout(() => {
      articles = [
        {
          id: 'a1',
          url: 'https://example.com/article-1',
          title: 'Major Policy Change Announced by Government Officials',
          text: 'Government officials announced a significant policy change today. The new policy will affect millions of citizens. Senator Smith stated that the policy was necessary for national security.',
          raw_text:
            'Government officials announced a controversial and shocking policy change today. The unprecedented new policy will dramatically affect millions of citizens. Senator Smith boldly stated that the policy was absolutely necessary for national security.',
          author: 'John Reporter',
          published_at: new Date().toISOString(),
          fetched_at: new Date().toISOString(),
          emotional_score: 0.45,
          provenance_score: 65,
          source_feed: 'https://example.com/feed',
        },
        {
          id: 'a2',
          url: 'https://example.com/article-2',
          title: 'Economic Report Shows Mixed Results',
          text: 'The latest economic report shows mixed results across different sectors. Manufacturing increased by 2.3% while services declined by 1.1%.',
          raw_text: null,
          author: 'Economics Desk',
          published_at: new Date(Date.now() - 3600000).toISOString(),
          fetched_at: new Date().toISOString(),
          emotional_score: 0.15,
          provenance_score: 85,
          source_feed: 'https://example.com/feed',
        },
      ];
      feedItems = [
        {
          id: 'f1',
          title: 'Breaking: New Development in Ongoing Investigation',
          link: 'https://example.com/article-3',
          published: new Date(Date.now() - 1800000).toISOString(),
          summary: 'Sources report new developments in the ongoing investigation...',
          authors: ['News Team'],
          categories: ['politics'],
          source_feed: 'https://example.com/feed',
        },
      ];
      isLoadingArticles = false;
    }, 500);
  }

  function handleArticleSelect(article: Article) {
    selectedArticle = article;
    isLoadingAnalysis = true;

    // Simulate loading analysis
    setTimeout(() => {
      claims = [
        {
          id: 'c1',
          subject: 'Senator Smith',
          predicate: 'stated',
          object: 'the policy was necessary for national security',
          claim_date: null,
          primary_source_url: 'https://senate.gov/statement/123',
          is_hearsay: false,
          confidence: 'High',
          article_id: article.id,
          community_note_id: null,
          created_at: new Date().toISOString(),
        },
        {
          id: 'c2',
          subject: 'The policy',
          predicate: 'will affect',
          object: 'millions of citizens',
          claim_date: null,
          primary_source_url: null,
          is_hearsay: true,
          confidence: 'Low',
          article_id: article.id,
          community_note_id: null,
          created_at: new Date().toISOString(),
        },
      ];

      defluffedContent = {
        original: article.raw_text || article.text,
        cleaned: article.text,
        removed_phrases: [
          {
            phrase: 'controversial and shocking',
            reason: 'Emotionally charged adjectives',
            category: 'EmotionalAdjective',
            position: 30,
          },
          {
            phrase: 'unprecedented',
            reason: 'Loaded intensifier without evidence',
            category: 'EmotionalAdjective',
            position: 65,
          },
          {
            phrase: 'dramatically',
            reason: 'Loaded adverb',
            category: 'LoadedAdverb',
            position: 95,
          },
          {
            phrase: 'boldly',
            reason: 'Loaded adverb',
            category: 'LoadedAdverb',
            position: 135,
          },
          {
            phrase: 'absolutely',
            reason: 'Loaded intensifier',
            category: 'LoadedAdverb',
            position: 175,
          },
        ],
        fallacies: [
          {
            fallacy_type: 'AppealToAuthority',
            text: "Senator Smith stated that the policy was necessary for national security",
            explanation:
              'Claims authority without providing supporting evidence or allowing for verification',
            confidence: 0.7,
          },
        ],
        emotional_score: 0.45,
      };

      isLoadingAnalysis = false;
    }, 800);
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
    
    const sub = subscriptions.find(s => s.id === selectedSubscriptionId);
    if (!sub) return;

    isLoadingArticles = true;
    errorMessage = null;

    try {
      // Fetch real feed items
      const items = await fetchFeed(sub.feed_url);
      feedItems = items;
      articles = []; // Clear mock articles when showing real feed
    } catch (err) {
      console.error('Failed to fetch feed:', err);
      errorMessage = `Failed to fetch feed: ${err instanceof Error ? err.message : String(err)}`;
    } finally {
      isLoadingArticles = false;
    }
  }

  function handleAddFeed() {
    showAddFeedModal = true;
  }

  function handleAddFeedSubmit() {
    if (!newFeedUrl || !newFeedName) return;

    const newSub: Subscription = {
      id: crypto.randomUUID(),
      feed_url: newFeedUrl,
      name: newFeedName,
      source_type: newFeedType,
      journalist_name: null,
      tags: [],
      is_active: true,
      last_fetched: null,
      created_at: new Date().toISOString(),
    };

    subscriptions = [...subscriptions, newSub];
    showAddFeedModal = false;
    newFeedUrl = '';
    newFeedName = '';
    newFeedType = 'independent';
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

<!-- Add Feed Modal -->
{#if showAddFeedModal}
  <!-- svelte-ignore a11y_click_events_have_key_events a11y_no_static_element_interactions a11y_no_noninteractive_element_interactions -->
  <div
    class="modal-backdrop"
    onclick={() => (showAddFeedModal = false)}
    onkeydown={(e) => e.key === 'Escape' && (showAddFeedModal = false)}
    role="presentation"
  >
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <div
      class="modal"
      onclick={(e) => e.stopPropagation()}
      onkeydown={(e) => e.stopPropagation()}
      role="dialog"
      aria-modal="true"
      aria-labelledby="modal-title"
      tabindex="-1"
    >
      <header class="modal-header">
        <h2 id="modal-title">Add Feed</h2>
        <button class="close-btn" onclick={() => (showAddFeedModal = false)} aria-label="Close modal">
          <svg width="16" height="16" viewBox="0 0 16 16" fill="currentColor">
            <path
              d="M4.646 4.646a.5.5 0 0 1 .708 0L8 7.293l2.646-2.647a.5.5 0 0 1 .708.708L8.707 8l2.647 2.646a.5.5 0 0 1-.708.708L8 8.707l-2.646 2.647a.5.5 0 0 1-.708-.708L7.293 8 4.646 5.354a.5.5 0 0 1 0-.708z"
            />
          </svg>
        </button>
      </header>

      <form class="modal-body" onsubmit={(e) => { e.preventDefault(); handleAddFeedSubmit(); }}>
        <div class="form-group">
          <label for="feed-url">Feed URL</label>
          <input
            id="feed-url"
            type="url"
            bind:value={newFeedUrl}
            placeholder="https://example.com/feed.xml"
            required
          />
        </div>

        <div class="form-group">
          <label for="feed-name">Display Name</label>
          <input
            id="feed-name"
            type="text"
            bind:value={newFeedName}
            placeholder="My Feed"
            required
          />
        </div>

        <div class="form-group">
          <label for="feed-type">Source Type</label>
          <select id="feed-type" bind:value={newFeedType}>
            <option value="independent">Independent</option>
            <option value="substack">Substack</option>
            <option value="msm">Mainstream Media</option>
            <option value="government">Government</option>
            <option value="other">Other</option>
          </select>
        </div>

        <div class="form-actions">
          <button type="button" onclick={() => (showAddFeedModal = false)}>Cancel</button>
          <button type="submit" class="primary">Add Feed</button>
        </div>
      </form>
    </div>
  </div>
{/if}

<!-- Error Toast -->
{#if error}
  <div class="error-toast" role="alert">
    <span>{error}</span>
    <button onclick={() => (error = null)}>Dismiss</button>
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

  /* Modal */
  .modal-backdrop {
    position: fixed;
    inset: 0;
    background-color: rgba(0, 0, 0, 0.6);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 100;
  }

  .modal {
    width: 100%;
    max-width: 420px;
    background-color: var(--bg-secondary);
    border: 1px solid var(--border-color);
    border-radius: var(--border-radius);
    box-shadow: 0 8px 32px rgba(0, 0, 0, 0.4);
  }

  .modal-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: var(--spacing-md);
    border-bottom: 1px solid var(--border-color);
  }

  .modal-header h2 {
    font-size: var(--font-size-lg);
  }

  .close-btn {
    padding: var(--spacing-xs);
    background: transparent;
    color: var(--text-secondary);
  }

  .close-btn:hover {
    color: var(--text-primary);
    background-color: var(--bg-hover);
  }

  .modal-body {
    padding: var(--spacing-lg);
  }

  .form-group {
    margin-bottom: var(--spacing-md);
  }

  .form-group label {
    display: block;
    margin-bottom: var(--spacing-xs);
    font-size: var(--font-size-sm);
    font-weight: 500;
    color: var(--text-secondary);
  }

  .form-group input,
  .form-group select {
    width: 100%;
  }

  .form-group select {
    font-family: inherit;
    font-size: var(--font-size-md);
    padding: var(--spacing-sm) var(--spacing-md);
    border: 1px solid var(--border-color);
    border-radius: var(--border-radius);
    background-color: var(--bg-secondary);
    color: var(--text-primary);
    cursor: pointer;
  }

  .form-actions {
    display: flex;
    justify-content: flex-end;
    gap: var(--spacing-sm);
    margin-top: var(--spacing-lg);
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
