import { getAccessToken } from '../stores/auth';

const API_BASE = '/api';

/**
 * Start a researcher engine for an investigation workspace.
 */
export async function startEngine(
  workspaceId: string,
  initialKg?: object,
  initialModel?: object,
  pollInterval: number = 300
): Promise<void> {
  const token = getAccessToken();
  await fetch(`${API_BASE}/investigation/${workspaceId}/start`, {
    method: 'POST',
    headers: {
      'Content-Type': 'application/json',
      ...(token ? { Authorization: `Bearer ${token}` } : {}),
    },
    body: JSON.stringify({
      workspace_id: workspaceId,
      initial_kg: initialKg,
      initial_model: initialModel,
      poll_interval: pollInterval,
    }),
  });
}

/**
 * Pause a running researcher engine.
 */
export async function pauseEngine(workspaceId: string): Promise<void> {
  const token = getAccessToken();
  await fetch(`${API_BASE}/investigation/${workspaceId}/pause`, {
    method: 'POST',
    headers: {
      ...(token ? { Authorization: `Bearer ${token}` } : {}),
    },
  });
}

/**
 * Resume a paused researcher engine.
 */
export async function resumeEngine(workspaceId: string): Promise<void> {
  const token = getAccessToken();
  await fetch(`${API_BASE}/investigation/${workspaceId}/resume`, {
    method: 'POST',
    headers: {
      ...(token ? { Authorization: `Bearer ${token}` } : {}),
    },
  });
}

/**
 * Stop a researcher engine.
 */
export async function stopEngine(workspaceId: string): Promise<void> {
  const token = getAccessToken();
  await fetch(`${API_BASE}/investigation/${workspaceId}/stop`, {
    method: 'POST',
    headers: {
      ...(token ? { Authorization: `Bearer ${token}` } : {}),
    },
  });
}

/**
 * Get the status of a researcher engine.
 */
export async function getEngineStatus(workspaceId: string): Promise<EngineStatus> {
  const token = getAccessToken();
  const resp = await fetch(`${API_BASE}/investigation/${workspaceId}/status`, {
    headers: {
      ...(token ? { Authorization: `Bearer ${token}` } : {}),
    },
  });
  
  if (!resp.ok) {
    throw new Error(`Failed to get engine status: ${resp.statusText}`);
  }
  
  return resp.json();
}

export interface EngineStatus {
  status: 'active' | 'paused' | 'complete' | 'not_running';
  workspace_id: string;
  cycle_count?: number;
  knowledge_graph?: {
    claims: number;
    evidence: number;
    sources: number;
    connections: number;
  };
  working_model?: {
    summary: string;
    confidence: number;
    stability: string;
    gaps: string[];
  };
}

/**
 * Callbacks for SSE researcher engine events.
 */
export interface EngineStreamCallbacks {
  onCycleStart?: (cycle: number) => void;
  onGapsIdentified?: (gaps: Array<{ type: string; claim_text: string; priority: number }>) => void;
  onNoGapsFound?: (message: string) => void;
  onSearchesPlanned?: (count: number) => void;
  onEvidenceGathered?: (data: { evidence_count: number; source_count: number }) => void;
  onEvaluationComplete?: (data: { claims_updated: number; new_connections: number }) => void;
  onGraphUpdated?: (data: { 
    total_claims: number; 
    total_evidence: number; 
    total_sources: number;
    working_model: object;
  }) => void;
  onCycleComplete?: (data: { cycle: number; next_cycle_in: number }) => void;
  onCycleError?: (data: { cycle: number; error: string }) => void;
  onEnginePaused?: () => void;
  onEngineResumed?: () => void;
  onEngineComplete?: () => void;
  onError?: (message: string) => void;
  onHeartbeat?: () => void;
}

/**
 * Stream researcher engine events via SSE.
 *
 * Returns an object with:
 * - `abort()`: cancel the stream
 * - `done`: promise that resolves when the stream ends
 */
