## QA Status: NEEDS_CHANGES

### Spec Compliance

- All acceptance criteria checked: yes
- Issues:
  - **AC #5 BROKEN** — "New evidence updates claim confidence and verdicts" — `_apply_updates` is `async def` but called without `await` at `researcher_engine.py:150`. The coroutine is created and immediately garbage-collected. The knowledge graph is **never updated**. Python emits `RuntimeWarning: coroutine '_apply_updates' was never awaited` at runtime.
  - **AC #6 BROKEN** — "Working model evolves with each cycle" — same root cause as AC #5. `_working_model` is never mutated after each cycle. `_update_working_model_summary` (also async, called inside `_apply_updates`) is likewise never executed.
  - **AC #3 DEVIATED** — "Gap identification uses LLM to analyze the knowledge graph" — `_identify_gaps` is a pure Python heuristic (no LLM call), whereas the spec requires STRONG_MODEL. The implementation is deterministic and cheaper, but does not meet the spec. This is an acceptable pragmatic deviation but should be noted.
  - **AC #12 PARTIAL** — `researcher_max_cycles` is defined in config and settable via env `VERACITY_RESEARCHER_MAX_CYCLES`, but `_run_loop` never checks or enforces it. The loop runs unbounded until manually stopped.
  - **AC #10 PARTIAL** — "Engine status indicator in sidebar reflects current state" — `InvestigationWorkspaceView` has a status indicator, but no changes were made to sidebar components (task 3 territory). Sidebar doesn't wire to `InvestigationWorkspaceView` yet.

### Build Verification

- Frontend: **PASS** — `npm run build` succeeds in 2.38s, no errors. One pre-existing CSS warning in `InlineProgress.svelte` (unrelated to this task).
- Engine (Python): **PASS** — all 3 new Python files compile cleanly via `py_compile`.
- API (Rust): **PASS** — `cargo check -p veracity-api` finishes cleanly, no errors or warnings.

### Code Quality

**Bug — Critical:**

1. `researcher_engine.py:150` — `self._apply_updates(new_evidence, new_sources, updates)` must be `await self._apply_updates(new_evidence, new_sources, updates)`. This is the root cause of stalled inner review cycles: the engine loop runs and emits events, but KG counts in `graph_updated` events always show 0 because the actual mutation never happens.

**Bugs — Minor:**

2. `researcher_engine.py:108` — `cycle_id = f"cycle_{self._cycle_count}"` is assigned but never used. Remove it.

3. `researcher_engine.py:308` — LLM prompt contains Chinese characters: `"find高质量 sources and evidence"`. This is an artifact. Replace with `"Find high-quality sources and evidence."`.

4. `researcher_engine.py:423-424` — Python inline comments inside f-string prompt text are passed literally to the LLM:
   ```python
   {json.dumps(claims[:10], indent=2)}  # Limit to 10 for context
   ```
   The `# Limit to 10 for context` comment appears in the prompt. Strip these inline comments from the f-string.

5. `researcher_engine.py` — `_run_loop` never checks `settings.researcher_max_cycles`. Add a guard after `while self.state == EngineState.ACTIVE:` or at cycle start.

6. `crates/api/src/routes/api/investigate.rs:309` — `extract_complete_events` calls `buffer.clear()` after returning the first event, discarding any subsequent complete events in the same chunk. This is acknowledged in a comment as "simplified", but means burst SSE events (e.g. `cycle_start` + `gaps_identified` in one chunk) will have only the first delivered. Acceptable for now but should be tracked.

**Non-issues:**

- Svelte 5: `onMount`/`onDestroy` are valid alongside runes. `$state`, `$derived`, `$props` usage is correct. No reactive deps read after early returns in `$effect`.
- `EngineRegistry` class-level dict is appropriate for single-worker deployment as noted in spec.
- `streamEngine` in TS follows the same SSE pattern as `investigation.ts`/`inquiry.ts`.
- `InvestigationWorkspaceView` `onGraphUpdated` passes stale `workspace.knowledgeGraph` to parent callbacks — the engine's `graph_updated` event only includes counts (not full KG), which is correct per the SSE schema. The local `totalClaims/Evidence/Sources` state is updated correctly from counts.

### Verdict

**NEEDS_CHANGES** — one critical fix required before merge:

1. **`researcher_engine.py:150`** — add `await` to `_apply_updates` call. This is the root cause of the stall; without it ACs #5 and #6 are broken and the engine produces no observable KG updates.

Recommended additional fixes (minor, same pass):

2. Remove unused `cycle_id` variable (line 108)
3. Fix Chinese text in LLM prompt (line 308)
4. Strip inline Python comments from f-string prompt bodies (lines 423-424, 426-427)
5. Enforce `researcher_max_cycles` in `_run_loop`

After fix #1, the core loop is functionally complete and all three builds pass. The AC #3 deviation (heuristic gap identification vs LLM) is acceptable given the deterministic behavior is more reliable and less expensive.
