import { createTauriTransport } from './transport/tauri';
import { createHttpTransport, streamResearchQuery as _streamResearchQuery, streamChat as _streamChat } from './transport/http';
import { detectTransportType } from './transport/mod';
import type { Transport, TransportConfig, TransportType } from './transport/mod';
import { getAccessToken } from './stores/auth';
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
  Workspace,
  WorkspaceDetail,
  WorkspaceSourceInfo,
  WorkspaceNoteInfo,
  MonitorUpdate,
  ResearchMode,
  ResearchSource,
  InvestigateRequest,
  PromoteWorkspaceRequest,
  PromoteWorkspaceResponse,
} from './types';

let transport: Transport | null = null;

export function getTransport(): Transport {
  if (!transport) {
    const type = detectTransportType();
    if (type === 'tauri') {
      transport = createTauriTransport();
    } else {
      transport = createHttpTransport({ getToken: getAccessToken });
    }
  }
  return transport;
}

export function getTransportType(): TransportType {
  return detectTransportType();
}

export function isTauriMode(): boolean {
  return detectTransportType() === 'tauri';
}

export function setTransport(newTransport: Transport): void {
  transport = newTransport;
}

export function initializeTransport(config?: TransportConfig): Transport {
  const type = detectTransportType();
  if (type === 'tauri') {
    transport = createTauriTransport(config);
  } else {
    // Merge in dynamic token supplier unless caller supplied their own getToken
    transport = createHttpTransport({ getToken: getAccessToken, ...config });
  }
  return transport;
}

export async function searchArticles(query: string, limit?: number): Promise<Article[]> {
  return getTransport().searchArticles(query, limit);
}

export async function fetchFeed(url: string): Promise<FeedItem[]> {
  return getTransport().fetchFeed(url);
}

export async function getFeedMetadata(url: string): Promise<FeedMetadata> {
  return getTransport().getFeedMetadata(url);
}

export async function fetchSubscriptionArticles(
  url: string,
  subscriptionType: string
): Promise<FeedItem[]> {
  return getTransport().fetchSubscriptionArticles(url, subscriptionType);
}

export async function scrapeArticle(url: string, signal?: AbortSignal): Promise<ScrapedContent> {
  return getTransport().scrapeArticle(url, signal);
}

export async function saveArticle(input: SaveArticleInput, signal?: AbortSignal): Promise<Article> {
  return getTransport().saveArticle(input, signal);
}

export async function getArticle(id: string): Promise<Article | null> {
  return getTransport().getArticle(id);
}

export async function getArticleByUrl(url: string): Promise<Article | null> {
  return getTransport().getArticleByUrl(url);
}

export async function getArticles(
  sourceFeed?: string,
  limit?: number,
  offset?: number
): Promise<Article[]> {
  return getTransport().getArticles(sourceFeed, limit, offset);
}

export async function getRecentArticles(limit?: number): Promise<Article[]> {
  return getTransport().getRecentArticles(limit);
}

export async function deleteArticle(id: string): Promise<boolean> {
  return getTransport().deleteArticle(id);
}

export async function getArticleCount(): Promise<number> {
  return getTransport().getArticleCount();
}

export async function getSubscriptions(): Promise<Subscription[]> {
  return getTransport().getSubscriptions();
}

export async function addSubscription(
  url: string,
  name: string,
  sourceType?: string,
  tags?: string[]
): Promise<Subscription> {
  return getTransport().addSubscription(url, name, sourceType, tags);
}

export async function removeSubscription(id: string): Promise<void> {
  return getTransport().removeSubscription(id);
}

export async function toggleSubscription(id: string, isActive: boolean): Promise<void> {
  return getTransport().toggleSubscription(id, isActive);
}

export async function getTopics(): Promise<Topic[]> {
  return getTransport().getTopics();
}

export async function followTopic(
  name: string,
  query?: string,
  description?: string
): Promise<Topic> {
  return getTransport().followTopic(name, query, description);
}

export async function unfollowTopic(id: string): Promise<boolean> {
  return getTransport().unfollowTopic(id);
}

