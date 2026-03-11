# Block 4e: HTTP Route Handlers, SSE, and AppState Wiring

## Overview

Wire everything together: create the HTTP route handler files (`graph.rs`, `rg_write.rs`), the SSE event system (`events.rs`), extend `AppState` and `main.rs`, and add the graph health endpoint. This is the integration layer that connects the query router to the Axum HTTP framework.

## References

- Parent spec: `specs/kg-implementation/block-4-query-router.md` (Sections 10–14)
- Existing route patterns: `crates/api/src/routes/api/workspaces.rs`, `research.rs`
- Existing AppState: `crates/api/src/main.rs`
- Existing route mod: `crates/api/src/routes/api/mod.rs` — `RouteError`, `RouteResult`
- Block 4a–4d output (all query_router modules must be complete)

## Files to Create

```
crates/api/src/query_router/
    events.rs                      — GraphEvent types, SSE handler, polling fallback, publish_graph_event
crates/api/src/routes/api/
    graph.rs                       — HTTP handlers for /api/graph/* read routes
    rg_write.rs                    — HTTP handlers for /api/research/{workspace_id}/* write routes
```

## Files to Modify

```
crates/api/src/query_router/mod.rs    — add `pub mod events;`
crates/api/src/main.rs                — add `mod query_router;`, extend AppState, initialize QueryRouter + Redis
crates/api/src/routes/api/mod.rs      — add `mod graph; mod rg_write;`, merge routers
crates/api/src/routes/health.rs       — add GET /health/graph endpoint
crates/api/Cargo.toml                 — add veracity-typedb, redis, deadpool-redis dependencies
```

## Prerequisites

- Blocks 4a–4d must be complete (all query_router submodules exist)

---

## CRITICAL: AppState Integration Pattern

### State Type

The router is built as `Router::<AppState>::new()`. All handler signatures MUST use `State<AppState>`, NOT `State<Arc<AppState>>`:

```rust
// CORRECT
async fn handler(State(state): State<AppState>, ...) { ... }

// WRONG — Axum cannot extract Arc<AppState> from Router<AppState>
async fn handler(State(state): State<Arc<AppState>>, ...) { ... }
```

### Option<Arc<QueryRouter>> Extraction

`query_router` is `Option<Arc<QueryRouter>>` for graceful degradation when TypeDB is unavailable at startup:
- Initialize to `Some(Arc::new(QueryRouter::new(...)))` on success
- Initialize to `None` if TypeDB is unreachable (log error, continue serving PG-only routes)

**Every handler that uses query_router must extract it with:**

```rust
let qr = state.query_router.as_ref()
    .ok_or_else(|| RouteError(
        StatusCode::SERVICE_UNAVAILABLE,
        "Query router unavailable — TypeDB not connected".to_string(),
    ))?;
```

---

## Existing Patterns to Follow

Study these files for the conventions used in this codebase:
- **Route handler pattern**: `crates/api/src/routes/api/workspaces.rs` — `pub fn router() -> Router<AppState>`, handler signatures, `RouteError` usage
- **SSE pattern**: `crates/api/src/routes/api/research.rs` — `Sse<impl Stream<Item = Result<Event, Infallible>>>`, `async_stream::stream!`
- **Router composition**: `crates/api/src/routes/api/mod.rs` — `.merge(module::router())`
- **Health routes**: `crates/api/src/routes/health.rs`
- **Error types**: `crates/api/src/routes/api/mod.rs` — `RouteError(StatusCode, String)`, `RouteResult<T>`

---

## Implementation Details

### 1. `events.rs` — SSE and Event Types

#### GraphEvent Types

```rust
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum GraphEvent {
    EvidenceAdded {
        workspace_id: String,
        entity_id: String,
        entity_type: String,
        at: chrono::DateTime<chrono::Utc>,
    },
    EvidenceStateChanged {
        workspace_id: String,
        entity_id: String,
        from: String,
        to: String,
        at: chrono::DateTime<chrono::Utc>,
    },
    TheoryUpdated {
        workspace_id: String,
        theory_id: String,
        change: String,  // "created" | "updated" | "deleted"
        at: chrono::DateTime<chrono::Utc>,
    },
    InferenceComplete {
        job_id: String,
        pattern: String,
        status: String,  // "success" | "error"
        at: chrono::DateTime<chrono::Utc>,
    },
    GraphSync {
        workspace_id: String,
        lag_ms: u64,
        pending_events: u64,
    },
}
```

