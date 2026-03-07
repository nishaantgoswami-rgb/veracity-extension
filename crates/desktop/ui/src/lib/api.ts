/**
 * Tauri API wrapper for invoking Rust commands.
 * Maps to commands defined in crates/desktop/src-tauri/src/main.rs
 */

import { invoke } from '@tauri-apps/api/core';
import type {
  FeedItem,
  FeedMetadata,
  ScrapedContent,
  Article,
  Subscription,
  Topic,
  CatalogEntry,
  CategoryInfo,
  DiscoveredFeed,
  DefluffedContent,
  ExtractedFact,
  OllamaStatus,
  EvidenceChainInfo,
  CommunityNoteMatchInfo,
  WebSearchResult,
  SourceDiscoveryResult,
} from './types';

// ============================================================================
// Feed Operations
// ============================================================================

/**
 * Fetch items from an RSS/Atom feed.
 * @param url - The feed URL to fetch
 * @returns Array of feed items
 */
export async function fetchFeed(url: string): Promise<FeedItem[]> {
  return invoke<FeedItem[]>('fetch_feed', { url });
}

/**
 * Get metadata about a feed without fetching all items.
 * @param url - The feed URL to check
 * @returns Feed metadata
 */
export async function getFeedMetadata(url: string): Promise<FeedMetadata> {
  return invoke<FeedMetadata>('get_feed_metadata', { url });
}

/**
 * Fetch articles from a subscription using the appropriate method.
 * For RSS subscriptions, fetches the feed. For web scrape subscriptions,
 * scrapes the website to discover article links.
 * @param url - The feed/website URL
 * @param subscriptionType - Either "rss" or "web_scrape"
 * @returns Array of feed items (articles)
 */
export async function fetchSubscriptionArticles(
  url: string,
  subscriptionType: string
): Promise<FeedItem[]> {
  return invoke<FeedItem[]>('fetch_subscription_articles', { url, subscriptionType });
}

// ============================================================================
// Article Operations
// ============================================================================

/**
 * Scrape and extract content from an article URL.
 * @param url - The article URL to scrape
 * @returns Scraped and cleaned content
 */
export async function scrapeArticle(url: string): Promise<ScrapedContent> {
  return invoke<ScrapedContent>('scrape_article', { url });
}

/** Input for saving an article */
export interface SaveArticleInput {
  url: string;
  title: string;
  text: string;
  rawText?: string | null;
  author?: string | null;
  publishedAt?: string | null;
  emotionalScore: number;
  provenanceScore: number;
  sourceFeed?: string | null;
}

/**
 * Save an article to the database.
 * If an article with the same URL exists, it will be updated.
 * @param input - Article data
 * @returns The saved article with its ID
 */
export async function saveArticle(input: SaveArticleInput): Promise<Article> {
  return invoke<Article>('save_article', { input });
}

/**
 * Get a stored article by ID.
 * @param id - Article UUID
 * @returns The article if found
 */
export async function getArticle(id: string): Promise<Article | null> {
  return invoke<Article | null>('get_article', { id });
}

/**
 * Get a stored article by URL.
 * @param url - Article URL
 * @returns The article if found
 */
export async function getArticleByUrl(url: string): Promise<Article | null> {
  return invoke<Article | null>('get_article_by_url', { url });
}

/**
 * Get all stored articles, optionally filtered by source feed.
 * @param sourceFeed - Optional source feed URL to filter by
 * @param limit - Maximum number of articles (default: 50)
 * @param offset - Pagination offset (default: 0)
 * @returns Array of articles ordered by fetch date
 */
export async function getArticles(
  sourceFeed?: string,
  limit?: number,
  offset?: number
): Promise<Article[]> {
  return invoke<Article[]>('get_articles', {
    sourceFeed: sourceFeed ?? null,
    limit: limit ?? null,
    offset: offset ?? null,
  });
}

/**
 * Get recent articles from all subscriptions (for "Today" view).
 * @param limit - Maximum number of articles (default: 100)
 * @returns Array of recent articles
 */
export async function getRecentArticles(limit?: number): Promise<Article[]> {
  return invoke<Article[]>('get_recent_articles', { limit: limit ?? null });
}

