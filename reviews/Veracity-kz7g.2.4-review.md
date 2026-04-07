# Review: Veracity-kz7g.2.4 — Canonical Workspace Detail Response

### Status: NEEDS_CHANGES

### Issue 1 (highest priority)
File: `crates/desktop/ui/src/lib/transport/tauri.ts:305-317`
Problem: The `getWorkspaceDetail` function in the Tauri transport is NOT using the canonical `WorkspaceDetail` response from the backend. It calls `invoke<Workspace>('get_workspace_detail', { id })` which returns a `Workspace`, then manually composes a `WorkspaceDetail` with empty sections on the client side. This violates the spec requirement: "the matching route and client contract definitions...so the JSON shape is identical on both sides."
Fix: The Tauri transport should call a Tauri command that returns the full canonical `WorkspaceDetail` with populated sections (or proper empty defaults from the backend), not compose it client-side.

### Issue 2 (medium priority)
File: `crates/service/src/workspace.rs:135-139`
Problem: The `notes` are fetched via `state.workspaces.get_notes(id)` but never used in building the `WorkspaceDetail` response. Per the spec: "builds that canonical detail response from the current persisted workspace state, current sources, **current notes**, and the investigation-aware workspace metadata."
Fix: Either use the notes in the detail response (e.g., in summary.tags or a dedicated notes field) or remove the unused fetch to avoid unnecessary I/O.

### Issue 3 (info)
File: `crates/service/src/types.rs:775-788` and `crates/service/src/types.rs:859-876`
Problem: There are two similar but distinct detail types: `PromoteWorkspaceDetail` (for promotion responses) and `WorkspaceDetail` (for general detail). The naming is similar but they have different structures (`Option` fields vs non-`Option`, `serde_json::Value` vs `WorkspaceDetailEvidence` for evidence). While this appears intentional per comments ("empty/omitted defaults rather than fabricating placeholder data"), it creates maintenance burden to keep them in sync.
Fix: Consider documenting the relationship between these types or creating a shared base type to reduce duplication.

### Summary

The core Rust types (`Workspace`, `WorkspaceDetail`, `WorkspaceDetailSummary`, `WorkspaceDetailAnalysis`, `WorkspaceDetailEvidence`) and the service implementation in `workspace.rs` correctly implement the canonical Block 2 detail shape with mandatory `summary`, `analysis`, `sources`, and `evidence` sections. The API routes in `workspaces.rs` properly return the canonical `WorkspaceDetail` type.

However, the **Tauri transport layer is not using the canonical shape** - it falls back to client-side composition of empty sections, which means the desktop app is not receiving the actual workspace detail from the backend. This must be fixed to ensure the JSON shape is identical on both sides as required by the spec.
