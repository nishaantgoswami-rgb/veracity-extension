## Review: Block 4 - Query Router (Veracity-mol-rctx)
### Status: NEEDS_CHANGES

**Wave 3 review** — verifying fixes from Wave 2.

---

### Fixes Confirmed from Wave 2

- `mod query_router` present in `main.rs:18` ✅
- `AppState.query_router: Option<Arc<QueryRouter>>` present in `main.rs:95` ✅
- `graph.rs` and `rg_write.rs` declared and merged in `routes/api/mod.rs:10,14-15,46-47` ✅
- `update_working_theory` uses `QueryBuilder::for_user(user_id).update_query()`, no `ScopedQuery::new` ✅
- `create_research_question` includes `has user-id $uid` on the inserted entity ✅
- `create_working_theory` includes `has user-id $uid` on the inserted entity ✅
- `add_reasoning_step` includes `has user-id $uid` on the inserted entity ✅
- `create_annotation` includes `has user-id $uid` on both the target and the annotation ✅
- `create_theory_relationship` now scopes both `$t1` and `$t2` with `has user-id $uid` ✅
- `fetch_direct_relationships` uses `escape_typeql_string()` and `format!()` ✅
- `fetch_evidence_lifecycle` uses `escape_typeql_string()` and `format!()` ✅
- `fetch_citation_graph` uses `escape_typeql_string()` and `format!()` ✅
- `fetch_corroboration_count` uses `escape_typeql_string()` and `format!()` ✅
- `check_redis_health` issues a live `ping()` call ✅
- `graph_snapshot` ETag uses `if let Ok()` — no unwrap ✅

---

### Critical Issues (must fix)

- [ ] **`fetch_entity` interpolates `entity_id` without escaping — injection risk** (`crates/api/src/query_router/typedb_queries.rs:40`)
  `format!(r#"..., has entity-id "{}", ..."#, entity_id)` passes the raw caller-supplied value directly into the TypeQL string. A value containing `"` or `\` will corrupt the query. Fix: call `escape_typeql_string(entity_id)` and use the result in the format string, as done in every other read function that was fixed in Wave 2.

- [ ] **`fetch_workspace_evidence` sends literal text `"$workspace_id"` to TypeDB — function always returns empty** (`crates/api/src/query_router/typedb_queries.rs:182-186`)
  The raw-string literal `r#"$w isa workspace, has workspace-id "$workspace_id";"#` is passed to `fetch_query` without Rust format interpolation. TypeDB receives the literal seven-character string `$workspace_id` as the attribute value filter, which will never match any real workspace. Every call returns an empty result regardless of input. Fix: convert to `format!()` with `escape_typeql_string(workspace_id)`.

- [ ] **`fetch_working_theories` sends literal text `"$workspace_id"` to TypeDB — function always returns empty** (`crates/api/src/query_router/typedb_queries.rs:254-256`)
  Same root cause as above. The raw string `r#"$t isa working-theory, has workspace-id "$workspace_id", ..."#` is not interpolated. All workspace theory lookups silently return empty arrays.

- [ ] **`fetch_theory_evidence_links` sends literal text `"$theory_id"` to TypeDB — function always returns empty** (`crates/api/src/query_router/typedb_queries.rs:319-324`)
  Raw string `r#"$t isa working-theory, has theory-id "$theory_id";"#` is not interpolated. Theory evidence link lookups always return empty.

- [ ] **`fetch_theory_relationships` sends literal text `"$theory_id"` to TypeDB — function always returns empty** (`crates/api/src/query_router/typedb_queries.rs:565-570`)
  Raw string `r#"$t1 isa working-theory, has theory-id "$theory_id";"#` is not interpolated. Theory relationship lookups always return empty.

- [ ] **`UserEntityGraph` classified as `Combined` but unhandled in `dispatch_combined` — HTTP 400 at runtime** (`crates/api/src/query_router/classifier.rs:49`, `mod.rs:330`)
  `QueryRequest::UserEntityGraph` is routed to `RouteDecision::Combined`. In `dispatch_combined`, it falls through to the wildcard `_ => Err(QueryRouterError::Classification("Invalid combined request"))` arm and returns HTTP 400 for every call. Either add an explicit match arm with an implementation, or remove `UserEntityGraph` from the `Combined` branch in `classify()`.

---

### Warnings (should fix)

- [ ] **`is_near_expiry` SWR baseline hardcoded to 60 seconds** (`crates/api/src/query_router/cache.rs:235`)
  `(ttl as f64) < (60.0 * (1.0 - fraction))` uses 60 as the reference TTL for all keys. This is accidentally correct for `cache_ttl_inference_s: 60` but produces wrong thresholds for workspace-meta (TTL 600 s) and article (TTL 1800 s). Pass the original TTL to the function rather than hardcoding.

---

### Notes (optional improvements)

- `get_evidence_feed_view`, `get_monitor_alerts`, and `get_llm_interaction_provenance` in `combined.rs` return empty arrays/values for their TypeDB halves. These are effectively PostgreSQL-only stubs that silently succeed.
- The SSE handler polls `get_cdc_lag()` for heartbeats only; it does not subscribe to Redis pub/sub, so events published via `publish_graph_event` do not reach connected clients.
- `request_inference_job` in `graph.rs` always dispatches to `run_single_point_of_origin` regardless of the requested `InferencePattern`.
- Workspace-detail cache is not invalidated on write mutations; stale data will be served until TTL expiry.