/**
 * Search articles by text content.
 * @param query - Search query
 * @param limit - Maximum number of results (default: 20)
 * @returns Matching articles
 */
export async function searchArticles(query: string, limit?: number): Promise<Article[]> {
  return invoke<Article[]>('search_articles', { query, limit: limit ?? null });
}

/**
 * Delete an article by ID.
 * @param id - Article UUID
 * @returns true if deleted
 */
export async function deleteArticle(id: string): Promise<boolean> {
  return invoke<boolean>('delete_article', { id });
}

/**
 * Get total count of stored articles.
 * @returns Number of articles in database
 */
export async function getArticleCount(): Promise<number> {
  return invoke<number>('get_article_count');
}

// ============================================================================
// Subscription Operations
// ============================================================================

/**
 * Get all subscriptions.
 * @returns Array of subscriptions
 */
export async function getSubscriptions(): Promise<Subscription[]> {
  return invoke<Subscription[]>('get_subscriptions');
}

/**
 * Add a new subscription.
 * @param url - URL of the feed
 * @param name - Display name
 * @param sourceType - Type of source (independent, msm, etc.)
 * @param tags - Optional topic tags
 * @returns The created subscription
 */
export async function addSubscription(
  url: string,
  name: string,
  sourceType?: string,
  tags?: string[]
): Promise<Subscription> {
  return invoke<Subscription>('add_subscription', { 
    url, 
    name, 
    sourceType: sourceType ?? null,
    tags: tags ?? null 
  });
}

/**
 * Remove a subscription.
 * @param id - Subscription UUID
 */
export async function removeSubscription(id: string): Promise<void> {
  return invoke<void>('remove_subscription', { id });
}

/**
 * Toggle subscription active state.
 * @param id - Subscription UUID
 * @param isActive - New active state
 */
export async function toggleSubscription(id: string, isActive: boolean): Promise<void> {
  return invoke<void>('toggle_subscription', { id, isActive });
}

// ============================================================================
// Topic Operations
// ============================================================================

/**
 * Get all followed topics.
 * @returns Array of topics
 */
export async function getTopics(): Promise<Topic[]> {
  return invoke<Topic[]>('get_topics');
}

/**
 * Follow a new topic.
 * @param name - Display name for the topic
 * @param query - Optional search query (defaults to name)
 * @param description - Optional description
 * @returns The created topic
 */
export async function followTopic(
  name: string,
  query?: string,
  description?: string
): Promise<Topic> {
  return invoke<Topic>('follow_topic', { 
    name, 
    query: query ?? null,
    description: description ?? null 
  });
}

/**
 * Unfollow a topic.
 * @param id - Topic UUID
 * @returns true if unfollowed successfully
 */
export async function unfollowTopic(id: string): Promise<boolean> {
  return invoke<boolean>('unfollow_topic', { id });
}

// ============================================================================
// Analysis Operations (Ollama DeFluffer)
// ============================================================================

/**
 * De-fluff article text (remove emotional language, detect fallacies).
 * Requires Ollama to be running locally.
 * @param text - Article text to analyze
 * @returns Analysis results including cleaned text, removed phrases, and fallacies
 */
export async function defluffArticle(text: string): Promise<DefluffedContent> {
  return invoke<DefluffedContent>('defluff_article', { text });
}

/**
 * Get quick emotional score for text without full analysis.
 * @param text - Text to score
 * @returns Score from 0.0 (neutral) to 1.0 (highly emotional)
 */
export async function quickEmotionalScore(text: string): Promise<number> {
  return invoke<number>('quick_emotional_score', { text });
}

/**
 * Check if Ollama is available and ready.
 * @returns Status including available models
 */
export async function checkOllamaStatus(): Promise<OllamaStatus> {
  return invoke<OllamaStatus>('check_ollama_status');
}

/**
 * Extract factual claims from article text.
 * Uses pattern matching to identify subject-verb-object assertions
 * and detect hearsay indicators.
 * @param text - Article text to analyze
 * @returns Array of extracted facts with confidence scores
 */
export async function extractFacts(text: string): Promise<ExtractedFact[]> {
  return invoke<ExtractedFact[]>('extract_facts', { text });
}

