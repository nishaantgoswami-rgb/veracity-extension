import type { InvestigationDepth, InvestigationPhase, InvestigationResult } from './investigation';

export type ActivityKind = 'search' | 'read' | 'extract' | 'graph' | 'crossref' | 'source' | 'claim' | 'phase' | 'delegate' | 'thinking' | 'classify' | 'plan' | 'evaluate' | 'critique' | 'evidence';

export interface ActivityEntry {
  id: number;
  kind: ActivityKind;
  message: string;
  detail?: string;
  ts: number;
}

export interface QueuedQuery {
  query: string;
  depth: InvestigationDepth;
}

// Discriminated union for inquiry messages
export type InquiryMessage =
  | QueryMessage
  | ProgressMessage
  | ResultMessage
  | ErrorMessage
  | InquiryChatMessage;

export interface QueryMessage {
  kind: 'query';
  id: string;
  query: string;
  depth?: InvestigationDepth; // Optional - depth is for investigations, not inquiry
  ts: number;
}

export interface ProgressMessage {
  kind: 'progress';
  id: string;
  investigationId: string;
  phase: InvestigationPhase;
  sourcesFound: number;
  claimsExtracted: number;
  activities: ActivityEntry[];
  sourcePreviews: Array<{ url: string; title: string }>;
  claimPreviews: Array<{ text: string }>;
}

export interface ResultMessage {
  kind: 'result';
  id: string;
  investigationId: string;
  result: InvestigationResult;
  ts: number;
}

export interface ErrorMessage {
  kind: 'error';
  id: string;
  message: string;
  ts: number;
}

export interface InquiryChatMessage {
  kind: 'chat';
  id: string;
  text: string;
  sources: Array<{ url: string; title: string; snippet?: string }>;
  ts: number;
  isStreaming?: boolean;
}

export interface Inquiry {
  id: string;
  title: string;
  createdAt: number;
  updatedAt: number;
  messages: InquiryMessage[];
  queue: QueuedQuery[];
  activeInvestigationId: string | null;
  workspaceId: string | null;   // DEPRECATED: use focusId
  focusId: string | null;       // NEW: server-persisted focus link
}
