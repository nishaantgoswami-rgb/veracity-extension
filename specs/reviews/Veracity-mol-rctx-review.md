## Review: Block 4 — Query Router (Veracity-mol-rctx)

### Status: NEEDS_CHANGES

---

### Critical Issues (must fix)

- [ ] **Wrong `AtomicBool` import path — compile failure** (`crates/api/src/query_router/mod.rs:22`)
  `use tokio::sync::atomic::{AtomicBool, Ordering};` — `tokio::sync::atomic` does not exist. The correct import is `use std::sync::atomic::{AtomicBool, Ordering};`. The code will not compile.

- [ ] **`Deserialize` not imported in `combined.rs` — compile failure** (`crates/api/src/query_router/combined.rs:406`)
  `#[derive(..., Deserialize)]` on `InferenceResult` uses bare `Deserialize` but there is no `use serde::Deserialize;` in this file. Compile error.

- [ ] **`QueryRouterConfig` defined twice — type conflict** (`mod.rs:35` and `combined.rs:21`)
  Both files independently define `pub struct QueryRouterConfig` with identical fields. `mod.rs:29` then imports `combined::QueryRouterConfig` alongside the locally defined one. Combined functions accept `&QueryRouterConfig` from `combined`; `mod.rs` passes the local one. Rust treats these as different types. This is a structural bug that will cause type mismatch errors.

- [ ] **TypeQL injection in all write functions — security violation** (`crates/api/src/query_router/typedb_write.rs`, multiple lines: 26, 35, 68, 98, 101, 144, 172, 202, 234, 267, 268, 299)
  `question_text`, `theory_text`, `annotation_text`, `step_text`, and `target_type` are all interpolated directly into TypeQL strings using `format!()`. The spec explicitly requires injection via `QueryBuilder`, not string interpolation. A `theory_text` containing `"` or TypeQL syntax will corrupt the query or enable injection. This violates the "no TypeQL injection" security requirement.

- [ ] **Schema role violation in `add_reasoning_step`** (`crates/api/src/query_router/typedb_write.rs:237`)
  `$chain isa reasoning-chain (prior-step: $t, next-step: $step)` where `$t isa working-theory`. The schema defines `reasoning-chain` roles (`prior-step`, `next-step`) as played exclusively by `reasoning-step` entities. `working-theory` does not play any role in `reasoning-chain`. TypeDB will reject this at runtime.

- [ ] **`theory-addresses-question` does not own `created-at`** (`crates/api/src/query_router/typedb_write.rs:174`)
  Schema: `theory-addresses-question` owns only `user-id` and `workspace-id`. The insert attempts `has created-at now;` which TypeDB will reject.

- [ ] **`theory-relationship` does not own `created-at`** (`crates/api/src/query_router/typedb_write.rs:205`)
  Schema: `theory-relationship` owns `relationship-type`, `user-id`, `workspace-id` — no `created-at`. The insert will be rejected by TypeDB.

---

### Warnings (should fix)

- [ ] **`fetch_entity` ignores `entity_id` in the actual query** (`crates/api/src/query_router/typedb_queries.rs:34-44`)
  Lines 34–40 build a `format!`-interpolated `pattern` string that is immediately discarded. The actual query on lines 42–44 has no `entity_id` filter — it matches any evidence-entity for the user and returns `rows[0]`, an arbitrary result. The entity_id lookup is completely broken.

- [ ] **`update_working_theory` uses `fetch_query` not an update query** (`crates/api/src/query_router/typedb_write.rs:114-115`)
  `QueryBuilder::for_user(user_id).fetch_query(...)` generates a `match ... fetch` statement which reads data but performs no writes. The update clause is silently ignored. Theory text/status changes are not persisted.

- [ ] **`HeaderValue::from_str(...).unwrap()` in production handler** (`crates/api/src/query_router/events.rs:128`)
  `unwrap()` on fallible operation in a request handler. The computed hex ETag is safe in practice but violates the no-`unwrap()` rule. Should propagate the error.

- [ ] **`is_near_expiry` stale-while-revalidate logic is broken** (`crates/api/src/query_router/cache.rs:193-242`)
  The function fetches TTL twice in rapid succession and compares the two near-identical values against each other. It never compares against the original configured TTL. The SWR threshold will never trigger as intended.

---

### Notes (optional improvements)

- `check_redis_health()` (`mod.rs:405`) is a stub that always returns `healthy: true, latency_ms: 1`. The spec requires a live PING. This means the health endpoint always reports Redis as healthy even if it is down.

- `get_evidence_feed_view`, `get_monitor_alerts`, and `get_llm_interaction_provenance` in `combined.rs` all return empty arrays for their TypeDB halves (`entity_extractions: vec![]`, `alerts: vec![]`, `produced_artifacts: json!([])`). These are stubs. The TypeDB portions of these "combined" queries are not implemented.

- The SSE handler in `events.rs` does not subscribe to Redis pub/sub. It only polls `get_cdc_lag()` every 30 seconds. Events published via `publish_graph_event` will not reach connected SSE clients.

- `deadpool_redis::Subscription` and `PooledRuntime`/`RedisConnectionManager` imports (`cache.rs:7`) may not exist in the deadpool-redis API. The `subscribe()` function using a pooled connection for pub/sub is incorrect; pub/sub requires a dedicated non-pooled connection.

- Required route handler files `crates/api/src/routes/api/graph.rs` and `crates/api/src/routes/api/rg_write.rs` (from spec "Files to Create" section) are absent from the diff. The HTTP layer for the query router is not wired up.

- The `target_type` parameter in `create_annotation` (`typedb_write.rs:268`) is injected directly into the type position of an `isa` clause via `format!()`. This allows callers to match any TypeDB entity type, not just valid annotation targets — an unvalidated type injection.
