import type { Focus, KgNode, KgEdge, FocusType, KgNodeType, ConfidenceLevel, ProvenanceType } from '../types/focus';
import * as api from '../api/focus';

const STORAGE_KEY = 'veracity_focuses';

function loadFromStorage(): Focus[] {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    return raw ? JSON.parse(raw) : [];
  } catch {
    return [];
  }
}

function persistToStorage(items: Focus[]) {
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(items));
  } catch { /* quota exceeded, ignore */ }
}

function updatedAtMs(updatedAt: string): number {
  return Date.parse(updatedAt) || 0;
}

function mergeFocusSnapshots(localFocuses: Focus[], serverFocuses: Focus[]): Focus[] {
  if (serverFocuses.length === 0) {
    return localFocuses;
  }

  const localById = new Map(localFocuses.map((focus) => [focus.id, focus]));
  const merged = serverFocuses.map((serverFocus) => {
    const localFocus = localById.get(serverFocus.id);
    if (!localFocus) {
      return serverFocus;
    }

    if (updatedAtMs(localFocus.updated_at) > updatedAtMs(serverFocus.updated_at)) {
      return localFocus;
    }

    return {
      ...serverFocus,
      inquiry_ids: (serverFocus.inquiry_ids?.length ?? 0) > 0
        ? serverFocus.inquiry_ids
        : localFocus.inquiry_ids,
    };
  });

  for (const localFocus of localFocuses) {
    if (!serverFocuses.some((serverFocus) => serverFocus.id === localFocus.id)) {
      merged.push(localFocus);
    }
  }

  return merged.sort((a, b) => updatedAtMs(b.updated_at) - updatedAtMs(a.updated_at));
}

class FocusStore {
  focuses = $state<Focus[]>(loadFromStorage());
  _loaded = $state(false);

  // KG data is per-focus, not persisted to localStorage (too large)
  private kgNodes = $state<Map<string, KgNode[]>>(new Map());
  private kgEdges = $state<Map<string, KgEdge[]>>(new Map());

  private mutate(fn: (focuses: Focus[]) => Focus[]) {
    this.focuses = fn(this.focuses);
    persistToStorage(this.focuses);
  }

  // ── Server sync ──

  async loadFromServer() {
    try {
      const serverFocuses = await api.fetchFocuses();
      this.focuses = mergeFocusSnapshots(this.focuses, serverFocuses);
      persistToStorage(this.focuses);
      this._loaded = true;
    } catch {
      // Offline — keep localStorage cache as fallback
      this._loaded = true;
    }
  }

  // ── Focus CRUD ──

  async createFocus(type: FocusType, title: string, focusStatement?: string): Promise<Focus> {
    const focus = await api.createFocus({
      type,
      title,
      focus_statement: focusStatement ?? null,
    });
    this.mutate(focuses => [focus, ...focuses]);
    return focus;
  }

  async deleteFocus(id: string) {
    await api.deleteFocus(id);
    this.mutate(focuses => focuses.filter(f => f.id !== id));
    const newNodes = new Map(this.kgNodes);
    newNodes.delete(id);
    this.kgNodes = newNodes;
    const newEdges = new Map(this.kgEdges);
    newEdges.delete(id);
    this.kgEdges = newEdges;
  }

  async updateFocus(id: string, updates: Partial<{ title: string; focus_statement: string | null }>) {
    const updated = await api.updateFocus(id, updates);
    this.mutate(focuses => focuses.map(f => f.id === id ? updated : f));
  }

  /** Remove a focus from local state only (no API call). Used when server returns 404. */
  removeLocal(id: string) {
    this.mutate(focuses => focuses.filter(f => f.id !== id));
  }

  get(id: string): Focus | undefined {
    return this.focuses.find(f => f.id === id);
  }

  // ── Inquiry links ──

