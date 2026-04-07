# Review: Veracity-kz7g.2.5 - Add desktop command and transport parity for workspace flows

### Status: PASS

## Summary

The implementation successfully achieves desktop command and transport parity for workspace flows. The `getWorkspaceDetail` no longer has fallback behavior, `promote_to_workspace` is properly implemented and delegates to the service layer, and all workspace-related commands are registered in `main.rs`. Transport shapes are aligned between HTTP and desktop without introducing desktop-specific types.

## Spec Requirements

| # | Requirement | Status |
|---|-------------|--------|
| 1 | Remove `getWorkspaceDetail` fallback (fabricated zero-count object) | ✅ PASS |
| 2 | Add invoke calls for workspace detail retrieval and promotion | ✅ PASS |
| 3 | Implement matching Tauri commands in `commands.rs`, registered in `main.rs` | ✅ PASS |
| 4 | Tauri payload/response shapes aligned with HTTP contract | ✅ PASS |
| 5 | No desktop-only workspace contract | ✅ PASS |
| 6 | No business logic bypass (delegate to service layer) | ✅ PASS |

## Implementation Details

### TypeScript Transport Layer (`crates/desktop/ui/src/lib/transport/tauri.ts`)

**`getWorkspaceDetail` (lines 307-310):**
```typescript
async getWorkspaceDetail(id: string, _signal?: AbortSignal): Promise<WorkspaceDetail> {
  // Tauri desktop: call the canonical workspace detail command
  return invoke<WorkspaceDetail>('get_workspace_detail', { id });
}
```
No fallback behavior with fabricated data - directly invokes the Rust command.

**`promoteToWorkspace` (lines 337-339):**
```typescript
async promoteToWorkspace(input: PromoteWorkspaceRequest, _signal?: AbortSignal): Promise<PromoteWorkspaceResponse> {
  return invoke<PromoteWorkspaceResponse>('promote_to_workspace', { input });
}
```
Correctly passes `PromoteWorkspaceRequest` and returns `PromoteWorkspaceResponse` matching the HTTP contract.

### Rust Command Handlers (`crates/desktop/src/commands.rs`)

**`get_workspace_detail` (lines 902-912):**
- Checks state readiness before executing
- Delegates to `veracity_service::workspace::get_workspace_detail`
- Returns `WorkspaceDetail` aligned with Block 2 canonical shape

**`promote_to_workspace` (lines 919-1013):**
- Validates `engine.auto_start` is only valid for `investigation` workspaces (per contract)
- Creates workspace via `veracity_service::workspace::promote_workspace`
- Seeds content from request (notes, sources, artifacts)
- Constructs `PromotionResult` with counts
- Returns `PromoteWorkspaceResponse` matching HTTP contract shape
- Graceful handling: seed failures logged but don't fail the promotion
- Per contract: workspace creation succeeds even if engine start fails

### Command Registration (`crates/desktop/src/main.rs`)

All workspace commands registered at lines 107-115:
- `commands::create_workspace`
- `commands::get_workspaces`
- `commands::delete_workspace`
- `commands::update_workspace`
- `commands::get_workspace_detail`
- `commands::promote_to_workspace`
- `commands::add_workspace_source`
- `commands::get_workspace_sources`
- `commands::add_workspace_note`
- `commands::get_workspace_notes`

## What NOT To Do — Compliance

| Rule | Status |
|------|--------|
| No placeholder workspace-detail fallback | ✅ No fabricated data |
| No desktop-only workspace shape | ✅ Uses shared types from `../types` |
| No custom business logic | ✅ All logic delegated to service layer |

## Code Quality

- **Error handling**: Uses `thiserror::Error` for `CommandError` enum
- **Logging**: Uses `tracing::info!` and `tracing::warn!` for observability
- **No unwrap/expect on fallible operations**: Seed failures are handled gracefully with `match` and logged warnings
- **No hardcoded credentials**: All configuration is externalized

## Minor Notes (Non-blocking)

1. **Origin field not persisted**: The `PromotionOrigin` field from `PromoteWorkspaceRequest` is received but not passed to the service layer. This is **consistent** with the HTTP API implementation (`crates/api/src/routes/api/workspaces.rs`) which also ignores origin. If origin auditability is needed per spec, a future iteration should persist it.

2. **TypeScript optional vs nullable**: `PromoteWorkspaceDetail.summary` and `.analysis` are typed as `? | null` (optional AND nullable). Rust `Option<T>` serializes as `null` which TypeScript accepts. This is a minor type precision issue that doesn't cause runtime problems.

## QA History

The initial QA review (`reviews/Veracity-kz7g.2.5-qa.md`) reported 6 compile errors:
1. Missing `WorkspaceNoteInfo` import
2. `create_workspace()` called with wrong argument count

Both issues have been resolved in the current implementation.

## Additional Fix Applied During Verification

During final verification, a third compile issue was identified and fixed:
- **Missing `WorkspaceSourceInfo` import** in `crates/desktop/src/commands.rs:865` — the type is used in the return types of `add_workspace_source` and `get_workspace_sources` but was not included in the `use veracity_service::types::...` import. Added `WorkspaceSourceInfo` to the import list.

## Conclusion

Implementation is complete and correct. Desktop achieves full transport parity with HTTP for workspace operations, following the canonical Block 2 contract without introducing desktop-specific types or bypassing the service layer.
