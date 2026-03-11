## Review: Block 4 - Query Router (Veracity-mol-rctx)
### Status: NEEDS_CHANGES

**Reviewing:** All files introduced in `crates/api/src/query_router/` and `crates/api/src/routes/api/graph.rs`, `rg_write.rs` on branch `kg/Veracity-mol-rctx`.

**Fixes confirmed from Wave 2 review:**
- `std::sync::atomic` import correct (`mod.rs:22`) — fixed
- `Deserialize` import present in `combined.rs:8` — fixed
- `QueryRouterConfig` duplication resolved; `combined.rs` imports from `super` — fixed
- `add_reasoning_step` uses correct `step-anchored-by` relation with `working-theory` as `anchor` — fixed
- `check_redis_health` is a live PING call — fixed
- `fetch_entity` does include `entity_id` in the query format string on line 35 — confirmed correct

---

### Critical Issues (must fix)

- [ ] **`ScopedQuery::new` is `pub(crate)` — compile failure** (`crates/api/src/query_router/typedb_write.rs:123,145`)
  `veracity_typedb::ScopedQuery::new(user_id, &typeql)` is called from `crates/api`. The constructor is declared `pub(crate)` at `crates/typedb/src/query.rs:28` and is inaccessible outside the `veracity_typedb` crate. `update_working_theory` will not compile. The fix requires exposing an `update_query` builder method on `QueryBuilder` within the typedb crate, or restructuring the update to use only the public `QueryBuilder` API.

- [ ] **`mod query_router` missing from `main.rs` — compile failure** (`crates/api/src/main.rs`)
  The spec requires `mod query_router;` in `main.rs`. It is absent. `graph.rs` and `rg_write.rs` reference `super::query_router` — without this module declaration the files will not compile.

- [ ] **`AppState` missing `query_router` field — compile failure** (`crates/api/src/main.rs:84-94`)
  Every handler in `graph.rs` and `rg_write.rs` accesses `state.query_router`. The `AppState` struct has no such field. The spec requires `query_router: Arc<QueryRouter>` (and Redis pool initialization) be added to `AppState` and initialized in `main()`.

- [ ] **`graph.rs` and `rg_write.rs` not registered in `routes/api/mod.rs` — routes unreachable** (`crates/api/src/routes/api/mod.rs`)
  The spec requires `mod graph; mod rg_write;` declarations and `.merge(graph::router()).merge(rg_write::router())` calls in `router()`. Neither is present. All `/api/graph/*` and `/api/research/*` routes are dead code that is never compiled into the binary.

- [ ] **New entities inserted without `has user-id $uid` — multi-tenancy broken** (`crates/api/src/query_router/typedb_write.rs:33-36, 79-82, 279-283, 323-327`)
  `create_research_question`, `create_working_theory`, `add_reasoning_step`, and `create_annotation` each insert a new entity without `has user-id $uid` on the entity being inserted. `QueryBuilder::insert_query()` generates `match $uid == "<user_id>"; insert <pattern>` — the binding exists but is never attached to the created entity. Subsequent scoped reads that filter `has user-id $uid` will never find these entities, breaking multi-tenancy. The correct pattern is shown in `record_llm_interaction` (line 358-361) which includes `has user-id $uid` inside the entity body.

- [ ] **`entity_id`, `document_id`, `link_id` not escaped before TypeQL interpolation in read queries — injection risk** (`crates/api/src/query_router/typedb_queries.rs:35, 381, 622`)
  Entity ID parameters from HTTP path params are interpolated into TypeQL string literals via `format!()` without calling `escape_typeql_string()`. A value containing `"` breaks out of the TypeQL string literal, corrupting the query. Write functions consistently apply `escape_typeql_string()`; read functions must do the same.

- [ ] **`fetch_direct_relationships` sends the literal text `"$entity_id"` to TypeDB, not the actual ID** (`crates/api/src/query_router/typedb_queries.rs:102`)
  The raw string literal `$e has entity-id "$entity_id";` is not Rust interpolation — it is sent to TypeDB verbatim. TypeDB will look for entities whose `entity-id` attribute value is the string `$entity_id`. No real entity will match. The function always returns an empty result regardless of input. The entity ID must be interpolated via `format!()` as done in `fetch_entity` on line 35.

- [ ] **`create_theory_relationship` does not user-scope the primary theory — cross-user write possible** (`crates/api/src/query_router/typedb_write.rs:244-248`)
  The match for `$t1` is `$t1 isa working-theory, has theory-id "..."` with no `has user-id $uid`. Any theory in the database with that ID — including other users' theories — can become the `primary-theory`. Only `$t2` is user-scoped. This allows a user to create relationships originating from theories they do not own.

---

### Warnings (should fix)

- [ ] **`HeaderValue::from_str(...).unwrap()` in production handler** (`crates/api/src/query_router/events.rs:128`)
  `unwrap()` on a fallible operation in a request handler. The computed hex ETag value will not fail in practice, but the pattern violates the project's no-`unwrap()` rule and should use `?` or explicit error handling.

- [ ] **`UserEntityGraph` classified as `Combined` but unhandled in `dispatch_combined`** (`crates/api/src/query_router/mod.rs:330`)
  `QueryRequest::UserEntityGraph` is classified as `RouteDecision::Combined { pg_first: false }` in `classifier.rs:49`. In `dispatch_combined`, it reaches the wildcard `_ => Err(Classification(...))` arm and returns HTTP 400 at runtime. It needs either an explicit match arm or removal from the `Combined` routing category.

- [ ] **`is_near_expiry` SWR baseline hardcoded to 60 seconds** (`crates/api/src/query_router/cache.rs:230`)
  The comparison `ttl as f64 < (60.0 * (1.0 - fraction))` hardcodes 60 seconds as the TTL reference for all keys. This is accidentally correct for `cache_ttl_inference_s: 60` but will produce incorrect SWR thresholds for other TTLs (e.g., workspace-meta at 600 seconds). The original TTL should be passed to the function rather than hardcoded.

---

### Notes (optional improvements)

- `get_evidence_feed_view`, `get_monitor_alerts`, and `get_llm_interaction_provenance` in `combined.rs` return empty arrays/values for their TypeDB halves. These three "combined" query functions are effectively PostgreSQL-only stubs.

- The SSE handler in `events.rs` does not subscribe to Redis pub/sub. It polls `get_cdc_lag()` every 30 seconds and yields heartbeat events only. Events published via `publish_graph_event` will not reach connected SSE clients.

- `deadpool_redis::Subscription`, `PooledRuntime`, and `RedisConnectionManager` at `cache.rs:7` are unused imports that do not correspond to the deadpool-redis API. The `subscribe()` method uses a pooled connection for pub/sub which is incorrect — pub/sub requires a dedicated non-pooled connection.

- `request_inference_job` in `graph.rs:245` always dispatches to `run_single_point_of_origin` regardless of the requested `InferencePattern`. Other patterns are silently ignored.

- Workspace-detail cache key (`qr:ws-detail:{workspace_id}:{user_id}`) is not invalidated on theory or evidence write mutations. Stale workspace detail data will be served until TTL expiry after any write.