export async function defluffArticle(text: string, signal?: AbortSignal): Promise<ArticleAnalysisResult> {
  return getTransport().defluffArticle(text, signal);
}

export async function quickEmotionalScore(text: string): Promise<number> {
  return getTransport().quickEmotionalScore(text);
}

export async function checkOllamaStatus(): Promise<OllamaStatus> {
  return getTransport().checkOllamaStatus();
}

export async function extractFacts(text: string, signal?: AbortSignal): Promise<ExtractedFact[]> {
  return getTransport().extractFacts(text, signal);
}

export async function traceProvenance(
  articleUrl: string,
  articleTitle: string,
  links: string[],
  claim?: string,
  signal?: AbortSignal
): Promise<EvidenceChainInfo> {
  return getTransport().traceProvenance(articleUrl, articleTitle, links, claim, signal);
}

export async function quickProvenanceScore(
  articleUrl: string,
  links: string[]
): Promise<number> {
  return getTransport().quickProvenanceScore(articleUrl, links);
}

export async function findCommunityNotes(url: string, signal?: AbortSignal): Promise<CommunityNoteMatchInfo> {
  return getTransport().findCommunityNotes(url, signal);
}

export async function getCommunityNotesCount(): Promise<number> {
  return getTransport().getCommunityNotesCount();
}

export async function refreshAllFeeds(): Promise<number> {
  return getTransport().refreshAllFeeds();
}

export async function generateHeuristicLabel(titles: string[]): Promise<string> {
  return getTransport().generateHeuristicLabel(titles);
}

export async function searchFeeds(query: string): Promise<CatalogEntry[]> {
  return getTransport().searchFeeds(query);
}

export async function getFeedsByCategory(category: string): Promise<CatalogEntry[]> {
  return getTransport().getFeedsByCategory(category);
}

export async function getFeaturedFeeds(): Promise<CatalogEntry[]> {
  return getTransport().getFeaturedFeeds();
}

export async function getCategories(): Promise<CategoryInfo[]> {
  return getTransport().getCategories();
}

export async function discoverFeeds(url: string): Promise<DiscoveredFeed[]> {
  return getTransport().discoverFeeds(url);
}

export async function searchWeb(query: string): Promise<WebSearchResult[]> {
  return getTransport().searchWeb(query);
}

export async function searchAndDiscover(
  query: string,
  includeWebSearch: boolean = true
): Promise<SourceDiscoveryResult> {
  return getTransport().searchAndDiscover(query, includeWebSearch);
}

export async function getSearxngUrl(): Promise<string | null> {
  return getTransport().getSearxngUrl();
}

export async function setSearxngUrl(url: string): Promise<boolean> {
  return getTransport().setSearxngUrl(url);
}

export async function testSearxngConnection(url: string): Promise<SearxngStatus> {
  return getTransport().testSearxngConnection(url);
}

export async function getLlmModel(): Promise<string> {
  return getTransport().getLlmModel();
}

export async function setLlmModel(model: string): Promise<boolean> {
  return getTransport().setLlmModel(model);
}

export async function getLlmSettings(): Promise<LlmSettings> {
  return getTransport().getLlmSettings();
}

export async function setLlmSettings(
  provider: string,
  endpoint: string,
  apiKey: string | null,
  model: string
): Promise<boolean> {
  return getTransport().setLlmSettings(provider, endpoint, apiKey, model);
}

export async function testLlmConnection(
  provider: string,
  endpoint: string,
  apiKey?: string
): Promise<LlmConnectionStatus> {
  return getTransport().testLlmConnection(provider, endpoint, apiKey);
}

export async function markArticleRead(articleId: string): Promise<boolean> {
  return getTransport().markArticleRead(articleId);
}

export async function markArticleUnread(articleId: string): Promise<boolean> {
  return getTransport().markArticleUnread(articleId);
}

export async function getReadArticleIds(): Promise<string[]> {
  return getTransport().getReadArticleIds();
}

export async function clearReadHistory(): Promise<number> {
  return getTransport().clearReadHistory();
}

export async function startOAuthServer(): Promise<number> {
  return getTransport().startOAuthServer();
}

