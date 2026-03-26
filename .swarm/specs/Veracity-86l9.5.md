# 86l9.5 — Frontend Focus store with server sync

## Overview

## Target File

`crates/desktop/ui/src/lib/stores/focuses.svelte.ts`

Create a Svelte 5 runes-based store for Focus data and a corresponding API client module. The store manages focuses, KG nodes, and KG edges with server sync.

## Reference

- Read `crates/desktop/ui/src/lib/stores/inquiries.svelte.ts` — match this pattern exactly (class with `$state`, `mutate()` helper, `loadFromServer()`, `persistToStorage()`)
- Read `crates/desktop/ui/src/lib/api/inquiry.ts` — match the API client pattern (fetch wrappers returning typed data)
- Read `crates/desktop/ui/src/lib/types/focus.ts` (created in 86l9.1) — types used by both store and API

## What To Do

### Step 1: Create API Client

Create `crates/desktop/ui/src/lib/api/focus.ts`:

```typescript
import type { Focus, KgNode, KgEdge, FocusType, KgNodeType, ConfidenceLevel, ProvenanceType } from '../types/focus';

const API_BASE = '/api';

async function apiFetch<T>(path: string, options?: RequestInit): Promise<T> {
  const resp = await fetch(`${API_BASE}${path}`, {
    headers: { 'Content-Type': 'application/json' },
    ...options,
  });
  if (!resp.ok) {
    const text = await resp.text().catch(() => resp.statusText);
    throw new Error(`API error ${resp.status}: ${text}`);
  }
  return resp.json();
}

// ── Focus CRUD ──

export async function fetchFocuses(): Promise<Focus[]> {
  return apiFetch<Focus[]>('/focuses');
}

export async function fetchFocus(id: string): Promise<Focus> {
  return apiFetch<Focus>(`/focuses/${id}`);
}

export async function createFocus(data: {
  type: FocusType;
  title: string;
  focus_statement?: string | null;
}): Promise<Focus> {
  return apiFetch<Focus>('/focuses', {
    method: 'POST',
    body: JSON.stringify(data),
  });
}

export async function updateFocus(id: string, data: Partial<{
  title: string;
  focus_statement: string | null;
  status: string;
  engine_status: string | null;
}>): Promise<Focus> {
  return apiFetch<Focus>(`/focuses/${id}`, {
    method: 'PATCH',
    body: JSON.stringify(data),
  });
}

export async function deleteFocus(id: string): Promise<void> {
  await apiFetch<void>(`/focuses/${id}`, { method: 'DELETE' });
}

// ── Focus-Inquiry links ──

export async function linkInquiry(focusId: string, inquiryId: string): Promise<void> {
  await apiFetch<void>(`/focuses/${focusId}/inquiries/${inquiryId}`, {
    method: 'POST',
  });
}

export async function unlinkInquiry(focusId: string, inquiryId: string): Promise<void> {
  await apiFetch<void>(`/focuses/${focusId}/inquiries/${inquiryId}`, {
    method: 'DELETE',
  });
}

export async function fetchFocusInquiries(focusId: string): Promise<{ id: string; title: string }[]> {
  return apiFetch<{ id: string; title: string }[]>(`/focuses/${focusId}/inquiries`);
}

// ── KG Nodes ──

export async function fetchKgNodes(focusId: string): Promise<KgNode[]> {
  return apiFetch<KgNode[]>(`/focuses/${focusId}/kg/nodes`);
}

export async function createKgNode(focusId: string, data: {
  label: string;
  node_type: KgNodeType;
  display_name?: string | null;
  confidence_score?: number;
  confidence_level?: ConfidenceLevel;
  provenance_type: ProvenanceType;
  provenance_id?: string | null;
  metadata?: Record<string, unknown>;
}): Promise<KgNode> {
  return apiFetch<KgNode>(`/focuses/${focusId}/kg/nodes`, {
    method: 'POST',
    body: JSON.stringify(data),
  });
}

export async function updateKgNode(focusId: string, nodeId: string, data: Partial<{
  label: string;
  display_name: string | null;
  confidence_score: number;
  confidence_level: ConfidenceLevel;
  metadata: Record<string, unknown>;
}>): Promise<KgNode> {
  return apiFetch<KgNode>(`/focuses/${focusId}/kg/nodes/${nodeId}`, {
    method: 'PATCH',
    body: JSON.stringify(data),
  });
}

export async function deleteKgNode(focusId: string, nodeId: string): Promise<void> {
  await apiFetch<void>(`/focuses/${focusId}/kg/nodes/${nodeId}`, { method: 'DELETE' });
}

// ── KG Edges ──

export async function fetchKgEdges(focusId: string): Promise<KgEdge[]> {
  return apiFetch<KgEdge[]>(`/focuses/${focusId}/kg/edges`);
}

export async function createKgEdge(focusId: string, data: {
  from_node_id: string;
  to_node_id: string;
  relationship_type: string;
  label?: string | null;
  confidence_score?: number;
  provenance_type: ProvenanceType;
  provenance_id?: string | null;
}): Promise<KgEdge> {
  return apiFetch<KgEdge>(`/focuses/${focusId}/kg/edges`, {
    method: 'POST',
    body: JSON.stringify(data),
  });
}

export async function deleteKgEdge(focusId: string, edgeId: string): Promise<void> {
  await apiFetch<void>(`/focuses/${focusId}/kg/edges/${edgeId}`, { method: 'DELETE' });
}
```

