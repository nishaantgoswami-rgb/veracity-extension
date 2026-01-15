<script lang="ts">
  import { searchFeeds, getFeaturedFeeds, getFeedsByCategory, getCategories } from '../api';
  import type { CatalogEntry, CategoryInfo } from '../types';

  interface Props {
    onSubscribe: (entry: CatalogEntry) => void;
    onClose: () => void;
    subscribedFeedUrls?: Set<string>;
  }

  let { onSubscribe, onClose, subscribedFeedUrls = new Set() }: Props = $props();

  // State
  let searchQuery = $state('');
  let searchResults = $state<CatalogEntry[]>([]);
  let featuredFeeds = $state<CatalogEntry[]>([]);
  let categories = $state<CategoryInfo[]>([]);
  let selectedCategory = $state<string | null>(null);
  let categoryFeeds = $state<CatalogEntry[]>([]);
  let isLoading = $state(false);
  let isSearching = $state(false);
  let addingFeedId = $state<string | null>(null);

  // Load initial data
  $effect(() => {
    loadInitialData();
  });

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
      return;
    }

    isSearching = true;
    try {
      searchResults = await searchFeeds(searchQuery);
    } catch (err) {
      console.error('Search failed:', err);
    } finally {
      isSearching = false;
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

  function isSubscribed(entry: CatalogEntry): boolean {
    return subscribedFeedUrls.has(entry.feed_url);
  }

  // Debounced search
  let searchTimeout: ReturnType<typeof setTimeout>;
  function onSearchInput() {
    clearTimeout(searchTimeout);
    searchTimeout = setTimeout(handleSearch, 300);
  }
</script>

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
          placeholder="Search sources... (e.g., Reuters, ProPublica)"
          bind:value={searchQuery}
          oninput={onSearchInput}
        />
        {#if isSearching}
          <span class="spinner"></span>
        {/if}
      </div>
    </div>

    <div class="discovery-content">
      <!-- Search Results -->
      {#if searchQuery && searchResults.length > 0}
        <section class="results-section">
          <h3>Search Results</h3>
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
      {:else if searchQuery && !isSearching}
        <p class="no-results">No sources found for "{searchQuery}"</p>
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
    background-color: rgba(0, 0, 0, 0.7);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 100;
  }

  .discovery-panel {
    width: 90%;
    max-width: 700px;
    max-height: 80vh;
    background-color: var(--bg-primary);
    border: 1px solid var(--border-color);
    border-radius: 12px;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .discovery-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: var(--spacing-md) var(--spacing-lg);
    border-bottom: 1px solid var(--border-color);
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
    border-bottom: 1px solid var(--border-color);
  }

  .search-box {
    display: flex;
    align-items: center;
    gap: var(--spacing-sm);
    padding: var(--spacing-sm) var(--spacing-md);
    background-color: var(--bg-secondary);
    border: 1px solid var(--border-color);
    border-radius: var(--border-radius);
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
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(280px, 1fr));
    gap: var(--spacing-md);
  }

  .feed-card {
    display: flex;
    align-items: stretch;
    background-color: var(--bg-secondary);
    border: 1px solid var(--border-color);
    border-radius: var(--border-radius);
    text-align: left;
    transition: all 0.15s ease;
    overflow: hidden;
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
    padding: var(--spacing-md);
    min-width: 0;
  }

  .feed-card-actions {
    display: flex;
    align-items: center;
    padding: var(--spacing-sm);
    border-left: 1px solid var(--border-color);
    background-color: var(--bg-tertiary, rgba(0,0,0,0.1));
  }

  .feed-card-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: var(--spacing-xs);
    gap: var(--spacing-sm);
  }

  .feed-name {
    font-weight: 600;
    color: var(--text-primary);
  }

  .feed-category {
    font-size: var(--font-size-xs);
    color: var(--text-secondary);
    text-transform: capitalize;
  }

  .featured-badge {
    font-size: var(--font-size-xs);
    padding: 2px 6px;
    background-color: var(--accent-color);
    color: white;
    border-radius: 4px;
  }

  .feed-description {
    font-size: var(--font-size-sm);
    color: var(--text-secondary);
    margin-bottom: var(--spacing-xs);
    line-height: 1.4;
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
</style>
