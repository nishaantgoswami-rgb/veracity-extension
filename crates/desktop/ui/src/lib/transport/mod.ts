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
  SearxngStatus,
  LlmSettings,
  LlmConnectionStatus,
  ResearchQueryInput,
  ResearchResult,
  ResearchSource,
  Workspace,
  ResearchMode,
} from '../types';

export type {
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
  SearxngStatus,
  LlmSettings,
  LlmConnectionStatus,
  ResearchQueryInput,
  ResearchResult,
  ResearchSource,
  Workspace,
  ResearchMode,
};

export type TransportType = 'tauri' | 'http';

declare global {
  interface Window {
    __TAURI__?: unknown;
  }
}

export function detectTransportType(): TransportType {
  if (typeof window !== 'undefined') {
    if (typeof window.__TAURI__ !== 'undefined') {
      return 'tauri';
    }
  }
  if (typeof import.meta !== 'undefined') {
    const env = import.meta as { env?: Record<string, unknown> };
    if (env.env?.TAURI) {
      return 'tauri';
    }
  }
  return 'http';
}

export interface Transport {
  fetchFeed(url: string): Promise<FeedItem[]>;
  getFeedMetadata(url: string): Promise<FeedMetadata>;
  fetchSubscriptionArticles(url: string, subscriptionType: string): Promise<FeedItem[]>;
  scrapeArticle(url: string): Promise<ScrapedContent>;
  saveArticle(input: SaveArticleInput): Promise<Article>;
  getArticle(id: string): Promise<Article | null>;
  getArticleByUrl(url: string): Promise<Article | null>;
  getArticles(sourceFeed?: string, limit?: number, offset?: number): Promise<Article[]>;
  getRecentArticles(limit?: number): Promise<Article[]>;
  searchArticles(query: string, limit?: number): Promise<Article[]>;
  deleteArticle(id: string): Promise<boolean>;
  getArticleCount(): Promise<number>;
  getSubscriptions(): Promise<Subscription[]>;
  addSubscription(url: string, name: string, sourceType?: string, tags?: string[]): Promise<Subscription>;
  removeSubscription(id: string): Promise<void>;
  toggleSubscription(id: string, isActive: boolean): Promise<void>;
  getTopics(): Promise<Topic[]>;
  followTopic(name: string, query?: string, description?: string): Promise<Topic>;
  unfollowTopic(id: string): Promise<boolean>;
  defluffArticle(text: string): Promise<ArticleAnalysisResult>;
  quickEmotionalScore(text: string): Promise<number>;
  checkOllamaStatus(): Promise<OllamaStatus>;
  extractFacts(text: string): Promise<ExtractedFact[]>;
  traceProvenance(articleUrl: string, articleTitle: string, links: string[], claim?: string): Promise<EvidenceChainInfo>;
  quickProvenanceScore(articleUrl: string, links: string[]): Promise<number>;
  findCommunityNotes(url: string): Promise<CommunityNoteMatchInfo>;
  getCommunityNotesCount(): Promise<number>;
  refreshAllFeeds(): Promise<number>;
  generateHeuristicLabel(titles: string[]): Promise<string>;
  searchFeeds(query: string): Promise<CatalogEntry[]>;
  getFeedsByCategory(category: string): Promise<CatalogEntry[]>;
  getFeaturedFeeds(): Promise<CatalogEntry[]>;
  getCategories(): Promise<CategoryInfo[]>;
  discoverFeeds(url: string): Promise<DiscoveredFeed[]>;
  searchWeb(query: string): Promise<WebSearchResult[]>;
  searchAndDiscover(query: string, includeWebSearch?: boolean): Promise<SourceDiscoveryResult>;
  getSearxngUrl(): Promise<string | null>;
  setSearxngUrl(url: string): Promise<boolean>;
  testSearxngConnection(url: string): Promise<SearxngStatus>;
  getLlmModel(): Promise<string>;
  setLlmModel(model: string): Promise<boolean>;
  getLlmSettings(): Promise<LlmSettings>;
  setLlmSettings(provider: string, endpoint: string, apiKey: string | null, model: string): Promise<boolean>;
  testLlmConnection(provider: string, endpoint: string, apiKey?: string): Promise<LlmConnectionStatus>;
  markArticleRead(articleId: string): Promise<boolean>;
  markArticleUnread(articleId: string): Promise<boolean>;
  getReadArticleIds(): Promise<string[]>;
  clearReadHistory(): Promise<number>;
  startOAuthServer(): Promise<number>;
  researchQuery(input: ResearchQueryInput): Promise<ResearchResult>;
  deepResearch(query: string, maxDepth?: number): Promise<ResearchResult>;
  createWorkspace(name: string, description?: string | null): Promise<Workspace>;
  getWorkspaces(): Promise<Workspace[]>;
  deleteWorkspace(id: string): Promise<boolean>;
  updateWorkspace(id: string, name: string, description?: string | null): Promise<Workspace>;
  getModels(): Promise<string[]>;
}

export interface TransportConfig {
  baseUrl?: string;
  apiKey?: string;
}
