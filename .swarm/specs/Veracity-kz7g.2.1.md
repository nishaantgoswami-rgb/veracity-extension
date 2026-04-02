# Persist canonical workspace contract fields

## Target File

`crates/core/src/storage/types.rs`

## What To Do

1. Update the `Workspace` struct in `crates/core/src/storage/types.rs` to persist the canonical Block 2 fields required by ADR-0019 and ADR-0020: add `workspace_type: String`, `engine_status: Option<String>`, and `last_reviewed_at: Option<DateTime<Utc>>` while keeping the existing `template`, `status`, and `monitoring_enabled` fields.
2. Update `Workspace::new` in the same file so new workspaces default to `workspace_type = "research"`, `status = "active"`, `monitoring_enabled = false`, `engine_status = None`, and `last_reviewed_at = None`.
3. Mirror those new fields in the existing workspace DTO definitions in `crates/service/src/types.rs` and `crates/desktop/ui/src/lib/types.ts` so the service and frontend contract stay aligned.
4. Update the workspace repository implementations in `crates/core/src/storage/sqlite/workspace_repo.rs` and `crates/core/src/storage/postgres/workspace_repo.rs` so they read and write the new fields. If a schema change is required, add the migration in the backend-specific migration location already used by that repository.
5. Run `cargo check -p veracity-core -p veracity-service -p veracity-api`.

## What NOT To Do

- Do not implement promotion endpoints or workspace detail projection in this bead.
- Do not invent the artifact/evidence schema here beyond the canonical workspace metadata fields.
- Do not rename `Workspace` back to `Focus` or introduce a second durable object model.
