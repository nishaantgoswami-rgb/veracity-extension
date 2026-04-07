# Review: Veracity-kz7g.2.3 — Integrate investigation engine with workspace contract

## Status: NEEDS_CHANGES

### Issue 1 (highest priority)
File: `crates/api/src/routes/api/investigate.rs:1246,1275,1310-1313,1352,1422,1568,1615,1658,1714,1769,1934,1982,2031`
Problem: Multiple `unwrap()` calls on `serde_json::to_value()` in production code. These can panic if serialization fails (e.g., if a struct contains non-serializable types or cycles).
Fix: Replace with proper error handling using `map_err`:

```rust
// Instead of:
Ok(Json(serde_json::to_value(focus).unwrap()))

// Use:
serde_json::to_value(focus)
    .map(Json)
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to serialize focus");
        (axum::http::StatusCode::INTERNAL_SERVER_ERROR, format!("Serialization error: {e}"))
    })
```

### Issue 2 (minor)
File: `crates/api/src/routes/api/investigate.rs:1313`
Problem: `as_object_mut().unwrap()` assumes JSON is always an object. This is likely true for Focus structs but could panic if the struct serializes as an array or primitive.
Fix: Use pattern matching or `as_object()` with proper error handling.

## Summary

**What was implemented correctly:**
1. ✅ Workspace-type gating: `validate_investigation_workspace()` correctly gates all engine operations (start, pause, resume, stop, stream, status) to `investigation` workspaces only
2. ✅ Recoverable engine failures: `promote_workspace()` in workspace.rs handles engine-start failures gracefully — workspace stays created regardless of engine state
3. ✅ Python engine contract: `StartEngineRequest` properly accepts `workspace_id`, `initial_kg`, `initial_model`, and `context_metadata` per the canonical promoted seed context
4. ✅ Investigation-only DTOs: `InvestigationEngineStatus` enum and `InvestigationEngineStatusDetail` struct surface engine fields for workspace detail projection
5. ✅ Logging: All error paths use `tracing::error!` macro
6. ✅ Error types: `ServiceError` uses `thiserror` in service layer
7. ✅ No hardcoded credentials found
8. ✅ Docker Compose has health checks for all services including investigation-engine

**What needs fixing:**
- Multiple `unwrap()` calls on `serde_json::to_value()` in investigate.rs production handlers need to be replaced with proper error handling. This is the only substantive issue preventing a PASS.

**Compliance with spec:**
- ✅ Engine gated by `workspace_type = "investigation"` (Rule 1 of contract)
- ✅ Engine input contract satisfied (workspace_id, initial KG/model, context metadata)
- ✅ Engine outputs projected via `engine_status` field (Rule 3)
- ✅ Required V1 endpoints present (start/pause/resume/stop/stream/status)
- ✅ Engine events projectable via SSE stream
- ✅ Investigation engine not required for all V1 value (research workspaces unaffected)
- ✅ Raw Cognee internals NOT exposed to frontend
