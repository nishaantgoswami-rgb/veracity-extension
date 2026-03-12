# QA Report: Veracity-mol-4wvc — Block 7 Frontend KG Integration

**Date:** 2026-03-13
**Branch:** kg/Veracity-mol-4wvc
**Reviewer:** QA Agent (Claude Sonnet 4.6)

---

## VERDICT: PASS (after fixes)

Build passes. All acceptance criteria met. 6 broken API endpoint paths were corrected before this report.

---

## Build Status

**PASS** — `npm run build` completes successfully with zero TypeScript errors.

Pre-existing warnings (not caused by this block):
- Svelte CSS unused-selector warnings in `SettingsModal.svelte`
- Tauri dynamic import warning in transport layer

---

## Acceptance Criteria

| Criterion | Status |
|---|---|
| `types/kg.ts` exists with all KG types from spec | PASS |
| `Transport` interface has all 14 new KG methods | PASS |
| `http.ts` implements all 14 KG methods | PASS (endpoint paths fixed) |
| `tauri.ts` implements all 14 KG methods (delegation) | PASS |
| `api.ts` exports all KG functions as top-level async | PASS |
| `api.ts` exports `subscribeToGraphEvents` with SSE + Tauri fallback | PASS |
| `GraphSyncBanner.svelte` renders nothing/amber/red by sync state | PASS |
| `EntityRelationships.svelte` loads one-hop relationships | PASS |
| `EvidenceTimeline.svelte` displays vertical lifecycle timeline | PASS |
| `EvidencePanel.svelte` three tabs, SSE subscription, cleanup | PASS |
| Claims tab is intentional placeholder per spec | PASS |
| `TheoryManager.svelte` full CRUD + link/unlink evidence | PASS |
| `ResearchWorkspace.svelte` gains `workspaceId` prop + Evidence/Theories tabs | PASS |
| `Sidebar.svelte` accepts `kgEntityCount`/`kgTheoryCount` props | PASS |
| `app.css` gains `--lifecycle-*` and `--qualification-*` CSS variables | PASS |
| All new components use Svelte 5 runes (`$props`, `$state`, `$derived`, `$effect`) | PASS |
| All components use CSS variables only (no hardcoded colors) | PASS |
| `npm run build` passes without TypeScript errors | PASS |

---

## Critical Issues Fixed

**File:** `crates/desktop/ui/src/lib/transport/http.ts`

### 1. Singular → Plural endpoint paths (4 fixes)

The implementation used singular path segments where the backend uses plural:

| Wrong | Fixed |
|---|---|
| `/api/graph/workspace/{id}` | `/api/graph/workspaces/{id}` |
| `/api/graph/entity/{id}` | `/api/graph/entities/{id}` |
| `/api/graph/entity/{id}/relationships` | `/api/graph/entities/{id}/relationships` |
| `/api/graph/entity/{id}/lifecycle` | `/api/graph/entities/{id}/lifecycle` |

### 2. Wrong base path for theories read

| Wrong | Fixed |
|---|---|
| `/api/research/{id}/theories` (GET) | `/api/graph/workspaces/{id}/theories` |

The read endpoint lives under `/api/graph/`, not `/api/research/`.

### 3. No GET endpoint for questions

`/api/research/{id}/questions` does not exist as a GET endpoint. Fixed by loading questions from the workspace graph snapshot: `GET /api/graph/workspaces/{id}` returns `questions[]` in the envelope.

### 4. Response type mismatches (write endpoints)

| Endpoint | Backend actual response | Fix applied |
|---|---|---|
| `POST /api/research/{id}/theories` | `{ theory_id: string }` on 201 | Post-fetch full theory list; find by `theory_id` |
| `PATCH /api/research/{id}/theories/{tid}` | `{ theory_id: string }` on 200 | Post-fetch full theory list; find by `theory_id` |
| `DELETE /api/research/{id}/theories/{tid}` | `{ deleted: boolean }` | Ignore response body; return `true` |

---

## Non-Critical Issues (Not Fixed)

- **`EvidencePanel.svelte` SSE re-fetch on own writes:** `theory-updated` events trigger a re-fetch even for writes the current user initiated. This is slightly over-fetching but produces correct results. The spec suggests suppressing own-write events but does not mandate it.
- **`TheoryManager.svelte` `$state(initialEntityId)` Svelte warning:** Intentional — the panel initialises to a passed-in entity ID and then tracks selection independently. Correct behaviour; Svelte compiler warning is benign.

---

## TODOs / Stubs

None found in any of the 13 changed files. The only "coming soon" text is the explicitly spec'd Claims tab placeholder.

---

## Files Reviewed

- `crates/desktop/ui/src/lib/types/kg.ts`
- `crates/desktop/ui/src/lib/api.ts`
- `crates/desktop/ui/src/lib/transport/mod.ts`
- `crates/desktop/ui/src/lib/transport/http.ts` ← fixed
- `crates/desktop/ui/src/lib/transport/tauri.ts`
- `crates/desktop/ui/src/lib/components/EvidencePanel.svelte`
- `crates/desktop/ui/src/lib/components/TheoryManager.svelte`
- `crates/desktop/ui/src/lib/components/EvidenceTimeline.svelte`
- `crates/desktop/ui/src/lib/components/EntityRelationships.svelte`
- `crates/desktop/ui/src/lib/components/GraphSyncBanner.svelte`
- `crates/desktop/ui/src/lib/components/ResearchWorkspace.svelte`
- `crates/desktop/ui/src/lib/components/Sidebar.svelte`
- `crates/desktop/ui/src/app.css`
- `crates/api/src/routes/api/graph.rs` (backend endpoint verification)
- `crates/api/src/routes/api/rg_write.rs` (backend endpoint verification)
