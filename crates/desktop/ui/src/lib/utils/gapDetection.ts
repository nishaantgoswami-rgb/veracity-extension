import type { KgNode, KgEdge, KgNodeType } from '../types/focus';

export interface GhostNode {
  id: string;                    // 'ghost-' prefix + deterministic hash
  suggested_label: string;       // Human-readable suggestion
  suggested_question: string;    // Full question to launch as inquiry
  gap_type: 'unsupported_claim' | 'isolated_source' | 'missing_bridge';
  related_node_ids: string[];    // Existing nodes this ghost connects to
  position_hint: { x: number; y: number } | null;  // Suggested position near related nodes
  priority: number;              // 0-1, higher = more important gap
}

/**
 * Analyze graph structure and detect knowledge gaps.
 * Pure function — no side effects.
 *
 * @param nodes - All KG nodes for this focus
 * @param edges - All KG edges for this focus
 * @param maxGhosts - Maximum ghost nodes to return (default 5)
 * @returns Array of GhostNode suggestions, sorted by priority descending
 */
export function detectGaps(
  nodes: KgNode[],
  edges: KgEdge[],
  maxGhosts: number = 5,
): GhostNode[] {
  const ghosts: GhostNode[] = [];

  // --- Gap Type 1: Unsupported Claims ---
  // Claims with no "supports" evidence edges pointing to them
  const claimNodes = nodes.filter(n => n.node_type === 'claim');
  for (const claim of claimNodes) {
    const supportingEdges = edges.filter(
      e => e.to_node_id === claim.id && e.relationship_type === 'supports'
    );
    if (supportingEdges.length === 0) {
      ghosts.push({
        id: `ghost-unsupported-${claim.id}`,
        suggested_label: `Evidence for: ${truncate(claim.label, 40)}`,
        suggested_question: `Find evidence that supports or refutes the claim: "${claim.label}"`,
        gap_type: 'unsupported_claim',
        related_node_ids: [claim.id],
        position_hint: null,
        priority: 0.9,  // High priority — unsupported claims are critical
      });
    }
  }

  // --- Gap Type 2: Isolated Sources ---
  // Source nodes connected to only one other node (suggest cross-reference)
  const sourceNodes = nodes.filter(n => n.node_type === 'source');
  for (const source of sourceNodes) {
    const connectedEdges = edges.filter(
      e => e.from_node_id === source.id || e.to_node_id === source.id
    );
    const connectedNodeIds = new Set(
      connectedEdges.flatMap(e => [e.from_node_id, e.to_node_id])
        .filter(id => id !== source.id)
    );
    if (connectedNodeIds.size <= 1) {
      const connectedNode = connectedNodeIds.size === 1
        ? nodes.find(n => n.id === [...connectedNodeIds][0])
        : null;
      ghosts.push({
        id: `ghost-isolated-${source.id}`,
        suggested_label: `Cross-reference: ${truncate(source.label, 40)}`,
        suggested_question: connectedNode
          ? `Find additional sources that discuss "${connectedNode.label}" to cross-reference with "${source.label}"`
          : `Find related sources to cross-reference "${source.label}"`,
        gap_type: 'isolated_source',
        related_node_ids: [source.id, ...(connectedNode ? [connectedNode.id] : [])],
        position_hint: null,
        priority: 0.6,
      });
    }
  }

  // --- Gap Type 3: Missing Bridges ---
  // Find disconnected clusters and suggest connecting concepts
  const clusters = findClusters(nodes, edges);
  if (clusters.length > 1) {
    // For each pair of clusters, suggest a bridge
    for (let i = 0; i < clusters.length - 1 && ghosts.length < maxGhosts * 2; i++) {
      for (let j = i + 1; j < clusters.length && ghosts.length < maxGhosts * 2; j++) {
        const clusterA = clusters[i];
        const clusterB = clusters[j];
        // Pick representative nodes (highest edge count in each cluster)
        const repA = pickRepresentative(clusterA, edges, nodes);
        const repB = pickRepresentative(clusterB, edges, nodes);
        if (repA && repB) {
          ghosts.push({
            id: `ghost-bridge-${repA.id}-${repB.id}`,
            suggested_label: `Connection: ${truncate(repA.label, 20)} ↔ ${truncate(repB.label, 20)}`,
            suggested_question: `How are "${repA.label}" and "${repB.label}" related? Find connecting evidence or concepts.`,
            gap_type: 'missing_bridge',
            related_node_ids: [repA.id, repB.id],
            position_hint: null,
            priority: 0.75,
          });
        }
      }
    }
  }

  // Sort by priority descending, take top maxGhosts
  ghosts.sort((a, b) => b.priority - a.priority);
  return ghosts.slice(0, maxGhosts);
}

// --- Helpers (not exported) ---

function truncate(s: string, max: number): string {
  return s.length > max ? s.slice(0, max - 1) + '…' : s;
}

function findClusters(nodes: KgNode[], edges: KgEdge[]): KgNode[][] {
  const parent = new Map<string, string>();
  for (const n of nodes) parent.set(n.id, n.id);

  function find(id: string): string {
    while (parent.get(id) !== id) {
      parent.set(id, parent.get(parent.get(id)!)!);
      id = parent.get(id)!;
    }
    return id;
  }

  function union(a: string, b: string) {
    const ra = find(a);
    const rb = find(b);
    if (ra !== rb) parent.set(ra, rb);
  }

  for (const e of edges) {
    if (parent.has(e.from_node_id) && parent.has(e.to_node_id)) {
      union(e.from_node_id, e.to_node_id);
    }
  }

  const groups = new Map<string, KgNode[]>();
  for (const n of nodes) {
    const root = find(n.id);
    if (!groups.has(root)) groups.set(root, []);
    groups.get(root)!.push(n);
  }

  return [...groups.values()];
}

function pickRepresentative(cluster: KgNode[], edges: KgEdge[], allNodes: KgNode[]): KgNode | null {
  if (cluster.length === 0) return null;
  const clusterIds = new Set(cluster.map(n => n.id));
  let best = cluster[0];
  let bestCount = 0;
  for (const n of cluster) {
    const count = edges.filter(
      e => (e.from_node_id === n.id && clusterIds.has(e.to_node_id)) ||
           (e.to_node_id === n.id && clusterIds.has(e.from_node_id))
    ).length;
    if (count > bestCount) {
      best = n;
      bestCount = count;
    }
  }
  return best;
}
