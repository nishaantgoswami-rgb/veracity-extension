# Review: Veracity-kz7g.2.2 — Workspace Promotion Service and HTTP Contract

### Status: NEEDS_CHANGES

---

### Issue 1 (highest priority — COMPILATION ERROR)
File: `crates/api/src/routes/api/workspaces.rs:190` and `crates/api/src/routes/api/workspaces.rs:198`

Problem: The code calls `RouteError::BadRequest(...)` but `RouteError` is defined in `crates/api/src/routes/api/mod.rs:53` as a tuple struct `pub struct RouteError(pub StatusCode, pub String)` with no `BadRequest` constructor method. This will fail to compile.

Fix: Replace `RouteError::BadRequest(msg)` with `RouteError(axum::http::StatusCode::BAD_REQUEST, msg)` on both lines.

---

### Issue 2 (medium priority — Contract Alignment)
File: `crates/service/src/types.rs:669-676`

Problem: The `WorkspaceDetail` struct contains `{ workspace, source_count, note_count }` but the promotion contract spec defines `detail` as `{ summary: {}, analysis: {}, sources: [], evidence: [] }`. The response structure doesn't match the spec's canonical shape.

Fix: Either (a) extend `WorkspaceDetail` to include the spec fields (`summary`, `analysis`, `sources`, `evidence`) with empty/null defaults, or (b) create a separate `PromoteWorkspaceDetail` type that matches the contract. Per the "don't fabricate" instruction, use empty/placeholder values rather than generating real analysis data.

---

### Issue 3 (low priority — Redundant Validation)
File: `crates/service/src/workspace.rs:270-276` and `crates/api/src/routes/api/workspaces.rs:188-194`

Problem: Workspace type validation is performed twice — once in the route handler and again in the service layer `promote_workspace` function. While not incorrect, this is redundant.

Fix: Remove the validation from either the route (preferred, since service functions should be reusable) or the service layer.

---

### What Was Implemented Correctly

1. **Promotion endpoint**: `POST /api/workspaces/promote` correctly wired at `/workspaces/promote`
2. **Request DTOs**: All canonical fields (`workspace_type`, `template`, `origin`, `seed`, `monitoring`, `engine`) defined in `crates/service/src/types.rs`
3. **Service layer**: `promote_workspace` creates workspace with canonical fields, persists `workspace_type` and `template`
4. **Seeding**: `seed_workspace_content` correctly seeds `notes` and `sources` from the promotion payload
5. **Engine semantics**: Engine is NOT started for `research` workspaces (only `investigation`)
6. **Failure semantics**: Workspace is returned even if seeding fails (warnings logged via `tracing::warn!`)
7. **Direct creation**: `create_workspace` now accepts and persists `workspace_type` and `template`
8. **Error types**: Uses `thiserror` for `ServiceError` and proper `tracing` macros for logging
9. **Response DTOs**: `PromoteWorkspaceResponse` with `{ workspace, detail, promotion_result }` structure

---

### Summary

The implementation is functionally correct except for the compilation error on `RouteError::BadRequest`. Fix that call site and the code should compile. The response detail structure differs from the spec's canonical shape, which is a moderate concern for contract alignment but not a functional blocker.
