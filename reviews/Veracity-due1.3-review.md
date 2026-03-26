# Review: Veracity-due1.3 — Hypothesis Tracking Panel (ACH-lite)

### Status: PASS

### Summary

All spec requirements have been implemented correctly. The types are properly appended to `focus.ts`, and `HypothesisPanel.svelte` implements all required features.

### Verification Results

| Check | Status |
|-------|--------|
| HypothesisPanel.svelte exists | ✅ |
| Hypothesis types in focus.ts | ✅ |
| HypothesisStatus type | ✅ |
| EvidenceRelation type | ✅ |

### Implementation Review

**Types (focus.ts):** All 4 new types correctly appended:
- `HypothesisStatus` with values `'active' | 'confirmed' | 'refuted' | 'abandoned'`
- `EvidenceRelation` with values `'supports' | 'contradicts' | 'neutral'`
- `HypothesisEvidence` interface with `node_id`, `relation`, `linked_at`
- `Hypothesis` interface with all required fields

**HypothesisPanel.svelte (911 lines):**
- ✅ Props interface matches spec exactly
- ✅ Status filter tabs with color coding per ClaimsPanel pattern
- ✅ Count badges per status
- ✅ Hypothesis cards with status badge, statement, confidence bar
- ✅ Evidence summary: "N supporting, M contradicting, K neutral"
- ✅ Expand toggle showing grouped evidence with colored left borders
- ✅ Each evidence item shows node label, node_type badge, confidence score
- ✅ Add hypothesis form with input + button
- ✅ Input clears after submit via `newStatement = ''`
- ✅ Drag-and-drop with `ondragover`, `ondragleave`, `ondrop` handlers
- ✅ Drop indicator with `outline: 2px dashed var(--accent-primary); outline-offset: -2px`
- ✅ Relation auto-determination using existing edges
- ✅ ACH matrix as HTML table (not chart library)
- ✅ Matrix columns truncated to 30 chars
- ✅ Top 10 evidence nodes by edge count
- ✅ Matrix only shows with ≥2 hypotheses AND ≥2 evidence nodes
- ✅ Legend: `+` supports, `-` contradicts, `?` neutral
- ✅ Selection with `var(--accent-primary)` border
- ✅ BEM-like `.hp-*` prefixed classes

### Rust Validation Note

`cargo check --workspace` fails with:
```
error: The `frontendDist` configuration is set to `"ui/dist"` but this path doesn't exist
```

This is expected — the frontend hasn't been built. The workspace will compile once `ui/dist` exists (after `npm run build`).

### Notes

- The `counts` object uses `filter.key` as property access, which works but is technically unsafe (TypeScript strict mode may warn). This matches the pattern used in ClaimsPanel.
- The ACH matrix `getRelation` function is a closure that captures `hypotheses` — this is intentional and efficient.
- No existing review file to update; this is the initial review.
