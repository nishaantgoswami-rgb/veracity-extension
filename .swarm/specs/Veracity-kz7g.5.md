# Runtime architecture and transport parity for critical flows

## Target File

`crates/desktop/ui/src/lib/transport/tauri.ts`

## What To Do

1. Update `crates/desktop/ui/src/lib/transport/tauri.ts` and `crates/desktop/ui/src/lib/transport/http.ts` so launch-critical workspace and monitor flows use the same contract for workspace detail, workspace promotion, monitor updates, and monitor actions.
2. Fill any missing adapter coverage in `crates/desktop/src/commands.rs` and `crates/desktop/src/main.rs` so desktop commands are thin wrappers around the same canonical service behavior rather than reduced placeholders.
3. Update `crates/service/src/analysis.rs` and the directly used extraction path so deterministic article extraction remains usable without an installed LLM runtime.
4. Keep the implementation aligned with ADR-0021: provider or runtime selection must remain backend-owned, not hardcoded into divergent UI branches.
5. Update any affected API route contracts in `crates/api/src/routes/api/analysis.rs`, `crates/api/src/routes/api/workspaces.rs`, and `crates/api/src/routes/api/monitor.rs` so the HTTP path matches the desktop path for launch-critical flows.
6. Run `cargo check -p veracity-api -p veracity-desktop -p veracity-service` and `cd crates/desktop/ui && bun run check`.

## What NOT To Do

- Do not leave desktop-only placeholder transport behavior in place.
- Do not make launch-critical flows depend on provider-specific UI branching.
- Do not replace deterministic extraction with LLM-only behavior.