// ============================================================================
// Provenance Operations (Primary Source Hunter)
// ============================================================================

/**
 * Trace the provenance of an article by following its links to find primary sources.
 * @param articleUrl - URL of the article being analyzed
 * @param articleTitle - Title of the article
 * @param links - URLs extracted from the article content
 * @param claim - Optional claim text to trace (defaults to article title)
 * @returns Evidence chain showing the path from article to primary sources
 */
export async function traceProvenance(
  articleUrl: string,
  articleTitle: string,
  links: string[],
  claim?: string
): Promise<EvidenceChainInfo> {
  return invoke<EvidenceChainInfo>('trace_provenance', {
    articleUrl,
    articleTitle,
    links,
    claim: claim ?? null,
  });
}

/**
 * Get a quick provenance score without full chain building.
 * @param articleUrl - URL of the article
 * @param links - URLs extracted from the article
 * @returns Credibility score from 0-100
 */
export async function quickProvenanceScore(
  articleUrl: string,
  links: string[]
): Promise<number> {
  return invoke<number>('quick_provenance_score', { articleUrl, links });
}

// ============================================================================
// Community Notes Operations
// ============================================================================

/**
 * Search for Community Notes matching a URL.
 * @param url - The article URL to check for notes
 * @returns Match result with any found notes
 */
export async function findCommunityNotes(url: string): Promise<CommunityNoteMatchInfo> {
  return invoke<CommunityNoteMatchInfo>('find_community_notes', { url });
}

/**
 * Get the count of loaded community notes.
 * @returns Number of notes in the database
 */
export async function getCommunityNotesCount(): Promise<number> {
  return invoke<number>('get_community_notes_count');
}

/**
 * Refresh all active subscriptions.
 * @returns Number of new articles fetched
 */
export async function refreshAllFeeds(): Promise<number> {
  return invoke<number>('refresh_all_feeds');
}

// ============================================================================
// Narrative Clustering Operations
// ============================================================================

/**
 * Generate a heuristic label for a set of article titles.
 * This is a fast, offline operation that doesn't require Ollama.
 * @param titles - Array of article titles to analyze
 * @returns A short descriptive label for the narrative theme
 */
export async function generateHeuristicLabel(titles: string[]): Promise<string> {
  return invoke<string>('generate_heuristic_label', { titles });
}

// ============================================================================
// Feed Discovery Operations
// ============================================================================

/**
 * Search the curated feed catalog.
 * @param query - Search query (name, tag, description)
 * @returns Matching catalog entries
 */
export async function searchFeeds(query: string): Promise<CatalogEntry[]> {
  return invoke<CatalogEntry[]>('search_feeds', { query });
}

/**
 * Get feeds by category.
 * @param category - Category ID
 * @returns Catalog entries in that category
 */
export async function getFeedsByCategory(category: string): Promise<CatalogEntry[]> {
  return invoke<CatalogEntry[]>('get_feeds_by_category', { category });
}

/**
 * Get featured/popular feeds for discovery.
 * @returns Featured catalog entries
 */
export async function getFeaturedFeeds(): Promise<CatalogEntry[]> {
  return invoke<CatalogEntry[]>('get_featured_feeds');
}

/**
 * Get all available categories.
 * @returns List of categories with display names
 */
export async function getCategories(): Promise<CategoryInfo[]> {
  return invoke<CategoryInfo[]>('get_categories');
}

/**
 * Auto-discover RSS feeds from a website URL.
 * @param url - Website URL
 * @returns Discovered feed URLs
 */
export async function discoverFeeds(url: string): Promise<DiscoveredFeed[]> {
  return invoke<DiscoveredFeed[]>('discover_feeds', { url });
}

/**
 * Search the web for news sources.
 * @param query - Search query (source name, topic)
 * @returns Web search results
 */
export async function searchWeb(query: string): Promise<WebSearchResult[]> {
  return invoke<WebSearchResult[]>('search_web', { query });
}

/**
 * Combined search: catalog + web + feed discovery.
 * @param query - Search query
 * @param includeWebSearch - Whether to also search the web
 * @returns Combined results from catalog and web
 */
