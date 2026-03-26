// Types for Research Focus and Knowledge Graph
// Matches the Postgres schema from Phase 1 (8zj3.1, 8zj3.2)

export type FocusType = 'research' | 'investigation';
export type FocusStatus = 'active' | 'archived';
export type EngineStatus = 'active' | 'paused' | 'complete' | null;
export type KgNodeType = 'entity' | 'concept' | 'claim' | 'source' | 'event';
export type ConfidenceLevel = 'low' | 'medium' | 'high' | 'very_high';
export type ProvenanceType = 'inquiry' | 'engine' | 'user';

export interface Focus {
  id: string;
  user_id: string;
  type: FocusType;
  title: string;
  focus_statement: string | null;
  status: FocusStatus;
  engine_status: EngineStatus;
  created_at: string;  // ISO 8601
  updated_at: string;  // ISO 8601
  inquiry_ids?: string[];  // populated from inquiry_focus_links
}

export interface KgNode {
  id: string;
  focus_id: string;
  label: string;
  node_type: KgNodeType;
  display_name: string | null;
  confidence_score: number;      // 0.0 - 1.0
  confidence_level: ConfidenceLevel;
  provenance_type: ProvenanceType;
  provenance_id: string | null;
  metadata: Record<string, unknown>;
  created_at: string;
  updated_at: string;
}

export interface KgEdge {
  id: string;
  focus_id: string;
  from_node_id: string;
  to_node_id: string;
  relationship_type: string;  // 'supports' | 'contradicts' | 'relates' | custom
  label: string | null;
  confidence_score: number;
  provenance_type: ProvenanceType;
  provenance_id: string | null;
  created_at: string;
}

export type HypothesisStatus = 'active' | 'confirmed' | 'refuted' | 'abandoned';
export type EvidenceRelation = 'supports' | 'contradicts' | 'neutral';

export interface HypothesisEvidence {
  node_id: string;
  relation: EvidenceRelation;
  linked_at: string;  // ISO 8601
}

export interface Hypothesis {
  id: string;
  focus_id: string;
  statement: string;
  status: HypothesisStatus;
  confidence: number;  // 0.0 - 1.0, computed from evidence balance
  evidence: HypothesisEvidence[];
  created_at: string;
  updated_at: string;
}

export type EngineActivityType = 'synthesis' | 'gap_analysis' | 'confidence_update' | 'hypothesis_eval';

export interface EngineActivity {
  id: string;
  focus_id: string;
  activity_type: EngineActivityType;
  description: string;
  created_at: string;  // ISO 8601
  related_node_ids: string[];
}
