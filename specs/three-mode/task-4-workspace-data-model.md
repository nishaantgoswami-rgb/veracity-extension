# Task 4: Workspace Data Model + Persistence

## Overview

Create the Workspace entity that powers Research and Investigation modes. This is a data model + store task -- no backend changes, no new UI views. The workspace store follows the same Svelte 5 `$state` class pattern as the inquiry store.

## Dependencies

- Task 1 (rename to inquiries) must be complete, because the Inquiry type needs the `workspaceId` field.

## Files to Create

### 1. Types file: `crates/desktop/ui/src/lib/types/workspace.ts`

```typescript
// ============================================================================
// Workspace Types for Three-Mode Architecture
// ============================================================================

export type WorkspaceType = 'research' | 'investigation';

export type ClaimVerdict =
  | 'confirmed'
  | 'refuted'
  | 'contested'
  | 'unverifiable'
  | 'pending';

export type ModelStability = 'shifting' | 'stabilizing' | 'stable';

export type ResearcherEngineStatus = 'active' | 'paused' | 'complete';

export type ConnectionType = 'supports' | 'contradicts' | 'related';

// ── Knowledge Graph entities ──

export interface Claim {
  id: string;
  text: string;
  verdict: ClaimVerdict;
  confidence: number;       // 0-1
  evidenceIds: string[];     // Evidence IDs that reference this claim
  createdAt: number;
  updatedAt: number;
}

export interface Evidence {
  id: string;
  text: string;
  sourceId: string;          // Source this evidence came from
  supports: string[];        // Claim IDs this evidence supports
  refutes: string[];         // Claim IDs this evidence refutes
  confidence: number;        // 0-1, how reliable this evidence is
  createdAt: number;
}

export interface Source {
  id: string;
  url: string;
  title: string;
  domain: string;
  reliability: number;       // 0-1, built over time via cross-referencing
  fetchedAt: number;
  snippet?: string;          // Brief excerpt from the source
}

export interface Connection {
  id: string;
  fromClaimId: string;
  toClaimId: string;
  type: ConnectionType;
  strength: number;          // 0-1, how strong the connection is
}

// ── Knowledge Graph aggregate ──

export interface KnowledgeGraph {
  claims: Claim[];
  evidence: Evidence[];
  sources: Source[];
  connections: Connection[];
}

// ── Working Model ──

export interface WorkingModel {
  summary: string;           // Current understanding in plain text
  confidence: number;        // 0-1, overall confidence
  stability: ModelStability;
  gaps: string[];            // Known gaps that need research
  lastUpdated: number;
}

// ── Workspace ──

export interface Workspace {
  id: string;
  title: string;
  focus: string;             // The core question/topic
  type: WorkspaceType;
  createdAt: number;
  updatedAt: number;
  inquiryIds: string[];      // Associated inquiry sessions

  knowledgeGraph: KnowledgeGraph;
  workingModel: WorkingModel;

  // Investigation-specific
  researcherEngineStatus?: ResearcherEngineStatus;

  // Metadata
  tags?: string[];
}

// ── Factory functions ──

export function createEmptyKnowledgeGraph(): KnowledgeGraph {
  return {
    claims: [],
    evidence: [],
    sources: [],
    connections: [],
  };
}

export function createEmptyWorkingModel(): WorkingModel {
  return {
    summary: '',
    confidence: 0,
    stability: 'shifting',
    gaps: [],
    lastUpdated: Date.now(),
  };
}

export function createWorkspace(
  title: string,
  focus: string,
  type: WorkspaceType,
  initialInquiryId?: string,
): Workspace {
  return {
    id: `ws_${Date.now()}_${Math.random().toString(36).slice(2, 6)}`,
    title,
    focus,
    type,
    createdAt: Date.now(),
    updatedAt: Date.now(),
    inquiryIds: initialInquiryId ? [initialInquiryId] : [],
    knowledgeGraph: createEmptyKnowledgeGraph(),
    workingModel: createEmptyWorkingModel(),
    researcherEngineStatus: type === 'investigation' ? 'active' : undefined,
  };
}
```

### 2. Store file: `crates/desktop/ui/src/lib/stores/workspaces.svelte.ts`

