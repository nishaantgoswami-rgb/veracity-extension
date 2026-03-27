### Status: PASS

## Summary
All spec requirements met.

## Checks

### Files Created/Modified
- `crates/desktop/ui/src/lib/components/focus/KnowledgeGraphCanvas.svelte` — engine markers and review rings added
- `crates/desktop/ui/src/lib/components/focus/LifecycleStatusBadge.svelte` — new component created

### KnowledgeGraphCanvas Verification
- ✅ Engine nodes: gear icon overlay at `(cx + r*0.6 - 5, cy - r*0.6 - 5)` with correct SVG path
- ✅ Gear icon color: `var(--text-muted)` — no click handlers (purely visual)
- ✅ Unreviewed engine nodes: pulsing amber ring (`#fbbf24`, `stroke-width: 2`, `needs-review-pulse` class)
- ✅ CSS `@keyframes review-pulse` in style block — no JavaScript animations
- ✅ No `filter: drop-shadow` — uses stroke opacity animation
- ✅ Tick handler updates gear/ring positions during force simulation
- ✅ Base node rendering unchanged (only overlays added)
- ✅ User/inquiry nodes render normally (no overlays)

### LifecycleStatusBadge Verification
- ✅ Props: `status: 'active' | 'synthesizing' | 'dormant' | 'concluded'`
- ✅ STATUS_CONFIG: all 4 statuses with correct colors (#4ade80, #818cf8, #fbbf24, #9ca3af)
- ✅ Svelte 5 runes: `$props()` and `$derived()`
- ✅ Pulse animation for active/synthesizing; no pulse for dormant/concluded
- ✅ Pill badge with dot + uppercase label — matches spec template exactly

### Validation
- `cargo check --workspace`: pre-existing failure (frontendDist path not built) — unrelated to Svelte changes; confirmed same error on main
- `docker compose config --quiet`: PASS
