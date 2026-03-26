# jabi.4 — Engine vs user node markers + lifecycle badge

## Summary

Update the KnowledgeGraphCanvas (from Phase 2 / Veracity-86l9) to visually distinguish engine-created nodes from user/inquiry nodes, and highlight unreviewed nodes. Also create a LifecycleStatusBadge component.

## Target Files

- Modify `crates/desktop/ui/src/lib/components/focus/KnowledgeGraphCanvas.svelte` (created by 86l9.1)
- Create `crates/desktop/ui/src/lib/components/focus/LifecycleStatusBadge.svelte`

## Reference

- The `KnowledgeGraphCanvas.svelte` is created by Phase 2 task 86l9.1. Read it for the SVG rendering pattern (it renders nodes as SVG circles/groups)
- Read `engine/src/migrations/005_kg_tables.sql` (from 8zj3.2) for the `provenance_type` values: `'inquiry'`, `'engine'`, `'user'`
- Read `crates/desktop/ui/src/lib/components/workspace/InvestigationWorkspaceView.svelte` for the existing engine status badge pattern

## What To Do

### Node Marker Rules

Each node in the KG canvas has `provenance_type` and `metadata`. Apply these visual rules:

### 1. Engine nodes (`provenance_type === 'engine'`)

- Add a small gear icon overlay in the top-right of the node circle
- The gear should be 10x10px, positioned at `(cx + r*0.6, cy - r*0.6)` relative to the node center
- Use an SVG gear path (see below)
- Color: `var(--text-muted, #666)`

SVG gear icon (simplified, 10x10 viewBox):
```svg
<g transform="translate({cx + r*0.6 - 5}, {cy - r*0.6 - 5})">
  <path d="M5 1.5L6 0h-2l1 1.5zm0 7L4 10h2L5 8.5zM1.5 5L0 4v2l1.5-1zm7 0L10 6V4L8.5 5zM2.5 2.5L1 1.5.3 2.8l1.5 1zM7.5 7.5L9 8.5l.7-1.3-1.5-1zM2.5 7.5l-1.2.7L2 9.5l1-1.5zM7.5 2.5l1.2-.7L8 .5 7 2z"
    fill="currentColor"/>
  <circle cx="5" cy="5" r="2" fill="none" stroke="currentColor" stroke-width="0.5"/>
</g>
```

### 2. Unreviewed engine nodes (`provenance_type === 'engine'` AND `metadata.reviewed !== true`)

- Add a pulsing amber border ring around the node
- Use CSS animation on the SVG circle stroke:

```svg
<circle
  cx={node.x} cy={node.y} r={node.radius + 3}
  fill="none"
  stroke="#fbbf24"
  stroke-width="2"
  class="needs-review-pulse"
/>
```

CSS animation:
```css
.needs-review-pulse {
  animation: review-pulse 2s ease-in-out infinite;
}

@keyframes review-pulse {
  0%, 100% { opacity: 0.3; stroke-width: 1; }
  50% { opacity: 0.9; stroke-width: 3; }
}
```

### 3. User/inquiry nodes (`provenance_type === 'user'` or `provenance_type === 'inquiry'`)

- Render normally (no overlay, no special ring)
- These are the default appearance

### Implementation in KnowledgeGraphCanvas

In the SVG node rendering loop (the `{#each nodes as node}` block), add conditional overlays:

```svelte
{#each nodes as node (node.id)}
  <!-- Base node circle (existing) -->
  <circle cx={node.x} cy={node.y} r={node.radius} ... />

  <!-- Engine marker: gear icon overlay -->
  {#if node.provenance_type === 'engine'}
    <g class="engine-marker" transform="translate({node.x + node.radius * 0.6 - 5}, {node.y - node.radius * 0.6 - 5})">
      <!-- gear SVG path -->
    </g>
  {/if}

  <!-- Needs review: pulsing amber ring -->
  {#if node.provenance_type === 'engine' && !node.metadata?.reviewed}
    <circle
      cx={node.x} cy={node.y} r={node.radius + 3}
      fill="none" stroke="#fbbf24" stroke-width="2"
      class="needs-review-pulse"
    />
  {/if}

  <!-- Node label (existing) -->
  <text ... />
{/each}
```

## LifecycleStatusBadge Component

Create `crates/desktop/ui/src/lib/components/focus/LifecycleStatusBadge.svelte`:

### Props

```typescript
interface Props {
  status: 'active' | 'synthesizing' | 'dormant' | 'concluded';
}
```

### Visual

A pill-shaped badge with status-specific color, label, and pulse animation when active.

| Status | Color | Label | Pulse |
|--------|-------|-------|-------|
| `active` | `#4ade80` (green) | Active | Yes |
| `synthesizing` | `#818cf8` (indigo) | Synthesizing | Yes (slower) |
| `dormant` | `#fbbf24` (amber) | Dormant | No |
| `concluded` | `#9ca3af` (gray) | Concluded | No |

### Template

```svelte
<script lang="ts">
  interface Props {
    status: 'active' | 'synthesizing' | 'dormant' | 'concluded';
  }

  let { status }: Props = $props();

  const STATUS_CONFIG = {
    active: { color: '#4ade80', label: 'Active', pulse: true },
    synthesizing: { color: '#818cf8', label: 'Synthesizing', pulse: true },
    dormant: { color: '#fbbf24', label: 'Dormant', pulse: false },
    concluded: { color: '#9ca3af', label: 'Concluded', pulse: false },
  } as const;

  let config = $derived(STATUS_CONFIG[status]);
</script>

<span
  class="lifecycle-badge"
  class:pulse={config.pulse}
  style="--badge-color: {config.color}"
>
  <span class="badge-dot"></span>
  <span class="badge-label">{config.label}</span>
</span>

<style>
  .lifecycle-badge {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 4px 12px;
    border-radius: 12px;
    background: color-mix(in srgb, var(--badge-color) 15%, transparent);
    font-size: 12px;
    font-weight: 500;
    color: var(--badge-color);
  }

  .badge-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--badge-color);
  }

  .pulse .badge-dot {
    animation: badge-pulse 2s ease-in-out infinite;
  }

  @keyframes badge-pulse {
    0%, 100% { opacity: 1; transform: scale(1); }
    50% { opacity: 0.5; transform: scale(0.8); }
  }

  .badge-label {
    text-transform: uppercase;
    letter-spacing: 0.5px;
  }
</style>
```

## What NOT to Do

- Do NOT modify the KnowledgeGraphCanvas until Phase 2 (86l9.1) has created it — this task depends on 86l9.1
- Do NOT use JavaScript animations for the pulse — use CSS `@keyframes` on SVG elements
- Do NOT add click handlers to the gear icon — it is purely visual
- Do NOT change the base node rendering — only add overlays on top
- Do NOT use `filter: drop-shadow` for the pulse — it is expensive; use stroke opacity animation instead

## Verification

```bash
cd /home/nishantg/Projects/MCPL/Veracity
test -f crates/desktop/ui/src/lib/components/focus/LifecycleStatusBadge.svelte && echo "OK"
# Check markers
grep "provenance_type" crates/desktop/ui/src/lib/components/focus/KnowledgeGraphCanvas.svelte
grep "needs-review-pulse" crates/desktop/ui/src/lib/components/focus/KnowledgeGraphCanvas.svelte
grep "engine-marker" crates/desktop/ui/src/lib/components/focus/KnowledgeGraphCanvas.svelte
# Check lifecycle badge
grep "active.*synthesizing.*dormant.*concluded" crates/desktop/ui/src/lib/components/focus/LifecycleStatusBadge.svelte
```
