## QA Review: Block 4b TypeDB Read Queries

**Reviewer:** QA Agent (claude-sonnet-4-6)
**Date:** 2026-03-12
**Commit reviewed:** 1c676ac
**Files changed:** `crates/api/src/query_router/mod.rs`, `crates/api/src/query_router/typedb_queries.rs`

### Status: NEEDS_CHANGES

`cargo check -p veracity-api` passes with zero errors (46 dead-code warnings, all expected for functions not yet wired in block-4c). The implementation is structurally sound, the multi-tenancy security model is correctly applied to all primary entities, and the result types are complete. Three specific correctness bugs remain unfixed from the previous review cycles.

---

### Critical Issues (must fix before merge)

- [ ] `typedb_queries.rs:453-454` — **4.8: `function_call()` generates invalid TypeDB 3.x TypeQL.**

  The current code calls:
  ```rust
  QueryBuilder::for_user(user_id).function_call("detect_single_point_of_origin", &[user_id])
  ```
  Reading `crates/typedb/src/query.rs:147`, `function_call()` generates:
  ```
  match
  let $result = detect_single_point_of_origin(<raw_user_id_string>);
  ```
  Two problems:
  1. `let $result = fn()` is not valid TypeDB 3.x TypeQL syntax. TypeDB 3.x functions are invoked by pattern-matching their return stream, not by binding them to a `$result` variable with `let`. This query will be rejected by the TypeDB server at parse time.
  2. The args array passes `user_id` as a bare string without quoting. The function signature is `fun detect_single_point_of_origin($uid: string)` — the argument must be a TypeQL string literal (`"<uuid>"`), not a bare identifier.

  The `function_call()` builder itself is broken. The spec acceptance criterion requires its use, but using it will cause a runtime parse failure. The 4.8 function will always return a `QueryRouterError::TypeDB` error at runtime, never returning data.

  **Fix option A (preferred):** Fix `QueryBuilder::function_call()` in `crates/typedb/src/query.rs` to generate valid TypeDB 3.x syntax for invoking a stream-returning function. The correct form for calling `detect_single_point_of_origin` would be a `match` + `fetch` query that calls the function inline, e.g.:
  ```typeql
  match
    $uid == "<user_id>";
    { $claim, $origin } in detect_single_point_of_origin($uid);
  fetch
    $claim: claim-id;
    $origin: document-id;
  ```

  **Fix option B (pragmatic):** Implement 4.8 as a `fetch_query` replicating the function body directly (same pattern as 4.9), and update the spec acceptance criterion to document this pattern for entity-returning functions.

- [ ] `typedb_queries.rs:462-468` — **4.8: Result deserialization uses wrong column names for function call results.**

  Even if the `function_call()` generator were fixed, the result deserialization assumes:
  ```rust
  row.get_string("claim")     // accessing variable $claim
  row.get_string("source-document")  // accessing variable $origin
  ```
  In a `ConceptRowStream`, `concept_row_to_json()` (verified at `crates/typedb/src/types.rs:86-99`) keys by **variable name without `$`** and serializes entities as `{"type": "entity", "label": "claim"}` — a JSON object, not a string. `row.get_string("claim")` will always return `None` because the value is an object, not a string.

  To get the actual `claim-id` and `document-id` values, the function must use a `fetch` clause that extracts those attributes explicitly, then access them via `row.get_string("claim-id")` and `row.get_string("document-id")` (from a FETCH document) or navigate the nested structure.

- [ ] `typedb_queries.rs:584-589` — **4.11: Wrong accessor keys for `match_query` result.**

  `fetch_corroboration_count` uses `match_query()` which returns a `ConceptRowStream`. In `concept_row_to_json()`, column keys are the **variable names** from the query (without `$`), not the attribute names.

  The query binds: `has document-id $docid` and `has publisher $pub`. Column names in the result are: `link`, `prov`, `src`, `uid`, `docid`, `pub`.

  The deserialization code accesses:
  - `row.get_string("document-id")` → key `"document-id"` does not exist → always `None`
  - `row.get_string("publisher")` → key `"publisher"` does not exist → always `None`

  Both `source_document_id` and `publisher` will always be `None` regardless of what data exists in TypeDB.

  **Fix:** Change to `row.get_string("docid")` and `row.get_string("pub")`.

