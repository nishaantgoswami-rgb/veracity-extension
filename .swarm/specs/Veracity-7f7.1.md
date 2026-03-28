# Investigation API Client: TypeScript Types + API Client + SSE Handler

## Bead: Veracity-7f7.1

## Goal
Create TypeScript types mirroring the Python investigation engine models, an API client for the `/investigate` endpoints, and an SSE event handler that parses progress events and dispatches to callbacks. This is the data layer that the UI components will consume.

## Files to Create
- `crates/desktop/ui/src/lib/types/investigation.ts` — investigation types
- `crates/desktop/ui/src/lib/api/investigation.ts` — API client + SSE handler

## Files to Modify
- `crates/desktop/ui/src/lib/types.ts` — re-export investigation types (or add to existing)

## Requirements

### 1. Investigation Types (`crates/desktop/ui/src/lib/types/investigation.ts`)

```typescript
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

/** Investigation phase */
export type InvestigationPhase =
  | 'decompose'
  | 'search'
  | 'extract'
  | 'analyze'
  | 'synthesize'
  | 'complete';

/** Source type classification */
export type SourceType =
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
  source_type: SourceType;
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

// ── Request/Response Types ──

export interface InvestigateRequest {
  query: string;
  depth: InvestigationDepth;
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

// ── SSE Event Types ──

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
  | 'error';

export interface SSEProgressEvent {
  event: SSEEventType;
  data: Record<string, unknown>;
}

// ── Depth Display Config ──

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
```

### 2. API Client + SSE Handler (`crates/desktop/ui/src/lib/api/investigation.ts`)

