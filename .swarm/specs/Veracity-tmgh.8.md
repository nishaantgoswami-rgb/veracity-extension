# Rust proxy routes for inquiry history

## Bead: Veracity-tmgh.8

## Description

Add proxy routes in crates/api/src/routes/api/investigate.rs: GET /inquiries (list), GET /inquiries/{id} (detail), DELETE /inquiries/{id}. Follow existing proxy pattern with X-User-Id header forwarding.

## Files

- `crates/api/src/routes/api/investigate.rs` — MODIFY: add proxy routes

## Details

### New routes

Add to the router function:

```rust
.route("/inquiries", get(list_inquiries_handler))
.route("/inquiries/{id}", get(get_inquiry_handler).delete(delete_inquiry_handler))
```

### Handler implementations

Follow the exact same proxy pattern already used in the file for `/inquiry` and `/investigate`. Each handler:

1. Extracts user_id from auth (or defaults to "anonymous")
2. Builds URL to engine: `http://{engine_host}:{engine_port}/api/v1/inquiries[/{id}]`
3. Forwards the request with `X-User-Id` header
4. Returns the engine's response

```rust
async fn list_inquiries_handler(
    State(state): State<AppState>,
    // auth extraction same as other handlers
) -> impl IntoResponse {
    let url = format!("{}/api/v1/inquiries", state.engine_url);
    // Forward with X-User-Id header
    // Return JSON response
}

async fn get_inquiry_handler(
    State(state): State<AppState>,
    Path(id): Path<String>,
    // auth
) -> impl IntoResponse {
    let url = format!("{}/api/v1/inquiries/{}", state.engine_url, id);
    // Forward
}

async fn delete_inquiry_handler(
    State(state): State<AppState>,
    Path(id): Path<String>,
    // auth
) -> impl IntoResponse {
    let url = format!("{}/api/v1/inquiries/{}", state.engine_url, id);
    // Forward as DELETE
}
```

**Study the existing handlers** in the file carefully and replicate their exact pattern for auth extraction, error handling, and response forwarding.

## Reference

See `crates/api/src/routes/api/investigate.rs` for existing proxy patterns.
