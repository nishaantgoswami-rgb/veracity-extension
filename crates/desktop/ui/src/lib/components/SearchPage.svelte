<script lang="ts">
  import { searchAndDiscover, followTopic } from '../api';
  import { onMount } from 'svelte';
  import type { DiscoveredSource, DiscoveredFeed, Topic } from '../types';
  import { showError, showSuccess } from '../stores/notifications';

  interface Props {
    onSubscribeSource: (url: string, name: string, feedUrl?: string) => Promise<void>;
    onFollowTopic: (topic: Topic) => void;
    subscribedFeedUrls: Set<string>;
    followedTopicNames: Set<string>;
  }

  let { onSubscribeSource, onFollowTopic, subscribedFeedUrls, followedTopicNames }: Props = $props();

  // State
  let searchQuery = $state('');
  let searchInput = $state('');
  let sources = $state<DiscoveredSource[]>([]);
  let isSearching = $state(false);
  let hasSearched = $state(false);
  
  // Debounce timer
  let debounceTimer: ReturnType<typeof setTimeout> | null = null;
  
  // Track current search to discard stale results
  let currentSearchId = $state(0);
  
  // Adding state
  let addingUrl = $state<string | null>(null);
  let followingTopic = $state(false);

  // Event listeners
  let unlistenSource: (() => void) | null = null;
  let unlistenComplete: (() => void) | null = null;

  onMount(() => {
    setupEventListeners();
    return () => {
      unlistenSource?.();
      unlistenComplete?.();
    };
  });

  async function setupEventListeners() {
    try {
      const { listen } = await import('@tauri-apps/api/event');
      
      unlistenSource = await listen<DiscoveredSource>('discovered-source', (event) => {
        sources = [...sources, event.payload];
      });
      
      unlistenComplete = await listen('discovery-complete', () => {
        isSearching = false;
      });
    } catch (e) {
      console.log('Running in browser mode - Tauri events not available');
    }
  }

  function onInput() {
    if (debounceTimer) clearTimeout(debounceTimer);
    debounceTimer = setTimeout(() => {
      if (searchInput.trim() && searchInput.trim() !== searchQuery) {
        executeSearch(searchInput.trim());
      }
    }, 500);
  }

  function onKeyDown(e: KeyboardEvent) {
    if (e.key === 'Enter' && searchInput.trim()) {
      if (debounceTimer) clearTimeout(debounceTimer);
      executeSearch(searchInput.trim());
    }
  }

  async function executeSearch(query: string) {
    searchQuery = query;
    currentSearchId++;
    const thisSearchId = currentSearchId;
    
    isSearching = true;
    hasSearched = true;
    sources = [];
    
    try {
      await searchAndDiscover(query, true);
      // Results stream in via events
    } catch (err) {
      console.error('Search failed:', err);
      showError('Search failed. Please try again.');
    } finally {
      if (thisSearchId === currentSearchId) {
        isSearching = false;
      }
    }
  }

  function isSourceSubscribed(source: DiscoveredSource): boolean {
    if (source.feeds && source.feeds.length > 0) {
      return source.feeds.some(f => subscribedFeedUrls.has(f.url));
    }
    return subscribedFeedUrls.has(source.url);
  }

  async function handleSubscribe(source: DiscoveredSource, feed?: DiscoveredFeed) {
    const feedUrl = feed?.url || source.feeds?.[0]?.url;
    addingUrl = source.url;

    try {
      await onSubscribeSource(source.url, source.title, feedUrl);
      showSuccess(`Added "${source.title}" to your feeds`);
    } catch (err) {
      console.error('Failed to subscribe:', err);
      showError(`Failed to add "${source.title}"`);
    } finally {
      addingUrl = null;
    }
  }

  function isTopicFollowed(): boolean {
    return followedTopicNames.has(searchQuery.toLowerCase());
  }

  async function handleFollowTopic() {
    if (!searchQuery.trim() || isTopicFollowed()) return;

    followingTopic = true;
    try {
      const topic = await followTopic(searchQuery.trim());
      onFollowTopic(topic);
      showSuccess(`Now following "${searchQuery.trim()}"`);
    } catch (err) {
      console.error('Failed to follow topic:', err);
      showError('Failed to follow topic. Please try again.');
    } finally {
      followingTopic = false;
    }
  }
</script>