```typescript
import type {
  Workspace,
  WorkspaceType,
  KnowledgeGraph,
  WorkingModel,
  Claim,
  Evidence,
  Source,
  Connection,
} from '../types/workspace';
import { createWorkspace, createEmptyKnowledgeGraph, createEmptyWorkingModel } from '../types/workspace';

const STORAGE_KEY = 'veracity_workspaces';
const MAX_WORKSPACES = 50;

function loadFromStorage(): Workspace[] {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    return raw ? JSON.parse(raw) : [];
  } catch {
    return [];
  }
}

function persistToStorage(items: Workspace[]) {
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(items));
  } catch {
    try {
      // If storage is full, prune old completed investigations
      const pruned = items
        .filter(w => w.researcherEngineStatus !== 'complete')
        .slice(0, Math.floor(items.length / 2));
      localStorage.setItem(STORAGE_KEY, JSON.stringify(pruned));
    } catch { /* give up */ }
  }
}

class WorkspaceStore {
  workspaces = $state<Workspace[]>(loadFromStorage());

  private mutate(fn: (workspaces: Workspace[]) => Workspace[]) {
    this.workspaces = fn(this.workspaces);
    persistToStorage(this.workspaces);
  }

  // ── CRUD ──

  create(title: string, focus: string, type: WorkspaceType, initialInquiryId?: string): string {
    const ws = createWorkspace(title, focus, type, initialInquiryId);
    this.mutate(workspaces => [ws, ...workspaces].slice(0, MAX_WORKSPACES));
    return ws.id;
  }

  get(id: string): Workspace | undefined {
    return this.workspaces.find(w => w.id === id);
  }

  update(id: string, patch: Partial<Omit<Workspace, 'id' | 'createdAt'>>) {
    this.mutate(workspaces => workspaces.map(w =>
      w.id === id ? { ...w, ...patch, updatedAt: Date.now() } : w
    ));
  }

  delete(id: string) {
    this.mutate(workspaces => workspaces.filter(w => w.id !== id));
  }

  // ── Inquiry association ──

  addInquiry(workspaceId: string, inquiryId: string) {
    this.mutate(workspaces => workspaces.map(w => {
      if (w.id !== workspaceId) return w;
      if (w.inquiryIds.includes(inquiryId)) return w;
      return { ...w, inquiryIds: [...w.inquiryIds, inquiryId], updatedAt: Date.now() };
    }));
  }

  removeInquiry(workspaceId: string, inquiryId: string) {
    this.mutate(workspaces => workspaces.map(w => {
      if (w.id !== workspaceId) return w;
      return { ...w, inquiryIds: w.inquiryIds.filter(id => id !== inquiryId), updatedAt: Date.now() };
    }));
  }

  // ── Knowledge Graph mutations ──

  addClaim(workspaceId: string, claim: Claim) {
    this.mutate(workspaces => workspaces.map(w => {
      if (w.id !== workspaceId) return w;
      return {
        ...w,
        updatedAt: Date.now(),
        knowledgeGraph: {
          ...w.knowledgeGraph,
          claims: [...w.knowledgeGraph.claims, claim],
        },
      };
    }));
  }

  updateClaim(workspaceId: string, claimId: string, patch: Partial<Claim>) {
    this.mutate(workspaces => workspaces.map(w => {
      if (w.id !== workspaceId) return w;
      return {
        ...w,
        updatedAt: Date.now(),
        knowledgeGraph: {
          ...w.knowledgeGraph,
          claims: w.knowledgeGraph.claims.map(c =>
            c.id === claimId ? { ...c, ...patch, updatedAt: Date.now() } : c
          ),
        },
      };
    }));
  }

  addEvidence(workspaceId: string, evidence: Evidence) {
    this.mutate(workspaces => workspaces.map(w => {
      if (w.id !== workspaceId) return w;
      return {
        ...w,
        updatedAt: Date.now(),
        knowledgeGraph: {
          ...w.knowledgeGraph,
          evidence: [...w.knowledgeGraph.evidence, evidence],
        },
      };
    }));
  }

  addSource(workspaceId: string, source: Source) {
    this.mutate(workspaces => workspaces.map(w => {
      if (w.id !== workspaceId) return w;
      // Deduplicate by URL
      if (w.knowledgeGraph.sources.some(s => s.url === source.url)) return w;
      return {
        ...w,
        updatedAt: Date.now(),
        knowledgeGraph: {
          ...w.knowledgeGraph,
          sources: [...w.knowledgeGraph.sources, source],
        },
      };
    }));
  }

  addConnection(workspaceId: string, connection: Connection) {
    this.mutate(workspaces => workspaces.map(w => {
      if (w.id !== workspaceId) return w;
      return {
        ...w,
        updatedAt: Date.now(),
        knowledgeGraph: {
          ...w.knowledgeGraph,
          connections: [...w.knowledgeGraph.connections, connection],
        },
      };
    }));
  }

  // ── Working Model ──

  updateWorkingModel(workspaceId: string, model: Partial<WorkingModel>) {
    this.mutate(workspaces => workspaces.map(w => {
      if (w.id !== workspaceId) return w;
      return {
        ...w,
        updatedAt: Date.now(),
        workingModel: { ...w.workingModel, ...model, lastUpdated: Date.now() },
      };
    }));
  }

  // ── Bulk KG update (used by research pipeline response) ──

  updateKnowledgeGraph(workspaceId: string, kg: Partial<KnowledgeGraph>) {
    this.mutate(workspaces => workspaces.map(w => {
      if (w.id !== workspaceId) return w;
      const merged: KnowledgeGraph = {
        claims: kg.claims ? [...w.knowledgeGraph.claims, ...kg.claims] : w.knowledgeGraph.claims,
        evidence: kg.evidence ? [...w.knowledgeGraph.evidence, ...kg.evidence] : w.knowledgeGraph.evidence,
        sources: kg.sources ? deduplicateSources([...w.knowledgeGraph.sources, ...kg.sources]) : w.knowledgeGraph.sources,
        connections: kg.connections ? [...w.knowledgeGraph.connections, ...kg.connections] : w.knowledgeGraph.connections,
      };
      return { ...w, knowledgeGraph: merged, updatedAt: Date.now() };
    }));
  }

  // ── Investigation engine status ──

  setEngineStatus(workspaceId: string, status: 'active' | 'paused' | 'complete') {
    this.update(workspaceId, { researcherEngineStatus: status });
  }

  // ── Derived getters ──

  getByType(type: WorkspaceType): Workspace[] {
    return this.workspaces.filter(w => w.type === type);
  }

  getForInquiry(inquiryId: string): Workspace | undefined {
    return this.workspaces.find(w => w.inquiryIds.includes(inquiryId));
  }

  clear() {
    this.workspaces = [];
    persistToStorage([]);
  }
}

function deduplicateSources(sources: Source[]): Source[] {
  const seen = new Map<string, Source>();
  for (const s of sources) {
    const existing = seen.get(s.url);
    if (!existing || s.reliability > existing.reliability) {
      seen.set(s.url, s);
    }
  }
  return [...seen.values()];
}

export const workspaceStore = new WorkspaceStore();
```

