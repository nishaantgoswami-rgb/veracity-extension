# jabi.6 — Build InvestigationFocusView

## Summary

Create the main Investigation Focus View component that inherits the Research Focus layout and adds: activity feed as default right panel, lifecycle status badge, engine controls, and review queue badge. This is the "War Room" view.

## Target Files

- Create `crates/desktop/ui/src/lib/components/focus/InvestigationFocusView.svelte`

## Reference

- Read `crates/desktop/ui/src/lib/components/workspace/InvestigationWorkspaceView.svelte` for engine control patterns (pause/resume/stop), SSE streaming, state management
- Read `crates/desktop/ui/src/lib/components/workspace/ResearchWorkspaceView.svelte` if it exists — it shows the Research Focus layout to inherit from
- Read `crates/desktop/ui/src/lib/components/focus/ActivityFeed.svelte` (from jabi.2)
- Read `crates/desktop/ui/src/lib/components/focus/LifecycleStatusBadge.svelte` (from jabi.4)
- Read `crates/desktop/ui/src/lib/components/focus/KnowledgeGraphCanvas.svelte` (from 86l9.1)

## What To Do

### Dependencies

This task depends on:
- jabi.1 (KG persistence — engine writes to DB)
- jabi.2 (ActivityFeed component)
- jabi.4 (node markers + LifecycleStatusBadge)
- jabi.5 (graph pulse animation)

## Props

```typescript
interface Props {
  focusId: string;
}
```

## Layout

```
+------------------------------------------------------------------+
|  [Focus Title]    [LifecycleStatusBadge]  [Pause][Resume][Stop]   |
+------------------------------------------------------------------+
|                                |                                  |
|    KNOWLEDGE GRAPH CANVAS      |  ACTIVITY FEED (default)         |
|    (KnowledgeGraphCanvas)      |  -- or --                       |
|                                |  INSPECTOR (on node select)      |
|    + Pulse on recent nodes     |                                  |
|    + Engine markers on nodes   |  [3 need review] badge           |
|                                |                                  |
+-------------------------------|-----------------------------------+
|  INQUIRY THREADS BAR (from ResearchFocusView, if available)       |
+------------------------------------------------------------------+
```

## State

```typescript
let focusId: string;              // From props
let focusTitle = $state('');       // Fetched on mount
let focusStatement = $state('');   // Fetched on mount
let engineStatus: 'active' | 'synthesizing' | 'dormant' | 'concluded' = $state('active');
let nodes: KgNode[] = $state([]);  // KG nodes fetched from API
let edges: KgEdge[] = $state([]);  // KG edges fetched from API
let activities: EngineActivity[] = $state([]);
let reviewCount = $state(0);
let selectedNode: KgNode | null = $state(null);  // Node selected in canvas
let rightPanel: 'activity' | 'inspector' = $state('activity');  // Toggle
```

## Behavior

### On mount

1. Fetch focus metadata: `GET /api/focuses/{focusId}`
2. Fetch KG nodes + edges: `GET /api/focuses/{focusId}/kg` (or use the KG API from Phase 2)
3. Fetch activities: `GET /api/focuses/{focusId}/activity`
4. Fetch review count: `GET /api/focuses/{focusId}/activity/review`
5. Determine engine status from focus metadata

### Right panel toggle

- **Default**: Show ActivityFeed
- **On node selection** (click in KnowledgeGraphCanvas): Switch to Inspector panel showing node details
- **On clicking "Activity" tab or deselecting node**: Switch back to ActivityFeed

### Engine controls

In the top bar, show:
- `LifecycleStatusBadge` with current `engineStatus`
- Pause button (visible when `engineStatus === 'active'`)
- Resume button (visible when `engineStatus === 'dormant'`)
- Stop button (visible when `engineStatus !== 'concluded'`)

Engine control handlers call the existing API:
```typescript
import { pauseEngine, resumeEngine, stopEngine } from '../../api/researcher-engine';

async function handlePause() {
  await pauseEngine(focusId);
  engineStatus = 'dormant';
}

async function handleResume() {
  await resumeEngine(focusId);
  engineStatus = 'active';
}

async function handleStop() {
  await stopEngine(focusId);
  engineStatus = 'concluded';
}
```

### Review queue

- Show review count badge next to "Activity" heading
- When user clicks the review badge, call `onReviewItem` which scrolls to or highlights the node in the canvas

## Template Structure

