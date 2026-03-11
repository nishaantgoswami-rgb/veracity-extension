# Block 7: Frontend KG Integration

## Overview

Wire the Knowledge Graph API surface (Block 4 query router + Block 6 research write API) into the Svelte 5 UI. This block is entirely frontend — no backend changes. It adds TypeScript types for KG entities, new API client functions in `api.ts` and the transport layer, five new Svelte components, and targeted modifications to `ResearchWorkspace.svelte` and `Sidebar.svelte` to surface evidence, theories, and real-time graph sync state inside the existing workspace UI.

## References

- Query router API surface: `docs/design/query-router.md` — sections 3, 9, 10 (HTTP endpoints, SSE event types, response envelopes)
- Existing API client: `crates/desktop/ui/src/lib/api.ts`
- Existing transport layer: `crates/desktop/ui/src/lib/transport/mod.ts`, `http.ts`, `tauri.ts`
- Existing types: `crates/desktop/ui/src/lib/types.ts`
- Existing workspace component: `crates/desktop/ui/src/lib/components/ResearchWorkspace.svelte`
- Existing sidebar: `crates/desktop/ui/src/lib/components/Sidebar.svelte`
- CSS variables / design tokens: `crates/desktop/ui/src/app.css`

## Files to Create

- `crates/desktop/ui/src/lib/types/kg.ts` — KG-specific TypeScript interfaces
- `crates/desktop/ui/src/lib/components/EvidencePanel.svelte` — entities, claims, source documents linked to workspace
- `crates/desktop/ui/src/lib/components/TheoryManager.svelte` — create/edit theories, link evidence, compare theories
- `crates/desktop/ui/src/lib/components/EvidenceTimeline.svelte` — lifecycle state history for an entity
- `crates/desktop/ui/src/lib/components/EntityRelationships.svelte` — one-hop relationship view for an entity
- `crates/desktop/ui/src/lib/components/GraphSyncBanner.svelte` — partial/degraded/syncing graph state banner

## Files to Modify

- `crates/desktop/ui/src/lib/transport/mod.ts` — extend `Transport` interface with KG methods
- `crates/desktop/ui/src/lib/transport/http.ts` — implement KG methods in `createHttpTransport`
- `crates/desktop/ui/src/lib/transport/tauri.ts` — stub KG methods (return empty/degraded data; Tauri has no TypeDB path)
- `crates/desktop/ui/src/lib/api.ts` — add top-level KG functions + `subscribeToGraphEvents` SSE helper
- `crates/desktop/ui/src/lib/components/ResearchWorkspace.svelte` — add Evidence tab and Theory sidebar
- `crates/desktop/ui/src/lib/components/Sidebar.svelte` — show entity/theory counts per workspace

## Implementation Details

---

### 1. New TypeScript Types (`crates/desktop/ui/src/lib/types/kg.ts`)

Create a new file (do not add these to the main `types.ts` — that file already has 895 lines and KG types are a distinct domain).

Import this file from `api.ts` and from each new component that needs it.