## Relationship with Inquiry Store

The `Inquiry` type (from task 1) has a `workspaceId: string | null` field. The `Workspace` type has an `inquiryIds: string[]` field. This is a bidirectional relationship:

- `inquiry.workspaceId` -> quick lookup: "which workspace does this inquiry belong to?"
- `workspace.inquiryIds` -> list: "which inquiries feed into this workspace?"

When linking an inquiry to a workspace, BOTH sides must be updated:
1. `inquiryStore.setWorkspaceId(inquiryId, workspaceId)`
2. `workspaceStore.addInquiry(workspaceId, inquiryId)`

This bidirectional update will be handled by the escalation flow (task 7), not by the store itself.

## Relationship with Existing types.ts

The file `crates/desktop/ui/src/lib/types.ts` already has a `Workspace` interface for the existing workspace feature (used by `ResearchWorkspace.svelte`). The new `Workspace` type in `types/workspace.ts` is **different** -- it is the three-mode workspace with knowledge graph support. To avoid naming conflicts:

- The new type lives at `types/workspace.ts` (NOT in `types.ts`)
- Import as `import type { Workspace } from '../types/workspace'` (specific path)
- The old `Workspace` in `types.ts` is for the legacy research workspace feature
- If needed, the old type can be renamed to `LegacyWorkspace` or aliased on import

## localStorage Size Considerations

Knowledge graphs can grow large. Mitigation strategies:

1. **Pruning on persist**: Only store the most recent N claims/evidence if the graph exceeds a threshold
2. **Lazy loading**: For large workspaces, store KG summaries and load full data on demand
3. **Compression**: Consider compressing the JSON string before storing (LZ-string library)

For now, the simple approach (store everything in localStorage) is fine. The `MAX_WORKSPACES = 50` limit and the pruning in `persistToStorage` provide basic protection. If storage limits become an issue, migration to IndexedDB can be a follow-up task.

## Important Notes

- Use the exact same `$state` class pattern as `inquiries.svelte.ts` (the `mutate()` pattern).
- All ID generation follows the existing pattern: `ws_${Date.now()}_${random}`.
- The `createWorkspace` factory function sets `researcherEngineStatus` to `'active'` only for investigation type workspaces.
- The `WorkingModel.summary` field stores the current synthesized understanding in plain text -- it is what gets shown to the user as "here's what we know so far".
- Evidence stores both `supports` and `refutes` arrays to enable explicit modeling of contradictory evidence.

## Acceptance Criteria

1. `WorkspaceStore` class exists at `crates/desktop/ui/src/lib/stores/workspaces.svelte.ts`
2. All workspace types are exported from `crates/desktop/ui/src/lib/types/workspace.ts`
3. Store follows the Svelte 5 `$state` class pattern with `mutate()` helper
4. CRUD methods work: `create`, `get`, `update`, `delete`
5. Inquiry association methods work: `addInquiry`, `removeInquiry`
6. Knowledge graph mutation methods work: `addClaim`, `updateClaim`, `addEvidence`, `addSource`, `addConnection`
7. Bulk `updateKnowledgeGraph` merges new data with existing KG (deduplicates sources by URL)
8. Working model can be updated via `updateWorkingModel`
9. Engine status can be set via `setEngineStatus`
10. Data persists to localStorage under key `veracity_workspaces`
11. `getByType()` correctly filters workspaces by type
12. `getForInquiry()` finds workspace associated with an inquiry
13. No naming conflicts with the existing `Workspace` type in `types.ts`
14. Build passes