```typescript
import { getTransport } from '../api';
import { getAccessToken } from '../stores/auth';
import type {
  InvestigateRequest,
  InvestigateResponse,
  InvestigationResult,
  SSEEventType,
} from '../types/investigation';

const API_BASE = '/api';  // proxied by Rust API

/**
 * Start a new investigation.
 * Returns the investigation ID for streaming progress.
 */
export async function startInvestigation(
  request: InvestigateRequest
): Promise<InvestigateResponse> {
  const token = getAccessToken();
  const resp = await fetch(`${API_BASE}/investigate`, {
    method: 'POST',
    headers: {
      'Content-Type': 'application/json',
      ...(token ? { Authorization: `Bearer ${token}` } : {}),
    },
    body: JSON.stringify(request),
  });

  if (!resp.ok) {
    const error = await resp.text();
    throw new Error(`Failed to start investigation: ${error}`);
  }

  return resp.json();
}

/**
 * Get a completed investigation result.
 */
export async function getInvestigation(
  investigationId: string
): Promise<InvestigationResult> {
  const token = getAccessToken();
  const resp = await fetch(`${API_BASE}/investigate/${investigationId}`, {
    headers: {
      ...(token ? { Authorization: `Bearer ${token}` } : {}),
    },
  });

  if (!resp.ok) {
    throw new Error(`Failed to get investigation: ${resp.statusText}`);
  }

  return resp.json();
}

/**
 * Callbacks for SSE investigation progress events.
 */
export interface InvestigationStreamCallbacks {
  onPhaseStart?: (phase: string) => void;
  onToolCall?: (tool: string, input: Record<string, unknown>) => void;
  onSourcesFound?: (count: number, sources: Array<{ url: string; title: string }>) => void;
  onClaimsExtracted?: (count: number, claims: Array<{ text: string }>) => void;
  onAnalysisUpdate?: (data: Record<string, unknown>) => void;
  onComplete?: (result: InvestigationResult) => void;
  onError?: (message: string) => void;
}

/**
 * Stream investigation progress via SSE.
 *
 * Returns an object with:
 * - `abort()`: cancel the stream
 * - `done`: promise that resolves when the stream ends
 */
export function streamInvestigation(
  investigationId: string,
  callbacks: InvestigationStreamCallbacks
): { abort: () => void; done: Promise<void> } {
  const token = getAccessToken();
  const abortController = new AbortController();

  const done = (async () => {
    try {
      const resp = await fetch(
        `${API_BASE}/investigate/${investigationId}/stream`,
        {
          headers: {
            Accept: 'text/event-stream',
            ...(token ? { Authorization: `Bearer ${token}` } : {}),
          },
          signal: abortController.signal,
        }
      );

      if (!resp.ok) {
        callbacks.onError?.(`Stream failed: ${resp.statusText}`);
        return;
      }

      const reader = resp.body?.getReader();
      if (!reader) {
        callbacks.onError?.('No response body');
        return;
      }

      const decoder = new TextDecoder();
      let buffer = '';

      while (true) {
        const { done: readerDone, value } = await reader.read();
        if (readerDone) break;

        buffer += decoder.decode(value, { stream: true });

        // Parse SSE events from buffer
        const lines = buffer.split('\n');
        buffer = lines.pop() ?? ''; // keep incomplete line in buffer

        let currentEvent = '';
        let currentData = '';

        for (const line of lines) {
          if (line.startsWith('event: ')) {
            currentEvent = line.slice(7).trim();
          } else if (line.startsWith('data: ')) {
            currentData = line.slice(6);
          } else if (line === '' && currentEvent) {
            // End of event — dispatch
            try {
              const data = JSON.parse(currentData);
              _dispatchEvent(currentEvent as SSEEventType, data, callbacks);
            } catch {
              // Skip malformed events
            }
            currentEvent = '';
            currentData = '';
          }
        }
      }
    } catch (err) {
      if ((err as Error).name !== 'AbortError') {
        callbacks.onError?.(`Stream error: ${(err as Error).message}`);
      }
    }
  })();

  return {
    abort: () => abortController.abort(),
    done,
  };
}

function _dispatchEvent(
  event: SSEEventType,
  data: Record<string, unknown>,
  callbacks: InvestigationStreamCallbacks
): void {
  switch (event) {
    case 'phase_start':
      callbacks.onPhaseStart?.(data.phase as string);
      break;
    case 'tool_call':
      callbacks.onToolCall?.(
        data.tool as string,
        data.input as Record<string, unknown>
      );
      break;
    case 'sources_found':
      callbacks.onSourcesFound?.(
        data.count as number,
        data.sources as Array<{ url: string; title: string }>
      );
      break;
    case 'claims_extracted':
      callbacks.onClaimsExtracted?.(
        data.count as number,
        data.claims as Array<{ text: string }>
      );
      break;
    case 'analysis_update':
      callbacks.onAnalysisUpdate?.(data);
      break;
    case 'complete':
      callbacks.onComplete?.(data as unknown as InvestigationResult);
      break;
    case 'error':
      callbacks.onError?.(data.message as string);
      break;
  }
}

/**
 * Convenience: start investigation and immediately stream results.
 */
export async function investigate(
  request: InvestigateRequest,
  callbacks: InvestigationStreamCallbacks
): Promise<{ investigationId: string; abort: () => void; done: Promise<void> }> {
  const response = await startInvestigation(request);
  const stream = streamInvestigation(response.investigation_id, callbacks);
  return {
    investigationId: response.investigation_id,
    ...stream,
  };
}
```

### 3. Re-export from Main Types

Add to `crates/desktop/ui/src/lib/types.ts` at the end:
```typescript
// Investigation Engine types (ADR-0014)
export type {
  InvestigationDepth,
  ClaimStatus,
  InvestigationPhase,
  SourceType,
  InvestigationClaim,
  InvestigationSource,
  NarrativeFrame,
  TimelineEvent,
  InvestigationResult,
  InvestigateRequest,
} from './types/investigation';
```

## Acceptance Criteria
- [ ] All TypeScript types mirror the Python models (InvestigationResult, Claim, Source, NarrativeFrame, TimelineEvent)
- [ ] `startInvestigation()` sends POST to `/api/investigate` with auth header
- [ ] `getInvestigation()` fetches completed result by ID
- [ ] `streamInvestigation()` handles SSE parsing with proper event dispatching
- [ ] SSE handler correctly parses: phase_start, tool_call, sources_found, claims_extracted, complete, error
- [ ] `investigate()` convenience function combines start + stream
- [ ] AbortController support for canceling streams
- [ ] Auth token included in all requests
- [ ] Depth configs exported with display labels and colors
- [ ] Types re-exported from main `types.ts`

## Reference
See `crates/desktop/ui/src/lib/api.ts` and `crates/desktop/ui/src/lib/types.ts` for existing patterns.
See `engine/src/orchestrator/types.py` (Veracity-9vp.2) for the Python types to mirror.
See `engine/src/events.py` (Veracity-9vp.3) for the SSE event protocol.
