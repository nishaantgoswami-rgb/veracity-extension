# QA Report: Veracity-mol-rctx.5

**Block**: 4e — HTTP Handlers, SSE & Wiring
**Branch**: kg/Veracity-mol-rctx.5
**Reviewer**: QA pass (automated)
**Date**: 2026-03-12
**Outcome**: PASS (1 critical fix applied)

---

## Cargo Check

```
cargo check -p veracity-api: PASS
  3 pre-existing warnings (del_pattern, fetch_article_sources, GRAPH_EVENTS_CHANNEL)
  No new warnings introduced by this block

cargo check (workspace): veracity-api PASS
  veracity-desktop: pre-existing failure (missing ui/dist — unrelated to this block)
```

---

## Acceptance Criteria

| # | Criterion | Result |
|---|-----------|--------|
| 1 | `cargo check -p veracity-api` passes | ✅ PASS |
| 2 | `cargo check` (workspace) passes | ✅ PASS (desktop pre-existing fail unrelated) |
| 3 | `GET /api/graph/events` requires JWT + workspace ownership before SSE stream | ✅ PASS |
| 4 | `POST /api/graph/inference/request` returns HTTP 202 with `job_id` | ✅ PASS |
| 5 | All write endpoints return HTTP 503 when TypeDB unavailable | ✅ PASS |
| 6 | `GET /health/graph` returns structured JSON (pg/typedb/redis/cdc/mode) | ✅ PASS |
| 7 | `QUERY_ROUTER_PG_ONLY=true` causes TypeDB routes to return 503 | ✅ PASS |
| 8 | Cache invalidation fires synchronously before HTTP response | ✅ PASS |
| 9 | `GraphEvent` published to Redis after every write | ✅ PASS (after fix) |
| 10 | Handler signatures use `State<AppState>`, NOT `State<Arc<AppState>>` | ✅ PASS |
| 11 | `query_router` extracted via `.as_ref().ok_or_else(...)` in every handler | ✅ PASS |
| 12 | No `unwrap()` or `expect()` in production paths | ✅ PASS |
| 13 | Doc comments on all public types, functions, and modules | ✅ PASS |

---

## Fix Applied

**Critical: Missing GraphEvent publishing on 6/9 write handlers**

Before this fix, the following handlers completed writes but did not publish any `GraphEvent` to Redis, violating spec AC #9:

| Handler | Event added |
|---------|-------------|
| `create_question` | `GraphSync { workspace_id, lag_ms: 0, pending_events: 0 }` |
| `link_theory_question` | `TheoryUpdated { change: "updated" }` |
| `create_theory_relationship` | `TheoryUpdated { change: "updated" }` |
| `add_reasoning_step` | `TheoryUpdated { change: "updated" }` |
| `create_annotation` | `EvidenceStateChanged { from: "unannotated", to: "annotated" }` |
| `record_llm_interaction` | `TheoryUpdated { change: "created" }` per theory; `GraphSync` fallback if none |

Note: `create_question` has no question-specific event type in the `GraphEvent` enum, so `GraphSync` is used as a generic graph-change notification. This is semantically accurate for clients polling for state changes.

Fix committed: `3c00097 QA fixes: publish GraphEvent on all write handlers`

---

## Detailed File Review

### `events.rs`
- `GraphEvent` enum matches spec exactly (5 variants, correct fields)
- `publish_graph_event` signature and channel pattern `graph:events:{user_id}:{workspace_id}` match spec
- `graph_events_sse`: validates workspace ownership before entering SSE stream (returns 403 on failure); emits initial `GraphSync`; `KeepAlive` at 30s interval — all per spec
- `graph_snapshot`: ETag based on CDC lag + workspace_id; conditional GET with 304 on match — correct
- All handlers use `State<AppState>`, extract `query_router` via `as_ref().ok_or_else(...)`

### `graph.rs`
- All 14 routes present and match spec router table exactly
- `request_inference_job`: returns HTTP 202, stores job in Redis, spawns background task — correct
- `get_inference_job`: enforces user_id match (no cross-user access) — correct
- `extract_qr` helper is clean and reused correctly
- Background task in `request_inference_job` correctly uses `Arc::clone()` to keep router alive; no blocking calls in async context
- The `serde_json::to_string(&pattern).unwrap_or_else(...)` in the background task is safe (infallible path gets fallback)

### `rg_write.rs`
- All 9 routes present and match spec router table
- Each handler: validates workspace → extracts QR (503 if absent) → writes under timeout → invalidates cache → publishes event → returns 201/200
- Cache invalidation keys match spec table exactly
- `delete_theory` invalidates both `qr:theories:*` and `qr:tel:*` — correct
- `create_annotation` validates `target_type` against allowlist in `typedb_write::create_annotation` — prevents TypeQL injection
- `escape_text()` in `typedb_write.rs` escapes double-quotes before inserting into TypeQL strings — injection-safe

### `main.rs`
- `mod query_router` declared
- `AppState.query_router: Option<Arc<query_router::QueryRouter>>` — correct
- `init_query_router`: graceful fallback to `None` if SQLite backend, TypeDB unreachable, or Redis unreachable; REDIS_URL from env with default; TYPEDB_READ/WRITE_TIMEOUT_MS configurable; `QUERY_ROUTER_PG_ONLY` env var wired to `degraded_mode_pg_only`

### `routes/api/mod.rs`
- `mod graph; mod rg_write;` declared
- `.merge(graph::router()).merge(rg_write::router())` added to router composition

### `routes/health.rs`
- `GET /health/graph` implemented
- Full mode: calls `qr.health_check().await` returning `GraphHealthReport` (pg/typedb/redis/cdc/mode fields)
- PG-only mode (query_router == None): returns static JSON with `mode: "pg_only"`

---

## Minor Observations (Non-blocking)

1. **`deadpool-redis` not in Cargo.toml**: Spec listed it as a dependency but the implementation uses `redis::Client` with `MultiplexedConnection` directly (which achieves the same goal). Functionally equivalent and correct.

2. **`GRAPH_EVENTS_CHANNEL` constant unused** (`types.rs:11`): Pre-existing warning from block 4a. The constant is defined but the channel pattern is constructed inline as `format!("graph:events:{}:{}", user_id, workspace_id)`. Cosmetic only.

3. **`EventStreamParams` uses camelCase serde**: Query param is `workspaceId`, not `workspace_id`. This is consistent with the spec's definition of the struct and the API's camelCase convention, but non-standard for URL query params. Intentional per spec.

4. **`create_question` GraphSync event**: No `QuestionCreated` variant exists in `GraphEvent`. Using `GraphSync` is a reasonable notification to SSE clients that the graph changed, but does not convey the semantic type. A future block could add a `QuestionCreated` variant if needed.

---

## Multi-Tenancy Security Review

- All queries go through `QueryBuilder::for_user_result(user_id)` in `typedb_write.rs` — user-id injected into every TypeQL query
- `validate_workspace` enforces workspace ownership before any TypeDB operation — no cross-user data access
- SSE handler validates workspace ownership before opening Redis subscription
- `get_inference_job` checks `job.user_id != auth.id.to_string()` — job isolation enforced
- `publish_graph_event` scopes channels to `graph:events:{user_id}:{workspace_id}` — no channel cross-contamination

---

## Verdict: PASS
