import { getAccessToken } from '../stores/auth';

const API_BASE = '/api';

// ── Types ────────────────────────────────────────────────────────────────────

export interface EvidenceBalance {
  supporting_count: number;
  contradicting_count: number;
  qualifying_count: number;
  total_strength: number;
  contra_strength: number;
  net_support: number;
  balance_ratio: number;
}

export interface TheoryEvidenceLink {
  claim_id: string;
  relationship: string;
  strength: number;
}

export interface WorkingTheory {
  id: string;
  statement: string;
  summary: string;
  reasoning_chain: string;
  evidence_links: TheoryEvidenceLink[];
  evidence_balance: EvidenceBalance;
  status: string;
  created_by: string;
  user_id: string;
  last_updated: string;
}

export interface ConflictingEvidence {
  claim_id: string;
  relationship_to_a: string;
  relationship_to_b: string;
  strength_for_a: number;
  strength_for_b: number;
}

export interface TheoryComparison {
  theory_a_id: string;
  theory_b_id: string;
  theory_a_statement: string;
  theory_b_statement: string;
  shared_evidence: string[];
  unique_to_a: string[];
  unique_to_b: string[];
  conflicting: ConflictingEvidence[];
  verdict_hint: string;
}

// ── API calls ────────────────────────────────────────────────────────────────

/**
 * List all working theories for an investigation via GET /api/theories/{investigationId}.
 */
export async function listTheories(investigationId: string): Promise<WorkingTheory[]> {
  const token = getAccessToken();
  const resp = await fetch(`${API_BASE}/theories/${investigationId}`, {
    method: 'GET',
    headers: {
      ...(token ? { Authorization: `Bearer ${token}` } : {}),
    },
  });

  if (!resp.ok) {
    const error = await resp.text();
    throw new Error(`Failed to list theories: ${error}`);
  }

  return resp.json();
}

/**
 * Create a new working theory via POST /api/theories/{investigationId}.
 */
export async function createTheory(
  investigationId: string,
  statement: string,
  summary?: string
): Promise<WorkingTheory> {
  const token = getAccessToken();
  const resp = await fetch(`${API_BASE}/theories/${investigationId}`, {
    method: 'POST',
    headers: {
      'Content-Type': 'application/json',
      ...(token ? { Authorization: `Bearer ${token}` } : {}),
    },
    body: JSON.stringify({ statement, summary }),
  });

  if (!resp.ok) {
    const error = await resp.text();
    throw new Error(`Failed to create theory: ${error}`);
  }

  return resp.json();
}

/**
 * Compare two theories via POST /api/theories/{investigationId}/compare.
 */
export async function compareTheories(
  investigationId: string,
  theoryAId: string,
  theoryBId: string
): Promise<TheoryComparison> {
  const token = getAccessToken();
  const resp = await fetch(`${API_BASE}/theories/${investigationId}/compare`, {
    method: 'POST',
    headers: {
      'Content-Type': 'application/json',
      ...(token ? { Authorization: `Bearer ${token}` } : {}),
    },
    body: JSON.stringify({ theory_a_id: theoryAId, theory_b_id: theoryBId }),
  });

  if (!resp.ok) {
    const error = await resp.text();
    throw new Error(`Failed to compare theories: ${error}`);
  }

  return resp.json();
}