export async function researchQuery(input: ResearchQueryInput): Promise<ResearchResult> {
  return getTransport().researchQuery(input);
}

export async function deepResearch(query: string, maxDepth?: number): Promise<ResearchResult> {
  return getTransport().deepResearch(query, maxDepth);
}

/**
 * Start an investigation (Researcher Engine).
 * Returns the investigation ID that can be used to stream results.
 */
export async function startInvestigation(
  query: string,
  depth: 'quick_check' | 'investigation' | 'deep' = 'investigation'
): Promise<{ investigationId: string; status: string }> {
  const result = await getTransport().startInvestigation({ query, depth });
  return { investigationId: result.investigation_id, status: result.status };
}

/**
 * Stream a research query over SSE.  Falls back to the blocking
 * `researchQuery` call when running inside Tauri (desktop).
 */
export function streamResearchQuerySSE(
  input: ResearchQueryInput,
  callbacks: {
    onStatus?: (status: string) => void;
    onSources?: (sources: ResearchSource[]) => void;
    onAnswer?: (answer: string) => void;
    onDone?: (result: ResearchResult) => void;
    onError?: (error: string) => void;
  },
): { abort: () => void; done: Promise<void> } {
  if (detectTransportType() === 'tauri') {
    // In Tauri mode, fall back to blocking call and simulate callbacks.
    const controller = new AbortController();
    const done = (async () => {
      callbacks.onStatus?.('searching');
      try {
        const result = await getTransport().researchQuery(input);
        if (controller.signal.aborted) return;
        callbacks.onSources?.(result.sources);
        callbacks.onAnswer?.(result.answer);
        callbacks.onDone?.(result);
      } catch (e) {
        if (!controller.signal.aborted) {
          callbacks.onError?.(e instanceof Error ? e.message : String(e));
        }
      }
    })();
    return { abort: () => controller.abort(), done };
  }

  return _streamResearchQuery(
    { getToken: getAccessToken },
    input,
    callbacks,
  );
}

/**
 * Stream a chat message to the LLM.
 * In Tauri mode, falls back to the research query as a workaround.
 */
export function streamChatSSE(
  messages: Array<{ role: string; content: string }>,
  callbacks: {
    onStatus?: (status: string) => void;
    onDelta?: (text: string) => void;
    onDone?: (text: string) => void;
    onError?: (error: string) => void;
  },
): { abort: () => void; done: Promise<void> } {
  if (detectTransportType() === 'tauri') {
    // Tauri: fall back to research query and extract answer
    const controller = new AbortController();
    const lastUserMsg = [...messages].reverse().find(m => m.role === 'user');
    const done = (async () => {
      callbacks.onStatus?.('thinking');
      try {
        const result = await getTransport().researchQuery({
          query: lastUserMsg?.content ?? '',
          mode: 'research',
        });
        if (controller.signal.aborted) return;
        callbacks.onDelta?.(result.answer);
        callbacks.onDone?.(result.answer);
      } catch (e) {
        if (!controller.signal.aborted) {
          callbacks.onError?.(e instanceof Error ? e.message : String(e));
        }
      }
    })();
    return { abort: () => controller.abort(), done };
  }

  return _streamChat(
    { getToken: getAccessToken },
    messages,
    callbacks,
  );
}

export async function createWorkspace(
  name: string,
  description?: string | null,
  template?: string | null,
  workspaceType?: string | null,
): Promise<Workspace> {
  return getTransport().createWorkspace(name, description, template, workspaceType);
}

export async function promoteToWorkspace(input: PromoteWorkspaceRequest): Promise<PromoteWorkspaceResponse> {
  return getTransport().promoteToWorkspace(input);
}

export async function getWorkspaces(): Promise<Workspace[]> {
  return getTransport().getWorkspaces();
}

export async function deleteWorkspace(id: string): Promise<boolean> {
  return getTransport().deleteWorkspace(id);
}

export async function updateWorkspace(
  id: string,
  name: string,
  description?: string | null
): Promise<Workspace> {
  return getTransport().updateWorkspace(id, name, description);
}

export async function getWorkspaceDetail(id: string): Promise<WorkspaceDetail> {
  return getTransport().getWorkspaceDetail(id);
}

