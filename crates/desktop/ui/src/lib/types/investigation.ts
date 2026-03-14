// ============================================================================
// Investigation Engine Types
// Mirrors: engine/src/orchestrator/types.py and engine/src/models/
// ============================================================================

/** Investigation depth controls how thorough the analysis is */
export type InvestigationDepth = 'quick_check' | 'investigation' | 'deep';

/** Status of a claim based on corroboration structure */
export type ClaimStatus = 'verified' | 'disputed' | 'unverified' | 'opinion';

/** Status of a working theory */
export type TheoryStatus = 'active' | 'refined' | 'abandoned';

/** Investigation phase — progressive model, not a linear pipeline */
export type InvestigationPhase =
  | 'investigating'
  | 'synthesizing'
  | 'complete';

/** Source type classification for investigation sources */
export type InvestigationSourceType =
  | 'government'
  | 'academic'
  | 'news'
  | 'blog'
  | 'social_media'
  | 'press_release'
  | 'legal'
  | 'data_repository'
  | 'primary_document'
  | 'other';

// ── Core Data Types ──

export interface EvidenceChainLink {
  source_url: string;
  source_title: string;
  excerpt: string;
  relationship: 'supports' | 'contradicts' | 'qualifies';
  confidence: number;
}

export interface InvestigationClaim {
  text: string;
  status: ClaimStatus;
  confidence: number;
  evidence_chain: EvidenceChainLink[];
  reasoning?: string;
}

export interface InvestigationSource {
  url: string;
  title: string;
  source_type: InvestigationSourceType;
  credibility_indicators: Record<string, unknown>;
  is_primary?: boolean;
  published_date?: string;
  author?: string;
}

export interface NarrativeFrame {
  label: string;
  emphasis: string[];
  omissions: string[];
  source_urls: string[];
  language_patterns?: string[];
}

export interface TimelineEvent {
  date: string;
  date_precision: 'day' | 'month' | 'year' | 'approximate';
  description: string;
  source_urls: string[];
  conflicting_dates?: Array<{ date: string; source_url: string; note?: string }>;
  confidence: number;
}

export interface TimelineConflict {
  event_description: string;
  dates_reported: Array<{ date: string; source_url: string; source_title?: string }>;
  note?: string;
}

// ── Request/Response Types ─-

export interface InvestigateRequest {
  query: string;
  depth: InvestigationDepth;
  timezone?: string;
  language?: string;
}

export interface InvestigateResponse {
  investigation_id: string;
  status: string;
}

export interface InvestigationResult {
  investigation_id: string;
  query: string;
  summary: string;
  claims: InvestigationClaim[];
  sources: InvestigationSource[];
  narratives: NarrativeFrame[];
  timeline: TimelineEvent[];
  gaps: string[];
  follow_up_questions: string[];
  phase: InvestigationPhase;
  depth: InvestigationDepth;
}

// ── SSE Event Types ─-

export type SSEEventType =
  | 'phase_start'
  | 'phase_complete'
  | 'tool_call'
  | 'tool_result'
  | 'sources_found'
  | 'claims_extracted'
  | 'analysis_update'
  | 'synthesis_complete'
  | 'complete'
  | 'error'
  // v2 investigation events
  | 'query_classified'
  | 'inquiry_planned'
  | 'inquiry_started'
  | 'evidence_found'
  | 'inquiry_complete'
  | 'inquiry_killed'
  | 'evaluation_complete'
  | 'contradiction_detected'
  | 'working_model_updated'
  | 'synthesis_started'
  | 'critique_result';

export interface SSEProgressEvent {
  event: SSEEventType;
  data: Record<string, unknown>;
}

// ── v2 Investigation Callback Types ──

export interface InvestigationV2Callbacks {
  onQueryClassified?: (data: { type: string; strategy: Record<string, unknown> }) => void;
  onInquiryPlanned?: (data: { id: string; question: string; priority: number; hypothesis: string }) => void;
  onInquiryStarted?: (data: { id: string; question: string; agent_id: string }) => void;
  onEvidenceFound?: (data: { id: string; source_url: string; title: string; excerpt: string; loi_id: string }) => void;
  onInquiryComplete?: (data: { id: string; evidence_count: number; claim_count: number; key_findings: string[] }) => void;
  onInquiryKilled?: (data: { id: string; reason: string }) => void;
  onWorkingModelUpdated?: (data: { confidence: number; stability: string; iteration: number; key_claims_count: number }) => void;
  onCritiqueResult?: (data: { passed: boolean; quality: number; issues: string[] }) => void;
}

// ── Depth Display Config ─-

export interface DepthConfig {
  label: string;
  description: string;
  icon: string;
  accent: string;
}

export const DEPTH_CONFIGS: Record<InvestigationDepth, DepthConfig> = {
  quick_check: {
    label: 'Quick Check',
    description: 'Fast factual lookup with 1-2 source passes',
    icon: '\u26A1',
    accent: '#f59e0b',
  },
  investigation: {
    label: 'Investigation',
    description: 'Full analysis with multiple sources and cross-referencing',
    icon: '\uD83D\uDD0D',
    accent: 'var(--accent-primary)',
  },
  deep: {
    label: 'Deep Investigation',
    description: 'Exhaustive analysis with iterative refinement',
    icon: '\uD83E\uDDEC',
    accent: '#a78bfa',
  },
};
