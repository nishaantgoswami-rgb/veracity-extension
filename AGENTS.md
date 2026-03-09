# AGENTS.md - Veracity Project

Guidelines for AI coding agents working in this repository.

## Project Overview

**Veracity** is an AI-native investigative workspace for evidence-based knowledge work.

- **Stack:** Tauri v2 + Rust + SQLite + Svelte + Local/Hosted LLMs → Web SaaS + Desktop
- **Target:** Linux Desktop (current), then Web (`veracity.life`), Windows/macOS, Mobile
- **Source of Truth:** Read these docs first (in order):
  1. `docs/ProductNorthStar.md` — product vision and principles
  2. `docs/RuntimeAndWebMigrationPlan.md` — technical migration plan (active)
  3. `docs/ProductConceptModel.md` — concepts and data model
  4. `docs/ProductUserJourney.md` — user flows
- **Architecture Decisions:** `docs/000X-*.md` (ADRs)
- **Legacy docs:** Older BRD/product docs are historical only unless explicitly refreshed

---

## Build / Lint / Test Commands

### Rust (workspace root)

```bash
cargo build                              # Build all crates
cargo test                               # Run all tests
cargo test test_name                     # Single test by name
cargo test test_name -- --nocapture      # Single test with stdout
cargo test -p veracity-core              # Tests in specific crate
cargo clippy -- -D warnings              # Linting (fail on warnings)
cargo fmt                                # Format code
cargo fmt --check                        # CI format check
```

### Tauri Desktop (run from crates/desktop)

```bash
cd crates/desktop
cargo tauri dev                          # Development mode
cargo tauri build                        # Production build
```

### Frontend (crates/desktop/ui/)

```bash
cd crates/desktop/ui
bun install                              # Install dependencies
bun run dev                              # Dev server
bun run build                            # Production build
bun run check                            # Type check
```

---

## Code Style Guidelines

### Rust

**Naming:**
- Modules: `snake_case` (e.g., `primary_source_hunter.rs`)
- Types/Structs/Enums: `PascalCase` (e.g., `EvidenceChain`)
- Functions: `snake_case` (e.g., `fetch_article()`)
- Constants: `SCREAMING_SNAKE_CASE`
- Crate names: kebab-case (`veracity-core`)

**Imports (order with blank lines between groups):**
```rust
use std::collections::HashMap;           // 1. std library

use anyhow::{Context, Result};           // 2. External crates
use serde::{Deserialize, Serialize};

use crate::storage::ClaimRecord;         // 3. Internal crates
```

**Error Handling:**
```rust
// Application code: anyhow with context
use anyhow::{Context, Result};
fn process(url: &str) -> Result<Article> {
    fetch_url(url).context("Failed to fetch URL")?
}

// Library code: thiserror for custom types
#[derive(thiserror::Error, Debug)]
pub enum IngestionError {
    #[error("Invalid RSS feed: {0}")]
    InvalidFeed(String),
}
```

**Async:** Use `tokio` runtime, prefer `async fn`, use `tokio::spawn` for concurrency.

### TypeScript/Svelte

- Prettier defaults, 2-space indent, single quotes, semicolons required
- Components: `PascalCase.svelte`
- Functions/variables: `camelCase`
- Types: `PascalCase`

---

## Project Structure

```
veracity/
├── Cargo.toml              # Workspace manifest
├── docs/
│   ├── ProductNorthStar.md         # Product vision (source of truth)
│   ├── RuntimeAndWebMigrationPlan.md  # Active technical migration plan
│   ├── ProductConceptModel.md      # Concepts and data model
│   └── 000X-*.md                   # ADRs
├── crates/
│   ├── core/               # veracity-core (storage traits, LLM layer, ingestion)
│   │   └── src/            # storage/, llm/, ingestion/, analysis/
│   ├── service/            # veracity-service (shared business logic, platform-agnostic)
│   │   └── src/            # feed.rs, article.rs, research.rs, settings.rs, etc.
│   ├── desktop/            # Tauri v2 desktop app
│   │   ├── src/            # commands.rs (thin wrappers), main.rs, state.rs
│   │   ├── ui/             # Svelte frontend
│   │   └── tauri.conf.json
│   └── api/                # Axum REST API server (for web platform)
│       └── src/            # main.rs, auth.rs, routes/
└── extension/              # Browser extension
```

---

## Key Dependencies

**Rust:** `tokio`, `serde`, `sqlx`, `feed-rs`, `reqwest`, `scraper`, `tauri` v2, `anyhow`/`thiserror`, `axum`

**Frontend:** Svelte 5, TypeScript, Vite, Bun

---

## Task Tracking

