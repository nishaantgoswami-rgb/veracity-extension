## QA Review: Source Hunter Agent — Multi-Pass SearXNG Search

### Status: NEEDS_CHANGES

---

### Critical Issues (must fix before merge)

- [ ] **`engine/src/agents/source_hunter.py:5-6` — Two unused imports that fail `ruff check`**

  ```python
  from ..orchestrator.tools.search_web import SearchWebTool, SearchWebInput, SearchResult
  from ..config import settings
  ```

  - `SearchResult` (line 5): imported but never referenced — `sr` in the dedup loop is untyped.
  - `settings` (line 6): imported but never referenced — the `SourceHunter.__init__` hardcodes the SearXNG URL as a default argument instead.

  The spec's acceptance criteria **explicitly** require `ruff check engine/src/agents/source_hunter.py` to pass (spec line 203). The inner review flagged `settings` and called for removal. The fix was not applied in commit `c8593b0`. Both imports will produce `F401` errors under ruff.

  **Fix**: Remove `SearchResult` from the line-5 import and remove line 6 entirely.

---

### Warnings (should fix)

- [ ] **`source_hunter.py:113-121` — Docstring and implementation disagree on strategy 3**

  The docstring lists strategy 3 as "Key terms only (remove stop words)" but the code implements "Primary source variation (`site:.gov OR site:.edu OR site:.org`)". The actual strategies match the spec acceptance criteria (original, quoted, primary-source, document-focused, news), but the docstring is stale and misleading.

- [ ] **`SourceClassification.credibility_indicators` field name** edges toward "credibility judgment" language. ADR-0014 section "What stays" and the spec (line 202) prohibit credibility judgments. The field values are structural (`domain_authority`, `wire_service`, `has_https`), but the name itself is confusing. This was carried verbatim from the spec template, so it is spec-compliant, but consider renaming to `structural_indicators` in a follow-up.

- [ ] **Pytest collection fails** with `ModuleNotFoundError: No module named 'cognee'` in `test_cognee_smoke.py`. This is a pre-existing infrastructure condition (cognee requires Docker/venv), not introduced by this bead, but test suite health is degraded.

---

### Spec Compliance

- [x] `SourceHunter` class with `hunt()` method returning `SourceHunterOutput`: **MET** — class and method present, correct signature, correct return type.
- [x] Query variations (original, quoted, primary-source, document-focused, news): **MET** — all five strategies present in `_generate_variations`.
- [x] Parallel SearXNG searches via `asyncio.gather()`: **MET** — `asyncio.gather(*tasks, return_exceptions=True)`.
- [x] URL-based deduplication with query tracking: **MET** — `seen_urls` dict, `found_by_queries` list updated on revisit.
- [x] Source classification by domain pattern: **MET** — 8 types: government, academic, news, blog, social_media, legal, data_repository, other.
- [x] `is_primary` flag for government, academic, legal, data sources: **MET** — correctly set in `_classify_source`; PDFs also flagged as primary.
- [x] Results sorted (primary first, then cross-query frequency): **MET** — `sorted(..., key=lambda s: (-int(s.classification.is_primary), -len(s.found_by_queries)))`.
- [x] No credibility judgments — structural indicators only: **MET** — `_classify_source` docstring explicitly states "no judgment of trustworthiness"; all indicators are domain/format/protocol facts.
- [ ] `ruff check engine/src/agents/source_hunter.py` passes: **NOT MET** — two unused imports (`SearchResult`, `settings`) will produce F401 errors.

---

### Architecture Notes

- **Scope is correct**: this bead implements Phase 2 (Search & Gather) of ADR-0014's six-phase pipeline. No Cognee operations, no multi-tenancy scoping — both are appropriate since search is not user-data-specific at this layer.
- **Integration readiness**: the two new files (`engine/src/agents/__init__.py`, `engine/src/agents/source_hunter.py`) are additive with no changes to existing files. Will merge cleanly.
- **The only blocker is the unused imports** — a one-line fix. All functional logic is correct and complete.