## Step 2: Create Focus Store

Create `crates/desktop/ui/src/lib/stores/focuses.svelte.ts`:

```typescript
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
      if (serverFocuses.length > 0) {
        this.focuses = serverFocuses;
        persistToStorage(this.focuses);
      }
      this._loaded = true;
    } catch {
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
    this.kgNodes.delete(id);
    this.kgEdges.delete(id);
  }

  async updateFocus(id: string, updates: Partial<{ title: string; focus_statement: string | null }>) {
    const updated = await api.updateFocus(id, updates);
    this.mutate(focuses => focuses.map(f => f.id === id ? updated : f));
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
```

## What NOT to Do

- Do NOT persist KG data (nodes/edges) to localStorage — it is too large; always fetch from server
- Do NOT add WebSocket/SSE subscriptions in this task — server sync is pull-based for now
- Do NOT use `$derived` for the Maps — use `$state` and create new Map instances on mutation (Svelte 5 reactivity requires new references)
- Do NOT export individual functions — export a singleton class instance (`focusStore`)
- Do NOT add API calls that do not match the Phase 1 endpoints (GET/POST/PATCH/DELETE on /focuses and /focuses/{id}/kg/nodes, /focuses/{id}/kg/edges)
- Do NOT import from `workspaceStore` or mix workspace types with focus types
- Do NOT add `clear()` method that wipes server data — only clear localStorage cache

## Verification

```bash
cd /home/nishantg/Projects/MCPL/Veracity/crates/desktop/ui

# Check files exist
test -f src/lib/api/focus.ts && echo "API OK"
test -f src/lib/stores/focuses.svelte.ts && echo "Store OK"

# Check store exports singleton
grep "export const focusStore" src/lib/stores/focuses.svelte.ts

# Check API client has all endpoints
grep -c "export async function" src/lib/api/focus.ts
# Expected: 13 (fetchFocuses, fetchFocus, createFocus, updateFocus, deleteFocus,
#   linkInquiry, unlinkInquiry, fetchFocusInquiries,
#   fetchKgNodes, createKgNode, updateKgNode, deleteKgNode,
#   fetchKgEdges, createKgEdge, deleteKgEdge)

# Actually 15 functions — let me count:
# fetchFocuses, fetchFocus, createFocus, updateFocus, deleteFocus = 5
# linkInquiry, unlinkInquiry, fetchFocusInquiries = 3
# fetchKgNodes, createKgNode, updateKgNode, deleteKgNode = 4
# fetchKgEdges, createKgEdge, deleteKgEdge = 3
# Total = 15

# Type check
npx svelte-check --tsconfig ./tsconfig.json 2>&1 | tail -5
```