**Use Beads (`bd`) for all task management. Do NOT use TodoWrite.**

```bash
bd ready                              # Show work with no active blockers
bd list --status=open                 # All open issues
bd show <id>                          # View issue details
bd create --title="..." --description="Why/what" --type=task --priority=2
bd update <id> --status=in_progress   # Claim work
bd close <id>                         # Mark complete
bd close <id> --reason="explanation"  # Close with reason
bd dep add <issue> <depends-on>       # Add dependency
```

---

## Critical Rules for Agents

1. **Read Source of Truth First:** `docs/ProductNorthStar.md` and `docs/RuntimeAndWebMigrationPlan.md` before any implementation
2. **Check ADRs:** Architecture decisions in `docs/000X-*.md`
3. **Use `bd` for Tasks:** Never use TodoWrite; always use Beads CLI
4. **Service Layer:** Shared logic lives in `crates/service/`. Desktop `commands.rs` contains only thin wrappers.
5. **Privacy Critical:** No telemetry/data collection without explicit user consent
6. **Error Context:** Always use `.context()` with anyhow for meaningful errors
7. **Async I/O:** Use async/await for all I/O operations
8. **Run Quality Gates:** Always run `cargo fmt && cargo clippy` before committing

---

## Common Tasks

**New service function:**
1. Add to the appropriate module in `crates/service/src/`
2. Add a thin wrapper in `crates/desktop/src/commands.rs`
3. Register in `main.rs` if it's a new Tauri command

**New REST endpoint (API server):**
1. Add route handler in `crates/api/src/routes/`
2. Call the corresponding service function from `crates/service/`
3. Register route in `crates/api/src/main.rs`

**New core storage type:**
1. Define in `crates/core/src/storage/types.rs`
2. Add trait methods to `crates/core/src/storage/traits.rs`
3. Implement in SQLite adapter under `crates/core/src/storage/sqlite/`

---

## Landing the Plane (Session Completion)

**MANDATORY - Work is NOT complete until `git push` succeeds.**

1. **File issues for remaining work** - Use `bd create` with full context
2. **Run quality gates:** `cargo fmt && cargo clippy && cargo test`
3. **Update issue status:** Close finished work with `bd close`
4. **Push to remote:**
   ```bash
   git pull --rebase
   git add . && git commit -m "description"
   git push
   git status  # MUST show "up to date with origin"
   ```
5. **Verify** - All changes committed AND pushed
6. **Hand off** - Provide context for next session

**NEVER stop before pushing - that leaves work stranded locally.**

<!-- BEGIN BEADS INTEGRATION -->
## Issue Tracking with bd (beads)

**IMPORTANT**: This project uses **bd (beads)** for ALL issue tracking. Do NOT use markdown TODOs, task lists, or other tracking methods.

### Why bd?

- Dependency-aware: Track blockers and relationships between issues
- Git-friendly: Dolt-powered version control with native sync
- Agent-optimized: JSON output, ready work detection, discovered-from links
- Prevents duplicate tracking systems and confusion

### Quick Start

**Check for ready work:**

```bash
bd ready
```

**Create new issues:**

```bash
bd create --title="Issue title" --description="Why/what/how" --type=task --priority=2
```

**Claim and update:**

```bash
bd update <id> --status=in_progress
bd update <id> --priority=1
```

**Complete work:**

```bash
bd close <id> --reason="Completed"
```

### Issue Types

- `bug` - Something broken
- `feature` - New functionality
- `task` - Work item (tests, docs, refactoring)
- `epic` - Large feature with subtasks
- `chore` - Maintenance (dependencies, tooling)

### Priorities

- `0` - Critical (security, data loss, broken builds)
- `1` - High (major features, important bugs)
- `2` - Medium (default, nice-to-have)
- `3` - Low (polish, optimization)
- `4` - Backlog (future ideas)

### Workflow for AI Agents

1. **Check ready work**: `bd ready` shows unblocked issues
2. **Claim your task**: `bd update <id> --status=in_progress`
3. **Work on it**: Implement, test, document
4. **Discover new work?** Create linked issue immediately
5. **Complete**: `bd close <id> --reason="Done"`

### Auto-Sync

bd automatically syncs via Dolt:

- Each write auto-commits to Dolt history
- Use `bd dolt push`/`bd dolt pull` for remote sync
- No manual export/import needed

### Important Rules

- ✅ Use bd for ALL task tracking
- ✅ Link discovered work with dependencies
- ✅ Check `bd ready` before asking "what should I work on?"
- ❌ Do NOT create markdown TODO lists
- ❌ Do NOT use TodoWrite
- ❌ Do NOT duplicate tracking systems

<!-- END BEADS INTEGRATION -->
