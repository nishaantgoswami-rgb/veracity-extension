import type {
  ConfidenceLevel,
  Focus,
  FocusType,
  KgEdge,
  KgNode,
  KgNodeType,
  ProvenanceType,
} from '../types/focus';
import { fetchApi, requestApi } from '../transport/request';

// -- Focus CRUD ---------------------------------------------------------------

export async function fetchFocuses(): Promise<Focus[]> {
  return requestApi<Focus[]>('/api/focuses', { contentType: null });
}

export async function fetchFocus(id: string): Promise<Focus> {
  return requestApi<Focus>(`/api/focuses/${id}`, { contentType: null });
}

export async function createFocus(data: {
  type: FocusType;
  title: string;
  focus_statement?: string | null;
}): Promise<Focus> {
  return requestApi<Focus>('/api/focuses', {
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
  return requestApi<Focus>(`/api/focuses/${id}`, {
    method: 'PATCH',
    body: JSON.stringify(data),
  });
}

export async function deleteFocus(id: string): Promise<void> {
  await fetchApi(`/api/focuses/${id}`, { method: 'DELETE', contentType: null });
}

// -- Focus-Inquiry links ------------------------------------------------------

export async function linkInquiry(focusId: string, inquiryId: string): Promise<void> {
  await fetchApi(`/api/focuses/${focusId}/inquiries/${inquiryId}`, {
    method: 'POST',
    contentType: null,
  });
}

export async function unlinkInquiry(focusId: string, inquiryId: string): Promise<void> {
  await fetchApi(`/api/focuses/${focusId}/inquiries/${inquiryId}`, {
    method: 'DELETE',
    contentType: null,
  });
}

export async function fetchFocusInquiries(focusId: string): Promise<{ id: string; title: string }[]> {
  return requestApi<{ id: string; title: string }[]>(`/api/focuses/${focusId}/inquiries`, {
    contentType: null,
  });
}

// -- KG Nodes -----------------------------------------------------------------

export async function fetchKgNodes(focusId: string): Promise<KgNode[]> {
  return requestApi<KgNode[]>(`/api/focuses/${focusId}/kg/nodes`, { contentType: null });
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
  return requestApi<KgNode>(`/api/focuses/${focusId}/kg/nodes`, {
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
  return requestApi<KgNode>(`/api/focuses/${focusId}/kg/nodes/${nodeId}`, {
    method: 'PATCH',
    body: JSON.stringify(data),
  });
}

export async function deleteKgNode(focusId: string, nodeId: string): Promise<void> {
  await fetchApi(`/api/focuses/${focusId}/kg/nodes/${nodeId}`, {
    method: 'DELETE',
    contentType: null,
  });
}

// -- KG Edges -----------------------------------------------------------------

export async function fetchKgEdges(focusId: string): Promise<KgEdge[]> {
  return requestApi<KgEdge[]>(`/api/focuses/${focusId}/kg/edges`, { contentType: null });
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
  return requestApi<KgEdge>(`/api/focuses/${focusId}/kg/edges`, {
    method: 'POST',
    body: JSON.stringify(data),
  });
}

export async function deleteKgEdge(focusId: string, edgeId: string): Promise<void> {
  await fetchApi(`/api/focuses/${focusId}/kg/edges/${edgeId}`, {
    method: 'DELETE',
    contentType: null,
  });
}

// -- Entity Extraction --------------------------------------------------------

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
 */
export async function extractEntities(focusId: string, text: string): Promise<ExtractionResult> {
  return requestApi<ExtractionResult>(`/api/focuses/${focusId}/extract`, {
    method: 'POST',
    body: JSON.stringify({ text }),
  });
}
