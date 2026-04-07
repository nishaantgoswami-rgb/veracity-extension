# Review: Veracity-kz7g.2.3 — Investigation Engine Integration with Workspace Contract

## Status: PASS

The implementation correctly integrates the investigation engine with the workspace contract per ADR-0019 and the investigation-engine-integration-contract.

---

## Compliance Checklist

### ✅ 1. Engine Gating by Workspace Type (investigate.rs)

All engine control routes are gated by `validate_investigation_workspace()`:
- `start_engine` (line 703-706)
- `pause_engine` (line 774-777)
- `resume_engine` (line 822-825)
- `stop_engine` (line 873-876)
- `stream_engine` (line 921-924)
- `engine_status` (line 978-981)

The `validate_investigation_workspace` function checks that `workspace_type == "investigation"` and returns 403 Forbidden for `research` workspaces. This matches the contract rule: "Engine participation is workspace-type-gated."

### ✅ 2. Recoverable Engine-Start Failures (workspace.rs)

The `promote_workspace` function (line 265-381) correctly implements the recoverable failure model:
- Workspace is created first (line 287-302)
- Engine status is set to "starting" if `auto_start_engine` is true for investigation workspaces (line 293-296)
- Engine start failures do NOT rollback the workspace — they set `engine_status` to "start_failed" and log the error (line 342-357)
- The workspace DTO is returned with the final `engine_status` regardless of engine start outcome

### ✅ 3. Canonical Start Request Contract (investigation_engine.py)

The Python engine's `StartEngineRequest` (line 19-24) accepts the canonical promoted seed context:
- `workspace_id` (required)
- `initial_kg` (optional initial KG seed)
- `initial_model` (optional initial working model seed)
- `context_metadata` (optional, with query, summary_seed, source_refs, artifact_refs, origin_kind, origin_session_id, origin_inquiry_id)

This matches the contract's "Engine input contract" section exactly.

### ✅ 4. V1 Required Endpoints

All V1-required engine endpoints are implemented:
- `POST /investigation/{workspace_id}/start` (line 30)
- `POST /investigation/{workspace_id}/pause` (line 59)
- `POST /investigation/{workspace_id}/resume` (line 68)
- `POST /investigation/{workspace_id}/stop` (line 77)
- `GET /investigation/{workspace_id}/stream` (line 85)
- `GET /investigation/{workspace_id}/status` (line 93)

### ✅ 5. Workspace DTOs Surface Engine Status (types.rs)

The `Workspace` DTO (line 662-679) includes `engine_status: Option<String>` with documented values: "active", "paused", "starting", "stopped", "start_failed", or "unavailable" for investigation workspaces, and `None` for research workspaces.

The `InvestigationEngineStatus` enum (line 571-617) and `InvestigationEngineStatusDetail` struct (line 622-633) provide richer typed status information for later workspace detail projection.

### ✅ 6. No Raw Cognee Internals Exposed

The engine status endpoint returns only projectable fields (status, cycle_count, knowledge_graph stats, working_model summary) — not raw Cognee internals.

### ✅ 7. Engine Not Mandatory for Research Workspaces

The promotion handler in `workspaces.rs` (line 189-194) explicitly rejects `engine.auto_start` for research workspaces.

---

## Validation Results

| Check | Status |
|-------|--------|
| Workspace type gate on all engine routes | ✅ |
| Recoverable engine failures (no rollback) | ✅ |
| Canonical start request contract | ✅ |
| V1 required endpoints present | ✅ |
| Engine status in Workspace DTO | ✅ |
| No raw Cognee internals exposed | ✅ |
| Engine optional for research workspaces | ✅ |
| Uses `tracing` for logging | ✅ |
| Uses `thiserror` for errors | ✅ |
| No hardcoded credentials | ✅ |

---

## Minor Observations (No Changes Required)

1. **Decoupled engine start**: The `attempt_engine_start` function in `workspace.rs` (line 386-397) returns `Ok(false)` to indicate the API layer should make the HTTP call to the Python engine. This is a reasonable separation of concerns — the service layer manages workspace state while the API layer handles HTTP communication with the engine.

2. **Rust unwrap/expect usage**: The production code in the reviewed files uses safe patterns (`unwrap_or`, `unwrap_or_default`) rather than dangerous `unwrap()` or `expect()` on fallible operations.

---

## Summary

The implementation fully satisfies the integration contract. All workspace-type gates are in place, engine-start failures are properly handled as recoverable post-create failures, and the canonical request/response contracts are followed. No changes are required.
