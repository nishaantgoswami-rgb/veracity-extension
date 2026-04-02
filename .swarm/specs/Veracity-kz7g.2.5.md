# Add desktop command and transport parity for workspace flows

## Target File

`crates/desktop/ui/src/lib/transport/tauri.ts`

## What To Do

1. Remove the current fallback behavior in `crates/desktop/ui/src/lib/transport/tauri.ts` for `getWorkspaceDetail`; stop fabricating a detail object with zero counts.
2. Add the invoke calls required for the canonical Block 2 contract in `crates/desktop/ui/src/lib/transport/tauri.ts`, including real workspace detail retrieval and workspace promotion (`promote_to_workspace` or the final chosen command name).
3. Implement the matching Tauri commands in `crates/desktop/src/commands.rs` and register them in `crates/desktop/src/main.rs` so desktop can execute the same contract as HTTP.
4. Keep the Tauri payload and response shapes aligned with the HTTP contract from `specs/critical-path/promotion-api-contract.md`; the shared frontend should not need a desktop-only workspace contract.
5. Run `cargo check -p veracity-desktop` and `cd crates/desktop/ui && bun run check`.

## What NOT To Do

- Do not leave any placeholder workspace-detail fallback in place.
- Do not introduce a desktop-only workspace shape.
- Do not bypass the service layer with custom desktop-only business logic.
