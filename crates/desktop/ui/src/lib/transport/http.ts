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
  ResearchSource,
  Workspace,
  WorkspaceDetail,
  WorkspaceSourceInfo,
  WorkspaceNoteInfo,
  MonitorUpdate,
  SearxngStatus,
  InvestigateRequest,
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

const DEFAULT_API_URL = typeof import.meta !== 'undefined'
  ? ((import.meta as { env?: Record<string, unknown> }).env?.VITE_API_URL as string | undefined) ?? 'http://localhost:3000'
  : 'http://localhost:3000';

export function createHttpTransport(config?: TransportConfig): Transport {
  const baseUrl = config?.baseUrl ?? DEFAULT_API_URL;
  const apiKey = config?.apiKey;
  const getToken = config?.getToken;

  async function request<T>(endpoint: string, options?: RequestInit & { signal?: AbortSignal }): Promise<T> {
    const headers: Record<string, string> = {
      'Content-Type': 'application/json',
    };

    // Dynamic token takes priority over static apiKey
    const token = getToken?.() ?? apiKey;
    if (token) {
      headers['Authorization'] = `Bearer ${token}`;
    }

    const response = await fetch(`${baseUrl}${endpoint}`, {
      ...options,
      headers: {
        ...headers,
        ...options?.headers,
      },
      signal: options?.signal,
    });

    if (!response.ok) {
      const error = await response.text();
      throw new Error(`HTTP ${response.status}: ${error || response.statusText}`);
    }

    return response.json();
  }

  return {
    async fetchFeed(url: string): Promise<FeedItem[]> {
      return request<FeedItem[]>('/api/feeds/fetch', {
        method: 'POST',
        body: JSON.stringify({ url }),
      });
    },

    async getFeedMetadata(url: string): Promise<FeedMetadata> {
      return request<FeedMetadata>('/api/feeds/metadata', {
        method: 'POST',
        body: JSON.stringify({ url }),
      });
    },

    async fetchSubscriptionArticles(url: string, subscriptionType: string): Promise<FeedItem[]> {
      return request<FeedItem[]>('/api/subscriptions/articles', {
        method: 'POST',
        body: JSON.stringify({ url, subscription_type: subscriptionType }),
      });
    },

    async scrapeArticle(url: string, signal?: AbortSignal): Promise<ScrapedContent> {
      return request<ScrapedContent>('/api/articles/scrape', {
        method: 'POST',
        body: JSON.stringify({ url }),
        signal,
      });
    },

    async saveArticle(input: SaveArticleInput): Promise<Article> {
      return request<Article>('/api/articles', {
        method: 'POST',
        body: JSON.stringify(input),
      });
    },

    async getArticle(id: string): Promise<Article | null> {
      return request<Article | null>(`/api/articles/${id}`);
    },

    async getArticleByUrl(url: string): Promise<Article | null> {
      return request<Article | null>('/api/articles/by-url', {
        method: 'POST',
        body: JSON.stringify({ url }),
      });
    },

    async getArticles(sourceFeed?: string, limit?: number, offset?: number): Promise<Article[]> {
      const params = new URLSearchParams();
      if (sourceFeed) params.set('source_feed', sourceFeed);
      if (limit) params.set('limit', String(limit));
      if (offset) params.set('offset', String(offset));
      return request<Article[]>(`/api/articles?${params}`);
    },

    async getRecentArticles(limit?: number): Promise<Article[]> {
      const params = limit ? `?limit=${limit}` : '';
      return request<Article[]>(`/api/articles/recent${params}`);
    },

    async searchArticles(query: string, limit?: number): Promise<Article[]> {
      const params = new URLSearchParams({ query });
      if (limit) params.set('limit', String(limit));
      return request<Article[]>(`/api/articles/search?${params}`);
    },

    async deleteArticle(id: string): Promise<boolean> {
      return request<boolean>(`/api/articles/${id}`, { method: 'DELETE' });
    },

    async getArticleCount(): Promise<number> {
      return request<number>('/api/articles/count');
    },

    async getSubscriptions(): Promise<Subscription[]> {
      return request<Subscription[]>('/api/subscriptions');
    },

    async addSubscription(url: string, name: string, sourceType?: string, tags?: string[]): Promise<Subscription> {
      return request<Subscription>('/api/subscriptions', {
        method: 'POST',
        body: JSON.stringify({ url, name, source_type: sourceType, tags }),
      });
    },

    async removeSubscription(id: string): Promise<void> {
      return request<void>(`/api/subscriptions/${id}`, { method: 'DELETE' });
    },

    async toggleSubscription(id: string, isActive: boolean): Promise<void> {
      return request<void>(`/api/subscriptions/${id}/toggle`, {
        method: 'POST',
        body: JSON.stringify({ is_active: isActive }),
      });
    },

    async getTopics(): Promise<Topic[]> {
      return request<Topic[]>('/api/topics');
    },

    async followTopic(name: string, query?: string, description?: string): Promise<Topic> {
      return request<Topic>('/api/topics', {
        method: 'POST',
        body: JSON.stringify({ name, query, description }),
      });
    },

    async unfollowTopic(id: string): Promise<boolean> {
      return request<boolean>(`/api/topics/${id}`, { method: 'DELETE' });
    },

    async defluffArticle(text: string, signal?: AbortSignal): Promise<ArticleAnalysisResult> {
      return request<ArticleAnalysisResult>('/api/analysis/defluff', {
        method: 'POST',
        body: JSON.stringify({ text }),
        signal,
      });
    },

    async quickEmotionalScore(text: string): Promise<number> {
      return request<number>('/api/analysis/emotional-score', {
        method: 'POST',
        body: JSON.stringify({ text }),
      });
    },

    async checkOllamaStatus(): Promise<OllamaStatus> {
      return request<OllamaStatus>('/api/llm/status');
    },

    async extractFacts(text: string, signal?: AbortSignal): Promise<ExtractedFact[]> {
      return request<ExtractedFact[]>('/api/analysis/facts', {
        method: 'POST',
        body: JSON.stringify({ text }),
        signal,
      });
    },

    async traceProvenance(
      articleUrl: string,
      articleTitle: string,
      links: string[],
      claim?: string,
      signal?: AbortSignal
    ): Promise<EvidenceChainInfo> {
      return request<EvidenceChainInfo>('/api/provenance/trace', {
        method: 'POST',
        body: JSON.stringify({ article_url: articleUrl, article_title: articleTitle, links, claim }),
        signal,
      });
    },

    async quickProvenanceScore(articleUrl: string, links: string[]): Promise<number> {
      return request<number>('/api/provenance/score', {
        method: 'POST',
        body: JSON.stringify({ article_url: articleUrl, links }),
      });
    },

    async findCommunityNotes(url: string, signal?: AbortSignal): Promise<CommunityNoteMatchInfo> {
      return request<CommunityNoteMatchInfo>('/api/community-notes/find', {
        method: 'POST',
        body: JSON.stringify({ url }),
        signal,
      });
    },

    async getCommunityNotesCount(): Promise<number> {
      return request<number>('/api/community-notes/count');
    },

    async refreshAllFeeds(): Promise<number> {
      return request<number>('/api/feeds/refresh', { method: 'POST' });
    },

    async generateHeuristicLabel(titles: string[]): Promise<string> {
      return request<string>('/api/narrative/label', {
        method: 'POST',
        body: JSON.stringify({ titles }),
      });
    },

    async searchFeeds(query: string): Promise<CatalogEntry[]> {
      return request<CatalogEntry[]>(`/api/catalog/search?q=${encodeURIComponent(query)}`);
    },

    async getFeedsByCategory(category: string): Promise<CatalogEntry[]> {
      return request<CatalogEntry[]>(`/api/catalog/category/${category}`);
    },

    async getFeaturedFeeds(): Promise<CatalogEntry[]> {
      return request<CatalogEntry[]>('/api/catalog/featured');
    },

    async getCategories(): Promise<CategoryInfo[]> {
      return request<CategoryInfo[]>('/api/catalog/categories');
    },

    async discoverFeeds(url: string): Promise<DiscoveredFeed[]> {
      return request<DiscoveredFeed[]>('/api/feeds/discover', {
        method: 'POST',
        body: JSON.stringify({ url }),
      });
    },

    async searchWeb(query: string): Promise<WebSearchResult[]> {
      return request<WebSearchResult[]>(`/api/search?q=${encodeURIComponent(query)}`);
    },

    async searchAndDiscover(query: string, includeWebSearch?: boolean): Promise<SourceDiscoveryResult> {
      return request<SourceDiscoveryResult>('/api/search/discover', {
        method: 'POST',
        body: JSON.stringify({ query, include_web_search: includeWebSearch }),
      });
    },

    async getSearxngUrl(): Promise<string | null> {
      return request<string | null>('/api/settings/searxng');
    },

    async setSearxngUrl(url: string): Promise<boolean> {
      return request<boolean>('/api/settings/searxng', {
        method: 'POST',
        body: JSON.stringify({ url }),
      });
    },

    async testSearxngConnection(url: string): Promise<SearxngStatus> {
      return request<SearxngStatus>('/api/settings/searxng/test', {
        method: 'POST',
        body: JSON.stringify({ url }),
      });
    },

    async getLlmModel(): Promise<string> {
      return request<string>('/api/settings/llm/model');
    },

    async setLlmModel(model: string): Promise<boolean> {
      return request<boolean>('/api/settings/llm/model', {
        method: 'POST',
        body: JSON.stringify({ model }),
      });
    },

    async getLlmSettings(): Promise<LlmSettings> {
      return request<LlmSettings>('/api/settings/llm');
    },

    async setLlmSettings(
      provider: string,
      endpoint: string,
      apiKey: string | null,
      model: string
    ): Promise<boolean> {
      return request<boolean>('/api/settings/llm', {
        method: 'POST',
        body: JSON.stringify({ provider, endpoint, api_key: apiKey, model }),
      });
    },

    async testLlmConnection(
      provider: string,
      endpoint: string,
      apiKey?: string
    ): Promise<LlmConnectionStatus> {
      return request<LlmConnectionStatus>('/api/llm/test', {
        method: 'POST',
        body: JSON.stringify({ provider, endpoint, api_key: apiKey }),
      });
    },

    async markArticleRead(articleId: string): Promise<boolean> {
      return request<boolean>(`/api/read/${encodeURIComponent(articleId)}`, { method: 'POST' });
    },

    async markArticleUnread(articleId: string): Promise<boolean> {
      return request<boolean>(`/api/read/${encodeURIComponent(articleId)}`, { method: 'DELETE' });
    },

    async getReadArticleIds(): Promise<string[]> {
      return request<string[]>('/api/read');
    },

    async clearReadHistory(): Promise<number> {
      return request<number>('/api/read/clear', { method: 'POST' });
    },

    async startOAuthServer(): Promise<number> {
      return request<number>('/api/oauth/server', { method: 'POST' });
    },

    async researchQuery(input: ResearchQueryInput): Promise<ResearchResult> {
      return request<ResearchResult>('/api/research/query', {
        method: 'POST',
        body: JSON.stringify(input),
      });
    },

    async deepResearch(query: string, maxDepth?: number): Promise<ResearchResult> {
      return request<ResearchResult>('/api/research/deep', {
        method: 'POST',
        body: JSON.stringify({ query, max_depth: maxDepth }),
      });
    },

    async startInvestigation(input: { query: string; depth: string }): Promise<{ investigation_id: string; status: string }> {
      return request<{ investigation_id: string; status: string }>('/api/investigate', {
        method: 'POST',
        body: JSON.stringify(input),
      });
    },

    async createWorkspace(name: string, description?: string | null, template?: string | null, workspaceType?: string | null): Promise<Workspace> {
      return request<Workspace>('/api/workspaces', {
        method: 'POST',
        body: JSON.stringify({ name, description, template, workspace_type: workspaceType }),
      });
    },

    async getWorkspaces(): Promise<Workspace[]> {
      return request<Workspace[]>('/api/workspaces');
    },

    async deleteWorkspace(id: string): Promise<boolean> {
      return request<boolean>(`/api/workspaces/${id}`, { method: 'DELETE' });
    },

    async updateWorkspace(id: string, name: string, description?: string | null): Promise<Workspace> {
      return request<Workspace>(`/api/workspaces/${id}`, {
        method: 'PUT',
        body: JSON.stringify({ name, description }),
      });
    },

    async getWorkspaceDetail(id: string): Promise<WorkspaceDetail> {
      return request<WorkspaceDetail>(`/api/workspaces/${id}`);
    },

    async promoteToWorkspace(input: PromoteWorkspaceRequest): Promise<PromoteWorkspaceResponse> {
      return request<PromoteWorkspaceResponse>('/api/workspaces/promote', {
        method: 'POST',
        body: JSON.stringify(input),
      });
    },

    async addWorkspaceSource(workspaceId: string, url: string, title?: string | null, sourceType?: string | null): Promise<WorkspaceSourceInfo> {
      return request<WorkspaceSourceInfo>(`/api/workspaces/${workspaceId}/sources`, {
        method: 'POST',
        body: JSON.stringify({ url, title, source_type: sourceType }),
      });
    },

    async getWorkspaceSources(workspaceId: string): Promise<WorkspaceSourceInfo[]> {
      return request<WorkspaceSourceInfo[]>(`/api/workspaces/${workspaceId}/sources`);
    },

    async addWorkspaceNote(workspaceId: string, content: string, noteType?: string | null): Promise<WorkspaceNoteInfo> {
      return request<WorkspaceNoteInfo>(`/api/workspaces/${workspaceId}/notes`, {
        method: 'POST',
        body: JSON.stringify({ content, note_type: noteType }),
      });
    },

    async getWorkspaceNotes(workspaceId: string): Promise<WorkspaceNoteInfo[]> {
      return request<WorkspaceNoteInfo[]>(`/api/workspaces/${workspaceId}/notes`);
    },

    async getMonitorCount(): Promise<number> {
      return request<number>('/api/monitor/count');
    },

    async getMonitorUpdates(workspaceId: string, includeAcknowledged?: boolean): Promise<MonitorUpdate[]> {
      const qs = includeAcknowledged ? '?include_acknowledged=true' : '';
      return request<MonitorUpdate[]>(`/api/monitor/updates/${workspaceId}${qs}`);
    },

    async acknowledgeUpdate(id: string): Promise<boolean> {
      return request<boolean>(`/api/monitor/updates/${id}/ack`, { method: 'POST' });
    },

    async acknowledgeAllUpdates(workspaceId: string): Promise<number> {
      return request<number>(`/api/monitor/updates/${workspaceId}/acknowledge`, { method: 'POST' });
    },

    async toggleMonitoring(workspaceId: string, enabled: boolean): Promise<boolean> {
      return request<boolean>(`/api/monitor/toggle/${workspaceId}`, {
        method: 'POST',
        body: JSON.stringify({ enabled }),
      });
    },

    async getModels(): Promise<string[]> {
      return request<string[]>('/api/llm/models');
    },

    // Knowledge Graph reads
    async getWorkspaceGraph(workspaceId: string, signal?: AbortSignal): Promise<WorkspaceGraph> {
      return request<WorkspaceGraph>(`/api/graph/workspaces/${workspaceId}`, { signal });
    },

    async getEntityDetail(entityId: string, signal?: AbortSignal): Promise<EvidenceEntity> {
      return request<EvidenceEntity>(`/api/graph/entities/${entityId}`, { signal });
    },

    async getEntityRelationships(entityId: string, signal?: AbortSignal): Promise<EntityLink[]> {
      return request<EntityLink[]>(`/api/graph/entities/${entityId}/relationships`, { signal });
    },

    async getEntityLifecycle(entityId: string, signal?: AbortSignal): Promise<LifecycleTransition[]> {
      return request<LifecycleTransition[]>(`/api/graph/entities/${entityId}/lifecycle`, { signal });
    },

    async getWorkspaceTheories(workspaceId: string, signal?: AbortSignal): Promise<WorkingTheory[]> {
      return request<WorkingTheory[]>(`/api/graph/workspaces/${workspaceId}/theories`, { signal });
    },

    async getWorkspaceQuestions(workspaceId: string, signal?: AbortSignal): Promise<ResearchQuestion[]> {
      // Questions are loaded as part of the workspace graph snapshot; fall back to empty
      // if the backend does not expose a dedicated GET endpoint for them.
      const graph = await request<WorkspaceGraph>(`/api/graph/workspaces/${workspaceId}`, { signal });
      return graph.questions ?? [];
    },

    // Research Graph writes
    async createTheory(workspaceId: string, input: CreateTheoryInput, signal?: AbortSignal): Promise<WorkingTheory> {
      // Backend returns { theory_id } on 201; fetch the full theory list and return the new one.
      const result = await request<{ theory_id: string }>(`/api/research/${workspaceId}/theories`, {
        method: 'POST',
        body: JSON.stringify(input),
        signal,
      });
      const theories = await request<WorkingTheory[]>(`/api/graph/workspaces/${workspaceId}/theories`, { signal });
      return theories.find(t => t.theory_id === result.theory_id) ?? {
        theory_id: result.theory_id,
        theory_text: input.theory_text,
        theory_status: input.status ?? 'active',
        evidence_links: [],
        relationships: [],
        created_at: new Date().toISOString(),
      };
    },

    async updateTheory(workspaceId: string, theoryId: string, input: UpdateTheoryInput, signal?: AbortSignal): Promise<WorkingTheory> {
      // Backend returns { theory_id } on 200; fetch updated theory from graph.
      await request<{ theory_id: string }>(`/api/research/${workspaceId}/theories/${theoryId}`, {
        method: 'PATCH',
        body: JSON.stringify(input),
        signal,
      });
      const theories = await request<WorkingTheory[]>(`/api/graph/workspaces/${workspaceId}/theories`, { signal });
      const updated = theories.find(t => t.theory_id === theoryId);
      if (!updated) throw new Error(`Theory ${theoryId} not found after update`);
      return updated;
    },

    async deleteTheory(workspaceId: string, theoryId: string, signal?: AbortSignal): Promise<boolean> {
      await request<{ deleted: boolean }>(`/api/research/${workspaceId}/theories/${theoryId}`, {
        method: 'DELETE',
        signal,
      });
      return true;
    },

    async linkEvidence(workspaceId: string, theoryId: string, input: LinkEvidenceInput, signal?: AbortSignal): Promise<void> {
      return request<void>(`/api/research/${workspaceId}/theories/${theoryId}/evidence`, {
        method: 'POST',
        body: JSON.stringify(input),
        signal,
      });
    },

    async unlinkEvidence(workspaceId: string, theoryId: string, evidenceId: string, signal?: AbortSignal): Promise<void> {
      return request<void>(`/api/research/${workspaceId}/theories/${theoryId}/evidence/${evidenceId}`, {
        method: 'DELETE',
        signal,
      });
    },

    async createTheoryRelationship(workspaceId: string, theoryId: string, input: CreateTheoryRelationshipInput, signal?: AbortSignal): Promise<void> {
      return request<void>(`/api/research/${workspaceId}/theories/${theoryId}/relationships`, {
        method: 'POST',
        body: JSON.stringify(input),
        signal,
      });
    },

    async createQuestion(workspaceId: string, input: CreateQuestionInput, signal?: AbortSignal): Promise<ResearchQuestion> {
      return request<ResearchQuestion>(`/api/research/${workspaceId}/questions`, {
        method: 'POST',
        body: JSON.stringify(input),
        signal,
      });
    },

    async addReasoningStep(workspaceId: string, theoryId: string, input: AddReasoningStepInput, signal?: AbortSignal): Promise<void> {
      return request<void>(`/api/research/${workspaceId}/theories/${theoryId}/reasoning`, {
        method: 'POST',
        body: JSON.stringify(input),
        signal,
      });
    },
  };
}

