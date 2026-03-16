import { getAccessToken } from '../stores/auth';
import type { Claim, Evidence, Source, Connection, ConnectionType } from '../types/workspace';

const API_BASE = '/api';

export interface ResearchSource {
  url: string;
  title: string;
  snippet: string;
  domain?: string;
}

export interface ResearchEvidence {
  id: string;
  text: string;
  sourceId: string;
  supports: string[];
  refutes: string[];
  confidence: number;
}

export interface ClaimVerdict {
  claim_id: string;
  text: string;
  verdict: 'confirmed' | 'refuted' | 'contested' | 'unverifiable' | 'pending';
  confidence: number;
  summary: string;
  evidence_for_count: number;
  evidence_against_count: number;
}

export interface ResearchStreamCallbacks {
  onStart?: (researchId: string) => void;
  onQueryClassified?: (type: string, context: string) => void;
  onClaimsIdentified?: (claims: Array<{ id: string; text: string }>) => void;
  onEvidenceFound?: (data: {
    claim_id: string;
    claim_text: string;
    evidence_for: ResearchEvidence[];
    evidence_against: ResearchEvidence[];
    sources: ResearchSource[];
  }) => void;
  onCrossReference?: (connections: Connection[]) => void;
  onVerdicts?: (verdicts: ClaimVerdict[]) => void;
  onComplete?: (data: {
    claims: Claim[];
    evidence: Evidence[];
    sources: Source[];
    connections: Connection[];
  }) => void;
  onError?: (message: string) => void;
}

export interface ResearchRequest {
  query: string;
  workspaceId: string | null;
  existingClaims: Claim[];
  language?: string;
}

/**
 * Convert internal claim format to API format
 */
function claimsToApiFormat(claims: Claim[]): Array<{
  id: string;
  text: string;
  verdict: string;
  confidence: number;
}> {
  return claims.map(c => ({
    id: c.id,
    text: c.text,
    verdict: c.verdict,
    confidence: c.confidence,
  }));
}

/**
 * Stream research pipeline results via SSE.
 *
 * Returns an object with:
 * - `abort()`: cancel the stream
 * - `done`: promise that resolves when the stream ends
 */
export function streamResearch(
  request: ResearchRequest,
  callbacks: ResearchStreamCallbacks
): { abort: () => void; done: Promise<void> } {
  const token = getAccessToken();
  const abortController = new AbortController();

  const done = (async () => {
    try {
      const resp = await fetch(`${API_BASE}/research`, {
        method: 'POST',
        headers: {
          'Content-Type': 'application/json',
          Accept: 'text/event-stream',
          ...(token ? { Authorization: `Bearer ${token}` } : {}),
        },
        body: JSON.stringify({
          query: request.query,
          workspace_id: request.workspaceId,
          existing_claims: request.existingClaims ? claimsToApiFormat(request.existingClaims) : null,
          language: request.language || 'en',
        }),
        signal: abortController.signal,
      });

      if (!resp.ok) {
        callbacks.onError?.(`Request failed: ${resp.statusText}`);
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

/**
 * Convert backend connection format to frontend Connection type.
 * Backend sends: { from_id, to_id, type, reason }
 * Frontend expects: { id, fromClaimId, toClaimId, type, strength }
 */
function _convertConnections(connections: Array<{
  from_id: string;
  to_id: string;
  type: string;
  reason?: string;
}>): Connection[] {
  return connections.map((c, i) => ({
    id: `conn_${i}`,
    fromClaimId: c.from_id,
    toClaimId: c.to_id,
    type: c.type as ConnectionType,
    strength: 0.7, // Default strength since backend doesn't provide
  }));
}

function _dispatchEvent(
  event: string,
  data: Record<string, unknown>,
  callbacks: ResearchStreamCallbacks
): void {
  switch (event) {
    case 'research_start':
      callbacks.onStart?.(data.research_id as string);
      break;
    case 'query_classified':
      callbacks.onQueryClassified?.(
        data.type as string,
        data.context as string
      );
      break;
    case 'claims_identified':
      callbacks.onClaimsIdentified?.(data.claims as Array<{ id: string; text: string }>);
      break;
    case 'evidence_found':
      callbacks.onEvidenceFound?.({
        claim_id: data.claim_id as string,
        claim_text: data.claim_text as string,
        evidence_for: data.evidence_for as ResearchEvidence[],
        evidence_against: data.evidence_against as ResearchEvidence[],
        sources: data.sources as ResearchSource[],
      });
      break;
    case 'cross_reference':
      callbacks.onCrossReference?.(
        _convertConnections(data.connections as Array<{ from_id: string; to_id: string; type: string; reason?: string }>)
      );
      break;
    case 'verdicts':
      callbacks.onVerdicts?.(data.verdicts as ClaimVerdict[]);
      break;
    case 'research_complete':
      callbacks.onComplete?.({
        claims: _convertClaims(data.claims as ClaimVerdict[]),
        evidence: _convertEvidence(data.evidence as ResearchEvidence[]),
        sources: _convertSources(data.sources as ResearchSource[]),
        connections: _convertConnections(data.connections as Array<{ from_id: string; to_id: string; type: string; reason?: string }>),
      });
      break;
    case 'error':
      callbacks.onError?.(data.message as string);
      break;
  }
}

function _convertClaims(verdicts: ClaimVerdict[]): Claim[] {
  const now = Date.now();
  return verdicts.map(v => ({
    id: v.claim_id,
    text: v.text,
    verdict: v.verdict,
    confidence: v.confidence,
    evidenceIds: [],
    createdAt: now,
    updatedAt: now,
  }));
}

function _convertEvidence(evidenceList: ResearchEvidence[]): Evidence[] {
  const now = Date.now();
  return evidenceList.map(e => ({
    id: e.id,
    text: e.text,
    sourceId: e.sourceId,
    supports: e.supports,
    refutes: e.refutes,
    confidence: e.confidence,
    createdAt: now,
  }));
}

function _convertSources(sources: ResearchSource[]): Source[] {
  const now = Date.now();
  return sources.map(s => ({
    id: `src_${Math.random().toString(36).slice(2, 8)}`,
    url: s.url,
    title: s.title,
    domain: s.domain || _extractDomain(s.url),
    reliability: 0.7, // Default reliability
    fetchedAt: now,
    snippet: s.snippet,
  }));
}

function _extractDomain(url: string): string {
  try {
    const parsed = new URL(url);
    return parsed.hostname.replace(/^www\./, '');
  } catch {
    return '';
  }
}
