# AGENTS.md - Veracity Project

Guidelines for AI coding agents working in this repository.

## Project Overview

**Veracity** is an AI-native investigative workspace for evidence-based knowledge work.

- **Stack:** Tauri v2 + Rust + SQLite + Svelte + Local LLMs (Ollama)
- **Target:** Linux Desktop first, then Windows/macOS, Web, Mobile
- **Source of Truth:** `docs/ProductNorthStar.md`, `docs/ProductConceptModel.md`, and `docs/ProductUserJourney.md` - READ THESE FIRST
- **Architecture Decisions:** `docs/000X-*.md` (ADRs)
- **Legacy product docs:** Existing older product/BRD docs are historical only unless explicitly refreshed to align with the new source-of-truth set above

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
│   ├── VeracityBRD.md      # Requirements spec
│   └── 000X-*.md           # ADRs
├── crates/
│   ├── core/               # veracity-core (Truth Engine)
│   │   └── src/            # ingestion, processor, hunter, storage, narrative
│   ├── desktop/            # Tauri v2 app (run from here)
│   │   ├── src/            # commands.rs, main.rs, state.rs
│   │   ├── ui/             # Svelte frontend
│   │   └── tauri.conf.json
│   └── server/             # Future Axum API
├── extension/              # Browser extension (public on GitHub)
└── api/                   # Cloudflare Worker API
```

---

## Key Dependencies

**Rust:** `tokio`, `serde`, `sqlx`/`rusqlite`, `feed-rs`, `reqwest`, `scraper`, `ollama-rs`, `tauri` v2, `anyhow`/`thiserror`

**Frontend:** Svelte 5, TypeScript, Vite, Bun

---

## Task Tracking

**Use Beads (`bd`) for all task management. Do NOT use TodoWrite.**

```bash
bd list                    # List all tasks
bd add "Task description" # Create new task
bd start <id>              # Start working on task
bd done <id>               # Mark task complete
bd show <id>               # View task details
```

---

## Critical Rules for Agents

1. **Read BRD First:** `docs/VeracityBRD.md` before any implementation
2. **Check ADRs:** Architecture decisions in `docs/000X-*.md`
3. **Use `bd` for Tasks:** Never use TodoWrite; always use Beads CLI
4. **Local-First:** All processing local. No cloud dependencies for core features
5. **Privacy Critical:** No telemetry/data collection without explicit user consent
6. **Error Context:** Always use `.context()` with anyhow for meaningful errors
7. **Async I/O:** Use async/await for all I/O operations
8. **Run Quality Gates:** Always run `cargo fmt && cargo clippy` before committing

---

## Common Tasks

**New Rust module:**
1. Create `crates/core/src/module_name.rs`
2. Add `pub mod module_name;` to `lib.rs`
3. Write tests under `#[cfg(test)]`

**New Tauri command:**
1. Define in `crates/desktop/src/commands.rs`
2. Register in `main.rs` with `.invoke_handler()`
3. Call from frontend: `invoke('command_name', { args })`

**LLM Integration:**
- Use `ollama-rs` crate with timeout handling
- Default models: Qwen2.5-Coder-7B or Llama 3.2-3B

---

## Landing the Plane (Session Completion)

**MANDATORY - Work is NOT complete until `git push` succeeds.**

1. **File tasks for remaining work** - Use `bd add` with context
2. **Run quality gates:** `cargo fmt && cargo clippy && cargo test`
3. **Update task status:** Close finished work with `bd done`
4. **Push to remote:**
   ```bash
   git pull --rebase
   bd export -o .beads/issues.jsonl
   git add . && git commit -m "description"
   git push
   git status  # MUST show "up to date with origin"
   ```
5. **Clean up** - Clear stashes, prune remote branches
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
bd ready --json
```

**Create new issues:**

```bash
bd create "Issue title" --description="Detailed context" -t bug|feature|task -p 0-4 --json
bd create "Issue title" --description="What this issue is about" -p 1 --deps discovered-from:bd-123 --json
```

**Claim and update:**

```bash
bd update <id> --claim --json
bd update bd-42 --priority 1 --json
```

**Complete work:**

```bash
bd close bd-42 --reason "Completed" --json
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
2. **Claim your task atomically**: `bd update <id> --claim`
3. **Work on it**: Implement, test, document
4. **Discover new work?** Create linked issue:
   - `bd create "Found bug" --description="Details about what was found" -p 1 --deps discovered-from:<parent-id>`
5. **Complete**: `bd close <id> --reason "Done"`

### Auto-Sync

bd automatically syncs via Dolt:

- Each write auto-commits to Dolt history
- Use `bd dolt push`/`bd dolt pull` for remote sync
- No manual export/import needed!

### Important Rules

- ✅ Use bd for ALL task tracking
- ✅ Always use `--json` flag for programmatic use
- ✅ Link discovered work with `discovered-from` dependencies
- ✅ Check `bd ready` before asking "what should I work on?"
- ❌ Do NOT create markdown TODO lists
- ❌ Do NOT use external issue trackers
- ❌ Do NOT duplicate tracking systems

For more details, see README.md and docs/QUICKSTART.md.

## Landing the Plane (Session Completion)

**When ending a work session**, you MUST complete ALL steps below. Work is NOT complete until `git push` succeeds.

**MANDATORY WORKFLOW:**

1. **File issues for remaining work** - Create issues for anything that needs follow-up
2. **Run quality gates** (if code changed) - Tests, linters, builds
3. **Update issue status** - Close finished work, update in-progress items
4. **PUSH TO REMOTE** - This is MANDATORY:
   ```bash
   git pull --rebase
   bd sync
   git push
   git status  # MUST show "up to date with origin"
   ```
5. **Clean up** - Clear stashes, prune remote branches
6. **Verify** - All changes committed AND pushed
7. **Hand off** - Provide context for next session

**CRITICAL RULES:**
- Work is NOT complete until `git push` succeeds
- NEVER stop before pushing - that leaves work stranded locally
- NEVER say "ready to push when you are" - YOU must push
- If push fails, resolve and retry until it succeeds

<!-- END BEADS INTEGRATION -->