```typescript
// ============================================================================
// Graph metadata envelope — present on all combined (PG + TypeDB) responses
// ============================================================================

/** Metadata attached to every combined-query response from the query router */
export interface GraphMeta {
  /** True when TypeDB returned no data (lag, degradation, or genuine absence) */
  partial_graph: boolean;
  /** Milliseconds behind PG the graph is; null when TypeDB data is fresh */
  graph_lag_ms: number | null;
  /** Where the graph data came from */
  graph_source: 'typedb' | 'cache' | 'unavailable';
  /** Whether the result was served from Redis cache */
  cache_hit: boolean;
  /** Total query time in milliseconds */
  query_ms: number;
}

// ============================================================================
// Evidence lifecycle
// ============================================================================

/** Lifecycle state of an evidence entity in TypeDB */
export type EvidenceLifecycleState =
  | 'active'
  | 'superseded'
  | 'retracted'
  | 'negated'
  | 'fabricated'
  | 'recontextualized';

/** A single lifecycle transition in the history of an evidence entity */
export interface LifecycleTransition {
  /** ISO 8601 timestamp of the transition */
  transitioned_at: string;
  /** Human-readable reason provided at transition time */
  transition_reason: string;
  /** Type of transition relation in TypeDB */
  transition_type:
    | 'supersession'
    | 'negation'
    | 'retraction'
    | 'fabrication-marker'
    | 'recontextualization';
}

// ============================================================================
// Evidence entities
// ============================================================================

/** An evidence entity from TypeDB — person, organization, event, claim, concept, etc. */
export interface EvidenceEntity {
  /** TypeDB entity-id attribute (UUID, same as PG record if extracted from document) */
  entity_id: string;
  /** Display name */
  name: string;
  /** Current lifecycle state */
  lifecycle_state: EvidenceLifecycleState;
  /** Optional description */
  description: string | null;
  /** Aliases (alternate names) */
  aliases: string[];
  /** ISO 8601 */
  created_at: string;
}

/** A source document linked to a workspace via TypeDB `source-document` entity */
export interface SourceDocument {
  /** TypeDB document-id (bridges to PG article id) */
  document_id: string;
  /** Article title */
  title: string;
  /** Canonical URL */
  url: string;
  /** Publisher name */
  publisher: string | null;
  /** ISO 8601 */
  published_at: string | null;
}

/** An extracted claim (subject-predicate-object) from TypeDB */
export interface KgClaim {
  /** TypeDB claim-id */
  claim_id: string;
  subject: string;
  predicate: string;
  object: string;
  /** Current lifecycle state */
  lifecycle_state: EvidenceLifecycleState;
  /** Whether claim is from an unverified/anonymous source */
  is_hearsay: boolean;
  /** ISO 8601 */
  claim_date: string | null;
  /** ID of the source document this was extracted from */
  source_document_id: string | null;
}

/** A typed relationship between two evidence entities */
export interface EntityLink {
  /** TypeDB link-id */
  link_id: string;
  /** Relationship type label (e.g., "employed-by", "cited-by", "contradicts") */
  link_type: string;
  /** Lifecycle state of the link itself */
  lifecycle_state: EvidenceLifecycleState;
  /** The other entity in the relationship */
  related_entity: EvidenceEntity;
  /** Role this entity plays in the link: "subject" or "object" */
  role: 'subject' | 'object';
}

// ============================================================================
// Working theories
// ============================================================================

/** Qualification of how a piece of evidence relates to a theory */
export type TheoryQualification = 'supports' | 'weakens' | 'inconclusive';

/** Status of a working theory */
export type TheoryStatus = 'active' | 'abandoned' | 'confirmed';

/** A link between a working theory and an evidence entity */
export interface TheoryEvidenceLink {
  /** The evidence entity */
  evidence: EvidenceEntity;
  /** How this evidence relates to the theory */
  qualification: TheoryQualification;
  /** ISO 8601 */
  linked_at: string;
}

/** A relationship between two theories */
export type TheoryRelationshipType = 'mutually_exclusive' | 'overlaps' | 'subsumes';

/** A cross-theory relationship */
export interface TheoryRelationship {
  related_theory_id: string;
  related_theory_text: string;
  related_theory_status: TheoryStatus;
  relationship_type: TheoryRelationshipType;
}

/** A working theory in a workspace */
export interface WorkingTheory {
  /** TypeDB theory-id */
  theory_id: string;
  /** The theory statement */
  theory_text: string;
  /** Current status */
  theory_status: TheoryStatus;
  /** Evidence linked to this theory */
  evidence_links: TheoryEvidenceLink[];
  /** Relationships to other theories */
  relationships: TheoryRelationship[];
  /** ISO 8601 */
  created_at: string;
}

// ============================================================================
// Research questions
// ============================================================================

export type QuestionStatus = 'open' | 'answered' | 'abandoned';

/** A research question in a workspace */
export interface ResearchQuestion {
  question_id: string;
  question_text: string;
  question_status: QuestionStatus;
  /** Parent question ID if this is a sub-question */
  parent_question_id: string | null;
  /** ISO 8601 */
  created_at: string;
}

// ============================================================================
// Workspace graph — the combined PG + TypeDB response
// ============================================================================

/** Combined workspace graph data returned by GET /api/graph/workspace/{workspace_id} */
export interface WorkspaceGraph {
  /** Workspace metadata (from PG) */
  workspace_id: string;
  workspace_name: string;
  /** Evidence entities referenced in this workspace */
  entities: EvidenceEntity[];
  /** Source documents linked to this workspace */
  source_documents: SourceDocument[];
  /** Working theories */
  theories: WorkingTheory[];
  /** Research questions */
  questions: ResearchQuestion[];
  /** Graph metadata envelope */
  meta: GraphMeta;
}

// ============================================================================
// SSE event types from GET /api/graph/events?workspace_id=...
// ============================================================================

export type GraphEventType =
  | 'evidence-added'
  | 'evidence-state-changed'
  | 'theory-updated'
  | 'inference-complete'
  | 'graph-sync';

export interface GraphEventEvidenceAdded {
  type: 'evidence-added';
  workspace_id: string;
  entity_id: string;
  entity_type: string;
  at: string;
}

export interface GraphEventEvidenceStateChanged {
  type: 'evidence-state-changed';
  workspace_id: string;
  entity_id: string;
  from: EvidenceLifecycleState;
  to: EvidenceLifecycleState;
  at: string;
}

export interface GraphEventTheoryUpdated {
  type: 'theory-updated';
  workspace_id: string;
  theory_id: string;
  change: 'created' | 'updated' | 'deleted';
  at: string;
}

export interface GraphEventInferenceComplete {
  type: 'inference-complete';
  job_id: string;
  pattern: string;
  status: 'success' | 'error';
  at: string;
}

export interface GraphEventSync {
  type: 'graph-sync';
  workspace_id: string;
  lag_ms: number;
  pending_events: number;
}

export type GraphEvent =
  | GraphEventEvidenceAdded
  | GraphEventEvidenceStateChanged
  | GraphEventTheoryUpdated
  | GraphEventInferenceComplete
  | GraphEventSync;

// ============================================================================
// Input types for Research Graph write API
// ============================================================================

export interface CreateTheoryInput {
  theory_text: string;
  status?: TheoryStatus;
}

export interface UpdateTheoryInput {
  theory_text?: string;
  status?: TheoryStatus;
}

export interface LinkEvidenceInput {
  evidence_id: string;
  qualification: TheoryQualification;
}

export interface CreateQuestionInput {
  question_text: string;
  parent_question_id?: string | null;
}

export interface AddReasoningStepInput {
  step_text: string;
  chain_position: number;
}

export interface CreateTheoryRelationshipInput {
  related_theory_id: string;
  relationship_type: TheoryRelationshipType;
}
```