export async function searchAndDiscover(
  query: string,
  includeWebSearch: boolean = true
): Promise<SourceDiscoveryResult> {
  return invoke<SourceDiscoveryResult>('search_and_discover', { 
    query, 
    includeWebSearch 
  });
}

// ============================================================================
// Settings Operations
// ============================================================================

/**
 * SearXNG connection status.
 */
export interface SearxngStatus {
  available: boolean;
  url: string;
  message: string;
}

/**
 * Get the configured SearXNG URL.
 * @returns The SearXNG URL or null if using Veracity cloud API
 */
export async function getSearxngUrl(): Promise<string | null> {
  return invoke<string | null>('get_searxng_url');
}

/**
 * Set the SearXNG URL for web search.
 * @param url - SearXNG instance URL or empty to use Veracity cloud
 * @returns true if set successfully
 */
export async function setSearxngUrl(url: string): Promise<boolean> {
  return invoke<boolean>('set_searxng_url', { url });
}

/**
 * Test a SearXNG connection.
 * @param url - SearXNG instance URL to test
 * @returns Connection status
 */
export async function testSearxngConnection(url: string): Promise<SearxngStatus> {
  return invoke<SearxngStatus>('test_searxng_connection', { url });
}

/**
 * Get the currently selected LLM model.
 * @returns The model name
 */
export async function getLlmModel(): Promise<string> {
  return invoke<string>('get_llm_model');
}

/**
 * Set the LLM model to use for analysis.
 * @param model - Model name (e.g., "qwen2.5-coder:7b")
 * @returns true if set successfully
 */
export async function setLlmModel(model: string): Promise<boolean> {
  return invoke<boolean>('set_llm_model', { model });
}

/** LLM settings response */
export interface LlmSettings {
  provider: 'ollama' | 'openai';
  endpoint: string;
  has_api_key: boolean;
  model: string;
}

/** LLM connection test result */
export interface LlmConnectionStatus {
  available: boolean;
  models: string[];
  message: string;
}

/**
 * Get all LLM settings.
 * @returns LLM configuration
 */
export async function getLlmSettings(): Promise<LlmSettings> {
  return invoke<LlmSettings>('get_llm_settings');
}

/**
 * Update LLM settings.
 * @param provider - "ollama" or "openai"
 * @param endpoint - API endpoint URL
 * @param apiKey - API key (null to keep existing, empty string to clear)
 * @param model - Model name
 * @returns true if saved successfully
 */
export async function setLlmSettings(
  provider: string,
  endpoint: string,
  apiKey: string | null,
  model: string
): Promise<boolean> {
  return invoke<boolean>('set_llm_settings', { provider, endpoint, apiKey, model });
}

/**
 * Test LLM connection with given settings.
 * @param provider - "ollama" or "openai"
 * @param endpoint - API endpoint URL
 * @param apiKey - API key (optional)
 * @returns Connection status with available models
 */
export async function testLlmConnection(
  provider: string,
  endpoint: string,
  apiKey?: string
): Promise<LlmConnectionStatus> {
  return invoke<LlmConnectionStatus>('test_llm_connection', { provider, endpoint, apiKey });
}

// ============================================================================
// Read State Operations
// ============================================================================

/**
 * Mark an article as read.
 * @param articleId - The article identifier (typically the article URL)
 * @returns true on success
 */
export async function markArticleRead(articleId: string): Promise<boolean> {
  return invoke<boolean>('mark_article_read', { articleId });
}

/**
 * Mark an article as unread.
 * @param articleId - The article identifier
 * @returns true if the article was marked unread
 */
export async function markArticleUnread(articleId: string): Promise<boolean> {
  return invoke<boolean>('mark_article_unread', { articleId });
}

/**
 * Get all read article IDs.
 * @returns Array of article IDs that have been marked as read
 */
export async function getReadArticleIds(): Promise<string[]> {
  return invoke<string[]>('get_read_article_ids');
}

/**
 * Clear all read history.
 * @returns The number of records cleared
 */
export async function clearReadHistory(): Promise<number> {
  return invoke<number>('clear_read_history');
}

// ============================================================================
// Error Handling Utilities
// ============================================================================

