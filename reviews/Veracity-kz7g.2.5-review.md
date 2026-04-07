# Review: Veracity-kz7g.2.5 - Add desktop command and transport parity for workspace flows

### Status: PASS

### Summary

The implementation successfully adds desktop command parity for workspace flows. The `getWorkspaceDetail` no longer has fallback behavior, `promote_to_workspace` is properly implemented and delegates to the service layer, and commands are registered in main.rs. Transport shapes are aligned between HTTP and desktop without desktop-specific types.

### No Critical Issues

### Minor Notes

1. **Consistent origin handling (not a blocker)**
   File: `crates/desktop/src/commands.rs:944`
   Note: The `origin` field from `PromoteWorkspaceRequest` is not passed to the service layer (passed as `None`). This is **consistent** with the HTTP API implementation in `crates/api/src/routes/api/workspaces.rs` - both ignore the origin field. If origin is needed for auditability as stated in the spec, it should be stored in a future iteration, but this is not a regression.

2. **TypeScript optional vs nullable (acceptable)**
   File: `crates/desktop/ui/src/lib/types.ts:931-942`
   Note: `PromoteWorkspaceDetail.summary` and `.analysis` are typed as `? | null` (optional AND nullable). Rust `Option<T>` serializes as `null` when None, which TypeScript accepts. The deserialization works correctly - this is a minor type precision issue that doesn't cause runtime problems.

### Implementation Quality

| Requirement | Status |
|-------------|--------|
| Removed fallback in getWorkspaceDetail | ✅ No fabricated detail object |
| Added promote_to_workspace invoke | ✅ Line 338 in tauri.ts |
| Rust command delegates to service | ✅ Uses `veracity_service::workspace::promote_workspace` |
| Commands registered in main.rs | ✅ Lines 110-111 |
| Tauri shapes match HTTP contract | ✅ Uses shared PromoteWorkspaceRequest/Response |
| No desktop-only workspace shape | ✅ Types from shared `../types` module |
| No custom business logic | ✅ All logic delegated to service layer |

### Validation

The implementation passes review criteria:
- No `unwrap()` or `expect()` on fallible operations in production code (seed failures are logged gracefully)
- Error types use `thiserror::Error` (CommandError enum)
- Logging uses `tracing` macros (`info!`, `warn!`)
- No hardcoded credentials

### Conclusion

Implementation is complete and correct. The origin field not being used is consistent between HTTP and desktop, so it's not a desktop-specific regression.