/**
 * Stream a research query via SSE.
 *
 * This is a standalone function (not part of the Transport interface) because
 * it uses a callback-based API rather than returning a single promise.  The
 * Tauri transport doesn't need this — it can use IPC streaming natively.
 */
export function streamResearchQuery(
  config: TransportConfig | undefined,
  input: ResearchQueryInput,
  callbacks: {
    onStatus?: (status: string) => void;
    onSources?: (sources: ResearchSource[]) => void;
    onAnswer?: (answer: string) => void;
    onDone?: (result: ResearchResult) => void;
    onError?: (error: string) => void;
  },
): { abort: () => void; done: Promise<void> } {
  const baseUrl = config?.baseUrl ?? DEFAULT_API_URL;
  const controller = new AbortController();

  const done = (async () => {
    const token = config?.getToken?.() ?? config?.apiKey;
    const headers: Record<string, string> = {
      'Content-Type': 'application/json',
    };
    if (token) {
      headers['Authorization'] = `Bearer ${token}`;
    }

    const response = await fetch(`${baseUrl}/api/research/query/stream`, {
      method: 'POST',
      headers,
      body: JSON.stringify(input),
      signal: controller.signal,
    });

    if (!response.ok) {
      const text = await response.text();
      callbacks.onError?.(text || response.statusText);
      return;
    }

    const reader = response.body!.getReader();
    const decoder = new TextDecoder();
    let buffer = '';

    // SSE spec: events are separated by blank lines. Multi-line data
    // fields appear as consecutive "data:" lines and must be joined with "\n".
    // eslint-disable-next-line no-constant-condition
    while (true) {
      const { done: readerDone, value } = await reader.read();
      if (readerDone) break;

      buffer += decoder.decode(value, { stream: true });
      const lines = buffer.split('\n');
      buffer = lines.pop() || '';

      let currentEvent = '';
      let dataLines: string[] = [];

      for (const line of lines) {
        if (line.startsWith('event: ')) {
          currentEvent = line.slice(7).trim();
          dataLines = [];
        } else if (line.startsWith('data: ') || line === 'data:') {
          dataLines.push(line.startsWith('data: ') ? line.slice(6) : '');
        } else if (line.trim() === '' && currentEvent && dataLines.length > 0) {
          // Blank line = end of SSE event — dispatch accumulated data
          const data = dataLines.join('\n');
          switch (currentEvent) {
            case 'status':
              callbacks.onStatus?.(data);
              break;
            case 'sources':
              callbacks.onSources?.(JSON.parse(data) as ResearchSource[]);
              break;
            case 'answer':
              callbacks.onAnswer?.(data);
              break;
            case 'done':
              callbacks.onDone?.(JSON.parse(data) as ResearchResult);
              break;
            case 'error':
              callbacks.onError?.(data);
              break;
          }
          currentEvent = '';
          dataLines = [];
        }
      }
    }
  })().catch((err: unknown) => {
    if ((err as Error).name !== 'AbortError') {
      callbacks.onError?.(err instanceof Error ? err.message : String(err));
    }
  });

  return { abort: () => controller.abort(), done };
}