export async function addWorkspaceSource(
  workspaceId: string,
  url: string,
  title?: string | null,
  sourceType?: string | null,
): Promise<WorkspaceSourceInfo> {
  return getTransport().addWorkspaceSource(workspaceId, url, title, sourceType);
}

export async function getWorkspaceSources(workspaceId: string): Promise<WorkspaceSourceInfo[]> {
  return getTransport().getWorkspaceSources(workspaceId);
}

export async function addWorkspaceNote(
  workspaceId: string,
  content: string,
  noteType?: string | null,
): Promise<WorkspaceNoteInfo> {
  return getTransport().addWorkspaceNote(workspaceId, content, noteType);
}

export async function getWorkspaceNotes(workspaceId: string): Promise<WorkspaceNoteInfo[]> {
  return getTransport().getWorkspaceNotes(workspaceId);
}

export async function getMonitorCount(): Promise<number> {
  return getTransport().getMonitorCount();
}

export async function getMonitorUpdates(
  workspaceId: string,
  includeAcknowledged?: boolean,
): Promise<MonitorUpdate[]> {
  return getTransport().getMonitorUpdates(workspaceId, includeAcknowledged);
}

export async function acknowledgeUpdate(id: string): Promise<boolean> {
  return getTransport().acknowledgeUpdate(id);
}

export async function acknowledgeAllUpdates(workspaceId: string): Promise<number> {
  return getTransport().acknowledgeAllUpdates(workspaceId);
}

export async function toggleMonitoring(workspaceId: string, enabled: boolean): Promise<boolean> {
  return getTransport().toggleMonitoring(workspaceId, enabled);
}

export async function getModels(): Promise<string[]> {
  return getTransport().getModels();
}

export async function safeInvoke<T>(
  fn: () => Promise<T>,
  fallback: T
): Promise<{ data: T; error: string | null }> {
  try {
    const data = await fn();
    return { data, error: null };
  } catch (err) {
    const error = err instanceof Error ? err.message : String(err);
    console.error('API error:', error);
    return { data: fallback, error };
  }
}

export { type ResearchMode, type ResearchSource, type ResearchResult };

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
  GraphEvent,
  GraphEventEvidenceAdded,
  GraphEventEvidenceStateChanged,
  GraphEventTheoryUpdated,
  GraphEventInferenceComplete,
  GraphEventSync,
} from './types/kg';

// ── Knowledge Graph reads ──

export async function getWorkspaceGraph(workspaceId: string): Promise<WorkspaceGraph> {
  return getTransport().getWorkspaceGraph(workspaceId);
}

export async function getEntityDetail(entityId: string): Promise<EvidenceEntity> {
  return getTransport().getEntityDetail(entityId);
}

export async function getEntityRelationships(entityId: string): Promise<EntityLink[]> {
  return getTransport().getEntityRelationships(entityId);
}

export async function getEntityLifecycle(entityId: string): Promise<LifecycleTransition[]> {
  return getTransport().getEntityLifecycle(entityId);
}

export async function getWorkspaceTheories(workspaceId: string): Promise<WorkingTheory[]> {
  return getTransport().getWorkspaceTheories(workspaceId);
}

export async function getWorkspaceQuestions(workspaceId: string): Promise<ResearchQuestion[]> {
  return getTransport().getWorkspaceQuestions(workspaceId);
}

// ── Research Graph writes ──

export async function createTheory(workspaceId: string, input: CreateTheoryInput): Promise<WorkingTheory> {
  return getTransport().createTheory(workspaceId, input);
}

export async function updateTheory(workspaceId: string, theoryId: string, input: UpdateTheoryInput): Promise<WorkingTheory> {
  return getTransport().updateTheory(workspaceId, theoryId, input);
}

export async function deleteTheory(workspaceId: string, theoryId: string): Promise<boolean> {
  return getTransport().deleteTheory(workspaceId, theoryId);
}

export async function linkEvidence(workspaceId: string, theoryId: string, input: LinkEvidenceInput): Promise<void> {
  return getTransport().linkEvidence(workspaceId, theoryId, input);
}