```svelte
<div class="investigation-focus">
  <!-- Top bar -->
  <header class="focus-header">
    <div class="header-left">
      <h1 class="focus-title">{focusTitle}</h1>
    </div>
    <div class="header-center">
      <LifecycleStatusBadge status={engineStatus} />
    </div>
    <div class="header-right">
      {#if engineStatus === 'active'}
        <button class="ctrl-btn pause" onclick={handlePause}>Pause</button>
        <button class="ctrl-btn stop" onclick={handleStop}>Stop</button>
      {:else if engineStatus === 'dormant'}
        <button class="ctrl-btn resume" onclick={handleResume}>Resume</button>
        <button class="ctrl-btn stop" onclick={handleStop}>Stop</button>
      {/if}
    </div>
  </header>

  <!-- Main content area -->
  <div class="focus-body">
    <!-- Left: Knowledge Graph Canvas -->
    <div class="focus-graph">
      <KnowledgeGraphCanvas
        {nodes}
        {edges}
        onNodeSelect={(node) => { selectedNode = node; rightPanel = 'inspector'; }}
        onDeselect={() => { selectedNode = null; rightPanel = 'activity'; }}
      />
    </div>

    <!-- Right: Activity Feed or Inspector -->
    <div class="focus-panel">
      <div class="panel-tabs">
        <button
          class="panel-tab"
          class:active={rightPanel === 'activity'}
          onclick={() => { rightPanel = 'activity'; selectedNode = null; }}
        >
          Activity
          {#if reviewCount > 0}
            <span class="review-badge">{reviewCount}</span>
          {/if}
        </button>
        <button
          class="panel-tab"
          class:active={rightPanel === 'inspector'}
          onclick={() => rightPanel = 'inspector'}
          disabled={!selectedNode}
        >
          Inspector
        </button>
      </div>

      {#if rightPanel === 'activity'}
        <ActivityFeed
          {focusId}
          {activities}
          {reviewCount}
          onReviewItem={handleReviewItem}
        />
      {:else if rightPanel === 'inspector' && selectedNode}
        <!-- Inspector panel (reuse from Phase 2 if available, or simple details view) -->
        <div class="inspector">
          <h3>{selectedNode.label}</h3>
          <dl>
            <dt>Type</dt><dd>{selectedNode.node_type}</dd>
            <dt>Confidence</dt><dd>{Math.round(selectedNode.confidence_score * 100)}%</dd>
            <dt>Provenance</dt><dd>{selectedNode.provenance_type}</dd>
            <dt>Updated</dt><dd>{selectedNode.updated_at}</dd>
          </dl>
        </div>
      {/if}
    </div>
  </div>
</div>
```

## Styling

- Match the glass/dark design system from existing components
- Header: `background: var(--bg-secondary)`, bottom border
- Body: CSS grid with `grid-template-columns: 1fr 380px`
- Panel tabs: horizontal tab bar with active indicator
- Review badge: amber pill `background: #fbbf2420; color: #fbbf24;`
- Control buttons: match the existing pattern from InvestigationWorkspaceView (pause=amber, stop=red, resume=green)

## What NOT to Do

- Do NOT duplicate the KnowledgeGraphCanvas — import and use the one from Phase 2
- Do NOT duplicate engine control API calls — import from `../../api/researcher-engine`
- Do NOT start the engine from this component — the engine is started by `escalateToInvestigation` (jabi.7)
- Do NOT create a separate store for activities — fetch directly from API
- Do NOT use the old `InvestigationWorkspaceView` as a base — build fresh using the new Focus architecture
- Do NOT remove the inquiry threads bar if it exists in the Phase 2 layout — keep it for linked inquiries

## Verification

```bash
cd /home/nishantg/Projects/MCPL/Veracity
test -f crates/desktop/ui/src/lib/components/focus/InvestigationFocusView.svelte && echo "OK"
# Check imports
grep "KnowledgeGraphCanvas" crates/desktop/ui/src/lib/components/focus/InvestigationFocusView.svelte
grep "ActivityFeed" crates/desktop/ui/src/lib/components/focus/InvestigationFocusView.svelte
grep "LifecycleStatusBadge" crates/desktop/ui/src/lib/components/focus/InvestigationFocusView.svelte
# Check engine controls
grep "handlePause\|handleResume\|handleStop" crates/desktop/ui/src/lib/components/focus/InvestigationFocusView.svelte
# Check layout
grep "focus-graph\|focus-panel" crates/desktop/ui/src/lib/components/focus/InvestigationFocusView.svelte
```
