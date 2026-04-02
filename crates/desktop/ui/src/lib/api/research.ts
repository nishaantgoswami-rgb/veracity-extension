import type { Claim, Connection, ConnectionType, Evidence, Source } from '../types/workspace';
import { createApiHeaders, resolveApiUrl } from '../transport/request';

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

function claimsToApiFormat(claims: Claim[]): Array<{
  id: string;
  text: string;
  verdict: string;
  confidence: number;
}> {
  return claims.map((claim) => ({
    id: claim.id,
    text: claim.text,
    verdict: claim.verdict,
    confidence: claim.confidence,
  }));
}

/**
 * Stream research pipeline results via SSE.
 */
export function streamResearch(
  request: ResearchRequest,
  callbacks: ResearchStreamCallbacks,
): { abort: () => void; done: Promise<void> } {
  const abortController = new AbortController();

  const done = (async () => {
    try {
      const resp = await fetch(resolveApiUrl('/api/research'), {
        method: 'POST',
        headers: createApiHeaders({ headers: { Accept: 'text/event-stream' } }),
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

        const lines = buffer.split('\n');
        buffer = lines.pop() ?? '';

        let currentEvent = '';
        let currentData = '';

        for (const line of lines) {
          if (line.startsWith('event: ')) {
            currentEvent = line.slice(7).trim();
          } else if (line.startsWith('data: ')) {
            currentData = line.slice(6);
          } else if (line === '' && currentEvent) {
            try {
              const data = JSON.parse(currentData);
              dispatchEvent(currentEvent, data, callbacks);
            } catch {
              // Skip malformed events.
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

function convertConnections(connections: Array<{
  from_id: string;
  to_id: string;
  type: string;
  reason?: string;
}>): Connection[] {
  return connections.map((connection, index) => ({
    id: `conn_${index}`,
    fromClaimId: connection.from_id,
    toClaimId: connection.to_id,
    type: connection.type as ConnectionType,
    strength: 0.7,
  }));
}

function dispatchEvent(
  event: string,
  data: Record<string, unknown>,
  callbacks: ResearchStreamCallbacks,
): void {
  switch (event) {
    case 'research_start':
      callbacks.onStart?.(data.research_id as string);
      break;
    case 'query_classified':
      callbacks.onQueryClassified?.(data.type as string, data.context as string);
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
        convertConnections(
          data.connections as Array<{ from_id: string; to_id: string; type: string; reason?: string }>,
        ),
      );
      break;
    case 'verdicts':
      callbacks.onVerdicts?.(data.verdicts as ClaimVerdict[]);
      break;
    case 'research_complete':
      callbacks.onComplete?.({
        claims: data.claims as Claim[],
        evidence: data.evidence as Evidence[],
        sources: data.sources as Source[],
        connections: convertConnections(
          data.connections as Array<{ from_id: string; to_id: string; type: string; reason?: string }>,
        ),
      });
      break;
    case 'error':
      callbacks.onError?.(data.message as string);
      break;
  }
}
