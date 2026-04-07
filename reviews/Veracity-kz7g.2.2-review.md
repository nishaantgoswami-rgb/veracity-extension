# Review: Veracity-kz7g.2.2 — Workspace Promotion Service and HTTP Contract

### Status: PASS

### Issue 1 (informational)
File: `crates/api/src/routes/api/workspaces.rs:186`
Problem: The `origin` field from `PromoteWorkspaceRequest` is accepted in the request body but not persisted. The CoreWorkspace data model lacks an `origin` field.
Fix: This is likely by design for this bead since core persistence was not in scope. The origin data is logged at the API layer for now. A follow-up bead should extend CoreWorkspace to persist promotion origin for re-entry and auditability.

### Issue 2 (informational)
File: `crates/service/src/types.rs:596-600`
Problem: `SeededArtifact` is defined but artifacts are only counted (`seeded_artifacts`) in the response, not persisted. Per the spec, only `notes` and `sources` are currently supported for seeding.
Fix: No action needed — this matches "seeds the currently supported promoted content (`notes` and `sources`)". Artifacts can be added in a follow-up bead.

### Summary
The implementation correctly fulfills the promotion API contract:
- `POST /api/workspaces/promote` endpoint with canonical request fields (`workspace_type`, `template`, `origin`, `seed`, `monitoring`, `engine`)
- Service layer `promote_workspace()` function in `crates/service/src/workspace.rs` that creates workspaces with new canonical fields
- Response DTOs (`PromoteWorkspaceResponse`, `PromotionResult`, `PromoteWorkspaceDetail`) added to `crates/service/src/types.rs`
- `create_workspace` extended to accept and persist `workspace_type` and `template`
- Failure semantics correct: workspace is returned even if post-create seeding fails
- Engine auto-start blocked for `research` workspaces (only valid for `investigation`)
- No `unwrap()` or `expect()` in production code in the changed files
- Error types use `thiserror` (ServiceError in crates/service/src/error.rs)
- Logging uses `tracing` macros throughout
- Docker compose syntax valid with all services having health checks and environment variables referencing `.env` (via `${VAR}` syntax)
