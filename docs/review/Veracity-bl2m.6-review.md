## Status: NEEDS_CHANGES

### Acceptance Criteria
- [x] Criterion 1 — met: `ResearcherEngine` class with `start()`, `pause()`, `resume()`, `stop()` methods implemented in `engine/src/orchestrator/researcher_engine.py`
- [x] Criterion 2 — met: Engine runs autonomously in background via `_run_loop()` method, identifying gaps and searching for evidence continuously
- [x] Criterion 3 — PARTIALLY met: Gap identification uses heuristic analysis (low confidence, uncontested, single source, stale sources) rather than LLM as spec requires. This is an acceptable deviation but deviates from spec.
- [x] Criterion 4 — met: Evidence gathering reuses existing `SearchWebTool` from `engine/src/orchestrator/tools/search_web.py`
- [x] Criterion 5 — NOT met: `_apply_updates()` is an async function but is called without `await` at line 150, causing the coroutine to be garbage-collected. The knowledge graph is never actually updated.
- [x] Criterion 6 — NOT met: Same root cause as AC #5. Working model never evolves because `_apply_updates()` (and its inner call to `_update_working_model_summary()`) never executes.
- [x] Criterion 7 — met: SSE events stream via `stream_events()` method with all specified events
- [x] Criterion 8 — met: Pause/resume controls implemented in frontend and API endpoints
- [x] Criterion 9 — met: Activity feed component (`ActivityFeed.svelte`) shows autonomous actions
- [x] Criterion 10 — PARTIALLY met: Engine status indicator in `InvestigationWorkspaceView` works, but sidebar integration (Task 3) not implemented
- [x] Criterion 11 — met: `EngineRegistry` manages multiple concurrent engines correctly
- [x] Criterion 12 — PARTIALLY met: Configuration defined but `researcher_max_cycles` is never enforced in the loop
- [x] Criterion 13 — met: All builds pass

### Issues Found

#### Critical Issues

1. **`researcher_engine.py:150`** — `_apply_updates` is `async def` but called without `await`:
   ```python
   self._apply_updates(new_evidence, new_sources, updates)  # WRONG - missing await
   ```
   Should be:
   ```python
   await self._apply_updates(new_evidence, new_sources, updates)
   ```
   **Impact**: AC #5 and AC #6 are broken. The engine runs cycles but never actually updates the knowledge graph or working model. This causes the "graph_updated" events to always show 0 claims/evidence.

#### Minor Issues

2. **`researcher_engine.py:108`** — Unused variable:
   ```python
   cycle_id = f"cycle_{self._cycle_count}"  # Assigned but never used
   ```
   Remove this line.

3. **`researcher_engine.py:308`** — Chinese text in LLM prompt:
   ```python
   Focus on queries that will find高质量 sources and evidence."""
   ```
   Should be:
   ```python
   Focus on queries that will find high-quality sources and evidence."""
   ```

4. **`researcher_engine.py:423-424`** — Inline Python comments in f-string prompts:
   ```python
   {json.dumps(claims[:10], indent=2)}  # Limit to 10 for context
   {json.dumps(evidence[:10], indent=2)}  # Limit to 10 for context
   ```
   These comments appear literally in the prompt sent to the LLM. Remove the inline comments.

5. **`researcher_engine.py`** — `researcher_max_cycles` not enforced:
   The config defines `researcher_max_cycles: int = 100` but the `_run_loop` never checks if this limit is reached. Add a check after incrementing `_cycle_count`:
   ```python
   if self._cycle_count >= settings.researcher_max_cycles:
       self.stop()
       break
   ```

### Build Check
- Frontend: PASS — `npm run build` completes successfully (CSS warnings are pre-existing)
- Engine: PASS — `python -m py_compile` on all new Python files passes
- API: PASS — `cargo check -p veracity-api` completes successfully

### Files Created (Correct)
- `engine/src/orchestrator/researcher_engine.py` - Main ResearcherEngine class
- `engine/src/orchestrator/engine_registry.py` - Engine registry for managing multiple engines
- `engine/src/api/investigation_engine.py` - API endpoints for engine control
- `engine/src/config.py` - Configuration additions
- `crates/desktop/ui/src/lib/api/researcher-engine.ts` - Frontend API client
- `crates/desktop/ui/src/lib/components/workspace/ActivityFeed.svelte` - Activity feed component
- `crates/desktop/ui/src/lib/components/workspace/InvestigationWorkspaceView.svelte` - Investigation workspace view

### Files Modified (Correct)
- `engine/src/api.py` - Added investigation_engine router
- `crates/api/src/routes/api/investigate.rs` - Added investigation engine proxy routes

### Recommended Fixes

**Required (Critical):**
1. Add `await` before `self._apply_updates()` call on line 150

**Recommended (Minor):**
2. Remove unused `cycle_id` variable on line 108
3. Fix Chinese text in LLM prompt on line 308
4. Remove inline Python comments from f-strings on lines 423-424
5. Enforce `researcher_max_cycles` limit in `_run_loop`
