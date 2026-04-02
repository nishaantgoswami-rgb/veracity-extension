# Integrate investigation engine with workspace contract

## Target File

`crates/api/src/routes/api/investigate.rs`

## What To Do

1. Update the workspace-facing engine control path in `crates/api/src/routes/api/investigate.rs` so it matches ADR-0019 and `specs/critical-path/investigation-engine-integration-contract.md`: the engine must be gated by `workspace_type = "investigation"` and projected as workspace behavior rather than a separate product object.
2. In `crates/service/src/workspace.rs`, add the workspace-type gate and promotion/start policy used by Block 2: only `investigation` workspaces may request engine startup, and engine-start failures must be represented as recoverable post-create failures instead of rolling back the workspace.
3. Update `engine/src/api/investigation_engine.py` so the start request can accept the canonical promoted seed context already described in the contract (`workspace_id`, optional initial KG/model, and promoted context metadata) without breaking existing start/pause/resume/stop/status routes.
4. Ensure the canonical workspace DTOs in `crates/service/src/types.rs` surface investigation-only fields via `engine_status` so later workspace detail projection can use them directly.
5. Run `cargo check -p veracity-api` and `cd engine && uv run python -m compileall src`.

## What NOT To Do

- Do not expose raw Cognee internals directly to the frontend.
- Do not make the engine mandatory for `research` workspaces.
- Do not redesign the engine event stream beyond what is required for the canonical workspace contract.
