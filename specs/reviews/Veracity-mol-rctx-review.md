## Review: Block 4 — Query Router

### Status: NEEDS_CHANGES

**Wave 5 review** — verifying fixes from Wave 4 and conducting full re-review of current state.

---

### Wave 4 Fixes Confirmed

All critical issues from Wave 4 have been resolved:

- `AppState.query_router` Option handling: all handlers now use `.as_ref().ok_or_else(...)` returning 503 when router is absent
- `fetch_workspace_evidence` cross-user leak: fixed — `$w isa workspace, has workspace-id "{}", has user-id $uid;` (`typedb_queries.rs:146`)
- `fetch_direct_relationships` cross-user leak: fixed — `$e has entity-id "{}", has user-id $uid;` (`typedb_queries.rs:95`)
- `fetch_evidence_lifecycle` cross-user leak: fixed — user-id constraint on `$e` (`typedb_queries.rs:293`)
- `fetch_theory_evidence_links` cross-user leak: fixed (`typedb_queries.rs:244`)
- `fetch_theory_relationships` cross-user leak: fixed (`typedb_queries.rs:463`)
- `fetch_corroboration_count` cross-user leak: fixed (`typedb_queries.rs:510`)
- `delete_working_theory` silent fail on orphan theory: fixed — three separate delete queries with independent match patterns
- `fetch_evidence_lifecycle` transition type discarded: fixed — now reads `tr_type` variable with JSON fallback
- SSE handler state type mismatch: fixed — both handlers now use `State<crate::AppState>`

---

### Critical Issues (must fix)

- [ ] **[C1] `fetch_citation_graph` — depth>=2 references unbound variable `$cited2` in fetch clause, causing a runtime TypeDB error** (`crates/api/src/query_router/typedb_queries.rs:357-371`)

  When `depth >= 2`, the fetch clause becomes `"$cited1: ...; $cited2: ...;"`. The match pattern only ever binds `$cited1` — `$cited2` is never introduced. TypeDB will reject the query with an unbound-variable error. Every call with `depth >= 2` fails, which includes all calls from `get_source_document_view` (always passes depth=2). The match needs a second citation hop for depth=2, and `citation_chain` from `veracity-functions.tql` should be used for depth>2.

- [ ] **[C2] `run_cascading_negation` passes a raw string ID to a TypeDB function expecting a typed `evidence-entity` parameter** (`crates/api/src/query_router/typedb_queries.rs:428`)

  `veracity-functions.tql` line 322 declares `fun negation_impacted_theories($negated: evidence-entity)`. The call `QueryBuilder::for_user(user_id).function_call("negation_impacted_theories", &[negated_entity_id])` produces TypeQL like `let $result = negation_impacted_theories("uuid-string")`, passing a string literal to a typed entity parameter. TypeDB will reject this with a type mismatch. The entity must first be bound in a match clause, then the variable (not its ID string) passed to the function.

- [ ] **[C3] `link_theory_to_evidence` does not constrain the theory by `user-id` — cross-user write vulnerability** (`crates/api/src/query_router/typedb_write.rs:167-171`)

  The match pattern `$t isa working-theory, has theory-id "{}";` has no `has user-id $uid`. Any authenticated user who knows another user's `theory_id` UUID can link their own evidence to that foreign theory, corrupting another user's research graph. The `$uid` binding from QueryBuilder is only enforced on `$ev`. Fix: add `has user-id $uid` to the `$t` pattern.

- [ ] **[C4] Missing `/health/graph` endpoint — explicitly required by spec** (`crates/api/src/routes/health.rs`)

  The spec (§ Files to Modify) requires: *"Add `GET /health/graph` endpoint that calls `state.query_router.health_check()` and returns structured JSON."* The `QueryRouter::health_check()` method exists and returns a `GraphHealthReport`, but `health.rs` only exposes `GET /health`. The graph health endpoint is entirely absent.

- [ ] **[C5] `QueryBuilder::for_user()` panics on non-UUID user IDs — runtime panic in production** (`crates/typedb/src/query.rs:83`)

  `QueryBuilder::for_user()` calls `panic!` if `user_id` is not a valid UUID. All handlers pass `auth.id.to_string()` directly, so a malformed JWT sub claim crashes the async task. The safe alternative `QueryBuilder::for_user_result()` exists but is never used. All call sites in `typedb_queries.rs` and `typedb_write.rs` must switch to `for_user_result()` and propagate the error.

- [ ] **[C6] Transaction not committed on write failure — session leak** (`crates/typedb/src/typedb_write.rs:96–147`)

  `update_working_theory()` opens a write transaction and executes two sequential queries. If the second query fails, the function returns `Err(...)` without calling `tx.rollback()`. The dropped transaction may leave the session checked out from the pool. Add explicit `tx.rollback()` on all error paths; commit only after all queries succeed.

- [ ] **[C7] `escape_typeql_string` duplicated across two files — security-critical function has two divergent copies** (`crates/typedb/src/typedb_queries.rs:14` and `crates/typedb/src/typedb_write.rs:12`)

  If a bypass is discovered and patched in one file, the other remains vulnerable. Extract to a single shared location (e.g., `crates/typedb/src/utils.rs`).

---

### Warnings (should fix)

