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