  async linkInquiry(focusId: string, inquiryId: string) {
    await api.linkInquiry(focusId, inquiryId);
    this.mutate(focuses => focuses.map(f => {
      if (f.id !== focusId) return f;
      const ids = f.inquiry_ids ?? [];
      if (ids.includes(inquiryId)) return f;
      return { ...f, inquiry_ids: [...ids, inquiryId] };
    }));
  }

  async unlinkInquiry(focusId: string, inquiryId: string) {
    await api.unlinkInquiry(focusId, inquiryId);
    this.mutate(focuses => focuses.map(f => {
      if (f.id !== focusId) return f;
      return { ...f, inquiry_ids: (f.inquiry_ids ?? []).filter(id => id !== inquiryId) };
    }));
  }

  // ── KG accessors ──

  getNodes(focusId: string): KgNode[] {
    return this.kgNodes.get(focusId) ?? [];
  }

  getEdges(focusId: string): KgEdge[] {
    return this.kgEdges.get(focusId) ?? [];
  }

  // ── KG data loading ──

  async loadKg(focusId: string) {
    const [nodes, edges] = await Promise.all([
      api.fetchKgNodes(focusId),
      api.fetchKgEdges(focusId),
    ]);
    this.kgNodes = new Map(this.kgNodes).set(focusId, nodes);
    this.kgEdges = new Map(this.kgEdges).set(focusId, edges);
  }

  // ── KG mutations ──

  async addNode(focusId: string, data: {
    label: string;
    node_type: KgNodeType;
    display_name?: string | null;
    confidence_score?: number;
    confidence_level?: ConfidenceLevel;
    provenance_type: ProvenanceType;
    provenance_id?: string | null;
    metadata?: Record<string, unknown>;
  }): Promise<KgNode> {
    const node = await api.createKgNode(focusId, data);
    const current = this.kgNodes.get(focusId) ?? [];
    this.kgNodes = new Map(this.kgNodes).set(focusId, [...current, node]);
    return node;
  }

  async updateNode(focusId: string, nodeId: string, updates: Partial<{
    label: string;
    display_name: string | null;
    confidence_score: number;
    confidence_level: ConfidenceLevel;
    metadata: Record<string, unknown>;
  }>) {
    const updated = await api.updateKgNode(focusId, nodeId, updates);
    const current = this.kgNodes.get(focusId) ?? [];
    this.kgNodes = new Map(this.kgNodes).set(focusId, current.map(n => n.id === nodeId ? updated : n));
  }

  async deleteNode(focusId: string, nodeId: string) {
    await api.deleteKgNode(focusId, nodeId);
    const currentNodes = this.kgNodes.get(focusId) ?? [];
    this.kgNodes = new Map(this.kgNodes).set(focusId, currentNodes.filter(n => n.id !== nodeId));
    // Also remove edges connected to deleted node
    const currentEdges = this.kgEdges.get(focusId) ?? [];
    this.kgEdges = new Map(this.kgEdges).set(focusId, currentEdges.filter(e =>
      e.from_node_id !== nodeId && e.to_node_id !== nodeId
    ));
  }

  async addEdge(focusId: string, data: {
    from_node_id: string;
    to_node_id: string;
    relationship_type: string;
    label?: string | null;
    confidence_score?: number;
    provenance_type: ProvenanceType;
    provenance_id?: string | null;
  }): Promise<KgEdge> {
    const edge = await api.createKgEdge(focusId, data);
    const current = this.kgEdges.get(focusId) ?? [];
    this.kgEdges = new Map(this.kgEdges).set(focusId, [...current, edge]);
    return edge;
  }

  async deleteEdge(focusId: string, edgeId: string) {
    await api.deleteKgEdge(focusId, edgeId);
    const current = this.kgEdges.get(focusId) ?? [];
    this.kgEdges = new Map(this.kgEdges).set(focusId, current.filter(e => e.id !== edgeId));
  }
}

export const focusStore = new FocusStore();