Redis channel pattern: `graph:events:{user_id}:{workspace_id}`

#### SSE Handler

```rust
pub async fn graph_events_sse(
    State(state): State<AppState>,
    Query(params): Query<EventStreamParams>,
    auth: AuthUser,  // existing JWT extractor from crates/api/src/auth.rs
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> { ... }
```

Before opening the Redis subscription, validate that `params.workspace_id` belongs to `auth.user_id` by querying PG. If not found, return HTTP 403 (before entering the SSE stream).

Use `axum::response::sse::KeepAlive` with 30s interval. Emit a `graph-sync` event immediately on connection.

#### Polling Fallback

```rust
pub async fn graph_snapshot(
    State(state): State<AppState>,
    Path(workspace_id): Path<String>,
    headers: axum::http::HeaderMap,
    auth: AuthUser,
) -> impl IntoResponse { ... }
```

Validate workspace ownership. Compute ETag. Compare against `If-None-Match`. Return 304 on match, 200 with body on mismatch.

#### Post-Write Event Publishing

```rust
pub async fn publish_graph_event(
    cache: &RedisCache,
    user_id: &str,
    workspace_id: &str,
    event: &GraphEvent,
) -> Result<(), String> {
    let channel = format!("graph:events:{}:{}", user_id, workspace_id);
    let payload = serde_json::to_string(event).map_err(|e| e.to_string())?;
    cache.publish(&channel, &payload).await
}
```

### 2. `graph.rs` — Read Route Handlers

```rust
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/graph/entities/{entity_id}", get(get_entity))
        .route("/graph/entities/{entity_id}/relationships", get(get_entity_relationships))
        .route("/graph/workspaces/{workspace_id}/evidence", get(get_workspace_evidence))
        .route("/graph/workspaces/{workspace_id}/theories", get(get_workspace_theories))
        .route("/graph/workspaces/{workspace_id}", get(get_workspace_detail))
        .route("/graph/theories/{theory_id}/evidence", get(get_theory_evidence_links))
        .route("/graph/entities/{entity_id}/lifecycle", get(get_evidence_lifecycle))
        .route("/graph/documents/{document_id}/citations", get(get_citation_graph))
        .route("/graph/theories/{theory_id}/relationships", get(get_theory_relationships))
        .route("/graph/inference/request", post(request_inference_job))
        .route("/graph/inference/{job_id}", get(get_inference_job))
        .route("/graph/events", get(super::super::query_router::events::graph_events_sse))
        .route("/graph/snapshot/{workspace_id}", get(super::super::query_router::events::graph_snapshot))
}
```

Each handler translates path/query params into a `QueryRequest` variant, extracts `query_router` from state, calls `dispatch()`, and maps errors:

```rust
async fn get_entity(
    State(state): State<AppState>,
    Path(entity_id): Path<String>,
    auth: AuthUser,
) -> Result<Json<serde_json::Value>, RouteError> {
    let qr = state.query_router.as_ref()
        .ok_or_else(|| RouteError(
            StatusCode::SERVICE_UNAVAILABLE,
            "Query router unavailable".to_string(),
        ))?;

    let req = QueryRequest::EntityLookup {
        entity_id,
        user_id: auth.user_id.clone(),
    };
    qr.dispatch(req)
        .await
        .map(Json)
        .map_err(|e| RouteError(e.http_status(), e.to_string()))
}
```

For inference jobs: `request_inference_job` returns HTTP 202 with `{ "job_id": "..." }`. It stores the job in Redis and spawns a background task.

### 3. `rg_write.rs` — Research Graph Write Handlers