export function streamEngine(
  workspaceId: string,
  callbacks: EngineStreamCallbacks
): { abort: () => void; done: Promise<void> } {
  const token = getAccessToken();
  const abortController = new AbortController();

  const done = (async () => {
    try {
      const resp = await fetch(
        `${API_BASE}/investigation/${workspaceId}/stream`,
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
              _dispatchEvent(currentEvent, data, callbacks);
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
  event: string,
  data: Record<string, unknown>,
  callbacks: EngineStreamCallbacks
): void {
  switch (event) {
    case 'cycle_start':
      callbacks.onCycleStart?.(data.cycle as number);
      break;
    case 'gaps_identified':
      callbacks.onGapsIdentified?.(data.gaps as Array<{ type: string; claim_text: string; priority: number }>);
      break;
    case 'no_gaps_found':
      callbacks.onNoGapsFound?.(data.message as string);
      break;
    case 'searches_planned':
      callbacks.onSearchesPlanned?.(data.count as number);
      break;
    case 'evidence_gathered':
      callbacks.onEvidenceGathered?.(data as { evidence_count: number; source_count: number });
      break;
    case 'evaluation_complete':
      callbacks.onEvaluationComplete?.(data as { claims_updated: number; new_connections: number });
      break;
    case 'graph_updated':
      callbacks.onGraphUpdated?.(data as { 
        total_claims: number; 
        total_evidence: number; 
        total_sources: number;
        working_model: object;
      });
      break;
    case 'cycle_complete':
      callbacks.onCycleComplete?.(data as { cycle: number; next_cycle_in: number });
      break;
    case 'cycle_error':
      callbacks.onCycleError?.(data as { cycle: number; error: string });
      break;
    case 'engine_paused':
      callbacks.onEnginePaused?.();
      break;
    case 'engine_resumed':
      callbacks.onEngineResumed?.();
      break;
    case 'engine_complete':
      callbacks.onEngineComplete?.();
      break;
    case 'heartbeat':
      callbacks.onHeartbeat?.();
      break;
    case 'error':
      callbacks.onError?.(data.message as string);
      break;
  }
}

/**
 * Activity item for the activity feed.
 */
export interface ActivityItem {
  ts: number;
  event: string;
  message: string;
  detail?: string;
}

/**
 * Convert engine events to activity items.
 */
export function eventToActivity(event: string, data: Record<string, unknown>): ActivityItem {
  const ts = Math.floor(Date.now() / 1000);
  
  switch (event) {
    case 'cycle_start':
      return { ts, event, message: `Cycle ${data.cycle} started` };
    case 'gaps_identified':
      return { 
        ts, 
        event, 
        message: `Identified ${data.count} gaps in knowledge graph`,
        detail: data.gaps?.[0]?.claim_text as string
      };
    case 'no_gaps_found':
      return { ts, event, message: data.message as string };
    case 'searches_planned':
      return { ts, event, message: `Planned ${data.count} searches` };
    case 'evidence_gathered':
      return { 
        ts, 
        event, 
        message: `Gathered ${data.evidence_count} evidence from ${data.source_count} sources` 
      };
    case 'evaluation_complete':
      return { 
        ts, 
        event, 
        message: `Updated ${data.claims_updated} claims, ${data.new_connections} new connections` 
      };
    case 'graph_updated':
      return { 
        ts, 
        event, 
        message: `Knowledge graph: ${data.total_claims} claims, ${data.total_evidence} evidence, ${data.total_sources} sources` 
      };
    case 'cycle_complete':
      return { 
        ts, 
        event, 
        message: `Cycle ${data.cycle} complete. Next in ${Math.floor((data.next_cycle_in as number) / 60)} minutes.` 
      };
    case 'cycle_error':
      return { ts, event, message: `Cycle ${data.cycle} failed: ${data.error}`, detail: data.error as string };
    case 'engine_paused':
      return { ts, event, message: 'Engine paused' };
    case 'engine_resumed':
      return { ts, event, message: 'Engine resumed' };
    case 'engine_complete':
      return { ts, event, message: 'Engine completed' };
    case 'heartbeat':
      return { ts, event, message: 'Heartbeat' };
    default:
      return { ts, event, message: event };
  }
}
