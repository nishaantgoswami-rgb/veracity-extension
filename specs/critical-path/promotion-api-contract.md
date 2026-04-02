# Promotion API Contract

## Overview

Define the canonical contract for promoting temporary or ad hoc work into a durable workspace. This spec is a prerequisite for Block 2 because promotion is the transition that binds Workbench, Workspace, evidence persistence, and engine activation together.

## References

- `docs/0017-workspace-promotion-contract.md`
- `docs/0019-workspace-behavioral-types-and-engine-activation.md`
- `docs/0020-canonical-workspace-data-model-and-evidence-contract.md`
- `docs/0021-runtime-and-transport-parity-architecture.md`
- `specs/critical-path/block-2-promotion-and-workspace.md`
- `crates/api/src/routes/api/workspaces.rs`
- `crates/desktop/src/commands.rs`

## Scope

- HTTP promotion endpoint
- canonical request and response schema
- Tauri command signature
- promotion error semantics
- persistence expectations for research vs investigation workspaces

## Canonical Operation

### HTTP endpoint

- Method: `POST`
- Path: `/api/workspaces/promote`

### Request shape

```json
{
  "workspace_type": "research",
  "template": "dossier",
  "title": "What happened around X?",
  "description": "Optional user-provided framing",
  "origin": {
    "kind": "workbench",
    "session_id": "wb_123",
    "inquiry_id": "inq_456",
    "source": "user-promotion"
  },
  "seed": {
    "query": "What happened around X?",
    "summary_seed": "Initial user-visible summary if available",
    "notes": [
      {
        "content": "User note or promoted finding"
      }
    ],
    "sources": [
      {
        "url": "https://example.com/report",
        "title": "Optional title"
      }
    ],
    "artifacts": [
      {
        "artifact_type": "link",
        "label": "Report",
        "payload": {
          "url": "https://example.com/report"
        }
      }
    ]
  },
  "monitoring": {
    "enabled": false
  },
  "engine": {
    "auto_start": false,
    "initial_kg": null,
    "initial_model": null
  }
}
```

## Required request semantics

- `workspace_type` is required and must be one of `research` or `investigation`.
- `template` is optional but persisted if provided.
- `origin` preserves the source of promotion for re-entry and auditability.
- `seed` may include query, promoted notes/findings, sources, and artifacts.
- `engine.auto_start` is valid only for `investigation` workspaces.

## Response shape

```json
{
  "workspace": {
    "id": "ws_123",
    "workspace_type": "investigation",
    "template": "casefile",
    "name": "What happened around X?",
    "status": "active",
    "monitoring_enabled": true,
    "engine_status": "active",
    "last_reviewed_at": null,
    "created_at": "2026-04-02T12:00:00Z",
    "updated_at": "2026-04-02T12:00:00Z"
  },
  "detail": {
    "summary": {},
    "analysis": {},
    "sources": [],
    "evidence": []
  },
  "promotion_result": {
    "seeded_sources": 3,
    "seeded_artifacts": 2,
    "seeded_notes": 1,
    "engine_started": true
  }
}
```

## Tauri adapter contract

Desktop must expose a command equivalent to the HTTP contract rather than a thinner local-only create call.

Suggested command:

- `promote_to_workspace(payload)`

The payload and result shape should mirror the HTTP contract closely enough that the shared frontend transport can normalize both paths to one TypeScript type.

## Error cases

At minimum:

- invalid `workspace_type`
- invalid `engine.auto_start` for `research`
- malformed or unsupported artifact payload
- inaccessible source URL when eager validation is enabled
- failed engine start after workspace creation

## Failure policy

- workspace creation and engine start are separate steps,
- if workspace creation succeeds but engine start fails, return a successful workspace result with `engine_started: false` and a recoverable engine error field,
- promotion must not roll back a successfully created workspace purely because engine start failed.

## Acceptance Criteria

- [ ] HTTP promotion contract is explicit and implementation-ready.
- [ ] Desktop/Tauri adapter shape is explicit.
- [ ] Contract carries `workspace_type`, template, origin, and seed data.
- [ ] Contract supports `investigation` engine activation without requiring it for `research`.
- [ ] Error semantics preserve durable workspace creation when post-create operations fail.
