import type { Focus, KgNode, KgEdge } from '../types/focus';

const API_BASE = '/api/v1';

export async function fetchFocus(focusId: string): Promise<Focus> {
  const res = await fetch(`${API_BASE}/focuses/${focusId}`);
  if (!res.ok) throw new Error(`Failed to fetch focus: ${res.statusText}`);
  return res.json();
}

export async function fetchKgNodes(focusId: string): Promise<KgNode[]> {
  const res = await fetch(`${API_BASE}/focuses/${focusId}/kg/nodes`);
  if (!res.ok) throw new Error(`Failed to fetch KG nodes: ${res.statusText}`);
  return res.json();
}

export async function fetchKgEdges(focusId: string): Promise<KgEdge[]> {
  const res = await fetch(`${API_BASE}/focuses/${focusId}/kg/edges`);
  if (!res.ok) throw new Error(`Failed to fetch KG edges: ${res.statusText}`);
  return res.json();
}

export async function fetchFocusInquiries(focusId: string): Promise<{ id: string; title: string }[]> {
  const res = await fetch(`${API_BASE}/focuses/${focusId}/inquiries`);
  if (!res.ok) throw new Error(`Failed to fetch focus inquiries: ${res.statusText}`);
  return res.json();
}
