# InvestigationMap.svelte — SVG radial map

## What to Build

Create `crates/desktop/ui/src/lib/components/investigation/InvestigationMap.svelte`

A self-contained SVG component showing the investigation as a radial map. Center = query, branches = lines of inquiry.

## File

```svelte
<script lang="ts">
  interface MapLOI {
    id: string;
    question: string;
    status: 'planned' | 'active' | 'complete' | 'dead_end';
    evidenceCount: number;
    claimCount: number;
  }

  let {
    query = '',
    lois = [] as MapLOI[],
    phase = '',
    confidence = 0,
    stability = 'shifting',
  }: {
    query: string;
    lois: MapLOI[];
    phase: string;
    confidence: number;
    stability: string;
  } = $props();

  // SVG dimensions
  const W = 600;
  const H = 400;
  const CX = W / 2;
  const CY = H / 2;
  const RADIUS = 150; // distance from center to LOI nodes

  // Calculate positions for each LOI (evenly spaced around center)
  let loiPositions = $derived(
    lois.map((loi, i) => {
      const angle = (2 * Math.PI * i) / Math.max(lois.length, 1) - Math.PI / 2;
      return {
        ...loi,
        x: CX + RADIUS * Math.cos(angle),
        y: CY + RADIUS * Math.sin(angle),
        angle,
      };
    })
  );

  // Truncate text to fit
  function truncate(text: string, max: number): string {
    return text.length > max ? text.slice(0, max) + '...' : text;
  }

  // Status colors
  function statusColor(status: string): string {
    switch (status) {
      case 'planned': return '#60a5fa';
      case 'active': return '#fbbf24';
      case 'complete': return '#34d399';
      case 'dead_end': return '#f87171';
      default: return '#64748b';
    }
  }

  // Evidence dots around an LOI node
  function evidenceDots(loi: typeof loiPositions[0]): Array<{cx: number; cy: number}> {
    const dots = [];
    const count = Math.min(loi.evidenceCount, 8); // max 8 visible dots
    for (let i = 0; i < count; i++) {
      const dotAngle = loi.angle + (i - count / 2) * 0.15;
      const dotR = RADIUS + 25 + (i % 2) * 10;
      dots.push({
        cx: CX + dotR * Math.cos(dotAngle),
        cy: CY + dotR * Math.sin(dotAngle),
      });
    }
    return dots;
  }
</script>

<svg viewBox="0 0 {W} {H}" class="inv-map" xmlns="http://www.w3.org/2000/svg">
  <!-- Confidence ring around center -->
  {#if confidence > 0}
    <circle cx={CX} cy={CY} r="38"
      fill="none" stroke="#60a5fa" stroke-width="3" opacity="0.2" />
    <circle cx={CX} cy={CY} r="38"
      fill="none" stroke="#60a5fa" stroke-width="3"
      stroke-dasharray="{confidence * 239} 239"
      stroke-linecap="round"
      class="confidence-ring" />
  {/if}

  <!-- Branches: lines from center to LOI nodes -->
  {#each loiPositions as loi (loi.id)}
    <line
      x1={CX} y1={CY} x2={loi.x} y2={loi.y}
      class="branch branch-{loi.status}"
    />

    <!-- Evidence dots -->
    {#each evidenceDots(loi) as dot}
      <circle cx={dot.cx} cy={dot.cy} r="3"
        fill={statusColor(loi.status)} opacity="0.6"
        class="evidence-dot" />
    {/each}

    <!-- LOI node -->
    <circle cx={loi.x} cy={loi.y} r="8"
      fill={statusColor(loi.status)}
      class="loi-node loi-node-{loi.status}" />

    <!-- LOI label -->
    <text
      x={loi.x} y={loi.y + 20}
      class="loi-label"
      text-anchor="middle"
    >{truncate(loi.question, 40)}</text>

    <!-- Stats badge (when complete) -->
    {#if loi.status === 'complete' && loi.evidenceCount > 0}
      <text x={loi.x} y={loi.y - 14} class="loi-badge" text-anchor="middle">
        {loi.evidenceCount}e {loi.claimCount}c
      </text>
    {/if}
  {/each}

  <!-- Center query node -->
  <circle cx={CX} cy={CY} r="30" class="center-node" />
  <text x={CX} y={CY - 4} class="center-label" text-anchor="middle">
    {truncate(query, 25)}
  </text>
  <text x={CX} y={CY + 12} class="center-phase" text-anchor="middle">
    {phase || 'starting'}
  </text>
</svg>

<style>
  .inv-map {
    width: 100%;
    max-height: 300px;
  }

  .center-node {
    fill: var(--bg-tertiary, #1e293b);
    stroke: var(--accent-primary, #60a5fa);
    stroke-width: 2;
  }

  .center-label {
    fill: var(--text-primary, #e2e8f0);
    font-size: 11px;
    font-weight: 600;
  }

  .center-phase {
    fill: var(--text-muted, #64748b);
    font-size: 9px;
    text-transform: uppercase;
    letter-spacing: 0.05em;
  }

  .branch {
    stroke-width: 2;
    transition: all 0.5s ease;
  }
  .branch-planned { stroke: #60a5fa; stroke-dasharray: 4 4; opacity: 0.4; }
  .branch-active { stroke: #fbbf24; opacity: 0.8; animation: branch-pulse 1.5s ease-in-out infinite; }
  .branch-complete { stroke: #34d399; opacity: 0.6; }
  .branch-dead_end { stroke: #f87171; opacity: 0.3; stroke-dasharray: 2 6; }

  @keyframes branch-pulse {
    0%, 100% { opacity: 0.5; }
    50% { opacity: 1; }
  }

  .loi-node {
    transition: all 0.3s ease;
  }
  .loi-node-active {
    animation: node-glow 1.5s ease-in-out infinite;
  }
  @keyframes node-glow {
    0%, 100% { r: 8; }
    50% { r: 11; }
  }

  .loi-label {
    fill: var(--text-secondary, #94a3b8);
    font-size: 8px;
  }

  .loi-badge {
    fill: var(--text-muted, #64748b);
    font-size: 8px;
    font-weight: 600;
  }

  .evidence-dot {
    animation: dot-appear 0.3s ease-out;
  }
  @keyframes dot-appear {
    from { r: 0; opacity: 0; }
    to { r: 3; opacity: 0.6; }
  }

  .confidence-ring {
    transition: stroke-dasharray 0.8s ease;
    transform-origin: center;
    transform: rotate(-90deg);
  }
</style>
```

## Notes

- Pure presentational component — receives data via props, no event handling
- SVG viewBox makes it responsive
- Max 8 evidence dots per LOI to avoid clutter
- Labels truncated to 40 chars
- CSS animations: branch pulsing (active), node glow (active), dot appear (evidence arriving)
- Confidence ring shows as arc around center node
