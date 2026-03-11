## Review: Block 4 — Query Router
### Status: NEEDS_CHANGES

**Wave 4 review** — verifying fixes from Wave 3 and conducting full re-review of current state.

---

### Wave 3 Fixes Confirmed

- `fetch_workspace_evidence`, `fetch_working_theories`, `fetch_theory_evidence_links`, `fetch_theory_relationships` — all now use `format!()` with `escape_typeql_string()` ✅
- `fetch_entity`, `fetch_direct_relationships`, `fetch_corroboration_count`, `fetch_evidence_lifecycle`, `fetch_citation_graph` — all have `escape_typeql_string()` calls ✅
- `is_near_expiry` now takes and uses `original_ttl` parameter correctly ✅
- `check_redis_health` issues a live `ping()` call ✅

---

### Critical Issues (must fix)

- [ ] **`AppState.query_router` is `Option<Arc<QueryRouter>>` but all route handlers access it as non-optional — compile error / panic** (`crates/api/src/main.rs:95`, `crates/api/src/routes/api/graph.rs:48,237,241,283`, `crates/api/src/routes/api/rg_write.rs:64,73,104,112,147,156,184,188` and more)
  `AppState.query_router` is declared as `Option<Arc<QueryRouter>>`. Every handler in `graph.rs` and `rg_write.rs` accesses `.query_router.dispatch()`, `.query_router.typedb`, and `.query_router.cache` directly on the value without calling `.as_ref().unwrap()` or using `if let Some(qr) = &state.query_router`. In Rust `Option<Arc<T>>` does not Deref to `T`, so this is either a compile error (calling methods that don't exist on `Option`) or a panic at the field access layer. The field should either be changed to `Arc<QueryRouter>` with the initialization path returning an error instead of `None`, or every handler must unwrap and return a `503` when the router is absent.

- [ ] **`fetch_workspace_evidence` not scoped to calling user — cross-user workspace data readable** (`crates/api/src/query_router/typedb_queries.rs:183-188`)
  The match pattern `$w isa workspace, has workspace-id "{}";` does not include `has user-id $uid` on `$w`. The QueryBuilder injects `$uid == "<user_id>"` as a standalone value binding, but `$w` is not constrained to that binding. Any authenticated user who knows another user's `workspace_id` value can retrieve the full evidence list for that workspace. Fix: add `has user-id $uid` to the workspace match pattern: `$w isa workspace, has workspace-id "{}", has user-id $uid;`.

- [ ] **`fetch_direct_relationships` not scoped to calling user — cross-user entity relationships readable** (`crates/api/src/query_router/typedb_queries.rs:107-111`)
  `$e has entity-id "{}"` is matched without `has user-id $uid`. Relationships for any entity-id are returned regardless of who owns the entity. Fix: add `has user-id $uid` to the entity pattern.

- [ ] **`fetch_evidence_lifecycle` not scoped to calling user — cross-user lifecycle history readable** (`crates/api/src/query_router/typedb_queries.rs:391-398`)
  `$e isa evidence-entity, has entity-id "{}"` is matched without `has user-id $uid`. Any authenticated user who knows an entity-id can retrieve lifecycle transitions for entities they do not own. Fix: add `has user-id $uid` to the `$e` match.

- [ ] **`fetch_theory_evidence_links` not scoped to calling user — cross-user theory data readable** (`crates/api/src/query_router/typedb_queries.rs:323-327`)
  `$t isa working-theory, has theory-id "{}"` is matched without `has user-id $uid`. Fix: add `has user-id $uid` to the `$t` match.

- [ ] **`fetch_theory_relationships` not scoped to calling user — cross-user theory data readable** (`crates/api/src/query_router/typedb_queries.rs:570-574`)
  `$t1 isa working-theory, has theory-id "{}"` is matched without `has user-id $uid`. Fix: add `has user-id $uid` to the `$t1` match.

- [ ] **`fetch_corroboration_count` not scoped to calling user — cross-user link data readable** (`crates/api/src/query_router/typedb_queries.rs:636-640`)
  `$link isa entity-link, has link-id "{}"` is matched without `has user-id $uid`. The `entity-link` schema type owns `user-id`, so the fix is to add `has user-id $uid` to the `$link` match pattern.

- [ ] **`delete_working_theory` silently fails for theories with no evidence-links or question-links** (`crates/api/src/query_router/typedb_write.rs:405-412`)
  The match pattern requires `$links isa theory-evidence-link (theory: $t)` AND `$questions isa theory-addresses-question (addressing-theory: $t)` in a conjunction. In TypeQL, all clauses of a `match` must be satisfied for any result to be returned. A newly created theory (with no linked evidence and no linked question) produces an empty match, the delete executes on zero rows, `commit()` succeeds, and the theory remains in the database. The caller receives `Ok(())` believing the deletion succeeded. Fix: use separate queries — first delete the relations, then delete the entity — or use optional pattern matching with `not { ... }` guards and separate delete statements.

---

### Warnings (should fix)

- [ ] **`fetch_evidence_lifecycle` discards transition type information — all transitions returned as `"transition"`** (`crates/api/src/query_router/typedb_queries.rs:421`)
  The `LifecycleTransition.transition_type` field is hardcoded to `"transition".to_string()` for every row regardless of which relation type (supersession, negation, retraction, fabrication-marker, recontextualization) was matched. Callers cannot determine what happened to the evidence. Fix: bind a variable to the relation type label in the query and map it through to the result struct.

- [ ] **`graph_events_sse` and `graph_snapshot` handlers expect `State<Arc<crate::AppState>>` but the router wraps `AppState` directly** (`crates/api/src/query_router/events.rs:80,118`)
  Both SSE handlers are registered in `graph.rs` which uses `Router<AppState>`. The handler signatures declare `State<Arc<crate::AppState>>`. Axum will fail to extract `Arc<AppState>` from a router registered with `AppState`, causing a 500 on every SSE and snapshot request. Fix: change the handler signatures to `State<AppState>` to match the router's state type, consistent with every other handler in the codebase.

---

### Notes (optional improvements)

- `get_evidence_feed_view`, `get_monitor_alerts`, and `get_llm_interaction_provenance` in `combined.rs` return empty arrays for their TypeDB halves. These are functional PostgreSQL-only stubs that silently succeed without graph enrichment.
- The SSE handler polls `get_cdc_lag()` for heartbeats only; it does not subscribe to Redis pub/sub. Events published via `publish_graph_event` do not reach connected SSE clients.
- `request_inference_job` in `graph.rs:245` always dispatches to `run_single_point_of_origin` regardless of the requested `InferencePattern`, ignoring the `body.pattern` field.
- `workspace-evidence-ref` is also not filtered by user-id in `fetch_workspace_evidence`. After fixing `$w`, also add `$ref has user-id $uid` for defence-in-depth.
- `query_router` field in `AppState` passes through an `Arc<Pool>` reference via the `redis_pool` field creating two independent `Arc` references to the same underlying pool. This is harmless but redundant.
