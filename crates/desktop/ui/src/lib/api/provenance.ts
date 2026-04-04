import { getAccessToken } from '../stores/auth';

const API_BASE = '/api';

// ── Types ────────────────────────────────────────────────────────────────────

export interface TraceProvenanceRequest {
  investigation_id: string;
  claim_id: string;
  claim_text: string;
  source_urls: string[];
  max_depth?: number;
  max_fetches?: number;
}

export interface ProvenanceNode {
  id: string;
  url: string;
  title: string;
  source_type: string;
  is_primary: boolean;
  published_date: string | null;
  depth: number;
  excerpt: string;
  credibility_indicators: Record<string, unknown>;
}

export interface ProvenanceEdge {
  source_id: string;
  target_id: string;
  relationship: string;
  excerpt: string;
  confidence: number;
}

export interface ConvergencePoint {
  node_id: string;
  incoming_paths: number;
  significance: string;
}

export interface ProvenanceDAG {
  claim_id: string;
  claim_text: string;
  nodes: ProvenanceNode[];
  edges: ProvenanceEdge[];
  root_nodes: string[];
  convergence_points: ConvergencePoint[];
  dead_ends: string[];
  max_depth: number;
}

// ── API call ─────────────────────────────────────────────────────────────────

/**
 * Trace the provenance DAG for a claim via POST /api/provenance/dag/trace.
 */
export async function traceProvenanceDAG(
  req: TraceProvenanceRequest
): Promise<ProvenanceDAG> {
  const token = getAccessToken();
  const resp = await fetch(`${API_BASE}/provenance/dag/trace`, {
    method: 'POST',
    headers: {
      'Content-Type': 'application/json',
      ...(token ? { Authorization: `Bearer ${token}` } : {}),
    },
    body: JSON.stringify(req),
  });

  if (!resp.ok) {
    const error = await resp.text();
    throw new Error(`Failed to trace provenance: ${error}`);
  }

  return resp.json();
}