```rust
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/research/{workspace_id}/questions", post(create_question))
        .route("/research/{workspace_id}/theories", post(create_theory))
        .route("/research/{workspace_id}/theories/{theory_id}",
            patch(update_theory).delete(delete_theory))
        .route("/research/{workspace_id}/theories/{theory_id}/evidence",
            post(link_theory_evidence))
        .route("/research/{workspace_id}/theories/{theory_id}/questions/{question_id}",
            post(link_theory_question))
        .route("/research/{workspace_id}/theories/{theory_id}/relationships",
            post(create_theory_relationship))
        .route("/research/{workspace_id}/theories/{theory_id}/reasoning",
            post(add_reasoning_step))
        .route("/research/{workspace_id}/annotations", post(create_annotation))
        .route("/research/{workspace_id}/llm-interactions", post(record_llm_interaction))
}
```

Each write handler follows this sequence:
1. Extract `auth: AuthUser` and validate `workspace_id` belongs to `auth.user_id`
2. Extract `query_router` with the `Option<Arc<QueryRouter>>` pattern
3. Call the appropriate `typedb_write::*` function with `tokio::time::timeout`
4. On TypeDB unavailable: return 503
5. On success: invalidate affected cache keys (synchronous, before response)
6. On success: publish `GraphEvent` via `events::publish_graph_event`
7. Return 201 Created with entity ID, or 200 for updates

**Cache invalidation table** (must happen synchronously before HTTP response):

| Write | Keys to invalidate |
|---|---|
| Create/update theory | `qr:theories:{workspace_id}:{user_id}` |
| Link theory to evidence | `qr:tel:{theory_id}:{user_id}`, `qr:theories:{workspace_id}:{user_id}` |
| Link theory to question | `qr:theories:{workspace_id}:{user_id}` |
| Create theory relationship | `qr:theories:{workspace_id}:{user_id}` |
| Add reasoning step | `qr:theories:{workspace_id}:{user_id}` |
| Create annotation (entity) | `qr:entity:{user_id}:{target_id}` |
| Delete theory | `qr:theories:{workspace_id}:{user_id}`, `qr:tel:{theory_id}:{user_id}` |

### 4. File Modifications

**`crates/api/src/main.rs`**: Add `mod query_router;`. Extend `AppState` with `query_router: Option<Arc<query_router::QueryRouter>>` and `redis_pool: Arc<deadpool_redis::Pool>`. Initialize Redis pool from `REDIS_URL` env var (default `redis://localhost:6379`). Initialize QueryRouter with graceful fallback to `None` if TypeDB is unreachable. See parent spec Section 12 for full initialization code.

**`crates/api/src/routes/api/mod.rs`**: Add `mod graph; mod rg_write;` and `.merge(graph::router()).merge(rg_write::router())`.

**`crates/api/src/routes/health.rs`**: Add `GET /health/graph` that calls `state.query_router.health_check().await`. If `query_router` is `None`, return a static JSON indicating `pg_only` mode.

**`crates/api/Cargo.toml`**: Add `veracity-typedb = { path = "../typedb" }`, `redis = "0.27"`, `deadpool-redis = "0.15"`.

---

## Acceptance Criteria

- [ ] `cargo check -p veracity-api` passes with all new modules and route handlers
- [ ] `cargo check` (workspace) passes
- [ ] `GET /api/graph/events` requires valid JWT and validates workspace ownership before SSE stream
- [ ] `POST /api/graph/inference/request` returns HTTP 202 with `job_id`
- [ ] All Research Graph write endpoints return HTTP 503 when TypeDB is unavailable
- [ ] `GET /health/graph` returns structured JSON with pg/typedb/redis/cdc/mode fields
- [ ] `QUERY_ROUTER_PG_ONLY=true` causes TypeDB-only routes to return 503
- [ ] Cache invalidation fires synchronously before HTTP response for all writes
- [ ] `GraphEvent` is published to Redis after every write
- [ ] Handler signatures use `State<AppState>`, NOT `State<Arc<AppState>>`
- [ ] `query_router` is extracted via `state.query_router.as_ref().ok_or_else(...)` in every handler
- [ ] No `unwrap()` or `expect()` in production paths
- [ ] Doc comments on all public types, functions, and modules