---

### 2. Transport Interface Extension (`crates/desktop/ui/src/lib/transport/mod.ts`)

Add the KG methods to the `Transport` interface. Import the new KG types:

```typescript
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
```

Append to the `Transport` interface:

```typescript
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
```

Also add the KG types to the `export type { ... }` block at the top of `mod.ts`.

---

### 3. HTTP Transport Implementation (`crates/desktop/ui/src/lib/transport/http.ts`)

Inside `createHttpTransport`, add the KG method implementations. All follow the existing `request<T>()` helper pattern:

```typescript
// Knowledge Graph reads
async getWorkspaceGraph(workspaceId: string, signal?: AbortSignal): Promise<WorkspaceGraph> {
  return request<WorkspaceGraph>(`/api/graph/workspace/${workspaceId}`, { signal });
},

async getEntityDetail(entityId: string, signal?: AbortSignal): Promise<EvidenceEntity> {
  return request<EvidenceEntity>(`/api/graph/entity/${entityId}`, { signal });
},

async getEntityRelationships(entityId: string, signal?: AbortSignal): Promise<EntityLink[]> {
  return request<EntityLink[]>(`/api/graph/entity/${entityId}/relationships`, { signal });
},

async getEntityLifecycle(entityId: string, signal?: AbortSignal): Promise<LifecycleTransition[]> {
  return request<LifecycleTransition[]>(`/api/graph/entity/${entityId}/lifecycle`, { signal });
},

async getWorkspaceTheories(workspaceId: string, signal?: AbortSignal): Promise<WorkingTheory[]> {
  return request<WorkingTheory[]>(`/api/research/${workspaceId}/theories`, { signal });
},

async getWorkspaceQuestions(workspaceId: string, signal?: AbortSignal): Promise<ResearchQuestion[]> {
  return request<ResearchQuestion[]>(`/api/research/${workspaceId}/questions`, { signal });
},

// Research Graph writes
async createTheory(workspaceId: string, input: CreateTheoryInput, signal?: AbortSignal): Promise<WorkingTheory> {
  return request<WorkingTheory>(`/api/research/${workspaceId}/theories`, {
    method: 'POST',
    body: JSON.stringify(input),
    signal,
  });
},

async updateTheory(workspaceId: string, theoryId: string, input: UpdateTheoryInput, signal?: AbortSignal): Promise<WorkingTheory> {
  return request<WorkingTheory>(`/api/research/${workspaceId}/theories/${theoryId}`, {
    method: 'PATCH',
    body: JSON.stringify(input),
    signal,
  });
},

async deleteTheory(workspaceId: string, theoryId: string, signal?: AbortSignal): Promise<boolean> {
  return request<boolean>(`/api/research/${workspaceId}/theories/${theoryId}`, {
    method: 'DELETE',
    signal,
  });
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
```

