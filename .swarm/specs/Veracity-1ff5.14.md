# Visual polish: colors, skeletons, responsive

## Target Files

- `crates/desktop/ui/src/lib/components/investigation/InquiryView.svelte`
- `crates/desktop/ui/src/lib/components/investigation/InlineProgress.svelte`

## What To Do

### 1. Depth badge color consistency (InquiryView.svelte)

1. Find where depth badges are rendered (in QueryBubble or InquiryView). Depth values are: `quick_check`, `investigation`, `deep`.

2. Ensure consistent colors across all components:
   - `quick_check` → green (success color)
   - `investigation` → blue/primary (accent color)
   - `deep` → orange/amber (warning color)

3. If colors are defined inline, extract them to CSS custom properties used consistently.

### 2. Loading skeleton for investigation results

1. In InlineProgress.svelte, when the investigation has just started (0 sources, 0 claims, no activities yet), show a skeleton loading state instead of blank space.

2. Add a simple CSS skeleton animation:
```css
.skeleton {
  background: linear-gradient(90deg, var(--bg-secondary) 25%, var(--bg-tertiary) 50%, var(--bg-secondary) 75%);
  background-size: 200% 100%;
  animation: skeleton-shimmer 1.5s ease-in-out infinite;
  border-radius: 4px;
}
@keyframes skeleton-shimmer {
  0% { background-position: -200% 0; }
  100% { background-position: 200% 0; }
}
```

3. Show 3 skeleton lines (height: 12px, widths: 80%, 60%, 40%) in the activity feed area when activities array is empty:
```svelte
{#if message.activities.length === 0}
  <div class="skeleton" style="width: 80%; height: 12px; margin-bottom: 8px;"></div>
  <div class="skeleton" style="width: 60%; height: 12px; margin-bottom: 8px;"></div>
  <div class="skeleton" style="width: 40%; height: 12px;"></div>
{:else}
  <!-- existing activity feed -->
{/if}
```

## What NOT To Do

- Do NOT add responsive/mobile layout changes — that's a larger task
- Do NOT change the investigation progress logic
- Do NOT add time grouping to conversations — that's a separate task
- Keep changes minimal — this is polish, not a redesign

## Verification

```bash
cd crates/desktop/ui
npm run check 2>&1 | tail -20
```
