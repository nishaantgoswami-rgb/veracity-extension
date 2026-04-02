import { getAccessToken } from '../stores/auth';
import type {
  InvestigateRequest,
  InvestigateResponse,
  InvestigationResult,
  SSEEventType,
} from '../types/investigation';

const API_BASE = '/api'; // proxied by Rust API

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
  // v2 events
  onQueryClassified?: (data: { type: string; strategy: Record<string, unknown> }) => void;
  onInquiryPlanned?: (data: { id: string; question: string; priority: number; hypothesis: string }) => void;
  onInquiryStarted?: (data: { id: string; question: string; agent_id: string }) => void;
  onEvidenceFound?: (data: { id: string; source_url: string; title: string; excerpt: string; loi_id: string }) => void;
  onInquiryComplete?: (data: { id: string; evidence_count: number; claim_count: number; key_findings: string[] }) => void;
  onInquiryKilled?: (data: { id: string; reason: string }) => void;
  onWorkingModelUpdated?: (data: { confidence: number; stability: string; iteration: number; key_claims_count: number }) => void;
  onCritiqueResult?: (data: { passed: boolean; quality: number; issues: string[] }) => void;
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
    // v2 events
    case 'query_classified':
      callbacks.onQueryClassified?.(data as any);
      break;
    case 'inquiry_planned':
      callbacks.onInquiryPlanned?.(data as any);
      break;
    case 'inquiry_started':
      callbacks.onInquiryStarted?.(data as any);
      break;
    case 'evidence_found':
      callbacks.onEvidenceFound?.(data as any);
      break;
    case 'inquiry_complete':
      callbacks.onInquiryComplete?.(data as any);
      break;
    case 'inquiry_killed':
      callbacks.onInquiryKilled?.(data as any);
      break;
    case 'working_model_updated':
      callbacks.onWorkingModelUpdated?.(data as any);
      break;
    case 'critique_result':
      callbacks.onCritiqueResult?.(data as any);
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