/**
 * Stream a chat message to the LLM via SSE.
 *
 * Events: status, delta (full text so far), done (final text), error
 */
export function streamChat(
  config: TransportConfig | undefined,
  messages: Array<{ role: string; content: string }>,
  callbacks: {
    onStatus?: (status: string) => void;
    onDelta?: (text: string) => void;
    onDone?: (text: string) => void;
    onError?: (error: string) => void;
  },
): { abort: () => void; done: Promise<void> } {
  const baseUrl = config?.baseUrl ?? DEFAULT_API_URL;
  const controller = new AbortController();

  const done = (async () => {
    const token = config?.getToken?.() ?? config?.apiKey;
    const headers: Record<string, string> = {
      'Content-Type': 'application/json',
    };
    if (token) {
      headers['Authorization'] = `Bearer ${token}`;
    }

    const response = await fetch(`${baseUrl}/api/chat/stream`, {
      method: 'POST',
      headers,
      body: JSON.stringify({ messages }),
      signal: controller.signal,
    });

    if (!response.ok) {
      const text = await response.text();
      callbacks.onError?.(text || response.statusText);
      return;
    }

    const reader = response.body!.getReader();
    const decoder = new TextDecoder();
    let buffer = '';

    // SSE spec: events are separated by blank lines.
    // eslint-disable-next-line no-constant-condition
    while (true) {
      const { done: readerDone, value } = await reader.read();
      if (readerDone) break;

      buffer += decoder.decode(value, { stream: true });
      const lines = buffer.split('\n');
      buffer = lines.pop() || '';

      let currentEvent = '';
      let dataLines: string[] = [];

      for (const line of lines) {
        if (line.startsWith('event: ')) {
          currentEvent = line.slice(7).trim();
          dataLines = [];
        } else if (line.startsWith('data: ') || line === 'data:') {
          dataLines.push(line.startsWith('data: ') ? line.slice(6) : '');
        } else if (line.trim() === '' && currentEvent && dataLines.length > 0) {
          const data = dataLines.join('\n');
          switch (currentEvent) {
            case 'status':
              callbacks.onStatus?.(data);
              break;
            case 'delta':
              callbacks.onDelta?.(data);
              break;
            case 'done':
              callbacks.onDone?.(data);
              break;
            case 'error':
              callbacks.onError?.(data);
              break;
          }
          currentEvent = '';
          dataLines = [];
        }
      }
    }
  })().catch((err: unknown) => {
    if ((err as Error).name !== 'AbortError') {
      callbacks.onError?.(err instanceof Error ? err.message : String(err));
    }
  });

  return { abort: () => controller.abort(), done };
}
