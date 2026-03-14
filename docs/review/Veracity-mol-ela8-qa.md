## QA Review: JuniorResearcher Agent (Veracity-mol-ela8)

### Status: NEEDS_CHANGES

---

### Critical Issues (must fix before merge)

- [ ] **`_parse_findings` never populates `evidence_ids` / `claim_ids` in the returned `JuniorReport`**
  — `junior.py:_parse_findings` constructs `JuniorReport` with only `line_of_inquiry_id` and `tool_calls_used`. The `self.loi.evidence_ids` and `self.loi.claim_ids` lists (correctly populated during the tool loop) are never copied into the report. Consequence: every caller of `investigate()` receives a report with `evidence_ids=[]` and `claim_ids=[]`, and the `inquiry_complete` SSE event always emits `evidence_count: 0, claim_count: 0` even when dozens of items were collected. Fix:
  ```python
  report.evidence_ids = list(self.loi.evidence_ids)
  report.claim_ids    = list(self.loi.claim_ids)
  ```

---

### Warnings (should fix)

- [ ] **`_collect_evidence` type mismatch**: `tool_result` is typed `Any` at the dispatch level but sub-methods `_collect_search_evidence` and `_collect_scrape_evidence` call `.get()` assuming a `dict`. If a tool returns a non-dict (string error, `None`, etc.) all three collection methods will throw `AttributeError`. A guard like `if not isinstance(tool_result, dict): return` at the top of each sub-method would prevent silent crashes.

- [ ] **Pytest blocked by missing `cognee` module** — `tests/test_cognee_smoke.py` fails with `ModuleNotFoundError: No module named 'cognee'`. Pre-existing issue, not introduced by this bead, but the test suite cannot run a clean pass without it. Filed for visibility.

---

### Spec Compliance

- [x] **`JuniorReport` Pydantic model**: MET — all fields present (`line_of_inquiry_id`, `evidence_ids`, `claim_ids`, `key_findings`, `surprises`, `gaps`, `tool_calls_used`, `error`)
- [x] **`JUNIOR_SYSTEM_PROMPT`**: MET — matches spec verbatim; added dynamic date context (reasonable extension)
- [x] **`JuniorResearcher(BaseAgent)` class**: MET — correct inheritance, constructor accepts `model`, `registry`, `event_bus`, `evidence_store`, `loi`, `user_id`
- [x] **`investigate()` async method**: MET — emits `inquiry_started`, runs `_run_tool_loop_with_evidence`, parses findings, emits `inquiry_complete`
- [x] **`search_web` → EvidenceItem + `evidence_found` event**: MET — `_collect_search_evidence` creates items per result, calls `add_evidence`, emits `evidence_found` with `evidence_id`, `source_url`, `source_title`, `investigation_id`, `loi_id`
- [x] **`scrape_url` → update existing EvidenceItem + `evidence_found` event**: MET — `_collect_scrape_evidence` finds existing item by URL, updates `content`/`source_title`, emits `evidence_found` with `updated: True`; edge case of no prior item creates new one
- [x] **`extract_claims` → Claim objects via `add_claim`**: MET — `_collect_claims_evidence` creates `Claim` per entry, calls `add_claim`, links to source evidence, emits `claim_found`
- [x] **`user_id` injected into knowledge tool inputs**: MET — `_run_tool_loop_with_evidence` injects `tool_input["user_id"] = self.user_id` for `add_to_knowledge` and `search_knowledge`
- [ ] **`JuniorReport.evidence_ids` and `claim_ids` reflect collected IDs**: NOT MET — `_parse_findings` does not copy from `self.loi.evidence_ids` / `self.loi.claim_ids` (see Critical Issues)
- [x] **`__init__.py` exports**: MET — `JuniorResearcher` and `JuniorReport` added to `agents/__init__.py` and `__all__`
- [x] **Ruff lint**: MET — `uvx ruff check src/agents/junior.py src/agents/__init__.py` → All checks passed

---

### Architecture Notes

- **No credibility judgments**: System prompt explicitly says "You NEVER judge whether sources are trustworthy. You report what you found." — ADR-0014 compliance confirmed.
- **Multi-tenancy**: `user_id` flows from constructor through evidence items (`EvidenceItem.user_id`) and into knowledge tools. Correct.
- **Own tool loop (`_run_tool_loop_with_evidence`) vs `BaseAgent.run_tool_loop`**: The implementation adds a private loop instead of extending `run_tool_loop`. Spec says "Override the tool result handling in `run_tool_loop` or add a post-tool-call hook" — the private method satisfies the intent but duplicates the loop logic from `base.py`. Acceptable for now; flag for potential refactor.
- **Cognee not used directly**: `JuniorResearcher` writes to `EvidenceStore` (in-memory), not directly to Cognee. Cognee integration lives in the knowledge tools (`add_to_knowledge`, `search_knowledge`). This is correct per the pipeline design.
- **Two changed files only**: `engine/src/agents/junior.py` and `engine/src/agents/__init__.py` — clean, minimal footprint.
