<script lang="ts">
  import { searchFeeds, getFeaturedFeeds, getFeedsByCategory, getCategories, searchAndDiscover } from '../api';
  import { listen, type UnlistenFn } from '@tauri-apps/api/event';
  import { onMount } from 'svelte';
  import type { CatalogEntry, CategoryInfo, DiscoveredSource, DiscoveredFeed, CategorizedWebResults } from '../types';

  interface Props {
    onSubscribe: (entry: CatalogEntry) => void;
    onSubscribeUrl: (url: string, name: string, feedUrl?: string) => Promise<void>;
    onClose: () => void;
    subscribedFeedUrls?: Set<string>;
  }

  let { onSubscribe, onSubscribeUrl, onClose, subscribedFeedUrls = new Set() }: Props = $props();

  // State
  let searchQuery = $state('');
  let searchResults = $state<CatalogEntry[]>([]);
  let categorizedWebResults = $state<CategorizedWebResults>({ official: [], news: [], blogs: [], community: [], other: [] });
  let featuredFeeds = $state<CatalogEntry[]>([]);
  let categories = $state<CategoryInfo[]>([]);
  let selectedCategory = $state<string | null>(null);
  let categoryFeeds = $state<CatalogEntry[]>([]);
  let isLoading = $state(false);
  let isSearching = $state(false);
  let isSearchingWeb = $state(false);
  let addingFeedId = $state<string | null>(null);
  let addingUrl = $state<string | null>(null);
  
  // Event listeners cleanup
  let unlistenSource: UnlistenFn | null = null;
  let unlistenComplete: UnlistenFn | null = null;
  
  // Computed: check if we have any web results
  let hasWebResults = $derived(
    categorizedWebResults.official.length > 0 ||
    categorizedWebResults.news.length > 0 ||
    categorizedWebResults.blogs.length > 0 ||
    categorizedWebResults.community.length > 0 ||
    categorizedWebResults.other.length > 0
  );

  // Set up event listeners for streaming results
  onMount(() => {
    setupEventListeners();
    loadInitialData();
    
    return () => {
      // Cleanup listeners on unmount
      unlistenSource?.();
      unlistenComplete?.();
    };
  });
  
  async function setupEventListeners() {
    // Listen for streamed discovered sources
    unlistenSource = await listen<DiscoveredSource>('discovered-source', (event) => {
      const source = event.payload;
      // Add to appropriate category
      switch (source.category) {
        case 'official':
          categorizedWebResults.official = [...categorizedWebResults.official, source];
          break;
        case 'news':
          categorizedWebResults.news = [...categorizedWebResults.news, source];
          break;
        case 'blog':
          categorizedWebResults.blogs = [...categorizedWebResults.blogs, source];
          break;
        case 'community':
          categorizedWebResults.community = [...categorizedWebResults.community, source];
          break;
        default:
          categorizedWebResults.other = [...categorizedWebResults.other, source];
      }
    });
    
    // Listen for discovery completion
    unlistenComplete = await listen('discovery-complete', () => {
      isSearchingWeb = false;
    });
  }

  async function loadInitialData() {
    isLoading = true;
    try {
      const [featured, cats] = await Promise.all([
        getFeaturedFeeds(),
        getCategories(),
      ]);
      featuredFeeds = featured;
      categories = cats;
    } catch (err) {
      console.error('Failed to load discovery data:', err);
    } finally {
      isLoading = false;
    }
  }

  async function handleSearch() {
    if (!searchQuery.trim()) {
      searchResults = [];
      categorizedWebResults = { official: [], news: [], blogs: [], community: [], other: [] };
      return;
    }

    isSearching = true;
    try {
      // First, search the catalog (fast)
      searchResults = await searchFeeds(searchQuery);
    } catch (err) {
      console.error('Catalog search failed:', err);
    } finally {
      isSearching = false;
    }

    // If no catalog results, automatically search the web
    if (searchResults.length === 0) {
      await handleWebSearch();
    }
  }

  async function handleWebSearch() {
    if (!searchQuery.trim()) return;
    
    isSearchingWeb = true;
    // Clear previous results before streaming new ones
    categorizedWebResults = { official: [], news: [], blogs: [], community: [], other: [] };
    
    try {
      // This kicks off the search - results will stream in via events
      const result = await searchAndDiscover(searchQuery, true);
      searchResults = result.catalog_results;
      // Note: web_results are already populated via events, but we get final state here too
    } catch (err) {
      console.error('Web search failed:', err);
      isSearchingWeb = false;
    }
  }

  async function handleCategorySelect(categoryId: string) {
    if (selectedCategory === categoryId) {
      selectedCategory = null;
      categoryFeeds = [];
      return;
    }

    selectedCategory = categoryId;
    isLoading = true;
    try {
      categoryFeeds = await getFeedsByCategory(categoryId);
    } catch (err) {
      console.error('Failed to load category:', err);
    } finally {
      isLoading = false;
    }
  }

  async function handleSubscribe(entry: CatalogEntry, event: MouseEvent) {
    event.stopPropagation();
    if (isSubscribed(entry)) return;
    
    addingFeedId = entry.id;
    try {
      await onSubscribe(entry);
    } finally {
      addingFeedId = null;
    }
  }

  async function handleSubscribeWebSource(source: DiscoveredSource, feed?: DiscoveredFeed, event?: MouseEvent) {
    event?.stopPropagation();
    
    const feedUrl = feed?.url || source.feeds?.[0]?.url;
    if (feedUrl && subscribedFeedUrls.has(feedUrl)) return;
    
    addingUrl = source.url;
    try {
      await onSubscribeUrl(source.url, source.title, feedUrl);
    } finally {
      addingUrl = null;
    }
  }

  function isSubscribed(entry: CatalogEntry): boolean {
    return subscribedFeedUrls.has(entry.feed_url);
  }

  function isWebSourceSubscribed(source: DiscoveredSource): boolean {
    // Check if any feed is subscribed
    if (source.feeds?.length) {
      return source.feeds.some(f => subscribedFeedUrls.has(f.url));
    }
    // For web scrape sources, check if the URL itself is subscribed
    return subscribedFeedUrls.has(source.url);
  }

  // Debounced search
  let searchTimeout: ReturnType<typeof setTimeout>;
  function onSearchInput() {
    clearTimeout(searchTimeout);
    searchTimeout = setTimeout(handleSearch, 500);
  }
