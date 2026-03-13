## QA Review: Timeline Builder Agent (Veracity-b7s.3)

### Status: NEEDS_CHANGES

---

### Critical Issues (must fix before merge)

- [ ] **`dataset_name` parameter is dead code** (`engine/src/agents/timeline_builder.py:83`): The parameter is accepted and documented as "Cognee dataset for additional context" but is never used. The spec includes `from ..knowledge.engine import search_knowledge` as an import — the clear intent is that `build_timeline` should query Cognee for KG context to enrich event extraction. `ClaimVerifier` (the preceding agent) establishes the pattern: it imports and uses `search_knowledge`. `TimelineBuilder` breaks this contract silently. Either: (a) add a `search_knowledge` call using `dataset_name`, or (b) remove `dataset_name` from the signature if Cognee enrichment is deferred.

---

### Warnings (should fix)

- [ ] **Silent exception swallowing without logging** (`timeline_builder.py:195-196`): `except Exception: return []` discards all LLM errors, JSON parse errors, and API failures without any trace. Other agents in the project should be checked for consistency, but at minimum a `logger.warning(...)` or `tracing`-style log should be emitted so failures are observable in production.

- [ ] **Anachronistic evidence detection not implemented** (`timeline_builder.py:53`): The class docstring explicitly lists "Anachronistic evidence (evidence that predates the event it describes)" as a detection capability. No code implements this. The ADR-0014 Phase 4 includes it in the inference catalog. It is not in the acceptance criteria, so this is not blocking, but the docstring claim is misleading. Either implement it or remove the docstring bullet.

- [ ] **Chronological sort is lexicographic, not temporal** (`timeline_builder.py:107`): `events.sort(key=lambda e: e.date)` sorts by the raw ISO string. Mixed-precision dates (`"2024"`, `"2024-03"`, `"2024-03-15"`) sort correctly by string comparison, but approximate dates (e.g. `"circa 2020"` or any non-ISO string the LLM produces despite the prompt) will sort incorrectly and not raise errors. Not blocking, but worth a comment.

---

### Spec Compliance

- [x] **`TimelineBuilder` class with `build_timeline()` method**: MET — class and method present with correct signature
- [x] **Extracts date-anchored events from source texts via LLM**: MET — `_extract_events` uses litellm with structured prompt
- [x] **Events sorted chronologically with date precision indicators**: MET — sorted by `.date`, `date_precision` field populated
- [x] **Detects conflicts where sources report different dates for the same event**: MET — `_detect_conflicts` with Jaccard word-overlap heuristic
- [x] **Detects publication clusters (coordinated publication timing)**: MET — `_detect_publication_clusters` with 24h sliding window
- [x] **Date range calculated (earliest to latest event)**: MET — `date_range` dict populated after sort
- [x] **Handles imprecise dates (month-level, year-level, approximate)**: MET — LLM instructed to use YYYY-MM/YYYY formats; `date_precision` field models precision
- [x] **Returns empty result gracefully when no sources provided**: MET — early return on `if not sources`
- [x] **System prompt focused on precision and conflict detection**: MET — system message explicitly targets date precision and disagreement
- [x] **`TimelineBuilder` exported from `__init__.py`**: MET — all five public symbols exported
- [~] **`ruff check` passes**: UNVERIFIABLE — ruff not installed in CI environment; code is clean by inspection (no obvious lint violations; unused `date` import from spec was correctly excluded)
- [~] **`search_knowledge` import / Cognee context**: NOT MET per spec intent — import absent, `dataset_name` unused (see Critical Issues)

---

### Architecture Notes (ADR-0014)

**Compliant:**
- Python-only engine agent, not embedded in Rust — OK
- LLM orchestrated via litellm — OK
- Pydantic models for all I/O — OK
- Async throughout, no blocking calls — OK
- **No credibility judgments anywhere** — clean; grep for credib/trust/reliab/bias returns zero matches

**Deviations:**
- ADR-0014 Phase 4 states: "Analysis agents query the knowledge graph for patterns." `TimelineBuilder` does not query Cognee at all. The `dataset_name` parameter implies it should. `ClaimVerifier` (the block before this) correctly calls `search_knowledge`. This agent is the odd one out.
- Multi-tenancy: no user-scoping applied because Cognee is not called. If `dataset_name` is later wired to a user identity, the fix is localized to `build_timeline`.

**Integration:**
- No new dependencies introduced
- `__init__.py` exports are complete and consistent with existing agent exports
- pytest fails at collection due to `cognee` module not installed — this is a pre-existing environment issue, not introduced by this change

---

### Recommended Fix (minimal)

In `build_timeline`, after extracting events, add a Cognee knowledge query using `dataset_name` to enrich temporal context — matching the `ClaimVerifier` pattern. If Cognee enrichment is intentionally deferred for this agent, remove `dataset_name` from the signature and update the docstring to not imply KG usage.
