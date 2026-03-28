# Rust API: Proxy Investigation Requests to Python Engine

## Bead: Veracity-dpi

## Goal
Add `/api/investigate/*` routes to the Rust API server that proxy requests to the Python investigation engine. Handle SSE forwarding so the client receives real-time progress events. Pass the authenticated user_id for multi-tenancy scoping. Remove old `/research/*` routes (if not already removed by Veracity-nta).

## Files to Create
- `crates/api/src/routes/api/investigate.rs` — investigation proxy routes

## Files to Modify
- `crates/api/src/routes/api/mod.rs` — register investigation routes
- `crates/api/src/config.rs` — add `INVESTIGATION_ENGINE_URL` config
- `crates/api/src/main.rs` or app state — add investigation engine URL to AppState

## Requirements

### 1. Configuration

Add to the API server's config/environment:
```rust
// In config or AppState
pub struct AppState {
    // ... existing fields ...
    pub investigation_engine_url: String, // e.g., "http://investigation-engine:8000"
}
```

Environment variable: `INVESTIGATION_ENGINE_URL` (default: `http://investigation-engine:8000`)

### 2. Investigation Routes (`crates/api/src/routes/api/investigate.rs`)

```rust
use axum::{
    extract::{Path, State},
    response::sse::{Event, Sse},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/investigate", post(start_investigation))
        .route("/investigate/:id/stream", get(stream_investigation))
        .route("/investigate/:id", get(get_investigation))
}
```

#### `POST /investigate` — Start Investigation

Request body:
```rust
#[derive(Deserialize)]
pub struct InvestigateRequest {
    pub query: String,
    pub depth: InvestigationDepth,  // "quick_check" | "investigation" | "deep"
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum InvestigationDepth {
    QuickCheck,
    Investigation,
    Deep,
}
```

Handler:
1. Extract `user_id` from JWT claims (already available via `require_jwt` middleware)
2. Forward to Python engine: `POST http://{engine_url}/api/v1/investigate`
3. Include `X-User-Id: {user_id}` header
4. Return the investigation ID from the Python engine's response

Response:
```rust
#[derive(Serialize)]
pub struct InvestigateResponse {
    pub investigation_id: String,
    pub status: String,  // "started"
}
```

#### `GET /investigate/:id/stream` — SSE Progress Stream

Handler:
1. Extract `user_id` from JWT
2. Open SSE connection to Python engine: `GET http://{engine_url}/api/v1/investigate/{id}/stream`
3. Include `X-User-Id: {user_id}` header
4. Forward each SSE event from Python engine to the client with minimal buffering
5. Use `reqwest::Client` with streaming response

The SSE forwarding must:
- Set `Cache-Control: no-cache`
- Set `Connection: keep-alive`
- Forward event names and data exactly as received from the Python engine
- Close the stream when the Python engine closes its stream
- Handle connection drops gracefully

#### `GET /investigate/:id` — Get Investigation Result

Handler:
1. Extract `user_id` from JWT
2. Forward to Python engine: `GET http://{engine_url}/api/v1/investigate/{id}`
3. Include `X-User-Id: {user_id}` header
4. Return the full investigation result

### 3. Route Registration

In `crates/api/src/routes/api/mod.rs`, add:
```rust
mod investigate;

// In router() function:
.merge(investigate::router())
```

### 4. Docker Compose Update

In `docker-compose.yml`, add to the `api:` service environment:
```yaml
INVESTIGATION_ENGINE_URL: http://investigation-engine:8000
```

### 5. HTTP Client

Use `reqwest` (already likely a dependency) for making HTTP requests to the Python engine. Create a shared `reqwest::Client` in AppState for connection pooling.

```rust
// In AppState initialization:
let investigation_client = reqwest::Client::builder()
    .timeout(std::time::Duration::from_secs(300))  // investigations can be long
    .build()
    .expect("Failed to build HTTP client");
```

## Acceptance Criteria
- [ ] `POST /api/investigate` proxies to Python engine and returns investigation ID
- [ ] `GET /api/investigate/:id/stream` forwards SSE events from Python engine to client
- [ ] `GET /api/investigate/:id` returns full investigation result
- [ ] All endpoints pass `user_id` from JWT to Python engine via `X-User-Id` header
- [ ] SSE stream has no buffering delay (events arrive at client within ~10ms of Python engine emitting)
- [ ] Connection drops handled gracefully (no panics, proper cleanup)
- [ ] `cargo check --workspace` passes
- [ ] Old `/research/*` routes removed (or confirmed already removed by Veracity-nta)

## Reference
See `docs/0014-investigation-engine-cognee.md` sections 1 and 7 for the proxy architecture and multi-tenancy.
See `crates/api/src/routes/api/research.rs` for the existing SSE pattern to follow.
