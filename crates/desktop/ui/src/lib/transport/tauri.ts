import { invoke } from '@tauri-apps/api/core';
import type { Transport, TransportConfig } from './mod';
import { createHttpTransport } from './http';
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
  WorkspaceDetail,
  WorkspaceSourceInfo,
  WorkspaceNoteInfo,
  MonitorUpdate,
  SearxngStatus,
  PromoteWorkspaceRequest,
  PromoteWorkspaceResponse,
} from '../types';

export function createTauriTransport(config?: TransportConfig): Transport {
  const httpKgDelegate = createHttpTransport(config);
  return {
    async fetchFeed(url: string, _signal?: AbortSignal): Promise<FeedItem[]> {
      return invoke<FeedItem[]>('fetch_feed', { url });
    },

    async getFeedMetadata(url: string, _signal?: AbortSignal): Promise<FeedMetadata> {
      return invoke<FeedMetadata>('get_feed_metadata', { url });
    },

    async fetchSubscriptionArticles(url: string, subscriptionType: string, _signal?: AbortSignal): Promise<FeedItem[]> {
      return invoke<FeedItem[]>('fetch_subscription_articles', { url, subscriptionType });
    },

    async scrapeArticle(url: string, _signal?: AbortSignal): Promise<ScrapedContent> {
      return invoke<ScrapedContent>('scrape_article', { url });
    },

    async saveArticle(input: SaveArticleInput, _signal?: AbortSignal): Promise<Article> {
      return invoke<Article>('save_article', { input });
    },

    async getArticle(id: string, _signal?: AbortSignal): Promise<Article | null> {
      return invoke<Article | null>('get_article', { id });
    },

    async getArticleByUrl(url: string, _signal?: AbortSignal): Promise<Article | null> {
      return invoke<Article | null>('get_article_by_url', { url });
    },

    async getArticles(sourceFeed?: string, limit?: number, offset?: number, _signal?: AbortSignal): Promise<Article[]> {
      return invoke<Article[]>('get_articles', {
        sourceFeed: sourceFeed ?? null,
        limit: limit ?? null,
        offset: offset ?? null,
      });
    },

    async getRecentArticles(limit?: number, _signal?: AbortSignal): Promise<Article[]> {
      return invoke<Article[]>('get_recent_articles', { limit: limit ?? null });
    },

    async searchArticles(query: string, limit?: number, _signal?: AbortSignal): Promise<Article[]> {
      return invoke<Article[]>('search_articles', { query, limit: limit ?? null });
    },

    async deleteArticle(id: string, _signal?: AbortSignal): Promise<boolean> {
      return invoke<boolean>('delete_article', { id });
    },

    async getArticleCount(_signal?: AbortSignal): Promise<number> {
      return invoke<number>('get_article_count');
    },

    async getSubscriptions(_signal?: AbortSignal): Promise<Subscription[]> {
      return invoke<Subscription[]>('get_subscriptions');
    },

    async addSubscription(url: string, name: string, sourceType?: string, tags?: string[], _signal?: AbortSignal): Promise<Subscription> {
      return invoke<Subscription>('add_subscription', {
        url,
        name,
        sourceType: sourceType ?? null,
        tags: tags ?? null,
      });
    },

    async removeSubscription(id: string, _signal?: AbortSignal): Promise<void> {
      return invoke<void>('remove_subscription', { id });
    },

    async toggleSubscription(id: string, isActive: boolean, _signal?: AbortSignal): Promise<void> {
      return invoke<void>('toggle_subscription', { id, isActive });
    },

    async getTopics(_signal?: AbortSignal): Promise<Topic[]> {
      return invoke<Topic[]>('get_topics');
    },

    async followTopic(name: string, query?: string, description?: string, _signal?: AbortSignal): Promise<Topic> {
      return invoke<Topic>('follow_topic', {
        name,
        query: query ?? null,
        description: description ?? null,
      });
    },

    async unfollowTopic(id: string, _signal?: AbortSignal): Promise<boolean> {
      return invoke<boolean>('unfollow_topic', { id });
    },

    async defluffArticle(text: string, _signal?: AbortSignal): Promise<ArticleAnalysisResult> {
      return invoke<ArticleAnalysisResult>('defluff_article', { text });
    },

    async quickEmotionalScore(text: string, _signal?: AbortSignal): Promise<number> {
      return invoke<number>('quick_emotional_score', { text });
    },

    async checkOllamaStatus(_signal?: AbortSignal): Promise<OllamaStatus> {
      return invoke<OllamaStatus>('check_ollama_status');
    },

    async extractFacts(text: string, _signal?: AbortSignal): Promise<ExtractedFact[]> {
      return invoke<ExtractedFact[]>('extract_facts', { text });
    },

    async traceProvenance(
      articleUrl: string,
      articleTitle: string,
      links: string[],
      claim?: string,
      _signal?: AbortSignal
    ): Promise<EvidenceChainInfo> {
      return invoke<EvidenceChainInfo>('trace_provenance', {
        articleUrl,
        articleTitle,
        links,
        claim: claim ?? null,
      });
    },

    async quickProvenanceScore(articleUrl: string, links: string[], _signal?: AbortSignal): Promise<number> {
      return invoke<number>('quick_provenance_score', { articleUrl, links });
    },

    async findCommunityNotes(url: string, _signal?: AbortSignal): Promise<CommunityNoteMatchInfo> {
      return invoke<CommunityNoteMatchInfo>('find_community_notes', { url });
    },

    async getCommunityNotesCount(_signal?: AbortSignal): Promise<number> {
      return invoke<number>('get_community_notes_count');
    },

    async refreshAllFeeds(_signal?: AbortSignal): Promise<number> {
      return invoke<number>('refresh_all_feeds');
    },

    async generateHeuristicLabel(titles: string[], _signal?: AbortSignal): Promise<string> {
      return invoke<string>('generate_heuristic_label', { titles });
    },

    async searchFeeds(query: string, _signal?: AbortSignal): Promise<CatalogEntry[]> {
      return invoke<CatalogEntry[]>('search_feeds', { query });
    },

    async getFeedsByCategory(category: string, _signal?: AbortSignal): Promise<CatalogEntry[]> {
      return invoke<CatalogEntry[]>('get_feeds_by_category', { category });
    },

    async getFeaturedFeeds(_signal?: AbortSignal): Promise<CatalogEntry[]> {
      return invoke<CatalogEntry[]>('get_featured_feeds');
    },

    async getCategories(_signal?: AbortSignal): Promise<CategoryInfo[]> {
      return invoke<CategoryInfo[]>('get_categories');
    },

    async discoverFeeds(url: string, _signal?: AbortSignal): Promise<DiscoveredFeed[]> {
      return invoke<DiscoveredFeed[]>('discover_feeds', { url });
    },

    async searchWeb(query: string, _signal?: AbortSignal): Promise<WebSearchResult[]> {
      return invoke<WebSearchResult[]>('search_web', { query });
    },

    async searchAndDiscover(query: string, includeWebSearch?: boolean, _signal?: AbortSignal): Promise<SourceDiscoveryResult> {
      return invoke<SourceDiscoveryResult>('search_and_discover', {
        query,
        includeWebSearch,
      });
    },

    async getSearxngUrl(_signal?: AbortSignal): Promise<string | null> {
      return invoke<string | null>('get_searxng_url');
    },

    async setSearxngUrl(url: string, _signal?: AbortSignal): Promise<boolean> {
      return invoke<boolean>('set_searxng_url', { url });
    },

    async testSearxngConnection(url: string, _signal?: AbortSignal): Promise<SearxngStatus> {
      return invoke<SearxngStatus>('test_searxng_connection', { url });
    },

    async getLlmModel(_signal?: AbortSignal): Promise<string> {
      return invoke<string>('get_llm_model');
    },

    async setLlmModel(model: string, _signal?: AbortSignal): Promise<boolean> {
      return invoke<boolean>('set_llm_model', { model });
    },

    async getLlmSettings(_signal?: AbortSignal): Promise<LlmSettings> {
      return invoke<LlmSettings>('get_llm_settings');
    },

    async setLlmSettings(
      provider: string,
      endpoint: string,
      apiKey: string | null,
      model: string,
      _signal?: AbortSignal
    ): Promise<boolean> {
      return invoke<boolean>('set_llm_settings', { provider, endpoint, apiKey, model });
    },

    async testLlmConnection(
      provider: string,
      endpoint: string,
      apiKey?: string,
      _signal?: AbortSignal
    ): Promise<LlmConnectionStatus> {
      return invoke<LlmConnectionStatus>('test_llm_connection', { provider, endpoint, apiKey });
    },

    async markArticleRead(articleId: string, _signal?: AbortSignal): Promise<boolean> {
      return invoke<boolean>('mark_article_read', { articleId });
    },

    async markArticleUnread(articleId: string, _signal?: AbortSignal): Promise<boolean> {
      return invoke<boolean>('mark_article_unread', { articleId });
    },

    async getReadArticleIds(_signal?: AbortSignal): Promise<string[]> {
      return invoke<string[]>('get_read_article_ids');
    },

    async clearReadHistory(_signal?: AbortSignal): Promise<number> {
      return invoke<number>('clear_read_history');
    },

    async startOAuthServer(_signal?: AbortSignal): Promise<number> {
      return invoke<number>('start_oauth_server');
    },

    async researchQuery(input: ResearchQueryInput, _signal?: AbortSignal): Promise<ResearchResult> {
      return invoke<ResearchResult>('research_query', { input });
    },

    async deepResearch(query: string, maxDepth?: number, _signal?: AbortSignal): Promise<ResearchResult> {
      return invoke<ResearchResult>('deep_research', {
        query,
        maxDepth: maxDepth ?? null,
      });
    },

    async createWorkspace(name: string, description?: string | null, template?: string | null, workspaceType?: string | null, _signal?: AbortSignal): Promise<Workspace> {
      return invoke<Workspace>('create_workspace', {
        name,
        description: description ?? null,
        template: template ?? null,
        workspace_type: workspaceType ?? null,
      });
    },

    async getWorkspaces(_signal?: AbortSignal): Promise<Workspace[]> {
      return invoke<Workspace[]>('get_workspaces');
    },

    async deleteWorkspace(id: string, _signal?: AbortSignal): Promise<boolean> {
      return invoke<boolean>('delete_workspace', { id });
    },

    async updateWorkspace(id: string, name: string, description?: string | null, _signal?: AbortSignal): Promise<Workspace> {
      return invoke<Workspace>('update_workspace', {
        id,
        name,
        description: description ?? null,
      });
    },

    async getWorkspaceDetail(id: string, _signal?: AbortSignal): Promise<WorkspaceDetail> {
      // Tauri desktop: call the canonical workspace detail command
      return invoke<WorkspaceDetail>('get_workspace_detail', { id });
    },

    async addWorkspaceSource(workspaceId: string, url: string, title?: string | null, sourceType?: string | null, _signal?: AbortSignal): Promise<WorkspaceSourceInfo> {
      return invoke<WorkspaceSourceInfo>('add_workspace_source', {
        workspaceId,
        url,
        title: title ?? null,
        sourceType: sourceType ?? null,
      });
    },

    async getWorkspaceSources(workspaceId: string, _signal?: AbortSignal): Promise<WorkspaceSourceInfo[]> {
      return invoke<WorkspaceSourceInfo[]>('get_workspace_sources', { workspaceId });
    },

    async addWorkspaceNote(workspaceId: string, content: string, noteType?: string | null, _signal?: AbortSignal): Promise<WorkspaceNoteInfo> {
      return invoke<WorkspaceNoteInfo>('add_workspace_note', {
        workspaceId,
        content,
        noteType: noteType ?? null,
      });
    },

    async getWorkspaceNotes(workspaceId: string, _signal?: AbortSignal): Promise<WorkspaceNoteInfo[]> {
      return invoke<WorkspaceNoteInfo[]>('get_workspace_notes', { workspaceId });
    },

    async promoteToWorkspace(input: PromoteWorkspaceRequest, _signal?: AbortSignal): Promise<PromoteWorkspaceResponse> {
      return invoke<PromoteWorkspaceResponse>('promote_to_workspace', { input });
    },

    async getMonitorCount(_signal?: AbortSignal): Promise<number> {
      return invoke<number>('get_monitor_count');
    },

    async getMonitorUpdates(workspaceId: string, includeAcknowledged?: boolean, _signal?: AbortSignal): Promise<MonitorUpdate[]> {
      return invoke<MonitorUpdate[]>('get_monitor_updates', { workspaceId, includeAcknowledged: includeAcknowledged ?? false });
    },

    async acknowledgeUpdate(id: string, _signal?: AbortSignal): Promise<boolean> {
      return invoke<boolean>('acknowledge_update', { id });
    },

    async acknowledgeAllUpdates(workspaceId: string, _signal?: AbortSignal): Promise<number> {
      return invoke<number>('acknowledge_all_updates', { workspaceId });
    },

    async toggleMonitoring(workspaceId: string, enabled: boolean, _signal?: AbortSignal): Promise<boolean> {
      return invoke<boolean>('toggle_monitoring', { workspaceId, enabled });
    },

    async getModels(_signal?: AbortSignal): Promise<string[]> {
      return invoke<string[]>('get_models');
    },

    // KG methods delegate to HTTP (TypeDB is remote-only)
    getWorkspaceGraph: httpKgDelegate.getWorkspaceGraph.bind(httpKgDelegate),
    getEntityDetail: httpKgDelegate.getEntityDetail.bind(httpKgDelegate),
    getEntityRelationships: httpKgDelegate.getEntityRelationships.bind(httpKgDelegate),
    getEntityLifecycle: httpKgDelegate.getEntityLifecycle.bind(httpKgDelegate),
    getWorkspaceTheories: httpKgDelegate.getWorkspaceTheories.bind(httpKgDelegate),
    getWorkspaceQuestions: httpKgDelegate.getWorkspaceQuestions.bind(httpKgDelegate),
    createTheory: httpKgDelegate.createTheory.bind(httpKgDelegate),
    updateTheory: httpKgDelegate.updateTheory.bind(httpKgDelegate),
    deleteTheory: httpKgDelegate.deleteTheory.bind(httpKgDelegate),
    linkEvidence: httpKgDelegate.linkEvidence.bind(httpKgDelegate),
    unlinkEvidence: httpKgDelegate.unlinkEvidence.bind(httpKgDelegate),
    createTheoryRelationship: httpKgDelegate.createTheoryRelationship.bind(httpKgDelegate),
    createQuestion: httpKgDelegate.createQuestion.bind(httpKgDelegate),
    addReasoningStep: httpKgDelegate.addReasoningStep.bind(httpKgDelegate),
  };
}
