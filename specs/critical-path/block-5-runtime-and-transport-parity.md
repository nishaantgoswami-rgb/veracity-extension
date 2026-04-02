# Block 5: Runtime architecture and transport parity for critical flows

## Overview

Finish the shared runtime shape needed for a complete product. The critical requirement is that launch-critical workspace and monitor flows behave the same on desktop and web, while deterministic extraction and provider selection are owned below the UI layer.

## References

- `docs/RuntimeAndWebMigrationPlan.md`
- `docs/0007-hybrid-model-runtime-and-web-platform.md`
- `docs/0018-shared-workspace-monitor-contract.md`
- `docs/0021-runtime-and-transport-parity-architecture.md`
- `specs/critical-path/promotion-api-contract.md`
- `specs/critical-path/investigation-engine-integration-contract.md`
- `crates/service/src/analysis.rs`
- `crates/desktop/ui/src/lib/transport/http.ts`
- `crates/desktop/ui/src/lib/transport/tauri.ts`
- `crates/desktop/src/commands.rs`
- `crates/api/src/routes/api/analysis.rs`
- `crates/api/src/routes/api/workspaces.rs`
- `crates/api/src/routes/api/monitor.rs`

## Files to Modify

- `crates/service/src/analysis.rs` and supporting `crates/core/src/content/` modules — complete deterministic extraction-first behavior.
- `crates/desktop/src/commands.rs` and `crates/desktop/src/main.rs` — fill missing adapter coverage for the shared contract.
- `crates/desktop/ui/src/lib/transport/tauri.ts` and `http.ts` — converge on one launch-critical transport contract.
- `crates/api/src/routes/api/*.rs` — ensure canonical backend surface matches the shared contract.
- provider and settings paths that still rely on UI hardcoding.

## Implementation Details

### 1. Deterministic extraction first

Article extraction must not require an LLM runtime for baseline usability.

### 2. Shared transport contract

Desktop and web must return the same contract for:

- workspace detail,
- workspace promotion,
- monitor updates,
- monitor actions,
- article extraction used by launch-critical flows.

### 3. Provider/runtime honesty

The UI selects between hosted, BYOK, local endpoint, and offline modes through a shared provider catalog rather than per-provider UI branching.

## Acceptance Criteria

- [ ] Desktop and HTTP transports support the same launch-critical workspace and monitor flows.
- [ ] Missing desktop command coverage is implemented.
- [ ] Deterministic article extraction works without an installed model runtime.
- [ ] Provider/model behavior is owned by shared backend/core logic, not hardcoded UI branches.
- [ ] Launch-critical contracts are parity-tested across transport paths.

## Dependencies

- Depends on: Block 2
- Blocks: Block 6
