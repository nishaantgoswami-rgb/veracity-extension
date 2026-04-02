# Implement workspace promotion service and HTTP contract

## Target File

`crates/api/src/routes/api/workspaces.rs`

## What To Do

1. Extend `crates/api/src/routes/api/workspaces.rs` with the promotion endpoint described in `specs/critical-path/promotion-api-contract.md`: add `POST /api/workspaces/promote` with a request body that includes `workspace_type`, `template`, `origin`, `seed`, `monitoring`, and `engine` fields.
2. In `crates/service/src/workspace.rs`, add a service-layer promotion function that creates a workspace using the new canonical fields, persists template and workspace type, and seeds the currently supported promoted content (`notes` and `sources`) from the request payload.
3. Add the response DTOs needed by the promotion contract to `crates/service/src/types.rs` so the route returns `{ workspace, detail, promotion_result }` instead of a bare workspace record.
4. Extend the existing `create_workspace` handling in `crates/api/src/routes/api/workspaces.rs` so direct workspace creation can also accept and persist `workspace_type` and `template` instead of silently dropping them.
5. Keep failure semantics aligned with the contract: a workspace that was successfully created must still be returned even if post-create engine start or optional seeding work fails.
6. Run `cargo check -p veracity-api`.

## What NOT To Do

- Do not wire Tauri commands in this bead.
- Do not fabricate placeholder workspace detail payloads.
- Do not start the engine for `research` workspaces.