---

### 4. Tauri Transport Stubs (`crates/desktop/ui/src/lib/transport/tauri.ts`)

The Tauri transport invokes Rust commands. TypeDB is not available in the Tauri desktop path (the desktop app calls the remote API server for KG data). Implement KG methods as thin HTTP pass-throughs using the same `request()` helper that `createTauriTransport` already uses for research endpoints, or if the transport has no `request` helper, throw a not-implemented error that falls back gracefully at the call site.

Preferred approach — delegate to the HTTP transport for KG methods since Tauri has no local TypeDB:

```typescript
// At the bottom of createTauriTransport, add:
const httpKgDelegate = createHttpTransport({ getToken });

return {
  // ...existing methods unchanged...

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
```

If the Tauri transport does not already import `createHttpTransport`, add the import. The `getToken` reference should come from the `getAccessToken` store, the same way the existing `http.ts` gets it.

---

### 5. API Client Functions (`crates/desktop/ui/src/lib/api.ts`)

Add the following exports. Follow the exact same pattern as all existing functions — one-liner delegation to `getTransport()`.

```typescript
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
```

#### SSE Subscription Function

The SSE connection to `GET /api/graph/events?workspace_id=...` is implemented directly in `api.ts` (not via the Transport interface) because EventSource cannot be meaningfully abstracted through Tauri's command system. In Tauri mode it falls back to polling `getWorkspaceGraph` every 30s.

```typescript
/**
 * Subscribe to real-time graph events for a workspace via SSE.
 * Falls back to polling in Tauri mode.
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
    // Tauri fallback: poll every 30s
    // Callers can use $effect with getWorkspaceGraph directly;
    // this stub just returns a no-op cleanup
    return () => {};
  }

  const token = getAccessToken();
  const baseUrl = /* same DEFAULT_API_URL logic as http.ts */ 'http://localhost:3000';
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
```

Also add the KG types to the existing re-export at the bottom of `api.ts`:

```typescript
export type {
  WorkspaceGraph, EvidenceEntity, KgClaim, EntityLink,
  WorkingTheory, TheoryEvidenceLink, ResearchQuestion,
  GraphMeta, EvidenceLifecycleState, TheoryQualification, TheoryStatus,
  GraphEvent, GraphEventType,
  CreateTheoryInput, UpdateTheoryInput, LinkEvidenceInput,
  CreateQuestionInput, AddReasoningStepInput, CreateTheoryRelationshipInput,
} from './types/kg';
```

---

### 6. `GraphSyncBanner.svelte`

**Purpose:** Displayed at the top of the workspace when `meta.partial_graph === true` or `lag_ms` is high.

**Props:**

```typescript
interface Props {
  /** True when TypeDB returned no data for this workspace */
  partialGraph: boolean;
  /** CDC lag in milliseconds; null means lag is unknown or zero */
  lagMs: number | null;
  /** True when TypeDB is fully unavailable (degraded_mode) */
  degraded?: boolean;
}
```

**Behavior:**

- If `degraded` is true, show a red banner: "Knowledge graph is offline. Relationship analysis and theory features are unavailable."
- If `partialGraph` is true and lag is non-null and > 5000ms, show an amber banner: "Knowledge graph is syncing — entity relationships may not be complete. Lag: {lagMs}ms."
- If `partialGraph` is true and lag is null or ≤ 5000ms, show a subtle amber notice: "Knowledge graph is syncing..."
- If nothing is wrong, render nothing (empty).

**CSS:** Use `--accent-warning` for amber, `--accent-danger` for red. Banner sits at the top of its containing element with `position: relative` (not fixed). Use `--glass-border` for the left-border style matching existing `.alert` classes in `app.css`. The banner has a left `3px` colored border as per the existing `.alert` pattern.

**No external dependencies.** Pure Svelte 5 `$props()` / `$derived()` component.

---

### 7. `EntityRelationships.svelte`

**Purpose:** Shows one-hop relationships from a selected evidence entity. Clicking a related entity fires an `onSelectEntity` callback to allow navigation.

**Props:**

```typescript
interface Props {
  entityId: string;
  onSelectEntity?: (entityId: string) => void;
  onClose?: () => void;
}
```

**Behavior:**