<div class="search-page">
  <header class="search-header">
    <h1>Search</h1>
    <p class="search-subtitle">Find news sources and topics to follow</p>
  </header>

  <div class="search-input-container">
    <svg class="search-icon" width="20" height="20" viewBox="0 0 16 16" fill="currentColor">
      <path d="M11.742 10.344a6.5 6.5 0 10-1.397 1.398h-.001c.03.04.062.078.098.115l3.85 3.85a1 1 0 001.415-1.414l-3.85-3.85a1.007 1.007 0 00-.115-.1zM12 6.5a5.5 5.5 0 11-11 0 5.5 5.5 0 0111 0z"/>
    </svg>
    <input
      type="text"
      class="search-input"
      placeholder="Search for topics like 'India AI', 'Climate Change', 'Salesforce'..."
      bind:value={searchInput}
      oninput={onInput}
      onkeydown={onKeyDown}
    />
    {#if isSearching}
      <span class="search-spinner"></span>
    {/if}
  </div>

  <div class="search-results">
    {#if !hasSearched}
      <!-- Empty state - suggestions -->
      <div class="search-suggestions">
        <h3>Popular Topics</h3>
        <div class="suggestion-chips">
          <button class="chip" onclick={() => { searchInput = 'India AI'; executeSearch('India AI'); }}>India AI</button>
          <button class="chip" onclick={() => { searchInput = 'Climate Change'; executeSearch('Climate Change'); }}>Climate Change</button>
          <button class="chip" onclick={() => { searchInput = 'Cryptocurrency'; executeSearch('Cryptocurrency'); }}>Cryptocurrency</button>
          <button class="chip" onclick={() => { searchInput = 'US Elections'; executeSearch('US Elections'); }}>US Elections</button>
          <button class="chip" onclick={() => { searchInput = 'Tech Startups'; executeSearch('Tech Startups'); }}>Tech Startups</button>
        </div>
      </div>
    {:else if sources.length === 0 && !isSearching}
      <div class="no-results">
        <p>No sources found for "{searchQuery}"</p>
        <p class="hint">Try a different search term or check your spelling</p>
      </div>
    {:else}
      <!-- Follow Topic Card -->
      {#if searchQuery && !isTopicFollowed()}
        <div class="topic-card">
          <div class="topic-info">
            <div class="topic-icon">
              <svg width="20" height="20" viewBox="0 0 16 16" fill="currentColor">
                <path d="M2 2a2 2 0 0 1 2-2h8a2 2 0 0 1 2 2v13.5a.5.5 0 0 1-.777.416L8 13.101l-5.223 2.815A.5.5 0 0 1 2 15.5V2zm2-1a1 1 0 0 0-1 1v12.566l4.723-2.482a.5.5 0 0 1 .554 0L13 14.566V2a1 1 0 0 0-1-1H4z"/>
              </svg>
            </div>
            <div class="topic-text">
              <span class="topic-name">Follow "{searchQuery}"</span>
              <span class="topic-description">Get aggregated news from all sources covering this topic</span>
            </div>
          </div>
          <button 
            class="follow-topic-btn"
            onclick={handleFollowTopic}
            disabled={followingTopic}
          >
            {#if followingTopic}
              <span class="btn-spinner"></span>
            {:else}
              + Follow Topic
            {/if}
          </button>
        </div>
      {:else if searchQuery && isTopicFollowed()}
        <div class="topic-card followed">
          <div class="topic-info">
            <div class="topic-icon">
              <svg width="20" height="20" viewBox="0 0 16 16" fill="currentColor">
                <path d="M2 2v13.5a.5.5 0 0 0 .74.439L8 13.069l5.26 2.87A.5.5 0 0 0 14 15.5V2a2 2 0 0 0-2-2H4a2 2 0 0 0-2 2z"/>
              </svg>
            </div>
            <div class="topic-text">
              <span class="topic-name">"{searchQuery}"</span>
              <span class="topic-description">You're following this topic</span>
            </div>
          </div>
          <span class="following-badge">
            <svg width="14" height="14" viewBox="0 0 16 16" fill="currentColor">
              <path d="M13.78 4.22a.75.75 0 010 1.06l-7.25 7.25a.75.75 0 01-1.06 0L2.22 9.28a.75.75 0 011.06-1.06L6 10.94l6.72-6.72a.75.75 0 011.06 0z"/>
            </svg>
            Following
          </span>
        </div>
      {/if}

      <!-- Sources -->
      {#if sources.length > 0}
        <section class="results-section" aria-live="polite" aria-label="Search results" aria-atomic="false">
          <h3>Sources covering "{searchQuery}"</h3>
          <div class="sources-list">
            {#each sources as source (source.url)}
              <div class="source-card" class:subscribed={isSourceSubscribed(source)}>
                <div class="source-info">
                  <div class="source-header">
                    <span class="source-name">{source.title}</span>
                    {#if source.feeds && source.feeds.length > 0}
                      <span class="badge rss">RSS</span>
                    {:else}
                      <span class="badge scrape">Web</span>
                    {/if}
                  </div>
                  <p class="source-description">{source.description || 'News and articles'}</p>
                  <span class="source-url">{source.url}</span>
                </div>
                <div class="source-actions">
                  {#if isSourceSubscribed(source)}
                    <span class="subscribed-badge">
                      <svg width="14" height="14" viewBox="0 0 16 16" fill="currentColor">
                        <path d="M13.78 4.22a.75.75 0 010 1.06l-7.25 7.25a.75.75 0 01-1.06 0L2.22 9.28a.75.75 0 011.06-1.06L6 10.94l6.72-6.72a.75.75 0 011.06 0z"/>
                      </svg>
                      Following
                    </span>
                  {:else}
                    <button 
                      class="follow-btn"
                      onclick={() => handleSubscribe(source)}
                      disabled={addingUrl === source.url}
                    >
                      {#if addingUrl === source.url}
                        <span class="btn-spinner"></span>
                      {:else}
                        + Follow
                      {/if}
                    </button>
                  {/if}
                </div>
              </div>
            {/each}
          </div>
        </section>
      {/if}

      {#if isSearching}
        <div class="searching-indicator">
          <span class="search-spinner"></span>
          <span>Finding more sources...</span>
        </div>
      {/if}
    {/if}
  </div>
</div>

<style>
  .search-page {
    flex: 1;
    display: flex;
    flex-direction: column;
    padding: var(--spacing-xl);
    max-width: 800px;
    margin: 0 auto;
    width: 100%;
  }

  .search-header {
    margin-bottom: var(--spacing-lg);
  }

  .search-header h1 {
    font-size: 2rem;
    font-weight: 600;
    color: var(--text-primary);
    margin: 0 0 var(--spacing-xs) 0;
  }

  .search-subtitle {
    color: var(--text-secondary);
    margin: 0;
  }

  .search-input-container {
    position: relative;
    margin-bottom: var(--spacing-xl);
  }

  .search-icon {
    position: absolute;
    left: var(--spacing-md);
    top: 50%;
    transform: translateY(-50%);
    color: var(--text-tertiary);
  }

  .search-input {
    width: 100%;
    padding: var(--spacing-md) var(--spacing-md) var(--spacing-md) calc(var(--spacing-md) * 2 + 20px);
    font-size: 1rem;
    border: 1px solid var(--border-color);
    border-radius: var(--radius-lg);
    background: var(--bg-secondary);
    color: var(--text-primary);
    transition: border-color 0.15s, box-shadow 0.15s;
  }

  .search-input:focus {
    outline: none;
    border-color: var(--accent-primary);
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--accent-primary) 10%, transparent);
  }

  .search-input::placeholder {
    color: var(--text-tertiary);
  }

  .search-spinner {
    position: absolute;
    right: var(--spacing-md);
    top: 50%;
    transform: translateY(-50%);
    width: 18px;
    height: 18px;
    border: 2px solid var(--border-color);
    border-top-color: var(--accent-primary);
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
  }

  @keyframes spin {
    to { transform: translateY(-50%) rotate(360deg); }
  }

  .search-suggestions {
    text-align: center;
    padding: var(--spacing-xl) 0;
  }

  .search-suggestions h3 {
    color: var(--text-secondary);
    font-size: 0.875rem;
    font-weight: 500;
    margin-bottom: var(--spacing-md);
    text-transform: uppercase;
    letter-spacing: 0.05em;
  }

  .suggestion-chips {
    display: flex;
    flex-wrap: wrap;
    gap: var(--spacing-sm);
    justify-content: center;
  }

  .chip {
    padding: var(--spacing-sm) var(--spacing-md);
    background: var(--bg-secondary);
    border: 1px solid var(--border-color);
    border-radius: var(--radius-full);
    color: var(--text-primary);
    font-size: 0.875rem;
    cursor: pointer;
    transition: background-color 0.15s, border-color 0.15s;
  }

  .chip:hover {
    background: var(--bg-tertiary);
    border-color: var(--accent-primary);
  }

  .no-results {
    text-align: center;
    padding: var(--spacing-xl);
    color: var(--text-secondary);
  }

  .no-results .hint {
    font-size: 0.875rem;
    color: var(--text-tertiary);
    margin-top: var(--spacing-sm);
  }

  .results-section {
    margin-bottom: var(--spacing-xl);
  }

  .results-section h3 {
    font-size: 0.875rem;
    font-weight: 500;
    color: var(--text-secondary);
    text-transform: uppercase;
    letter-spacing: 0.05em;
    margin-bottom: var(--spacing-md);
  }

  .sources-list {
    display: flex;
    flex-direction: column;
    gap: var(--spacing-sm);
  }

  .source-card {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: var(--spacing-md);
    background: var(--bg-secondary);
    border: 1px solid var(--border-color);
    border-radius: var(--radius-md);
    transition: border-color 0.15s;
  }

  .source-card:hover {
    border-color: var(--border-color-hover);
  }

  .source-card.subscribed {
    border-color: var(--accent-success);
    background: color-mix(in srgb, var(--accent-success) 5%, transparent);
  }

  .source-info {
    flex: 1;
    min-width: 0;
  }

  .source-header {
    display: flex;
    align-items: center;
    gap: var(--spacing-sm);
    margin-bottom: var(--spacing-xs);
  }

  .source-name {
    font-weight: 500;
    color: var(--text-primary);
  }

  .badge {
    font-size: 0.625rem;
    font-weight: 600;
    padding: 2px 6px;
    border-radius: var(--radius-sm);
    text-transform: uppercase;
  }

  .badge.rss {
    background: color-mix(in srgb, var(--accent-primary) 15%, transparent);
    color: var(--accent-primary);
  }

  .badge.scrape {
    background: color-mix(in srgb, var(--accent-warning) 15%, transparent);
    color: var(--accent-warning);
  }

  .source-description {
    font-size: 0.875rem;
    color: var(--text-secondary);
    margin: 0 0 var(--spacing-xs) 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .source-url {
    font-size: 0.75rem;
    color: var(--text-tertiary);
  }

  .source-actions {
    margin-left: var(--spacing-md);
    flex-shrink: 0;
  }

  .follow-btn {
    padding: var(--spacing-sm) var(--spacing-md);
    background: var(--accent-primary);
    color: var(--text-inverse);
    border: none;
    border-radius: var(--radius-md);
    font-size: 0.875rem;
    font-weight: 500;
    cursor: pointer;
    transition: background-color 0.15s;
    display: flex;
    align-items: center;
    gap: var(--spacing-xs);
  }

  .follow-btn:hover:not(:disabled) {
    background: var(--accent-primary-hover);
  }

  .follow-btn:disabled {
    opacity: 0.7;
    cursor: not-allowed;
  }

  .btn-spinner {
    width: 14px;
    height: 14px;
    border: 2px solid var(--glass-border);
    border-top-color: var(--text-primary);
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
  }

  .subscribed-badge {
    display: flex;
    align-items: center;
    gap: var(--spacing-xs);
    color: var(--accent-success);
    font-size: 0.875rem;
    font-weight: 500;
  }

  .searching-indicator {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: var(--spacing-sm);
    padding: var(--spacing-lg);
    color: var(--text-secondary);
  }

  .searching-indicator .search-spinner {
    position: static;
    transform: none;
  }

  /* Topic Card */
  .topic-card {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: var(--spacing-md);
    background: linear-gradient(135deg, color-mix(in srgb, var(--source-independent) 8%, transparent) 0%, color-mix(in srgb, var(--source-independent) 2%, transparent) 100%);
    border: 1px solid color-mix(in srgb, var(--source-independent) 20%, transparent);
    border-radius: var(--radius-md);
    margin-bottom: var(--spacing-lg);
  }

  .topic-card.followed {
    background: color-mix(in srgb, var(--accent-success) 5%, transparent);
    border-color: var(--accent-success);
  }

  .topic-info {
    display: flex;
    align-items: center;
    gap: var(--spacing-md);
  }

  .topic-icon {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 40px;
    height: 40px;
    background: color-mix(in srgb, var(--source-independent) 15%, transparent);
    border-radius: var(--radius-md);
    color: var(--source-independent);
  }

  .topic-card.followed .topic-icon {
    background: color-mix(in srgb, var(--accent-success) 15%, transparent);
    color: var(--accent-success);
  }

  .topic-text {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .topic-name {
    font-weight: 500;
    color: var(--text-primary);
  }

  .topic-description {
    font-size: 0.75rem;
    color: var(--text-tertiary);
  }

  .follow-topic-btn {
    padding: var(--spacing-sm) var(--spacing-md);
    background: var(--source-independent);
    color: var(--text-inverse);
    border: none;
    border-radius: var(--radius-md);
    font-size: 0.875rem;
    font-weight: 500;
    cursor: pointer;
    transition: background-color 0.15s;
    display: flex;
    align-items: center;
    gap: var(--spacing-xs);
  }

  .follow-topic-btn:hover:not(:disabled) {
    background: color-mix(in srgb, var(--source-independent) 85%, black);
  }

  .follow-topic-btn:disabled {
    opacity: 0.7;
    cursor: not-allowed;
  }

  .following-badge {
    display: flex;
    align-items: center;
    gap: var(--spacing-xs);
    color: var(--accent-success);
    font-size: 0.875rem;
    font-weight: 500;
  }
</style>
