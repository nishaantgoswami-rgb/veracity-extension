import { invoke } from '@tauri-apps/api/core';
import type { Transport, TransportConfig } from './mod';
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
  ArticleAnalysisResult,
  ExtractedFact,
  OllamaStatus,
  EvidenceChainInfo,
  CommunityNoteMatchInfo,
  WebSearchResult,
  SourceDiscoveryResult,
  SaveArticleInput,
  LlmSettings,
  LlmConnectionStatus,
  ResearchQueryInput,
  ResearchResult,
  Workspace,
  SearxngStatus,
} from '../types';

export function createTauriTransport(_config?: TransportConfig): Transport {
  return {
    async fetchFeed(url: string): Promise<FeedItem[]> {
      return invoke<FeedItem[]>('fetch_feed', { url });
    },

    async getFeedMetadata(url: string): Promise<FeedMetadata> {
      return invoke<FeedMetadata>('get_feed_metadata', { url });
    },

    async fetchSubscriptionArticles(url: string, subscriptionType: string): Promise<FeedItem[]> {
      return invoke<FeedItem[]>('fetch_subscription_articles', { url, subscriptionType });
    },

    async scrapeArticle(url: string): Promise<ScrapedContent> {
      return invoke<ScrapedContent>('scrape_article', { url });
    },

    async saveArticle(input: SaveArticleInput): Promise<Article> {
      return invoke<Article>('save_article', { input });
    },

    async getArticle(id: string): Promise<Article | null> {
      return invoke<Article | null>('get_article', { id });
    },

    async getArticleByUrl(url: string): Promise<Article | null> {
      return invoke<Article | null>('get_article_by_url', { url });
    },

    async getArticles(sourceFeed?: string, limit?: number, offset?: number): Promise<Article[]> {
      return invoke<Article[]>('get_articles', {
        sourceFeed: sourceFeed ?? null,
        limit: limit ?? null,
        offset: offset ?? null,
      });
    },

    async getRecentArticles(limit?: number): Promise<Article[]> {
      return invoke<Article[]>('get_recent_articles', { limit: limit ?? null });
    },

    async searchArticles(query: string, limit?: number): Promise<Article[]> {
      return invoke<Article[]>('search_articles', { query, limit: limit ?? null });
    },

    async deleteArticle(id: string): Promise<boolean> {
      return invoke<boolean>('delete_article', { id });
    },

    async getArticleCount(): Promise<number> {
      return invoke<number>('get_article_count');
    },

    async getSubscriptions(): Promise<Subscription[]> {
      return invoke<Subscription[]>('get_subscriptions');
    },

    async addSubscription(url: string, name: string, sourceType?: string, tags?: string[]): Promise<Subscription> {
      return invoke<Subscription>('add_subscription', {
        url,
        name,
        sourceType: sourceType ?? null,
        tags: tags ?? null,
      });
    },

    async removeSubscription(id: string): Promise<void> {
      return invoke<void>('remove_subscription', { id });
    },

    async toggleSubscription(id: string, isActive: boolean): Promise<void> {
      return invoke<void>('toggle_subscription', { id, isActive });
    },

    async getTopics(): Promise<Topic[]> {
      return invoke<Topic[]>('get_topics');
    },

    async followTopic(name: string, query?: string, description?: string): Promise<Topic> {
      return invoke<Topic>('follow_topic', {
        name,
        query: query ?? null,
        description: description ?? null,
      });
    },

    async unfollowTopic(id: string): Promise<boolean> {
      return invoke<boolean>('unfollow_topic', { id });
    },

    async defluffArticle(text: string): Promise<ArticleAnalysisResult> {
      return invoke<ArticleAnalysisResult>('defluff_article', { text });
    },

    async quickEmotionalScore(text: string): Promise<number> {
      return invoke<number>('quick_emotional_score', { text });
    },

    async checkOllamaStatus(): Promise<OllamaStatus> {
      return invoke<OllamaStatus>('check_ollama_status');
    },

    async extractFacts(text: string): Promise<ExtractedFact[]> {
      return invoke<ExtractedFact[]>('extract_facts', { text });
    },

    async traceProvenance(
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
    },

    async quickProvenanceScore(articleUrl: string, links: string[]): Promise<number> {
      return invoke<number>('quick_provenance_score', { articleUrl, links });
    },

    async findCommunityNotes(url: string): Promise<CommunityNoteMatchInfo> {
      return invoke<CommunityNoteMatchInfo>('find_community_notes', { url });
    },

    async getCommunityNotesCount(): Promise<number> {
      return invoke<number>('get_community_notes_count');
    },

    async refreshAllFeeds(): Promise<number> {
      return invoke<number>('refresh_all_feeds');
    },

    async generateHeuristicLabel(titles: string[]): Promise<string> {
      return invoke<string>('generate_heuristic_label', { titles });
    },

    async searchFeeds(query: string): Promise<CatalogEntry[]> {
      return invoke<CatalogEntry[]>('search_feeds', { query });
    },

    async getFeedsByCategory(category: string): Promise<CatalogEntry[]> {
      return invoke<CatalogEntry[]>('get_feeds_by_category', { category });
    },

    async getFeaturedFeeds(): Promise<CatalogEntry[]> {
      return invoke<CatalogEntry[]>('get_featured_feeds');
    },

    async getCategories(): Promise<CategoryInfo[]> {
      return invoke<CategoryInfo[]>('get_categories');
    },

    async discoverFeeds(url: string): Promise<DiscoveredFeed[]> {
      return invoke<DiscoveredFeed[]>('discover_feeds', { url });
    },

    async searchWeb(query: string): Promise<WebSearchResult[]> {
      return invoke<WebSearchResult[]>('search_web', { query });
    },

    async searchAndDiscover(query: string, includeWebSearch?: boolean): Promise<SourceDiscoveryResult> {
      return invoke<SourceDiscoveryResult>('search_and_discover', {
        query,
        includeWebSearch,
      });
    },

    async getSearxngUrl(): Promise<string | null> {
      return invoke<string | null>('get_searxng_url');
    },

    async setSearxngUrl(url: string): Promise<boolean> {
      return invoke<boolean>('set_searxng_url', { url });
    },

    async testSearxngConnection(url: string): Promise<SearxngStatus> {
      return invoke<SearxngStatus>('test_searxng_connection', { url });
    },

    async getLlmModel(): Promise<string> {
      return invoke<string>('get_llm_model');
    },

    async setLlmModel(model: string): Promise<boolean> {
      return invoke<boolean>('set_llm_model', { model });
    },

    async getLlmSettings(): Promise<LlmSettings> {
      return invoke<LlmSettings>('get_llm_settings');
    },

    async setLlmSettings(
      provider: string,
      endpoint: string,
      apiKey: string | null,
      model: string
    ): Promise<boolean> {
      return invoke<boolean>('set_llm_settings', { provider, endpoint, apiKey, model });
    },

    async testLlmConnection(
      provider: string,
      endpoint: string,
      apiKey?: string
    ): Promise<LlmConnectionStatus> {
      return invoke<LlmConnectionStatus>('test_llm_connection', { provider, endpoint, apiKey });
    },

    async markArticleRead(articleId: string): Promise<boolean> {
      return invoke<boolean>('mark_article_read', { articleId });
    },

    async markArticleUnread(articleId: string): Promise<boolean> {
      return invoke<boolean>('mark_article_unread', { articleId });
    },

    async getReadArticleIds(): Promise<string[]> {
      return invoke<string[]>('get_read_article_ids');
    },

    async clearReadHistory(): Promise<number> {
      return invoke<number>('clear_read_history');
    },

    async startOAuthServer(): Promise<number> {
      return invoke<number>('start_oauth_server');
    },

    async researchQuery(input: ResearchQueryInput): Promise<ResearchResult> {
      return invoke<ResearchResult>('research_query', { input });
    },

    async deepResearch(query: string, maxDepth?: number): Promise<ResearchResult> {
      return invoke<ResearchResult>('deep_research', {
        query,
        maxDepth: maxDepth ?? null,
      });
    },

    async createWorkspace(name: string, description?: string | null): Promise<Workspace> {
      return invoke<Workspace>('create_workspace', {
        name,
        description: description ?? null,
      });
    },

    async getWorkspaces(): Promise<Workspace[]> {
      return invoke<Workspace[]>('get_workspaces');
    },

    async deleteWorkspace(id: string): Promise<boolean> {
      return invoke<boolean>('delete_workspace', { id });
    },

    async updateWorkspace(id: string, name: string, description?: string | null): Promise<Workspace> {
      return invoke<Workspace>('update_workspace', {
        id,
        name,
        description: description ?? null,
      });
    },

    async getModels(): Promise<string[]> {
      return invoke<string[]>('get_models');
    },
  };
}
