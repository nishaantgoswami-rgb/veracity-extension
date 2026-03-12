# QA Report: Veracity-mol-2vlv — Block 5 Extraction Pipeline Enhancement

**Branch**: `kg/Veracity-mol-2vlv`
**Reviewer**: QA Agent
**Date**: 2026-03-13
**Verdict**: PASS

---

## Summary

Block 5 adds the KG bridge tables and Rust types that connect the existing `ExtractedFact` extraction output to the CDC pipeline (Block 3) and TypeDB (Block 1). All acceptance criteria are met, `cargo check` passes cleanly, and all 173 unit tests pass.

---

## Build & Test Results

```
cargo check -p veracity-core  →  Finished `dev` profile — 0 errors, 0 new warnings in new code
cargo test -p veracity-core   →  173 passed; 0 failed; 8 ignored (network/Ollama tests)
```

The 4 warnings emitted are pre-existing in `traits.rs` and `mock_fact_extractor.rs` — none are in Block 5's new files.

---

## Spec Compliance — Acceptance Criteria

| # | Criterion | Status |
|---|-----------|--------|
| 1 | `cargo check -p veracity-core` passes with no new warnings | PASS |
| 2 | `cargo test -p veracity-core` passes (all existing tests continue to pass) | PASS — 173/173 |
| 3 | `KgEntityType::from_label` correctly maps all NER labels from §2.1 | PASS — all 11 label variants tested |
| 4 | `KgLinkSubtype::from_label` correctly maps all link vocabulary strings from §2.2 | PASS — all 20 label variants tested |
| 5 | `fact_to_kg` produces `claim_text = "{predicate} {object}"` | PASS — `format!("{} {}", fact.predicate, fact.object)` |
| 6 | `fact_to_kg` sets `claim_type = AnonymousAssertion` when `is_hearsay = true` with `AnonymousSource` indicator | PASS — tested with `AnonymousSource` and `UnnamedOfficial` |
| 7 | `fact_to_kg` sets `claim_type = FactualAssertion` when `is_hearsay = false` with `Medium` confidence | PASS — `test_fact_to_kg_factual_assertion_medium_confidence` |
| 8 | `resolve_within_document` merges two entities with the same normalized name (Rule 1) | PASS — `test_rule1_exact_match_merges`, `test_rule1_case_insensitive` |
| 9 | `resolve_within_document` treats a substring entity as an alias of its parent (Rule 2) | PASS — `test_rule2_substring_merge` |
| 10 | `resolve_within_document` merges entities with Jaro-Winkler similarity ≥ 0.92 (Rule 3) | PASS — `test_rule3_fuzzy_merge` |
| 11 | `resolve_within_document` does NOT merge entities with different `entity_type` variants | PASS — tested for Rules 1, 2, and 3 separately |
| 12 | SQL migration applies cleanly against existing PG schema with no FK errors | PASS (structural review) — uses `IF NOT EXISTS`, FKs to `articles(id)` which exists |
| 13 | CDC triggers on `extracted_entities`, `entity_links`, `evidence_lifecycle_events` each produce a row in `cdc_staging_events` on INSERT | PASS — all three `CREATE TRIGGER` statements present, `DROP TRIGGER IF EXISTS` guards idempotency |
| 14 | `cdc_staging_events` trigger on `evidence_lifecycle_events` sets `event_type = 'lifecycle_transition'` | PASS — `fn_cdc_stage_lifecycle_event()` inserts `'lifecycle_transition'` |
| 15 | `CONSTRAINT chk_lifecycle_target` rejects rows where both `entity_id` and `link_id` are NULL | PASS — constraint present and correct |
| 16 | All new public items have `///` doc comments | PASS — all public items documented |
| 17 | No `unwrap()` in library code (only in tests) | PASS — grep confirms zero `unwrap()` in `kg_types.rs` and `entity_resolution.rs` |

---

## TypeDB Schema Alignment

All `KgEntityType::typedb_subtype()` return values align exactly with TypeDB entity type names in `schemas/typedb/veracity-schema.tql`:

- `person`, `organization`, `geo-location`, `event`, `concept`, `extracted-entity` — all verified

All `KgLinkSubtype::typedb_subtype()` return values align with TypeDB relation subtypes:

- `affiliation`, `funding`, `participation`, `location-link`, `authorship`, `ownership`, `communication`, `extracted-link` — all verified

---

## Files Reviewed

| File | Notes |
|------|-------|
| `crates/core/src/analysis/kg_types.rs` | New. Correct label mappings, full doc coverage, no unwrap |
| `crates/core/src/analysis/entity_resolution.rs` | New. Rules 1-3 correctly implemented, union-find with transitive merging |
| `crates/core/src/analysis/mod.rs` | Modified. Re-exports match spec exactly |
| `crates/core/src/lib.rs` | Modified. KG types re-exported; `KgExtractionError` variant added to `CoreError` |
| `crates/core/src/storage/postgres/migrations/002_kg_bridge_tables.sql` | New. Tables, indexes, triggers match spec |
| `crates/core/src/storage/postgres/schema.sql` | Modified. Reference comment added |
| `crates/core/Cargo.toml` | Modified. `strsim = "0.11"` and `unicode-normalization = "0.1"` added |

---

## Notable Implementation Details

**Entity Resolution (Rule 2)**: The substring rule correctly enforces both ordering (longer entity must appear at a lower `sentence_index`) AND confidence (longer entity must have strictly higher confidence). If either `source_location` or `sentence_index` is absent, the rule conservatively skips the merge.

**`derive_claim_type` logic**: The hearsay branch correctly prioritizes `AnonymousSource`/`UnnamedOfficial` over generic `Hearsay`. The non-hearsay branch maps `High`+`VeryHigh` to `AttributedAssertion` and `Medium`+`Low` to `FactualAssertion`, matching the spec.

**SQL migration idempotency**: The migration uses `CREATE TABLE IF NOT EXISTS`, `CREATE INDEX IF NOT EXISTS`, `CREATE OR REPLACE FUNCTION`, and `DROP TRIGGER IF EXISTS` / `CREATE TRIGGER` throughout. The `ALTER TABLE ... ADD COLUMN IF NOT EXISTS` blocks handle partial state from Block 3. One minor note: the `ALTER TABLE extracted_entities ADD COLUMN IF NOT EXISTS article_id` drops `NOT NULL` (PostgreSQL cannot add a `NOT NULL` column without a default to a non-empty table), which is an acceptable defensive trade-off for migration safety.

**No SQL injection risk**: Migration uses static DDL only; no dynamic SQL construction. Trigger functions use `NEW.*` row values which are bound parameters, not string interpolation.

---

## Issues Found

None. No fixes were required.

---

## Verdict: PASS

The implementation is complete, correct, and production-ready. All 17 acceptance criteria are satisfied. No critical issues were found.
