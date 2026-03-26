# jabi.5 — Graph pulse animation

## Summary

## Target File

`crates/desktop/ui/src/lib/components/focus/KnowledgeGraphCanvas.svelte`

Add a subtle radial pulse animation to recently-updated nodes and edges in the KnowledgeGraphCanvas. Nodes updated within the last 30 minutes get a pulsing glow whose intensity fades with age. Uses CSS animations on SVG circles for performance.

## Target Files

- Modify `crates/desktop/ui/src/lib/components/focus/KnowledgeGraphCanvas.svelte` (created by 86l9.1)

## Reference

- Read `crates/desktop/ui/src/lib/components/focus/KnowledgeGraphCanvas.svelte` for the SVG rendering structure
- Read `crates/desktop/ui/src/lib/components/workspace/InvestigationWorkspaceView.svelte` for the existing `@keyframes pulse` pattern (line 405-408)

## What To Do

### Freshness Calculation

Each node has an `updated_at` timestamp (ISO string or epoch). Calculate freshness as a 0-1 value:

```typescript
function nodeFreshness(updatedAt: string | number): number {
  const WINDOW_MS = 30 * 60 * 1000; // 30 minutes
  const now = Date.now();
  const updated = typeof updatedAt === 'string' ? new Date(updatedAt).getTime() : updatedAt;
  const age = now - updated;
  if (age >= WINDOW_MS) return 0;
  return 1 - (age / WINDOW_MS); // 1.0 = just changed, 0.0 = 30min old
}
```

## Node Pulse Implementation

For each node with freshness > 0, add a radial pulse ring **behind** the node circle:

```svelte
{#each nodes as node (node.id)}
  {#if nodeFreshness(node.updated_at) > 0}
    {@const freshness = nodeFreshness(node.updated_at)}
    <circle
      cx={node.x}
      cy={node.y}
      r={node.radius + 6}
      fill="none"
      stroke="var(--accent-primary, #4ade80)"
      stroke-width="1.5"
      class="node-pulse"
      style="--pulse-opacity: {freshness * 0.6}; --pulse-scale: {1 + freshness * 0.15};"
    />
  {/if}

  <!-- Base node circle (existing) -->
  <circle cx={node.x} cy={node.y} r={node.radius} ... />
  <!-- ... rest of node rendering ... -->
{/each}
```

## Edge Pulse Implementation

For edges connected to fresh nodes, add a brief glow:

```svelte
{#each edges as edge (edge.id)}
  <!-- Base edge line (existing) -->
  <line x1={edge.x1} y1={edge.y1} x2={edge.x2} y2={edge.y2} ... />

  {#if nodeFreshness(edge.created_at || edge.updated_at) > 0}
    {@const freshness = nodeFreshness(edge.created_at || edge.updated_at)}
    <line
      x1={edge.x1} y1={edge.y1}
      x2={edge.x2} y2={edge.y2}
      stroke="var(--accent-primary, #4ade80)"
      stroke-width="2"
      class="edge-pulse"
      style="--pulse-opacity: {freshness * 0.4};"
    />
  {/if}
{/each}
```

## CSS Animations (SVG-safe)

Add these styles to the component's `<style>` block:

```css
/* ── Graph pulse: recently-updated nodes ── */
.node-pulse {
  opacity: var(--pulse-opacity, 0.4);
  animation: graph-pulse 3s ease-in-out infinite;
  pointer-events: none; /* Don't interfere with node clicks */
}

@keyframes graph-pulse {
  0%, 100% {
    opacity: calc(var(--pulse-opacity, 0.4) * 0.3);
    r: calc(var(--base-r, 20) + 4px);
  }
  50% {
    opacity: var(--pulse-opacity, 0.4);
    r: calc(var(--base-r, 20) + 8px);
  }
}

/* Fallback: use transform if r animation not supported */
@supports not (r: 1px) {
  @keyframes graph-pulse {
    0%, 100% {
      opacity: calc(var(--pulse-opacity, 0.4) * 0.3);
      transform: scale(1);
    }
    50% {
      opacity: var(--pulse-opacity, 0.4);
      transform: scale(var(--pulse-scale, 1.1));
    }
  }

  .node-pulse {
    transform-origin: center;
    transform-box: fill-box;
  }
}

/* Edge pulse */
.edge-pulse {
  opacity: var(--pulse-opacity, 0.3);
  animation: edge-glow 3s ease-in-out infinite;
  pointer-events: none;
}

@keyframes edge-glow {
  0%, 100% { opacity: calc(var(--pulse-opacity, 0.3) * 0.2); }
  50% { opacity: var(--pulse-opacity, 0.3); }
}
```

## Performance Notes

- All animations are CSS-only on SVG elements — no JS `requestAnimationFrame` loops
- `pointer-events: none` on pulse elements prevents interference with click handlers
- The `nodeFreshness` function is called during render, not in a reactive loop
- For large graphs (>200 nodes), consider only pulsing nodes visible in the viewport
- The `@supports` fallback handles browsers where SVG `r` property is not animatable

## Interaction with jabi.4

This task adds pulse rings for freshness. jabi.4 adds pulse rings for review status. They should be visually distinct:
- **Freshness pulse** (this task): `var(--accent-primary)` color, behind the node
- **Review pulse** (jabi.4): `#fbbf24` amber, on the node border

Both can be active simultaneously — a fresh engine node needing review would have both rings.

## What NOT to Do

- Do NOT use JavaScript `requestAnimationFrame` or `setInterval` for animations
- Do NOT animate with `filter: drop-shadow` or `box-shadow` — these are expensive on SVG
- Do NOT add a `$effect` that recalculates freshness every second — calculate it at render time only
- Do NOT pulse nodes with `freshness === 0` — skip the SVG element entirely with `{#if}`
- Do NOT modify the base node/edge rendering — only add overlay elements

## Verification

```bash
cd /home/nishantg/Projects/MCPL/Veracity
# Check pulse classes exist
grep "node-pulse" crates/desktop/ui/src/lib/components/focus/KnowledgeGraphCanvas.svelte
grep "edge-pulse" crates/desktop/ui/src/lib/components/focus/KnowledgeGraphCanvas.svelte
grep "graph-pulse" crates/desktop/ui/src/lib/components/focus/KnowledgeGraphCanvas.svelte
# Check freshness function
grep "nodeFreshness" crates/desktop/ui/src/lib/components/focus/KnowledgeGraphCanvas.svelte
# Check CSS animations (not JS)
grep "@keyframes" crates/desktop/ui/src/lib/components/focus/KnowledgeGraphCanvas.svelte
# Should NOT have requestAnimationFrame
! grep "requestAnimationFrame" crates/desktop/ui/src/lib/components/focus/KnowledgeGraphCanvas.svelte && echo "OK: no JS animation"
```
