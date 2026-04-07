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
  WorkspaceDetail,
  WorkspaceSourceInfo,
  WorkspaceNoteInfo,
  MonitorUpdate,
  ResearchMode,
  InvestigateRequest,
  InvestigateResponse,
  PromoteWorkspaceRequest,
  PromoteWorkspaceResponse,
} from '../types';

import type {
  WorkspaceGraph,
  EvidenceEntity,
  EntityLink,
  WorkingTheory,
  ResearchQuestion,
  LifecycleTransition,
  CreateTheoryInput,
  UpdateTheoryInput,
  LinkEvidenceInput,
  CreateQuestionInput,
  AddReasoningStepInput,
  CreateTheoryRelationshipInput,
} from '../types/kg';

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
  WorkspaceDetail,
  WorkspaceSourceInfo,
  WorkspaceNoteInfo,
  MonitorUpdate,
  ResearchMode,
  InvestigateRequest,
  InvestigateResponse,
  PromoteWorkspaceRequest,
  PromoteWorkspaceResponse,
};

export type {
  WorkspaceGraph,
  EvidenceEntity,
  EntityLink,
  WorkingTheory,
  ResearchQuestion,
  LifecycleTransition,
  CreateTheoryInput,
  UpdateTheoryInput,
  LinkEvidenceInput,
  CreateQuestionInput,
  AddReasoningStepInput,
  CreateTheoryRelationshipInput,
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
  fetchFeed(url: string, signal?: AbortSignal): Promise<FeedItem[]>;
  getFeedMetadata(url: string, signal?: AbortSignal): Promise<FeedMetadata>;
  fetchSubscriptionArticles(url: string, subscriptionType: string, signal?: AbortSignal): Promise<FeedItem[]>;
  scrapeArticle(url: string, signal?: AbortSignal): Promise<ScrapedContent>;
  saveArticle(input: SaveArticleInput, signal?: AbortSignal): Promise<Article>;
  getArticle(id: string, signal?: AbortSignal): Promise<Article | null>;
  getArticleByUrl(url: string, signal?: AbortSignal): Promise<Article | null>;
  getArticles(sourceFeed?: string, limit?: number, offset?: number, signal?: AbortSignal): Promise<Article[]>;
  getRecentArticles(limit?: number, signal?: AbortSignal): Promise<Article[]>;
  searchArticles(query: string, limit?: number, signal?: AbortSignal): Promise<Article[]>;
  deleteArticle(id: string, signal?: AbortSignal): Promise<boolean>;
  getArticleCount(signal?: AbortSignal): Promise<number>;
  getSubscriptions(signal?: AbortSignal): Promise<Subscription[]>;
  addSubscription(url: string, name: string, sourceType?: string, tags?: string[], signal?: AbortSignal): Promise<Subscription>;
  removeSubscription(id: string, signal?: AbortSignal): Promise<void>;
  toggleSubscription(id: string, isActive: boolean, signal?: AbortSignal): Promise<void>;
  getTopics(signal?: AbortSignal): Promise<Topic[]>;
  followTopic(name: string, query?: string, description?: string, signal?: AbortSignal): Promise<Topic>;
  unfollowTopic(id: string, signal?: AbortSignal): Promise<boolean>;
  defluffArticle(text: string, signal?: AbortSignal): Promise<ArticleAnalysisResult>;
  quickEmotionalScore(text: string, signal?: AbortSignal): Promise<number>;
  checkOllamaStatus(signal?: AbortSignal): Promise<OllamaStatus>;
  extractFacts(text: string, signal?: AbortSignal): Promise<ExtractedFact[]>;
  traceProvenance(articleUrl: string, articleTitle: string, links: string[], claim?: string, signal?: AbortSignal): Promise<EvidenceChainInfo>;
  quickProvenanceScore(articleUrl: string, links: string[], signal?: AbortSignal): Promise<number>;
  findCommunityNotes(url: string, signal?: AbortSignal): Promise<CommunityNoteMatchInfo>;
  getCommunityNotesCount(signal?: AbortSignal): Promise<number>;
  refreshAllFeeds(signal?: AbortSignal): Promise<number>;
  generateHeuristicLabel(titles: string[], signal?: AbortSignal): Promise<string>;
  searchFeeds(query: string, signal?: AbortSignal): Promise<CatalogEntry[]>;
  getFeedsByCategory(category: string, signal?: AbortSignal): Promise<CatalogEntry[]>;
  getFeaturedFeeds(signal?: AbortSignal): Promise<CatalogEntry[]>;
  getCategories(signal?: AbortSignal): Promise<CategoryInfo[]>;
  discoverFeeds(url: string, signal?: AbortSignal): Promise<DiscoveredFeed[]>;
  searchWeb(query: string, signal?: AbortSignal): Promise<WebSearchResult[]>;
  searchAndDiscover(query: string, includeWebSearch?: boolean, signal?: AbortSignal): Promise<SourceDiscoveryResult>;
  getSearxngUrl(signal?: AbortSignal): Promise<string | null>;
  setSearxngUrl(url: string, signal?: AbortSignal): Promise<boolean>;
  testSearxngConnection(url: string, signal?: AbortSignal): Promise<SearxngStatus>;
  getLlmModel(signal?: AbortSignal): Promise<string>;
  setLlmModel(model: string, signal?: AbortSignal): Promise<boolean>;
  getLlmSettings(signal?: AbortSignal): Promise<LlmSettings>;
  setLlmSettings(provider: string, endpoint: string, apiKey: string | null, model: string, signal?: AbortSignal): Promise<boolean>;
  testLlmConnection(provider: string, endpoint: string, apiKey?: string, signal?: AbortSignal): Promise<LlmConnectionStatus>;
  markArticleRead(articleId: string, signal?: AbortSignal): Promise<boolean>;
  markArticleUnread(articleId: string, signal?: AbortSignal): Promise<boolean>;
  getReadArticleIds(signal?: AbortSignal): Promise<string[]>;
  clearReadHistory(signal?: AbortSignal): Promise<number>;
  startOAuthServer(signal?: AbortSignal): Promise<number>;
  researchQuery(input: ResearchQueryInput, signal?: AbortSignal): Promise<ResearchResult>;
  deepResearch(query: string, maxDepth?: number, signal?: AbortSignal): Promise<ResearchResult>;
  startInvestigation(input: InvestigateRequest, signal?: AbortSignal): Promise<InvestigateResponse>;
  createWorkspace(name: string, description?: string | null, template?: string | null, workspaceType?: string | null, signal?: AbortSignal): Promise<Workspace>;
  getWorkspaces(signal?: AbortSignal): Promise<Workspace[]>;
  deleteWorkspace(id: string, signal?: AbortSignal): Promise<boolean>;
  updateWorkspace(id: string, name: string, description?: string | null, signal?: AbortSignal): Promise<Workspace>;
  getWorkspaceDetail(id: string, signal?: AbortSignal): Promise<WorkspaceDetail>;
  promoteToWorkspace(input: PromoteWorkspaceRequest, signal?: AbortSignal): Promise<PromoteWorkspaceResponse>;
  addWorkspaceSource(workspaceId: string, url: string, title?: string | null, sourceType?: string | null, signal?: AbortSignal): Promise<WorkspaceSourceInfo>;
  getWorkspaceSources(workspaceId: string, signal?: AbortSignal): Promise<WorkspaceSourceInfo[]>;
  addWorkspaceNote(workspaceId: string, content: string, noteType?: string | null, signal?: AbortSignal): Promise<WorkspaceNoteInfo>;
  getWorkspaceNotes(workspaceId: string, signal?: AbortSignal): Promise<WorkspaceNoteInfo[]>;
  getMonitorCount(signal?: AbortSignal): Promise<number>;
  getMonitorUpdates(workspaceId: string, includeAcknowledged?: boolean, signal?: AbortSignal): Promise<MonitorUpdate[]>;
  acknowledgeUpdate(id: string, signal?: AbortSignal): Promise<boolean>;
  acknowledgeAllUpdates(workspaceId: string, signal?: AbortSignal): Promise<number>;
  toggleMonitoring(workspaceId: string, enabled: boolean, signal?: AbortSignal): Promise<boolean>;
  getModels(signal?: AbortSignal): Promise<string[]>;

  // Knowledge Graph methods
  getWorkspaceGraph(workspaceId: string, signal?: AbortSignal): Promise<WorkspaceGraph>;
  getEntityDetail(entityId: string, signal?: AbortSignal): Promise<EvidenceEntity>;
  getEntityRelationships(entityId: string, signal?: AbortSignal): Promise<EntityLink[]>;
  getEntityLifecycle(entityId: string, signal?: AbortSignal): Promise<LifecycleTransition[]>;
  getWorkspaceTheories(workspaceId: string, signal?: AbortSignal): Promise<WorkingTheory[]>;
  getWorkspaceQuestions(workspaceId: string, signal?: AbortSignal): Promise<ResearchQuestion[]>;

  // Research Graph writes
  createTheory(workspaceId: string, input: CreateTheoryInput, signal?: AbortSignal): Promise<WorkingTheory>;
  updateTheory(workspaceId: string, theoryId: string, input: UpdateTheoryInput, signal?: AbortSignal): Promise<WorkingTheory>;
  deleteTheory(workspaceId: string, theoryId: string, signal?: AbortSignal): Promise<boolean>;
  linkEvidence(workspaceId: string, theoryId: string, input: LinkEvidenceInput, signal?: AbortSignal): Promise<void>;
  unlinkEvidence(workspaceId: string, theoryId: string, evidenceId: string, signal?: AbortSignal): Promise<void>;
  createTheoryRelationship(workspaceId: string, theoryId: string, input: CreateTheoryRelationshipInput, signal?: AbortSignal): Promise<void>;
  createQuestion(workspaceId: string, input: CreateQuestionInput, signal?: AbortSignal): Promise<ResearchQuestion>;
  addReasoningStep(workspaceId: string, theoryId: string, input: AddReasoningStepInput, signal?: AbortSignal): Promise<void>;
}

export interface TransportConfig {
  baseUrl?: string;
  /** Static API key (legacy / server-to-server).  Takes lower priority than getToken. */
  apiKey?: string;
  /** Dynamic JWT supplier — called on every request so token refreshes are picked up. */
  getToken?: () => string | null;
}