- [ ] **[W1] `get_source_document_view` ignores `document_id` in PG query — returns wrong article** (`crates/api/src/query_router/combined.rs:155`)

  `pg_queries::fetch_article_sources(pg, workspace_id, user_id, 1, 0)` queries articles by `workspace_id` only, ignoring the `document_id` parameter. For any workspace with more than one article, the caller receives the wrong record.

- [ ] **[W2] `request_inference_job` hardcodes `run_single_point_of_origin` for every inference pattern** (`crates/api/src/routes/api/graph.rs:252-253`)

  The spawned task always calls `typedb_queries::run_single_point_of_origin` regardless of `body.pattern`. All six `InferencePattern` variants silently execute the same query. Use `combined::run_inference` which already dispatches correctly by pattern.

- [ ] **[W3] `cache.rs:17` — `db_index` stored but never used**

  The `db_index: u8` field is never passed to any Redis command; all operations use default database index 0. Either use it or remove it.

- [ ] **[W4] SSE workspace authorization missing** (`events.rs:107`)

  `let _ = auth.id;` in both SSE handlers confirms authentication but does not verify the user owns the requested `workspace_id`. A logged-in user can subscribe to another user's workspace SSE channel.

- [ ] **[W5] Health check starts with 30-second blind window** (`mod.rs:101–113`)

  The health check task begins with `sleep(30s)` before the first probe. For the first 30 seconds after startup, `typedb_available` is `true` even if TypeDB is offline. Fire one probe immediately on startup before entering the loop sleep.

- [ ] **[W6] Cache invalidation on theory mutations misses `qr:ws-detail` key** (`rg_write.rs:120`)

  `create_theory()` invalidates `qr:theories:{workspace_id}:{user_id}` but not `qr:ws-detail:{workspace_id}:{user_id}`. After any theory mutation, workspace-detail cache serves stale data for up to 600 seconds. Invalidate `qr:ws-detail:*` on all theory mutations.

---

### Notes (optional improvements)

- `get_evidence_feed_view`, `get_monitor_alerts`, and `get_llm_interaction_provenance` in `combined.rs` accept `_typedb` but never use it, returning empty arrays for their TypeDB halves. These are PG-only stubs that do not deliver the graph enrichment implied by their `Combined` classification.
- The SSE handler in `events.rs` emits periodic heartbeats via `get_cdc_lag()` but does not subscribe to Redis pub/sub. Events published via `publish_graph_event` never reach connected SSE clients.
- Cache keys for inference jobs use prefix `"inference:job:"` in `graph.rs` (TTL 3600s) versus `"qr:inference:"` in `combined.rs::get_inference_cached` (TTL 60s). These are separate namespaces that do not conflict, but the job-status cache and the inference-result cache are inconsistent in duration.
- Pool stats (`active_sessions: 0`, `max_sessions: 12`) in `mod.rs:384–399` are hardcoded rather than queried from the actual pool. Health reports are misleading.
- `QueryRequest::UserEntityGraph` dispatch (mod.rs:326–332) returns a hardcoded empty response with no log warning and no `partial_graph: true` in the meta. Callers silently receive empty data.

---

## Wave 6 Review

**All Wave 5 critical issues (C1–C7) and warnings (W1–W6) remain unresolved.**

### Additional Critical Issues Found

- [ ] **[C8] `theory-evidence-link` relation insert missing `user-id` and `workspace-id`** — `typedb_write.rs:169`

  Schema (`veracity-schema.tql:547-553`) declares `theory-evidence-link` owns `user-id`, `workspace-id`, and `created-at`. The insert at line 169 only sets `qualification` and `created-at`:
  ```typeql
  $link isa theory-evidence-link (theory: $t, evidence: $ev), has qualification "{}", has created-at now;
  ```
  Neither `has user-id $uid` nor `has workspace-id` is set on the relation. This is distinct from C3 (which is about the match pattern on `$t`): C3 prevents cross-user writes; C8 means created relations have no ownership attributes and cannot be correctly filtered by user in read queries.

  Fix: add `has user-id $uid, has workspace-id "{workspace_id}"` to the insert, and add `workspace_id: &str` parameter to `link_theory_to_evidence()`.

- [ ] **[C9] `theory-addresses-question` relation insert missing `user-id` and `workspace-id`** — `typedb_write.rs:202`

  Schema (`veracity-schema.tql:533-537`) declares `theory-addresses-question` owns `user-id` and `workspace-id`. The insert provides neither:
  ```typeql
  $rel isa theory-addresses-question (addressing-theory: $t, addressed-question: $q);
  ```
  Relations inserted here are unscoped — they are invisible to any query that enforces `has user-id $uid` on the relation, and readable by all users if a query omits the filter. Fix: add `has user-id $uid, has workspace-id "{workspace_id}"` to the insert.

- [ ] **[C10] `theory-relationship` relation insert missing `user-id` and `workspace-id`** — `typedb_write.rs:237`

  Schema (`veracity-schema.tql:558-563`) declares `theory-relationship` owns `relationship-type`, `user-id`, and `workspace-id`. The insert only provides `relationship-type`:
  ```typeql
  $rel isa theory-relationship (primary-theory: $t1, secondary-theory: $t2), has relationship-type "{}";
  ```
  Fix: add `has user-id $uid, has workspace-id "{workspace_id}"` to the insert.
