// ============================================================================
// Focus Types — Server-persisted data model for Research/Investigation focuses
// ============================================================================

export type FocusType = 'research' | 'investigation';

export type FocusStatus = 'active' | 'paused' | 'completed' | 'archived';

export type ConfidenceLevel = 'low' | 'medium' | 'high' | 'very_high';

export type NodeType = 'entity' | 'concept' | 'claim' | 'source' | 'event';

export type ProvenanceType = 'inquiry' | 'engine' | 'user';

export type HypothesisStatus = 'active' | 'confirmed' | 'refuted' | 'abandoned';

export type EngineStatus = 'active' | 'paused' | 'complete';

// ── Core Focus ──

export interface Focus {
  id: string;
  user_id: string;
  type: FocusType;
  title: string;
  focus_statement: string | null;
  status: FocusStatus;
  engine_status: string | null;
  created_at: string;  // ISO 8601 from server
  updated_at: string;
  inquiry_ids?: string[];  // populated by GET /focuses/{id}
}

export interface FocusCreate {
  type: FocusType;
  title: string;
  focus_statement?: string;
}

export interface FocusUpdate {
  title?: string;
  focus_statement?: string;
  status?: FocusStatus;
  engine_status?: string;
}

// ── Knowledge Graph ──

export interface KgNode {
  id: string;
  focus_id: string;
  label: string;
  node_type: NodeType;
  display_name: string | null;
  confidence_score: number;
  confidence_level: ConfidenceLevel;
  provenance_type: ProvenanceType;
  provenance_id: string | null;
  metadata: Record<string, unknown>;
  created_at: string;
  updated_at: string;
  edges?: KgEdge[];  // populated by GET /kg/nodes/{id}
}

export interface KgEdge {
  id: string;
  focus_id: string;
  from_node_id: string;
  to_node_id: string;
  relationship_type: string;
  label: string | null;
  confidence_score: number;
  provenance_type: ProvenanceType;
  provenance_id: string | null;
  created_at: string;
}

export interface KgSubgraph {
  nodes: KgNode[];
  edges: KgEdge[];
}

// ── Investigation-specific ──

export interface Hypothesis {
  id: string;
  focus_id: string;
  statement: string;
  status: HypothesisStatus;
  confidence_score: number;
  reasoning: string | null;
  supporting_node_ids: string[];
  contradicting_node_ids: string[];
  created_at: string;
  updated_at: string;
}

export interface EngineActivity {
  id: string;
  focus_id: string;
  activity_kind: string;
  message: string | null;
  detail: Record<string, unknown> | null;
  node_ids: string[];
  created_at: string;
}