</script>

{#snippet sourceCard(source: DiscoveredSource)}
  <div class="feed-card web-source" class:subscribed={isWebSourceSubscribed(source)}>
    <div class="feed-card-content">
      <div class="feed-card-header">
        <span class="feed-name">{source.title}</span>
        {#if source.feeds && source.feeds.length > 0}
          <span class="feed-badge rss">RSS</span>
        {:else}
          <span class="feed-badge scrape">Scrape</span>
        {/if}
      </div>
      <p class="feed-description">{source.description || source.url}</p>
      <span class="feed-url">{source.url}</span>
    </div>
    <div class="feed-card-actions">
      {#if isWebSourceSubscribed(source)}
        <span class="subscribed-badge">
          <svg width="14" height="14" viewBox="0 0 16 16" fill="currentColor">
            <path d="M13.78 4.22a.75.75 0 010 1.06l-7.25 7.25a.75.75 0 01-1.06 0L2.22 9.28a.75.75 0 011.06-1.06L6 10.94l6.72-6.72a.75.75 0 011.06 0z"/>
          </svg>
          Added
        </span>
      {:else if source.feeds && source.feeds.length > 0}
        <!-- Has RSS feed -->
        <button 
          class="add-btn" 
          onclick={(e) => handleSubscribeWebSource(source, source.feeds![0], e)}
          disabled={addingUrl === source.url}
        >
          {#if addingUrl === source.url}
            <span class="btn-spinner"></span>
          {:else}
            <svg width="14" height="14" viewBox="0 0 16 16" fill="currentColor">
              <path d="M8 2a.75.75 0 01.75.75v4.5h4.5a.75.75 0 010 1.5h-4.5v4.5a.75.75 0 01-1.5 0v-4.5h-4.5a.75.75 0 010-1.5h4.5v-4.5A.75.75 0 018 2z"/>
            </svg>
            Add
          {/if}
        </button>
      {:else}
        <!-- No RSS - offer web scraping -->
        <button 
          class="add-btn add-btn-scrape" 
          onclick={(e) => handleSubscribeWebSource(source, undefined, e)}
          disabled={addingUrl === source.url}
          title="Subscribe via web scraping (checks site periodically for new articles)"
        >
          {#if addingUrl === source.url}
            <span class="btn-spinner"></span>
          {:else}
            <svg width="14" height="14" viewBox="0 0 16 16" fill="currentColor">
              <path d="M8 2a.75.75 0 01.75.75v4.5h4.5a.75.75 0 010 1.5h-4.5v4.5a.75.75 0 01-1.5 0v-4.5h-4.5a.75.75 0 010-1.5h4.5v-4.5A.75.75 0 018 2z"/>
            </svg>
            Add
          {/if}
        </button>
      {/if}
    </div>
  </div>
{/snippet}

<!-- svelte-ignore a11y_click_events_have_key_events a11y_no_static_element_interactions -->
<div class="discovery-overlay" onclick={onClose} onkeydown={(e) => e.key === 'Escape' && onClose()} role="presentation">
  <!-- svelte-ignore a11y_no_static_element_interactions a11y_interactive_supports_focus -->
  <div class="discovery-panel" onclick={(e) => e.stopPropagation()} role="dialog" aria-modal="true" tabindex="-1">
    <header class="discovery-header">
      <h2>Add Sources</h2>
      <button class="close-btn" onclick={onClose} aria-label="Close">
        <svg width="20" height="20" viewBox="0 0 20 20" fill="currentColor">
          <path d="M6.28 5.22a.75.75 0 00-1.06 1.06L8.94 10l-3.72 3.72a.75.75 0 101.06 1.06L10 11.06l3.72 3.72a.75.75 0 101.06-1.06L11.06 10l3.72-3.72a.75.75 0 00-1.06-1.06L10 8.94 6.28 5.22z"/>
        </svg>
      </button>
    </header>

    <!-- Search -->
    <div class="search-section">
      <div class="search-box">
        <svg class="search-icon" width="16" height="16" viewBox="0 0 16 16" fill="currentColor">
          <path d="M11.742 10.344a6.5 6.5 0 10-1.397 1.398h-.001c.03.04.062.078.098.115l3.85 3.85a1 1 0 001.415-1.414l-3.85-3.85a1.007 1.007 0 00-.115-.1zM12 6.5a5.5 5.5 0 11-11 0 5.5 5.5 0 0111 0z"/>
        </svg>
        <input
          type="text"
          placeholder="Search any source... (e.g., Opindia, TechCrunch, any blog)"
          bind:value={searchQuery}
          oninput={onSearchInput}
        />
        {#if isSearching || isSearchingWeb}
          <span class="spinner"></span>
        {/if}
      </div>
    </div>

    <div class="discovery-content">
      <!-- Catalog Search Results -->
      {#if searchQuery && searchResults.length > 0}
        <section class="results-section">
          <h3>From Catalog</h3>
          <div class="feed-grid">
            {#each searchResults as entry}
              <div class="feed-card" class:subscribed={isSubscribed(entry)}>
                <div class="feed-card-content">
                  <div class="feed-card-header">
                    <span class="feed-name">{entry.name}</span>
                    <span class="feed-category">{entry.category.replace('_', ' ')}</span>
                  </div>
                  <p class="feed-description">{entry.description}</p>
                  {#if entry.region}
                    <span class="feed-region">{entry.region}</span>
                  {/if}
                </div>
                <div class="feed-card-actions">
                  {#if isSubscribed(entry)}
                    <span class="subscribed-badge">
                      <svg width="14" height="14" viewBox="0 0 16 16" fill="currentColor">
                        <path d="M13.78 4.22a.75.75 0 010 1.06l-7.25 7.25a.75.75 0 01-1.06 0L2.22 9.28a.75.75 0 011.06-1.06L6 10.94l6.72-6.72a.75.75 0 011.06 0z"/>
                      </svg>
                      Added
                    </span>
                  {:else}
                    <button 
                      class="add-btn" 
                      onclick={(e) => handleSubscribe(entry, e)}
                      disabled={addingFeedId === entry.id}
                    >
                      {#if addingFeedId === entry.id}
                        <span class="btn-spinner"></span>
                      {:else}
                        <svg width="14" height="14" viewBox="0 0 16 16" fill="currentColor">
                          <path d="M8 2a.75.75 0 01.75.75v4.5h4.5a.75.75 0 010 1.5h-4.5v4.5a.75.75 0 01-1.5 0v-4.5h-4.5a.75.75 0 010-1.5h4.5v-4.5A.75.75 0 018 2z"/>
                        </svg>
                        Add
                      {/if}
                    </button>
                  {/if}
                </div>
              </div>
            {/each}
          </div>
        </section>
      {/if}

      <!-- Categorized Web Search Results -->
      {#if searchQuery && hasWebResults}
        <!-- Official Sources -->
        {#if categorizedWebResults.official.length > 0}
          <section class="results-section web-results">
            <h3>Official Sources</h3>
            <div class="feed-grid">
              {#each categorizedWebResults.official as source}
                {@render sourceCard(source)}
              {/each}
            </div>
          </section>
        {/if}

        <!-- News Sources -->
        {#if categorizedWebResults.news.length > 0}
          <section class="results-section web-results">
            <h3>News Sites</h3>
            <div class="feed-grid">
              {#each categorizedWebResults.news as source}
                {@render sourceCard(source)}
              {/each}
            </div>
          </section>
        {/if}

        <!-- Blogs -->
        {#if categorizedWebResults.blogs.length > 0}
          <section class="results-section web-results">
            <h3>Blogs</h3>
            <div class="feed-grid">
              {#each categorizedWebResults.blogs as source}
                {@render sourceCard(source)}
              {/each}
            </div>
          </section>
        {/if}

        <!-- Community -->
        {#if categorizedWebResults.community.length > 0}
          <section class="results-section web-results">
            <h3>Community</h3>
            <div class="feed-grid">
              {#each categorizedWebResults.community as source}
                {@render sourceCard(source)}
              {/each}
            </div>
          </section>
        {/if}

        <!-- Other -->
        {#if categorizedWebResults.other.length > 0}
          <section class="results-section web-results">
            <h3>Other Sources</h3>
            <div class="feed-grid">
              {#each categorizedWebResults.other as source}
                {@render sourceCard(source)}
              {/each}
            </div>
          </section>
        {/if}
      {/if}

      <!-- Searching Web Indicator -->
      {#if isSearchingWeb}
        <div class="searching-web">
          <span class="spinner"></span>
          <span>Searching the web for "{searchQuery}"...</span>
        </div>
      {/if}

      <!-- No Results - with prominent web search -->
      {#if searchQuery && !isSearching && !isSearchingWeb && searchResults.length === 0 && !hasWebResults}
        <div class="no-results">
          <p>"{searchQuery}" not in our catalog</p>
          <button class="search-web-btn primary" onclick={handleWebSearch}>
            <svg width="16" height="16" viewBox="0 0 16 16" fill="currentColor">
              <path d="M0 8a8 8 0 1 1 16 0A8 8 0 0 1 0 8zm7.5-6.923c-.67.204-1.335.82-1.887 1.855A7.97 7.97 0 0 0 5.145 4H7.5V1.077zM4.09 4a9.267 9.267 0 0 1 .64-1.539 6.7 6.7 0 0 1 .597-.933A7.025 7.025 0 0 0 2.255 4H4.09zm-.582 3.5c.03-.877.138-1.718.312-2.5H1.674a6.958 6.958 0 0 0-.656 2.5h2.49zM4.847 5a12.5 12.5 0 0 0-.338 2.5H7.5V5H4.847zM8.5 5v2.5h2.99a12.495 12.495 0 0 0-.337-2.5H8.5zM4.51 8.5a12.5 12.5 0 0 0 .337 2.5H7.5V8.5H4.51zm3.99 0V11h2.653c.187-.765.306-1.608.338-2.5H8.5zM5.145 12c.138.386.295.744.468 1.068.552 1.035 1.218 1.65 1.887 1.855V12H5.145zm.182 2.472a6.696 6.696 0 0 1-.597-.933A9.268 9.268 0 0 1 4.09 12H2.255a7.024 7.024 0 0 0 3.072 2.472zM3.82 11a13.652 13.652 0 0 1-.312-2.5h-2.49c.062.89.291 1.733.656 2.5H3.82zm6.853 3.472A7.024 7.024 0 0 0 13.745 12H11.91a9.27 9.27 0 0 1-.64 1.539 6.688 6.688 0 0 1-.597.933zM8.5 12v2.923c.67-.204 1.335-.82 1.887-1.855.173-.324.33-.682.468-1.068H8.5zm3.68-1h2.146c.365-.767.594-1.61.656-2.5h-2.49a13.65 13.65 0 0 1-.312 2.5zm2.802-3.5a6.959 6.959 0 0 0-.656-2.5H12.18c.174.782.282 1.623.312 2.5h2.49zM11.27 2.461c.247.464.462.98.64 1.539h1.835a7.024 7.024 0 0 0-3.072-2.472c.218.284.418.598.597.933zM10.855 4a7.966 7.966 0 0 0-.468-1.068C9.835 1.897 9.17 1.282 8.5 1.077V4h2.355z"/>
            </svg>
            Search the web for "{searchQuery}"
          </button>
          <p class="hint">We'll find the website and auto-detect RSS feeds</p>
        </div>
      {/if}

      <!-- Categories -->
      {#if !searchQuery}
        <section class="categories-section">
          <h3>Browse by Category</h3>
          <div class="category-chips">
            {#each categories as cat}
              <button
                class="category-chip"
                class:active={selectedCategory === cat.id}
                onclick={() => handleCategorySelect(cat.id)}
              >
                {cat.name}
              </button>
            {/each}
          </div>
        </section>

        <!-- Category Results -->
        {#if selectedCategory && categoryFeeds.length > 0}
          <section class="results-section">
            <div class="feed-grid">
              {#each categoryFeeds as entry}
                <div class="feed-card" class:subscribed={isSubscribed(entry)}>
                  <div class="feed-card-content">
                    <div class="feed-card-header">
                      <span class="feed-name">{entry.name}</span>
                      {#if entry.featured}
                        <span class="featured-badge">Popular</span>
                      {/if}
                    </div>
                    <p class="feed-description">{entry.description}</p>
                    {#if entry.region}
                      <span class="feed-region">{entry.region}</span>
                    {/if}
                  </div>
                  <div class="feed-card-actions">
                    {#if isSubscribed(entry)}
                      <span class="subscribed-badge">
                        <svg width="14" height="14" viewBox="0 0 16 16" fill="currentColor">
                          <path d="M13.78 4.22a.75.75 0 010 1.06l-7.25 7.25a.75.75 0 01-1.06 0L2.22 9.28a.75.75 0 011.06-1.06L6 10.94l6.72-6.72a.75.75 0 011.06 0z"/>
                        </svg>
                        Added
                      </span>
                    {:else}
                      <button 
                        class="add-btn" 
                        onclick={(e) => handleSubscribe(entry, e)}
                        disabled={addingFeedId === entry.id}
                      >
                        {#if addingFeedId === entry.id}
                          <span class="btn-spinner"></span>
                        {:else}
                          <svg width="14" height="14" viewBox="0 0 16 16" fill="currentColor">
                            <path d="M8 2a.75.75 0 01.75.75v4.5h4.5a.75.75 0 010 1.5h-4.5v4.5a.75.75 0 01-1.5 0v-4.5h-4.5a.75.75 0 010-1.5h4.5v-4.5A.75.75 0 018 2z"/>
                          </svg>
                          Add
                        {/if}
                      </button>
                    {/if}
                  </div>
                </div>
              {/each}
            </div>
          </section>
        {/if}

        <!-- Featured -->
        {#if !selectedCategory}
          <section class="featured-section">
            <h3>Popular Sources</h3>
            <div class="feed-grid">
              {#each featuredFeeds as entry}
                <div class="feed-card" class:subscribed={isSubscribed(entry)}>
                  <div class="feed-card-content">
                    <div class="feed-card-header">
                      <span class="feed-name">{entry.name}</span>
                      <span class="feed-category">{entry.category.replace('_', ' ')}</span>
                    </div>
                    <p class="feed-description">{entry.description}</p>
                    {#if entry.region}
                      <span class="feed-region">{entry.region}</span>
                    {/if}
                  </div>
                  <div class="feed-card-actions">
                    {#if isSubscribed(entry)}
                      <span class="subscribed-badge">
                        <svg width="14" height="14" viewBox="0 0 16 16" fill="currentColor">
                          <path d="M13.78 4.22a.75.75 0 010 1.06l-7.25 7.25a.75.75 0 01-1.06 0L2.22 9.28a.75.75 0 011.06-1.06L6 10.94l6.72-6.72a.75.75 0 011.06 0z"/>
                        </svg>
                        Added
                      </span>
                    {:else}
                      <button 
                        class="add-btn" 
                        onclick={(e) => handleSubscribe(entry, e)}
                        disabled={addingFeedId === entry.id}
                      >
                        {#if addingFeedId === entry.id}
                          <span class="btn-spinner"></span>
                        {:else}
                          <svg width="14" height="14" viewBox="0 0 16 16" fill="currentColor">
                            <path d="M8 2a.75.75 0 01.75.75v4.5h4.5a.75.75 0 010 1.5h-4.5v4.5a.75.75 0 01-1.5 0v-4.5h-4.5a.75.75 0 010-1.5h4.5v-4.5A.75.75 0 018 2z"/>
                          </svg>
                          Add
                        {/if}
                      </button>
                    {/if}
                  </div>
                </div>
              {/each}
            </div>
          </section>
        {/if}
      {/if}

      {#if isLoading}
        <div class="loading">Loading...</div>
      {/if}
    </div>
  </div>
</div>

<style>
  .discovery-overlay {
    position: fixed;
    inset: 0;
    background-color: rgba(0, 0, 0, 0.6);
    backdrop-filter: blur(4px);
    -webkit-backdrop-filter: blur(4px);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 100;
  }

  .discovery-panel {
    width: 90%;
    max-width: 700px;
    max-height: 80vh;
    background: var(--glass-bg);
    backdrop-filter: blur(var(--blur-heavy));
    -webkit-backdrop-filter: blur(var(--blur-heavy));
    border: 1px solid var(--glass-border);
    border-radius: var(--border-radius-lg);
    display: flex;
    flex-direction: column;
    overflow: hidden;
    box-shadow: var(--shadow-lg), var(--shadow-glow);
  }

  .discovery-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: var(--spacing-md) var(--spacing-lg);
    border-bottom: 1px solid var(--glass-border-light);
    background: linear-gradient(180deg, rgba(255,255,255,0.03) 0%, transparent 100%);
  }

  .discovery-header h2 {
    font-size: var(--font-size-xl);
    font-weight: 600;
  }

  .close-btn {
    padding: var(--spacing-xs);
    background: transparent;
    color: var(--text-secondary);
    border-radius: var(--border-radius);
  }

  .close-btn:hover {
    background-color: var(--bg-hover);
    color: var(--text-primary);
  }

  .search-section {
    padding: var(--spacing-md) var(--spacing-lg);
    border-bottom: 1px solid var(--glass-border-light);
  }

  .search-box {
    display: flex;
    align-items: center;
    gap: var(--spacing-sm);
    padding: var(--spacing-sm) var(--spacing-md);
    background: var(--glass-bg-light);
    border: 1px solid var(--glass-border);
    border-radius: var(--border-radius);
    transition: all 0.2s ease;
  }

  .search-box:focus-within {
    border-color: var(--accent-color);
    box-shadow: 0 0 0 2px rgba(88, 166, 255, 0.15);
  }

  .search-icon {
    color: var(--text-secondary);
    flex-shrink: 0;
  }

  .search-box input {
    flex: 1;
    border: none;
    background: transparent;
    font-size: var(--font-size-md);
    color: var(--text-primary);
    outline: none;
  }

  .search-box input::placeholder {
    color: var(--text-secondary);
  }

  .spinner {
    width: 16px;
    height: 16px;
    border: 2px solid var(--border-color);
    border-top-color: var(--accent-color);
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
  }

  @keyframes spin {
    to { transform: rotate(360deg); }
  }

  .discovery-content {
    flex: 1;
    overflow-y: auto;
    padding: var(--spacing-lg);
  }

  section {
    margin-bottom: var(--spacing-xl);
  }

  section h3 {
    font-size: var(--font-size-sm);
    font-weight: 600;
    color: var(--text-secondary);
    text-transform: uppercase;
    letter-spacing: 0.05em;
    margin-bottom: var(--spacing-md);
  }

  .categories-section {
    margin-bottom: var(--spacing-lg);
  }

  .category-chips {
    display: flex;
    flex-wrap: wrap;
    gap: var(--spacing-sm);
  }

  .category-chip {
    padding: var(--spacing-xs) var(--spacing-md);
    background-color: var(--bg-secondary);
    border: 1px solid var(--border-color);
    border-radius: 20px;
    font-size: var(--font-size-sm);
    color: var(--text-secondary);
    cursor: pointer;
    transition: all 0.15s ease;
  }

  .category-chip:hover {
    border-color: var(--accent-color);
    color: var(--text-primary);
  }

  .category-chip.active {
    background-color: var(--accent-color);
    border-color: var(--accent-color);
    color: white;
  }

  .feed-grid {
    display: flex;
    flex-direction: column;
    gap: var(--spacing-sm);
  }

  .feed-card {
    display: flex;
    align-items: center;
    background-color: var(--bg-secondary);
    border: 1px solid var(--border-color);
    border-radius: var(--border-radius);
    text-align: left;
    transition: all 0.15s ease;
    overflow: hidden;
    padding: var(--spacing-sm) var(--spacing-md);
    gap: var(--spacing-md);
  }

  .feed-card:hover {
    border-color: var(--border-color-hover, #555);
  }

  .feed-card.subscribed {
    border-color: var(--success-color, #22c55e);
    background-color: rgba(34, 197, 94, 0.05);
  }

  .feed-card-content {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .feed-card-actions {
    display: flex;
    align-items: center;
    flex-shrink: 0;
  }

  .feed-card-header {
    display: flex;
    align-items: center;
    gap: var(--spacing-sm);
  }

  .feed-name {
    font-weight: 600;
    color: var(--text-primary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .feed-category {
    font-size: var(--font-size-xs);
    color: var(--text-secondary);
    text-transform: capitalize;
    white-space: nowrap;
  }

  .featured-badge {
    font-size: var(--font-size-xs);
    padding: 2px 6px;
    background-color: var(--accent-color);
    color: white;
    border-radius: 4px;
    white-space: nowrap;
  }

  .feed-description {
    font-size: var(--font-size-sm);
    color: var(--text-secondary);
    line-height: 1.3;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .feed-region {
    font-size: var(--font-size-xs);
    color: var(--text-tertiary);
  }

  .no-results {
    text-align: center;
    color: var(--text-secondary);
    padding: var(--spacing-xl);
  }

  .loading {
    text-align: center;
    color: var(--text-secondary);
    padding: var(--spacing-lg);
  }

  .add-btn {
    display: flex;
    align-items: center;
    gap: var(--spacing-xs);
    padding: var(--spacing-sm) var(--spacing-md);
    background-color: var(--accent-color);
    color: white;
    border: none;
    border-radius: var(--border-radius);
    font-size: var(--font-size-sm);
    font-weight: 500;
    cursor: pointer;
    transition: all 0.15s ease;
    white-space: nowrap;
  }

  .add-btn:hover:not(:disabled) {
    background-color: var(--accent-color-hover, #3b82f6);
    transform: scale(1.02);
  }

  .add-btn:disabled {
    opacity: 0.7;
    cursor: not-allowed;
  }

  .btn-spinner {
    width: 14px;
    height: 14px;
    border: 2px solid rgba(255,255,255,0.3);
    border-top-color: white;
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
  }

  .subscribed-badge {
    display: flex;
    align-items: center;
    gap: var(--spacing-xs);
    padding: var(--spacing-sm) var(--spacing-md);
    color: var(--success-color, #22c55e);
    font-size: var(--font-size-sm);
    font-weight: 500;
    white-space: nowrap;
  }

  /* Web search button */
  .search-web-btn {
    display: flex;
    align-items: center;
    gap: var(--spacing-sm);
    margin-top: var(--spacing-sm);
    padding: var(--spacing-sm) var(--spacing-md);
    background-color: transparent;
    border: 1px solid var(--accent-color);
    color: var(--accent-color);
    border-radius: var(--border-radius);
    font-size: var(--font-size-sm);
    cursor: pointer;
    transition: all 0.15s ease;
    justify-content: center;
  }

  .search-web-btn:hover {
    background-color: var(--accent-color);
    color: white;
  }

  .search-web-btn.primary {
    background-color: var(--accent-color);
    color: white;
    padding: var(--spacing-md) var(--spacing-lg);
    font-size: var(--font-size-md);
    font-weight: 500;
  }

  .search-web-btn.primary:hover {
    background-color: var(--accent-color-hover, #2563eb);
    transform: scale(1.02);
  }

  .hint {
    font-size: var(--font-size-xs);
    color: var(--text-tertiary);
    margin-top: var(--spacing-sm);
  }

  /* Web source cards */
  .feed-card.web-source {
    border-color: var(--border-color);
  }

  .feed-badge {
    font-size: var(--font-size-xs);
    padding: 2px 6px;
    border-radius: 4px;
    font-weight: 500;
  }

  .feed-badge.rss {
    background-color: var(--source-substack);
    color: var(--bg-primary);
  }

  .feed-badge.scrape {
    background-color: var(--accent-warning, #f59e0b);
    color: var(--bg-primary);
  }

  .feed-badge.web {
    background-color: var(--bg-tertiary);
    color: var(--text-secondary);
  }

  .add-btn-scrape {
    background-color: var(--accent-warning, #f59e0b);
  }

  .add-btn-scrape:hover:not(:disabled) {
    background-color: var(--accent-warning-hover, #d97706);
  }

  .feed-url {
    font-size: var(--font-size-xs);
    color: var(--text-tertiary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .no-feed-badge {
    font-size: var(--font-size-xs);
    color: var(--text-tertiary);
    padding: var(--spacing-sm);
  }

  /* Searching web indicator */
  .searching-web {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: var(--spacing-sm);
    padding: var(--spacing-xl);
    color: var(--text-secondary);
  }

  .no-results {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--spacing-md);
    text-align: center;
    color: var(--text-secondary);
    padding: var(--spacing-xl);
  }

  .no-results p {
    margin: 0;
  }
</style>
