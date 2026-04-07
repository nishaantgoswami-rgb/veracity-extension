### Status: FAIL

## Summary

`cargo check -p veracity-api` fails due to a missing import in `crates/api/src/routes/api/workspaces.rs`.

## Compile Error

```
error[E0412]: cannot find type `WorkspaceDetail` in this scope
  --> crates/api/src/routes/api/workspaces.rs:77:18
   |
77 | ) -> RouteResult<WorkspaceDetail> {
   |                  ^^^^^^^^^^^^^^^ not found in this scope
   |
help: consider importing this struct
   |
 3 + use veracity_service::types::WorkspaceDetail;
```

The `WorkspaceDetail` type is used by `get_workspace_detail` at line 77 but is not included in the import block (which imports `PromoteWorkspaceRequest`, `PromoteWorkspaceResponse`, `PromotionResult`, `SeededNote`, `SeededSource`, `Workspace`, `WorkspaceNoteInfo`, `WorkspaceSourceInfo` — but NOT `WorkspaceDetail`).

## Fix Required

Add `WorkspaceDetail` to the import in `crates/api/src/routes/api/workspaces.rs`:

```rust
use veracity_service::types::{
    PromoteWorkspaceRequest, PromoteWorkspaceResponse, PromotionResult, SeededNote, SeededSource,
    Workspace, WorkspaceDetail, WorkspaceNoteInfo, WorkspaceSourceInfo,
};
```

## Spec Compliance (Pre-Compile)

| Requirement | Status |
|---|---|
| POST /api/workspaces/promote endpoint | ✅ |
| Request body: workspace_type, template, origin, seed, monitoring, engine | ✅ |
| Service promote_workspace function | ✅ |
| Response DTOs: { workspace, detail, promotion_result } | ✅ |
| create_workspace accepts workspace_type and template | ✅ |
| Failure semantics: workspace returned even if seeding/engine fails | ✅ |
| No engine start for research workspaces | ✅ |
| No Tauri commands wired | ✅ |
| No fabricated placeholder payloads | ✅ |
| cargo check passes | ❌ FAIL |

## Verdict

FAIL — one-line fix needed (missing `WorkspaceDetail` import). All functional spec requirements are met; this is a pure import oversight.