---

### Warnings (should fix, not merge-blocking)

- [ ] **4.9: Spec acceptance criterion not met for `function_call()`** (`typedb_queries.rs:477-498`)

  The spec requires `function_call()` for 4.9. The implementation uses `fetch_query()` with inline logic that faithfully replicates `negation_impacted_theories($negated: evidence-entity)`. The deviation is architecturally justified: `function_call(&[&str])` cannot pass an entity-typed parameter. The doc comment explains this. A follow-up task should be filed to either add an entity-parameter variant to `function_call()` or update the spec to document this pattern.

- [ ] **4.10: One-directional theory-relationship traversal** (`typedb_queries.rs:531-533`)

  Only matches `$rel (primary-theory: $t1, secondary-theory: $t2)`. For symmetric relationship types like `mutually_exclusive`, the relation may be stored in either orientation. If the queried theory is in the `secondary-theory` role, those relationships are invisible. The `detect_shared_evidence` function in `veracity-functions.tql:504-519` documents the exact fix: add an `or` branch for `(secondary-theory: $t1, primary-theory: $t2)`. This is a data completeness issue: up to 50% of symmetric theory relationships may be missing from results.

- [ ] **4.11: Single sample conflated with aggregate count** (`typedb_queries.rs:582-595`)

  `source_count` counts all matching rows, but `source_document_id` and `publisher` come from only the first row. Callers cannot distinguish "1 source" from "5 sources, showing one sample". Either return only `source_count: i64`, or restructure to `Vec<CorroborationSource>`. This is a semantic API design issue.

- [ ] **All 11 functions: panicking UUID validation** (`typedb_queries.rs` — all functions)

  All 11 functions use `QueryBuilder::for_user(user_id)` which panics on invalid UUID input. `QueryBuilder::for_user_result(user_id)` exists for `Result`-based propagation. A malformed user_id from an upstream caller will panic the thread rather than returning a clean `QueryRouterError`. Prefer:
  ```rust
  let qb = QueryBuilder::for_user_result(user_id)
      .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;
  ```

- [ ] **4.3 and 4.5: Evidence entity `$ev` not explicitly user-scoped** (`typedb_queries.rs:197`, `277`)

  `$ev isa evidence-entity` lacks `has user-id $uid`. Implicit scoping via the user-scoped `workspace-evidence-ref` (4.3) and `theory-evidence-link` (4.5) relations is logically sufficient, but the spec's security section states "every main entity" must be constrained. Defense-in-depth: add `has user-id $uid` to `$ev` in both functions.

---

### Spec Compliance

- [x] **All 11 functions implemented** — MET. All 11 functions from spec table (4.1–4.11) are present and `pub async fn`. (`typedb_queries.rs:101, 140, 183, 224, 263, 304, 347, 444, 477, 519, 560`)

- [x] **All 11 use `QueryBuilder::for_user(user_id)`** — MET. Every function calls `QueryBuilder::for_user(user_id)` before constructing any query. No raw string interpolation of `user_id` occurs.

- [x] **No raw string interpolation of `user_id`** — MET. Only entity IDs (`entity_id`, `workspace_id`, etc. — non-security-sensitive lookup keys) are interpolated via `format!()`.

- [/] **All match patterns include `has user-id $uid` on user-owned entities** — MOSTLY MET. Primary entities in each function are constrained. `$ev` in 4.3 and 4.5 lacks explicit user-id (see Warning above). All lifecycle relations in 4.6 correctly include `has user-id $uid`. The `$t2` in 4.10 includes `has user-id $uid` at `typedb_queries.rs:533`.

- [x] **All result structs derive `serde::Serialize` and `Clone`** — MET. Verified for all structs in `result_types` module: `EntityResult`, `RelationshipResult`, `EvidenceItem`, `TheoryItem`, `TheoryEvidenceLinkResult`, `CitationNode`, `LifecycleEvent`, `TheoryRelationshipResult`, `CorroborationResult`, `SinglePointOfOriginResult`, `CascadingNegationResult`.

