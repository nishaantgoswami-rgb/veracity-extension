# jabi.2 — Durable ActivityFeed component

## Summary

Rewrite the ActivityFeed to be a durable, server-backed component that fetches from the API instead of only showing in-memory SSE events. Adds review queue badge, relative timestamps, filtering, and auto-refresh polling.

## Target Files

- Create `crates/desktop/ui/src/lib/components/focus/ActivityFeed.svelte` (new durable version)
- The old `crates/desktop/ui/src/lib/components/workspace/ActivityFeed.svelte` stays as-is for backward compat

## Reference

- Read `crates/desktop/ui/src/lib/components/workspace/ActivityFeed.svelte` for existing patterns (emojis for icons, feed-list layout)
- The API endpoint `GET /focuses/{id}/activity` is created by jabi.3 — this task depends on it

## What To Do

### Types

Add to `crates/desktop/ui/src/lib/types/activity.ts` (or inline in the component):

```typescript
export interface EngineActivity {
  id: string;
  focus_id: string;
  kind: string;
  message: string;
  detail: Record<string, unknown>;
  cycle_id: number | null;
  created_at: string; // ISO timestamp
}
```

## Component Spec

File: `crates/desktop/ui/src/lib/components/focus/ActivityFeed.svelte`

### Props

```typescript
interface Props {
  focusId: string;
  activities?: EngineActivity[];   // Initial activities (optional, for SSR/preload)
  reviewCount?: number;            // Number of items needing review
  onReviewItem?: (activityId: string) => void;  // Callback when user clicks review
}
```

### Behavior

1. **On mount**: Fetch `GET /api/focuses/{focusId}/activity?limit=50` and populate the feed
2. **Auto-refresh**: Poll every 30 seconds when the engine is active. Use `setInterval` in `onMount`, clear in `onDestroy`
3. **Chronological stream**: Show items newest first. Each item shows:
   - Kind icon (use SVG icons, not emojis — match the glass/dark design system)
   - Message text
   - Relative time (e.g., "3m ago", "1h ago", "2d ago")
   - Expandable detail section (click to expand, shows `detail` JSON formatted)
4. **Review badge**: At the top of the feed, show a badge with `reviewCount`. Clicking it calls `onReviewItem` for the oldest unreviewed item
5. **Filter by kind**: Dropdown or toggle buttons at the top to filter by activity kind (e.g., "all", "cycle", "gap", "evidence", "error")

### Kind Icons (SVG paths or CSS classes)

| Kind | Icon | Color |
|------|------|-------|
| `cycle_start` | Refresh/rotate | `var(--accent-primary)` |
| `cycle_complete` | Checkmark | `#4ade80` |
| `cycle_error` | X-circle | `#ef4444` |
| `gaps_identified` | Search/magnifier | `#fbbf24` |
| `evidence_gathered` | Book/document | `#818cf8` |
| `evaluation_complete` | Scale/balance | `#a78bfa` |
| `graph_updated` | Network/graph | `var(--accent-primary)` |
| `engine_paused` | Pause | `#fbbf24` |
| `engine_complete` | Flag | `#9ca3af` |
| default | Pin | `var(--text-muted)` |

### Relative Time Helper

```typescript
function relativeTime(isoString: string): string {
  const now = Date.now();
  const then = new Date(isoString).getTime();
  const diffMs = now - then;
  const diffMin = Math.floor(diffMs / 60000);
  if (diffMin < 1) return 'just now';
  if (diffMin < 60) return `${diffMin}m ago`;
  const diffHr = Math.floor(diffMin / 60);
  if (diffHr < 24) return `${diffHr}h ago`;
  const diffDay = Math.floor(diffHr / 24);
  return `${diffDay}d ago`;
}
```

### Layout

```
+--------------------------------------------+
| ACTIVITY  [3 need review]  [Filter: All v] |
+--------------------------------------------+
| [icon] 3m ago  Engine found new evidence   |
|        > detail expandable                 |
|------------------------------------------- |
| [icon] 12m ago Cycle 5 complete            |
|------------------------------------------- |
| [icon] 15m ago Gaps identified: 3          |
|        > detail expandable                 |
+--------------------------------------------+
```

### Styling

- Match the existing glass/dark design system (`var(--bg-secondary)`, `var(--glass-border)`, etc.)
- Feed items should have hover state with subtle background change
- Error items get `rgba(255, 0, 0, 0.1)` background
- Review badge: amber pill badge with count
- Smooth scroll for the feed list
- Max height with overflow-y auto

### API Integration

```typescript
async function fetchActivities() {
  const res = await fetch(`/api/focuses/${focusId}/activity?limit=50`);
  if (res.ok) {
    const data = await res.json();
    activities = data.activities;
  }
}

async function fetchReviewCount() {
  const res = await fetch(`/api/focuses/${focusId}/activity/review`);
  if (res.ok) {
    const data = await res.json();
    reviewCount = data.items.length;
  }
}
```

## What NOT to Do

- Do NOT delete the old `workspace/ActivityFeed.svelte` — it is still used by `InvestigationWorkspaceView.svelte` (dead code but referenced)
- Do NOT use emojis for icons — use SVG icons or CSS-drawn icons
- Do NOT use WebSocket — use simple HTTP polling (30s interval)
- Do NOT fetch on every render — only on mount and at the polling interval
- Do NOT show raw JSON in the feed — format the `detail` object into human-readable key-value pairs

## Verification

```bash
cd /home/nishantg/Projects/MCPL/Veracity
test -f crates/desktop/ui/src/lib/components/focus/ActivityFeed.svelte && echo "OK"
# Check it has the right props
grep "focusId" crates/desktop/ui/src/lib/components/focus/ActivityFeed.svelte
grep "reviewCount" crates/desktop/ui/src/lib/components/focus/ActivityFeed.svelte
grep "onReviewItem" crates/desktop/ui/src/lib/components/focus/ActivityFeed.svelte
# Check polling
grep "setInterval" crates/desktop/ui/src/lib/components/focus/ActivityFeed.svelte
grep "30000\|30_000\|30 * 1000" crates/desktop/ui/src/lib/components/focus/ActivityFeed.svelte
```
