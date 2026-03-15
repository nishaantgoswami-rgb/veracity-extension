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
