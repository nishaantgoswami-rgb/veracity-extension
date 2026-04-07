### Status: NEEDS_CHANGES

### Issue 1 (highest priority)
File: crates/desktop/ui/src/lib/transport/mod.ts
Problem: `promoteToWorkspace` is implemented in tauri.ts but NOT defined in the Transport interface. This breaks the abstraction pattern where both tauri.ts and http.ts should implement the same interface, allowing the shared frontend to switch transports transparently.
Fix: Add `promoteToWorkspace(input: PromoteWorkspaceRequest, signal?: AbortSignal): Promise<PromoteWorkspaceResponse>;` to the Transport interface in mod.ts.

### Issue 2 (highest priority)
File: crates/desktop/ui/src/lib/transport/http.ts
Problem: Even if the Transport interface is updated, http.ts has no implementation for `promoteToWorkspace`. The HTTP contract exists (per specs/critical-path/promotion-api-contract.md) but the HTTP transport is missing the implementation.
Fix: Add `promoteToWorkspace` implementation to http.ts following the pattern: `POST /api/workspaces/promote` with the `PromoteWorkspaceRequest` payload.

### Issue 3
File: crates/desktop/src/main.rs
Problem: Several Tauri commands called from tauri.ts are not registered in the invoke_handler: `add_workspace_source`, `get_workspace_sources`, `add_workspace_note`, `get_workspace_notes`, `get_monitor_count`, `get_monitor_updates`, `acknowledge_update`, `acknowledge_all_updates`, `toggle_monitoring`. These are pre-existing issues that prevent transport parity for workspace operations.
Fix: Either register the missing commands in main.rs and implement them in commands.rs, or document that these operations are HTTP-only for now.

### Issue 4
File: crates/desktop/ui/src/lib/types.ts
Problem: The `PromotionSeed` interface has `notes`, `sources`, and `artifacts` as required fields (non-optional arrays), but the spec contract and Rust types allow these to be absent or empty. This creates a type mismatch.
Fix: Change `notes: SeededNote[]`, `sources: SeededSource[]`, and `artifacts: SeededArtifact[]` to optional arrays: `notes?: SeededNote[]`, `sources?: SeededSource[]`, `artifacts?: SeededArtifact[]`.

### Summary

The implementation adds the `promote_to_workspace` Tauri command correctly with proper validation and error handling. The types are largely aligned with the promotion-api-contract.md. However, the method exists outside the Transport abstraction pattern - it's only in tauri.ts, not in the Transport interface or http.ts. This means desktop-specific code paths are needed to use this feature rather than a unified transport interface.

Additionally, several pre-existing workspace commands are missing Tauri registration, creating incomplete transport parity for workspace operations.