- On mount: call `getEntityRelationships(entityId)` via `$effect`. Show a spinner (`.spinner` from `app.css`) while loading.
- Display a list of `EntityLink` items. For each: show the `link_type` as a label, the `related_entity.name`, and the `related_entity.lifecycle_state` as a badge.
- Lifecycle state badge colors:
  - `active` → `--provenance-high` (#3fb950)
  - `superseded` → `--provenance-medium` (#d29922)
  - `retracted`, `negated`, `fabricated` → `--provenance-low` (#f85149)
  - `recontextualized` → `--accent-warning`
- Clicking a related entity name calls `onSelectEntity` if provided.
- If zero relationships, show "No relationships found for this entity." in `--text-muted`.
- Error state: "Failed to load relationships." in `--accent-danger`.

**Layout:** A compact panel (not a full-screen view). Width is controlled by the parent. Internally: a scrollable list with 8px padding, items at 10px top/bottom padding, `--glass-border` separator between items.

---

### 8. `EvidenceTimeline.svelte`

**Purpose:** Vertical timeline of lifecycle state transitions for an evidence entity.

**Props:**

```typescript
interface Props {
  entityId: string;
  currentState: EvidenceLifecycleState;
}
```

**Behavior:**

- On mount: call `getEntityLifecycle(entityId)` via `$effect`.
- Show a vertical timeline. Each entry is a `LifecycleTransition` with: formatted date (`transitioned_at`), the `transition_type` as a label (e.g., "Superseded", "Negated"), and the `transition_reason` text.
- If no transitions: show "No lifecycle changes recorded." — this means the entity has always been `active`.
- Show the current state at the top as a static header badge using the same color mapping as `EntityRelationships.svelte`.
- Timeline dots: 8px circles using the lifecycle badge color for each transition type.

**CSS:** Vertical timeline via a left-border `2px solid --glass-border` on the container, with items offset by 16px left padding. Each dot is `position: absolute; left: -5px`.

---

### 9. `EvidencePanel.svelte`

**Purpose:** The main evidence surface inside a workspace. Shows entities, source documents, and claims linked to the workspace. Selecting an entity opens `EntityRelationships.svelte` and `EvidenceTimeline.svelte` inline.

**Props:**

```typescript
interface Props {
  workspaceId: string;
  /** Optional: if provided, the panel jumps to this entity on mount */
  initialEntityId?: string | null;
}
```

**Internal state:**

```typescript
let graph: WorkspaceGraph | null = $state(null);
let loading = $state(true);
let error: string | null = $state(null);
let selectedEntityId: string | null = $state(null);
let activeTab: 'entities' | 'documents' | 'claims' = $state('entities');
```

**Behavior:**

1. On mount: call `getWorkspaceGraph(workspaceId)`. On success, set `graph`. On error, set `error`.
2. If `graph.meta.partial_graph` is true or `graph.meta.graph_lag_ms > 0`, render `GraphSyncBanner` at the top.
3. Three-tab sub-navigation: "Entities ({count})", "Documents ({count})", "Claims (coming soon)".
4. **Entities tab:**
   - List of `graph.entities` sorted by `created_at` descending.
   - Each row: entity name, lifecycle state badge, `created_at` relative time.
   - Clicking a row sets `selectedEntityId`. The detail panel (right side or below on mobile) shows `EntityRelationships` stacked above `EvidenceTimeline` for that entity.
   - If `selectedEntityId` is set, show a back button ("Back to list").
5. **Documents tab:**
   - List of `graph.source_documents`.
   - Each row: document title (linked to URL in a new tab), publisher, `published_at` date.
6. Empty state for each tab: "No {entities|documents} in this workspace yet."

**SSE subscription:**

```typescript
$effect(() => {
  const unsubscribe = subscribeToGraphEvents(workspaceId, {
    onEvidenceAdded: () => {
      // Reload the workspace graph
      getWorkspaceGraph(workspaceId).then(g => { graph = g; }).catch(() => {});
    },
    onEvidenceStateChanged: (evt) => {
      if (!graph) return;
      graph = {
        ...graph,
        entities: graph.entities.map(e =>
          e.entity_id === evt.entity_id ? { ...e, lifecycle_state: evt.to } : e
        ),
      };
    },
    onGraphSync: (evt) => {
      if (!graph) return;
      graph = {
        ...graph,
        meta: { ...graph.meta, graph_lag_ms: evt.lag_ms, partial_graph: evt.pending_events > 0 },
      };
    },
  });
  return unsubscribe;
});
```

**Layout:** Full height flex column. Top: `GraphSyncBanner` (conditionally). Below: tab bar (same `.rw-pill` style as ResearchWorkspace). Below: scrollable list or detail panel.

---

### 10. `TheoryManager.svelte`

**Purpose:** Create, edit, and compare working theories for a workspace. Link evidence to theories with qualification badges.

**Props:**

```typescript
interface Props {
  workspaceId: string;
  /** Available entities from the workspace graph for linking */
  entities: EvidenceEntity[];
}
```

**Internal state:**

```typescript
let theories: WorkingTheory[] = $state([]);
let loading = $state(true);
let error: string | null = $state(null);
let selectedTheoryId: string | null = $state(null);
let showCreateForm = $state(false);
let createInput: CreateTheoryInput = $state({ theory_text: '', status: 'active' });
let isCreating = $state(false);
```

**Behavior:**

1. On mount: call `getWorkspaceTheories(workspaceId)`. Set `theories`.
2. **Theory list view** (when `selectedTheoryId` is null and `showCreateForm` is false):
   - Each theory card shows:
     - Theory text (truncated to 3 lines with `text-overflow: ellipsis`)
     - Status badge: "active" → `--accent-primary`, "confirmed" → `--provenance-high`, "abandoned" → `--text-muted`
     - Evidence count: "{N} supporting / {N} weakening / {N} inconclusive" computed from `theory.evidence_links`
     - Relative `created_at` timestamp
   - Clicking a card sets `selectedTheoryId`.
   - "New Theory" button at the top sets `showCreateForm = true`.
3. **Create form** (when `showCreateForm` is true):
   - Textarea for `theory_text`, status select dropdown.
   - "Create" button calls `createTheory(workspaceId, createInput)`. On success, prepend to `theories`, reset form, hide form.
   - "Cancel" button hides the form.
4. **Theory detail view** (when `selectedTheoryId` is set):
   - Full theory text.
   - Status select (inline edit) — calls `updateTheory` on change.
   - "Evidence" section: list of `theory.evidence_links` with qualification badges.
     - "supports" badge: green (`--provenance-high`)
     - "weakens" badge: red (`--provenance-low`)
     - "inconclusive" badge: amber (`--accent-warning`)
   - "Link Evidence" sub-form: dropdown of workspace entities not already linked, qualification select, "Link" button → calls `linkEvidence`.
   - "Unlink" button on each evidence item → calls `unlinkEvidence`.
   - "Related Theories" section: list of `theory.relationships` with relationship type badge.
     - "mutually exclusive" → `--accent-danger` tint
     - "overlaps" → `--accent-primary` tint
     - "subsumes" → `--accent-warning` tint
   - "Delete Theory" button at the bottom (behind a confirm step) → calls `deleteTheory`.
   - Back button to list view.
5. **SSE subscription:** Listen for `theory-updated` events and reload `getWorkspaceTheories` on any change. Do not re-fetch on `theory-updated` events caused by the current user's own writes (they already update local state).

**CSS patterns:**
- Theory cards: `background: var(--bg-secondary); border: 1px solid var(--glass-border); border-radius: var(--border-radius); padding: 14px 16px;` with `:hover { border-color: var(--glass-border-hover); }`.
- Qualification badges: inline-flex, `border-radius: 4px`, 2px 8px padding, `font-size: 0.68rem`, `font-weight: 600`, `text-transform: uppercase`.
- Status badges: same sizing but use `--bg-tertiary` background.

---

### 11. Modifications to `ResearchWorkspace.svelte`

The existing `ResearchWorkspace.svelte` is the research chat UI. When this component is rendered inside a workspace context (i.e., `workspaceId` is provided), add:

1. **New prop:**

```typescript
interface Props {
  mode: ResearchMode;
  onModeChange: (mode: ResearchMode) => void;
  onPromoteToWorkspace?: (data: { query: string; sources: Array<{ url: string; title: string }> }) => void;
  /** When set, KG panels are enabled for this workspace */
  workspaceId?: string | null;
}
```

2. **Evidence tab in the top bar:** When `workspaceId` is provided, add a mode tab to the existing `.rw-topbar-modes` strip: "Evidence". This tab does not use the `ResearchMode` enum — it is a separate UI mode local to this component.

```typescript
type LocalTab = 'research' | 'evidence' | 'theories';
let localTab: LocalTab = $state('research');
```

When `localTab === 'research'`, render the existing chat UI. When `localTab === 'evidence'`, render `<EvidencePanel {workspaceId} />`. When `localTab === 'theories'`, render `<TheoryManager {workspaceId} entities={graphEntities} />`.

3. **Graph entities for TheoryManager:** Load `getWorkspaceGraph(workspaceId)` in a `$effect` and store entities in `let graphEntities: EvidenceEntity[] = $state([])`. Pass to `TheoryManager`.

4. **Tab styling:** The "Evidence" and "Theories" tabs use the same `.rw-pill` class as the existing mode pills. When active, use a fixed `--pill-accent: var(--accent-success)` and `--pill-bg: rgba(95, 191, 139, 0.12)` to visually distinguish KG tabs from research mode tabs.

5. **GraphSyncBanner** at the workspace level: when `localTab === 'research'` and `workspaceId` is set, show `GraphSyncBanner` below the topbar if the graph meta indicates partial or degraded state.

---

### 12. Modifications to `Sidebar.svelte`

When the sidebar is showing the "Casefiles" (`library`) or `workspace_detail` view, the sidebar nav section can show per-workspace KG counts. This is an optional enhancement that requires the parent to pass counts down.

**New props** (all optional — sidebar continues to work without them):

```typescript
interface Props {
  // ... existing props unchanged ...
  /** KG entity count for the selected workspace; null if graph not loaded */
  kgEntityCount?: number | null;
  /** Theory count for the selected workspace; null if not loaded */
  kgTheoryCount?: number | null;
}
```

**Usage:** When both `kgEntityCount` and `kgTheoryCount` are non-null and the view is `library` or `workspace_detail`, render a small KG stats line below the workspace name in the nav section:

```svelte
{#if kgEntityCount !== null && kgTheoryCount !== null}
  <div class="kg-stats">
    <span class="kg-stat">{kgEntityCount} entities</span>
    <span class="kg-sep">·</span>
    <span class="kg-stat">{kgTheoryCount} theories</span>
  </div>
{/if}
```

CSS for the stats line:

```css
.kg-stats {
  display: flex;
  align-items: center;
  gap: 4px;
  padding: 2px 12px 6px;
}

.kg-stat {
  font-size: 0.68rem;
  color: var(--text-muted);
}

.kg-sep {
  font-size: 0.65rem;
  color: var(--text-muted);
  opacity: 0.5;
}
```

The parent component (`App.svelte`) is responsible for loading these counts via `getWorkspaceGraph(selectedWorkspaceId)` and passing them into `Sidebar`.

---

### 13. CSS Variables / Design Token Rules

All new components must exclusively use CSS variables from `app.css`. No hardcoded hex values except where the design system has none (e.g., rgba transparency overlays may use numeric values).

**Required variables in use:**

| Purpose | Variable |
|---|---|
| Background levels | `--bg-primary`, `--bg-secondary`, `--bg-tertiary`, `--bg-hover` |
| Borders | `--glass-border`, `--glass-border-hover` |
| Text | `--text-primary`, `--text-secondary`, `--text-tertiary`, `--text-muted` |
| Accent | `--accent-primary`, `--accent-success`, `--accent-warning`, `--accent-danger` |
| Provenance/state | `--provenance-high`, `--provenance-medium`, `--provenance-low` |
| Typography | `--font-sans`, `--font-serif`, `--font-mono` |
| Spacing | `--spacing-xs`, `--spacing-sm`, `--spacing-md`, `--spacing-lg` |
| Radius | `--border-radius`, `--border-radius-sm`, `--border-radius-lg` |
| Transitions | `--transition-fast`, `--transition-normal` |

**New lifecycle state colors** (add to `:root` in `app.css`):

```css
/* Evidence lifecycle state colors */
--lifecycle-active: var(--provenance-high);
--lifecycle-superseded: var(--provenance-medium);
--lifecycle-retracted: var(--provenance-low);
--lifecycle-negated: var(--provenance-low);
--lifecycle-fabricated: var(--provenance-low);
--lifecycle-recontextualized: var(--accent-warning);
```

**Theory qualification colors** (also in `app.css`):

```css
/* Theory qualification */
--qualification-supports: var(--provenance-high);
--qualification-weakens: var(--provenance-low);
--qualification-inconclusive: var(--accent-warning);
```

Adding these to `app.css` means any future component can reference them without repeating the mapping.

---

### 14. Svelte 5 Patterns

All new components must use Svelte 5 runes syntax — no Svelte 4 `export let`, `$:`, or `onMount` (except where `onMount` is the correct Svelte API; `onMount` is still valid in Svelte 5 for one-time initialization side effects). The existing codebase already uses Svelte 5 consistently.

Required patterns:

- Props: `let { propA, propB }: Props = $props();`
- Reactive state: `let x = $state(...)` / `let y = $derived(...)` / `$effect(() => { ... })`
- Component imports: named imports from relative paths
- Scoped `<style>` blocks — no global selectors except via `:global()`
- No Svelte stores for component-local state — use `$state`

---

## Type Definitions

See Section 1 above. All types live in `crates/desktop/ui/src/lib/types/kg.ts`.

## Example Usage

```svelte
<!-- In a workspace detail view -->
<script lang="ts">
  import EvidencePanel from '$lib/components/EvidencePanel.svelte';
  import TheoryManager from '$lib/components/TheoryManager.svelte';
  import { getWorkspaceGraph } from '$lib/api';
  import type { EvidenceEntity } from '$lib/types/kg';

  let { workspaceId }: { workspaceId: string } = $props();

  let entities: EvidenceEntity[] = $state([]);

  $effect(() => {
    getWorkspaceGraph(workspaceId).then(g => {
      entities = g.entities;
    }).catch(() => {});
  });
</script>

<EvidencePanel {workspaceId} />
<TheoryManager {workspaceId} {entities} />
```

---

## Acceptance Criteria

- [ ] `crates/desktop/ui/src/lib/types/kg.ts` exists with all types specified in Section 1
- [ ] `Transport` interface in `mod.ts` includes all 14 new KG methods
- [ ] `createHttpTransport` in `http.ts` implements all 14 new KG methods with the correct HTTP verbs and endpoint paths matching the query router design doc
- [ ] `createTauriTransport` in `tauri.ts` implements all 14 KG methods (delegation pattern or explicit HTTP pass-through)
- [ ] `api.ts` exports all KG functions as top-level async functions
- [ ] `api.ts` exports `subscribeToGraphEvents` with SSE subscription and Tauri no-op fallback
- [ ] `GraphSyncBanner.svelte` renders nothing when graph is healthy, amber when `partial_graph`, red when `degraded`
- [ ] `EntityRelationships.svelte` loads and displays one-hop relationships with correct lifecycle state badge colors
- [ ] `EvidenceTimeline.svelte` displays a vertical timeline of `LifecycleTransition` records
- [ ] `EvidencePanel.svelte` has three tabs (Entities / Documents / Claims placeholder), shows `GraphSyncBanner` when appropriate, subscribes to SSE events via `subscribeToGraphEvents`, and cleans up the subscription in the `$effect` return
- [ ] `TheoryManager.svelte` supports create, update, delete, link evidence, unlink evidence, link theory relationship
- [ ] `ResearchWorkspace.svelte` gains the `workspaceId` prop and "Evidence" / "Theories" local tabs when it is set
- [ ] `Sidebar.svelte` accepts `kgEntityCount` and `kgTheoryCount` optional props and renders the stats line
- [ ] `app.css` gains `--lifecycle-*` and `--qualification-*` CSS variables in `:root`
- [ ] All new components use Svelte 5 runes syntax (`$props`, `$state`, `$derived`, `$effect`)
- [ ] All new components use only CSS variables from `app.css` (no hardcoded colors for semantic values)
- [ ] `vite build` (or `npm run build` in `crates/desktop/ui`) passes without TypeScript errors
- [ ] No existing tests broken

## Dependencies

- **Blocks this depends on:**
  - Block 4: Query Router — provides `GET /api/graph/workspace/{id}`, `GET /api/graph/entity/{id}`, `GET /api/graph/entity/{id}/relationships`, `GET /api/graph/entity/{id}/lifecycle`, `GET /api/graph/events`, `GET /api/research/{workspace_id}/theories`, `GET /api/research/{workspace_id}/questions`
  - Block 6: Research Write API — provides `POST/PATCH/DELETE /api/research/{workspace_id}/theories/*`, `POST /api/research/{workspace_id}/questions`, `POST /api/research/{workspace_id}/theories/{id}/evidence`, etc.
- **Blocks this does not depend on:** Blocks 1 (TypeDB client), 2 (CDC pipeline), 3 (schema), 5 (extraction) — those are backend concerns invisible to the frontend
- **npm packages needed:** None — uses browser-native `EventSource` for SSE; no new npm dependencies required
- **Build tooling:** Vite + SvelteKit as already configured; no changes to `vite.config.ts` needed
