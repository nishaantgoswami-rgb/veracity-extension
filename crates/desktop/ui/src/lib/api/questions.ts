import { authFetch } from '../stores/auth';

const API_BASE = '/api';

async function apiFetch<T>(path: string, options?: RequestInit): Promise<T> {
  const resp = await authFetch(`${API_BASE}${path}`, {
    ...options,
    headers: {
      'Content-Type': 'application/json',
      ...options?.headers,
    },
  });
  if (!resp.ok) {
    const text = await resp.text().catch(() => resp.statusText);
    throw new Error(`API error ${resp.status}: ${text}`);
  }
  return resp.json();
}

// ── Types ──

export interface QuestionEvidence {
  node_id: string;
  relevance: 'relevant' | 'key' | 'tangential';
  linked_at: string;
}

export interface ResearchQuestion {
  id: string;
  focus_id: string;
  question: string;
  position: number;
  status: 'open' | 'answered' | 'parked';
  created_at: string;
  updated_at: string;
  evidence: QuestionEvidence[];
}

// ── Question CRUD ──

export async function fetchQuestions(focusId: string): Promise<ResearchQuestion[]> {
  return apiFetch<ResearchQuestion[]>(`/focuses/${encodeURIComponent(focusId)}/questions`);
}

export async function createQuestion(focusId: string, question: string, position?: number): Promise<ResearchQuestion> {
  const body: Record<string, unknown> = { question };
  if (position !== undefined) body.position = position;
  return apiFetch<ResearchQuestion>(`/focuses/${encodeURIComponent(focusId)}/questions`, {
    method: 'POST',
    body: JSON.stringify(body),
  });
}

export async function updateQuestion(focusId: string, questionId: string, data: {
  question?: string;
  status?: ResearchQuestion['status'];
  position?: number;
}): Promise<ResearchQuestion> {
  return apiFetch<ResearchQuestion>(
    `/focuses/${encodeURIComponent(focusId)}/questions/${encodeURIComponent(questionId)}`,
    { method: 'PUT', body: JSON.stringify(data) },
  );
}

export async function deleteQuestion(focusId: string, questionId: string): Promise<void> {
  const resp = await authFetch(`${API_BASE}/focuses/${encodeURIComponent(focusId)}/questions/${encodeURIComponent(questionId)}`, {
    method: 'DELETE',
  });
  if (!resp.ok) throw new Error(`Failed to delete question: ${resp.status}`);
}

// ── Evidence Links ──

export async function linkEvidence(
  focusId: string,
  questionId: string,
  nodeId: string,
  relevance: QuestionEvidence['relevance'] = 'relevant',
): Promise<void> {
  const resp = await authFetch(
    `${API_BASE}/focuses/${encodeURIComponent(focusId)}/questions/${encodeURIComponent(questionId)}/evidence/${encodeURIComponent(nodeId)}`,
    { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ relevance }) },
  );
  if (!resp.ok) throw new Error(`Failed to link evidence: ${resp.status}`);
}

export async function unlinkEvidence(focusId: string, questionId: string, nodeId: string): Promise<void> {
  const resp = await authFetch(
    `${API_BASE}/focuses/${encodeURIComponent(focusId)}/questions/${encodeURIComponent(questionId)}/evidence/${encodeURIComponent(nodeId)}`,
    { method: 'DELETE' },
  );
  if (!resp.ok) throw new Error(`Failed to unlink evidence: ${resp.status}`);
}