export async function unlinkEvidence(workspaceId: string, theoryId: string, evidenceId: string): Promise<void> {
  return getTransport().unlinkEvidence(workspaceId, theoryId, evidenceId);
}

export async function createTheoryRelationship(
  workspaceId: string,
  theoryId: string,
  input: CreateTheoryRelationshipInput,
): Promise<void> {
  return getTransport().createTheoryRelationship(workspaceId, theoryId, input);
}

export async function createQuestion(workspaceId: string, input: CreateQuestionInput): Promise<ResearchQuestion> {
  return getTransport().createQuestion(workspaceId, input);
}

export async function addReasoningStep(
  workspaceId: string,
  theoryId: string,
  input: AddReasoningStepInput,
): Promise<void> {
  return getTransport().addReasoningStep(workspaceId, theoryId, input);
}

/**
 * Subscribe to real-time graph events for a workspace via SSE.
 * Falls back to polling in Tauri mode (returns no-op cleanup).
 * Returns an unsubscribe function.
 */
export function subscribeToGraphEvents(
  workspaceId: string,
  handlers: {
    onEvidenceAdded?: (event: GraphEventEvidenceAdded) => void;
    onEvidenceStateChanged?: (event: GraphEventEvidenceStateChanged) => void;
    onTheoryUpdated?: (event: GraphEventTheoryUpdated) => void;
    onInferenceComplete?: (event: GraphEventInferenceComplete) => void;
    onGraphSync?: (event: GraphEventSync) => void;
    onError?: (error: Event) => void;
  },
): () => void {
  if (detectTransportType() === 'tauri') {
    // Tauri fallback: callers can use $effect with getWorkspaceGraph directly
    return () => {};
  }

  const token = getAccessToken();
  const baseUrl = typeof import.meta !== 'undefined'
    ? ((import.meta as { env?: Record<string, unknown> }).env?.VITE_API_URL as string | undefined) ?? 'http://localhost:3000'
    : 'http://localhost:3000';
  const url = `${baseUrl}/api/graph/events?workspace_id=${encodeURIComponent(workspaceId)}`;

  // EventSource does not support Authorization headers natively.
  // Use the query-parameter token pattern supported by the backend.
  const fullUrl = token ? `${url}&token=${encodeURIComponent(token)}` : url;
  const es = new EventSource(fullUrl);

  function parseAndDispatch(eventType: string, rawData: string) {
    try {
      const payload = JSON.parse(rawData) as GraphEvent;
      switch (eventType) {
        case 'evidence-added':
          handlers.onEvidenceAdded?.(payload as GraphEventEvidenceAdded);
          break;
        case 'evidence-state-changed':
          handlers.onEvidenceStateChanged?.(payload as GraphEventEvidenceStateChanged);
          break;
        case 'theory-updated':
          handlers.onTheoryUpdated?.(payload as GraphEventTheoryUpdated);
          break;
        case 'inference-complete':
          handlers.onInferenceComplete?.(payload as GraphEventInferenceComplete);
          break;
        case 'graph-sync':
          handlers.onGraphSync?.(payload as GraphEventSync);
          break;
      }
    } catch {
      // malformed JSON — ignore
    }
  }

  for (const eventType of [
    'evidence-added',
    'evidence-state-changed',
    'theory-updated',
    'inference-complete',
    'graph-sync',
  ] as const) {
    es.addEventListener(eventType, (e: MessageEvent) => {
      parseAndDispatch(eventType, e.data);
    });
  }

  if (handlers.onError) {
    es.addEventListener('error', handlers.onError);
  }

  return () => es.close();
}

export type {
  WorkspaceGraph, EvidenceEntity, KgClaim, EntityLink,
  WorkingTheory, TheoryEvidenceLink, ResearchQuestion,
  GraphMeta, EvidenceLifecycleState, TheoryQualification, TheoryStatus,
  GraphEvent, GraphEventType,
  CreateTheoryInput, UpdateTheoryInput, LinkEvidenceInput,
  CreateQuestionInput, AddReasoningStepInput, CreateTheoryRelationshipInput,
} from './types/kg';