- [/] **Functions 4.8 and 4.9 use `function_call()`** — NOT MET. 4.8 calls `function_call()` but the generated TypeQL is invalid (critical issue). 4.9 uses `fetch_query()` with documented rationale.

- [x] **No `unwrap()` or `expect()` in production paths** — MET. No `.unwrap()` or `.expect()` calls in the file. All fallible operations use `?` with `map_err()`. `unwrap_or_default()` is used only for non-critical attribute extraction with an acceptable empty fallback.

- [x] **Doc comments on all public functions** — MET. All 11 `pub async fn` have doc comments with the spec query number.

- [x] **`cargo check -p veracity-api` passes** — MET. Zero errors. 46 warnings, all `dead_code` for functions not yet wired in block-4c.

- [x] **TypeQL attribute names match `veracity-schema.tql`** — MET. Verified: `entity-id`, `link-id`, `user-id`, `lifecycle-state`, `document-id`, `theory-id`, `theory-text`, `theory-status`, `workspace-id`, `qualification`, `relationship-type`, `transitioned-at`, `transition-reason`, `claim-id`, `publisher`, `url`, `title`, `link-type`, `created-at` — all match the schema. Note: `first-seen`/`last-seen` from the spec table do not exist in the schema; the implementation correctly uses `created-at` and documents `last_seen: None`.

- [x] **`pub mod typedb_queries` added to `mod.rs`** — MET. (`crates/api/src/query_router/mod.rs:7`)

---

### Architecture Notes

1. **Fetch vs match query deserialization distinction.** `fetch_query()` returns `ConceptDocumentStream` → `QueryRow::from_document()`. `match_query()` returns `ConceptRowStream` → `QueryRow::from_row()`. These have different JSON key structures: FETCH uses attribute names under variable keys; MATCH uses variable names as top-level keys. The codebase has an unresolved architectural question about whether `json_to_value()` in `types.rs` flattens FETCH documents or preserves nesting. If FETCH documents are preserved as nested JSON, then all fetch-query functions (4.1–4.7, 4.9, 4.10) will silently return default values. Static analysis cannot confirm this without live TypeDB testing. The previous QA pass flagged this but did not confirm it. **This is a risk that must be resolved before merge.**

2. **`function_call()` in `veracity-typedb` is broken.** The `QueryBuilder::function_call()` method generates `match\nlet $result = fn(args);` which is not valid TypeDB 3.x. This is a defect in the `veracity-typedb` crate itself that should be tracked. Until it's fixed, no block can use `function_call()` for any real query.

3. **`QueryRouter::new()` has `todo!()`.** Pre-existing from block-4a, documented as block-4c scope. The comment in `mod.rs:23` says "will be implemented in block-4b" but that's incorrect — it's block-4c. Cosmetic.

4. **Block-6 integration surface is ready.** All 11 functions are `pub async fn` taking `&TypeDbPool`, returning `Result<T, QueryRouterError>`, with fully serializable result types. This is the correct interface for block-6 HTTP handlers.

5. **Transaction lifecycle is correct.** Read transactions are acquired and held for the duration of query execution. No explicit `close()` call is needed — TypeDB 3.x drops the transaction when it goes out of scope. No commits are called on read transactions.

---

### Root Cause Analysis

The inner reviewer stalled across two cycles because two separate concerns were conflated:

**Concern A (structural):** Are the TypeQL patterns semantically correct? Answer: mostly yes, with the 4.10 one-directional traversal as the only data-completeness gap.

**Concern B (runtime):** Will the driver calls and deserialization actually work? This is the unresolved risk. The `function_call()` generator bug means 4.8 fails at runtime regardless of TypeQL correctness. The FETCH document JSON structure question means 4.1–4.7, 4.9, 4.10 may all silently return empty data.

The iterative review cycle focused on new structural issues per cycle rather than tracking whether runtime-level issues were actually resolved. The two issues that must be fixed to ship are:
1. Fix `function_call()` generated syntax (or implement 4.8 via a working query)
2. Verify FETCH document deserialization against a live TypeDB instance or the driver source
3. Fix the `match_query` variable-name vs attribute-name accessor bug in 4.11 (one-line fix)
