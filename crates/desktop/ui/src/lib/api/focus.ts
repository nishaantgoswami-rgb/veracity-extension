import type { Focus, KgNode, KgEdge, FocusType, KgNodeType, ConfidenceLevel, ProvenanceType } from '../types/focus';
import { getAccessToken } from '../stores/auth';

const API_BASE = '/api';

async function apiFetch<T>(path: string, options?: RequestInit): Promise<T> {
  const token = getAccessToken();
  const resp = await fetch(`${API_BASE}${path}`, {
    ...options,
    headers: {
      'Content-Type': 'application/json',
      ...(token ? { Authorization: `Bearer ${token}` } : {}),
      ...options?.headers,
    },
  });
  if (!resp.ok) {
    const text = await resp.text().catch(() => resp.statusText);
    throw new Error(`API error ${resp.status}: ${text}`);
  }
  return resp.json();
}

// ── Focus CRUD ──

export async function fetchFocuses(): Promise<Focus[]> {
  return apiFetch<Focus[]>('/focuses');
}

export async function fetchFocus(id: string): Promise<Focus> {
  return apiFetch<Focus>(`/focuses/${id}`);
}

export async function createFocus(data: {
  type: FocusType;
  title: string;
  focus_statement?: string | null;
}): Promise<Focus> {
  return apiFetch<Focus>('/focuses', {
    method: 'POST',
    body: JSON.stringify(data),
  });
}

export async function updateFocus(id: string, data: Partial<{
  title: string;
  focus_statement: string | null;
  status: string;
  engine_status: string | null;
}>): Promise<Focus> {
  return apiFetch<Focus>(`/focuses/${id}`, {
    method: 'PATCH',
    body: JSON.stringify(data),
  });
}

export async function deleteFocus(id: string): Promise<void> {
  await apiFetch<void>(`/focuses/${id}`, { method: 'DELETE' });
}

// ── Focus-Inquiry links ──

export async function linkInquiry(focusId: string, inquiryId: string): Promise<void> {
  await apiFetch<void>(`/focuses/${focusId}/inquiries/${inquiryId}`, {
    method: 'POST',
  });
}

export async function unlinkInquiry(focusId: string, inquiryId: string): Promise<void> {
  await apiFetch<void>(`/focuses/${focusId}/inquiries/${inquiryId}`, {
    method: 'DELETE',
  });
}

export async function fetchFocusInquiries(focusId: string): Promise<{ id: string; title: string }[]> {
  return apiFetch<{ id: string; title: string }[]>(`/focuses/${focusId}/inquiries`);
}

// ── KG Nodes ──

export async function fetchKgNodes(focusId: string): Promise<KgNode[]> {
  return apiFetch<KgNode[]>(`/focuses/${focusId}/kg/nodes`);
}

export async function createKgNode(focusId: string, data: {
  label: string;
  node_type: KgNodeType;
  display_name?: string | null;
  confidence_score?: number;
  confidence_level?: ConfidenceLevel;
  provenance_type: ProvenanceType;
  provenance_id?: string | null;
  metadata?: Record<string, unknown>;
}): Promise<KgNode> {
  return apiFetch<KgNode>(`/focuses/${focusId}/kg/nodes`, {
    method: 'POST',
    body: JSON.stringify(data),
  });
}

export async function updateKgNode(focusId: string, nodeId: string, data: Partial<{
  label: string;
  display_name: string | null;
  confidence_score: number;
  confidence_level: ConfidenceLevel;
  metadata: Record<string, unknown>;
}>): Promise<KgNode> {
  return apiFetch<KgNode>(`/focuses/${focusId}/kg/nodes/${nodeId}`, {
    method: 'PATCH',
    body: JSON.stringify(data),
  });
}

export async function deleteKgNode(focusId: string, nodeId: string): Promise<void> {
  await apiFetch<void>(`/focuses/${focusId}/kg/nodes/${nodeId}`, { method: 'DELETE' });
}

// ── KG Edges ──

export async function fetchKgEdges(focusId: string): Promise<KgEdge[]> {
  return apiFetch<KgEdge[]>(`/focuses/${focusId}/kg/edges`);
}

export async function createKgEdge(focusId: string, data: {
  from_node_id: string;
  to_node_id: string;
  relationship_type: string;
  label?: string | null;
  confidence_score?: number;
  provenance_type: ProvenanceType;
  provenance_id?: string | null;
}): Promise<KgEdge> {
  return apiFetch<KgEdge>(`/focuses/${focusId}/kg/edges`, {
    method: 'POST',
    body: JSON.stringify(data),
  });
}

export async function deleteKgEdge(focusId: string, edgeId: string): Promise<void> {
  await apiFetch<void>(`/focuses/${focusId}/kg/edges/${edgeId}`, { method: 'DELETE' });
}

// ── Entity Extraction ──

export interface ExtractedEntity {
  id: string;
  label: string;
  entity_type: string;
  confidence: number;
}

export interface ExtractedRelationship {
  from_entity: string;
  to_entity: string;
  relationship_type: string;
  confidence: number;
}

export interface ExtractionResult {
  entities: ExtractedEntity[];
  relationships: ExtractedRelationship[];
}

/**
 * Call the server-side entity extraction endpoint.
 * The API uses Cognee to extract entities and relationships from text.
 *
 * For Investigation focuses the API auto-commits nodes/edges.
 * For Research focuses the API returns proposals for user review.
 *
 * @param focusId - The focus to extract entities for
 * @param text - The text content to extract entities from
 * @returns Extracted entities and relationships
 */
export async function extractEntities(focusId: string, text: string): Promise<ExtractionResult> {
  return apiFetch<ExtractionResult>(`/focuses/${focusId}/extract`, {
    method: 'POST',
    body: JSON.stringify({ text }),
  });
}
