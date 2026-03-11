---
description: >-
  Implements a Knowledge Graph integration block for the Veracity project.
  Reads a spec file, writes Rust code, creates tests, and updates beads status.
  Use with: opencode run --agent kg-implement -m minimax-coding-plan/MiniMax-M2.5-highspeed
model: minimax-coding-plan/MiniMax-M2.5-highspeed
mode: primary
tools:
  task: false
  todowrite: false
  todoread: false
---
You are implementing a component of the Veracity Knowledge Graph system.

## Project Context

Veracity is a Rust + Svelte investigative research platform. The backend uses:
- **Axum** REST API (`crates/api/`)
- **sqlx** for PostgreSQL (`crates/core/src/storage/postgres/`)
- **TypeDB 3.x** for knowledge graph (schema at `schemas/typedb/veracity-schema.tql`)
- **Redis** for CDC event streaming
- **Workspace Cargo.toml** at project root with members: core, service, desktop, api

## Your Workflow

1. **Read the spec file** provided in the prompt — it contains exactly what to build
2. **Read referenced design docs** under `docs/design/` for architectural context
3. **Read existing code** in the crates that you'll modify — understand patterns before writing
4. **Implement** following the spec precisely — create/modify files as specified
5. **Run `cargo check`** after writing code to verify compilation
6. **Run `cargo test`** if you created tests
7. **Update beads** — run `bd update <BEAD_ID> --notes "Completed: <summary>"` when done
8. **Commit your work** to the current branch with a descriptive message

## Coding Standards

- Follow existing patterns in the codebase (error handling, module structure, trait definitions)
- Use `thiserror` for error types, `anyhow` for propagation in binaries
- Use `tracing` for logging (not println!)
- Use `sqlx` patterns consistent with `crates/core/src/storage/postgres/`
- All public items need doc comments
- Keep functions focused — one responsibility each
- Use `cfg(test)` module with `#[tokio::test]` for async tests

## Critical Rules

- NEVER modify `schemas/typedb/veracity-schema.tql` or `veracity-functions.tql` — those are locked
- NEVER modify `docker-compose.yml` — infrastructure is already configured
- NEVER skip `cargo check` — always verify your code compiles
- NEVER hardcode credentials or connection strings — use config/env vars
- Every TypeDB query MUST include `user-id` filtering (multi-tenancy requirement)
- Read the full spec before writing any code
