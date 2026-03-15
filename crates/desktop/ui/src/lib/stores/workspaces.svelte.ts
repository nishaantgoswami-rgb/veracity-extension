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
import { createWorkspace } from '../types/workspace';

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