/**
 * Wrapper to handle Tauri invoke errors consistently.
 */
export async function safeInvoke<T>(
  fn: () => Promise<T>,
  fallback: T
): Promise<{ data: T; error: string | null }> {
  try {
    const data = await fn();
    return { data, error: null };
  } catch (err) {
    const error = err instanceof Error ? err.message : String(err);
    console.error('Tauri invoke error:', error);
    return { data: fallback, error };
  }
}

// ============================================================================
// OAuth
// ============================================================================

export interface OAuthCallback {
  code: string | null;
  state: string | null;
  error: string | null;
  error_description: string | null;
}

/**
 * Start a loopback OAuth server and return the port.
 * The server will listen for a single OAuth callback, emit an 'oauth-callback' event, then shut down.
 * @returns The port number the server is listening on
 */
export async function startOAuthServer(): Promise<number> {
  return invoke<number>('start_oauth_server');
}

// ============================================================================
// Research Engine API
// ============================================================================

/** Research mode types */
export type ResearchMode = 'research' | 'deep' | 'defluff' | 'primary' | 'compare' | 'corpus';

/** A source in research output */
export interface ResearchSource {
  url: string;
  title: string;
  relevance_score: number;
  source_type: string;
  is_primary: boolean;
}

/** Source from user's personal corpus (saved articles, subscriptions) */
export interface CorpusSource {
  url: string;
  title: string;
  source_type: string;
  relevance_score: number;
  provenance_score: number;
  corpus_type: string;
  summary?: string;
  fetched_at?: string;
}

/** Gap analysis between corpus and web sources */
export interface GapAnalysis {
  has_corpus_coverage: boolean;
  web_only_topics: string[];
  corpus_only_topics: string[];
  recommendation: string;
}

/** Result from a research query */
export interface ResearchResult {
  answer: string;
  sources: ResearchSource[];
  mode: string;
  processing_time_ms: number;
  corpus_sources?: CorpusSource[];
  gap_analysis?: GapAnalysis;
}

/** Input for research query */
export interface ResearchQueryInput {
  query: string;
  mode: ResearchMode;
}

/**
 * Execute a research query based on the selected mode.
 * @param input - Query input with mode and optional context
 * @returns Research result with answer and sources
 */
export async function researchQuery(input: ResearchQueryInput): Promise<ResearchResult> {
  return invoke<ResearchResult>('research_query', { input });
}

/**
 * Execute deep research with recursive retrieval.
 * @param query - Research query
 * @param maxDepth - Maximum recursion depth (default: 3)
 * @returns Deep research result
 */
export async function deepResearch(query: string, maxDepth?: number): Promise<ResearchResult> {
  return invoke<ResearchResult>('deep_research', { 
    query, 
    maxDepth: maxDepth ?? null 
  });
}

// ============================================================================
// Workspace Operations
// ============================================================================

/** Workspace type matching the backend */
export interface Workspace {
  id: string;
  name: string;
  description: string | null;
  topics: string[];
  session_count: number;
  created_at: string;
  updated_at: string;
}

/**
 * Create a new workspace.
 * @param name - Workspace name
 * @param description - Optional description
 * @returns The created workspace
 */
export async function createWorkspace(
  name: string,
  description?: string | null
): Promise<Workspace> {
  return invoke<Workspace>('create_workspace', { 
    name, 
    description: description ?? null 
  });
}

/**
 * Get all workspaces.
 * @returns Array of workspaces
 */
export async function getWorkspaces(): Promise<Workspace[]> {
  return invoke<Workspace[]>('get_workspaces');
}

/**
 * Delete a workspace.
 * @param id - Workspace UUID
 * @returns true if deleted
 */
export async function deleteWorkspace(id: string): Promise<boolean> {
  return invoke<boolean>('delete_workspace', { id });
}

/**
 * Update a workspace.
 * @param id - Workspace UUID
 * @param name - New name
 * @param description - New description
 * @returns The updated workspace
 */
export async function updateWorkspace(
  id: string,
  name: string,
  description?: string | null
): Promise<Workspace> {
  return invoke<Workspace>('update_workspace', { 
    id, 
    name, 
    description: description ?? null 
  });
}
