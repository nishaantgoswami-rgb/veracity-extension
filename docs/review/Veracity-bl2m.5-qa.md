## QA Status: NEEDS_CHANGES

### Spec Compliance

All acceptance criteria checked: **yes**

- [x] 1. `POST /api/v1/research` endpoint exists in Python engine — registered in `engine/src/api.py` (not `__init__.py` as spec states, but correct: `api.py` is the actual router module, `api/` is a sibling directory of sub-handlers)
- [x] 2. Research pipeline decomposes query into 2-4 checkable claims
- [x] 3. Evidence gathered in parallel (`asyncio.gather` over `_research_claim` tasks)
- [x] 4. Cross-reference with existing workspace claims when `existing_claims` provided
- [x] 5. Each claim gets a verdict: confirmed / refuted / contested / unverifiable / pending
- [x] 6. Results are structured (claims, evidence, sources, connections)
- [x] 7. SSE events stream all pipeline stages to frontend
- [x] 8. `ResearchWorkspaceView` renders claims with verdict badges and evidence
- [x] 9. Workspace KG is updated on `onComplete` — **build passes**, but see CRITICAL issue below
- [x] 10. Working model updates with confidence, stability, and gaps
- [x] 11. Build passes (see Build Verification)
- [x] 12. Parallel pipeline design supports 3-minute budget

Issues:

- **CRITICAL**: AC #9 is functionally broken at runtime — see Code Quality section.

---

### Build Verification

- **Frontend**: PASS — `✓ built in 2.31s`. CSS warnings in `InlineProgress.svelte` (`.ilp-wm-bar`, `.ilp-wm-fill`, etc.) are pre-existing and unrelated to this task.
- **Engine**: PASS — `python -m py_compile` succeeds for both `engine/src/api/research.py` and `engine/src/orchestrator/research.py`.
- **API (Rust)**: PASS — `cargo check -p veracity-api` finishes with `Finished dev profile [unoptimized + debuginfo] target(s) in 0.14s`.

---

### Code Quality

#### CRITICAL — Connection type mismatch (unfixed from inner review)

The inner review flagged this. **It is still not fixed.**

**Backend** (`engine/src/orchestrator/research.py`) emits connections as:
```json
{ "from_id": "...", "to_id": "...", "type": "supports|contradicts|related", "reason": "..." }
```

**Frontend** (`crates/desktop/ui/src/lib/types/workspace.ts`) defines `Connection` as:
```typescript
interface Connection {
  id: string;
  fromClaimId: string;
  toClaimId: string;
  type: ConnectionType;
  strength: number;
}
```

**The fix applied** in `research.ts` (lines 196, 206):
```typescript
callbacks.onCrossReference?.(data.connections as Connection[]);
// ...
connections: data.connections as Connection[],
```

This is an **unsafe `as` cast** — TypeScript trusts it at compile time, but the objects passed to `workspaceStore.updateKnowledgeGraph` and `workspaceStore.onCrossReference` will have wrong field names (`from_id`/`to_id` instead of `fromClaimId`/`toClaimId`). Any code that reads `connection.fromClaimId` will get `undefined` at runtime, silently breaking connection display and KG integrity.

**Required fix**: Add a converter function in `research.ts` (as the inner reviewer specified):

```typescript
function _convertConnections(raw: Array<{ from_id: string; to_id: string; type: string; reason?: string }>): Connection[] {
  return raw.map((c, i) => ({
    id: `conn_${i}`,
    fromClaimId: c.from_id,
    toClaimId: c.to_id,
    type: c.type as ConnectionType,
    strength: 0.7,
  }));
}
```

Then replace both `as Connection[]` casts with calls to `_convertConnections(data.connections)`.

#### Minor — Spec note on `_classify_query` model

The spec's "Important Notes" says strong_model for classification, but the per-step description says FAST_MODEL. The implementation follows the per-step description (FAST_MODEL for classify). This is a spec contradiction — not an implementation bug. The per-step guidance is more specific and the choice is defensible.

#### Fixed from inner review ✓

- `researchMode` / `handleResearchModeChange` unused state: **removed** (grep confirms absent)
- Unused imports in `ResearchWorkspaceView.svelte`: **removed** (build succeeds cleanly)

---

### Integration

- Rust route correctly proxies SSE to engine (`/research` added to `investigate.rs`, router merged in `mod.rs` via existing `investigate::router()`)
- `InvestigationWorkspace.svelte` updated (+8/-5 lines) to route research workspaces to `ResearchWorkspaceView`
- `workspaceStore.updateKnowledgeGraph` and `updateWorkingModel` exist and are called correctly on `onComplete`
- `streamResearch` signature matches `ResearchStreamCallbacks` interface — SSE event parsing covers all 7 spec events

---

### Verdict

**NEEDS_CHANGES** — one issue blocks merge:

1. **Connection type mismatch** (`research.ts` lines 196, 206): replace `as Connection[]` with `_convertConnections()` to properly map `from_id`/`to_id`/`reason` → `fromClaimId`/`toClaimId`/`strength`. Runtime silent failure otherwise.

All other issues from the inner review are fixed. Once the connection converter is added, this is ready to merge.
