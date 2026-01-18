# AGENTS.md - Veracity Project

Guidelines for AI coding agents working in this repository.

## Project Overview

**Veracity** is an AI-powered forensic news analysis platform (pre-implementation phase).

- **Stack:** Tauri v2 + Rust + SQLite + Svelte + Local LLMs (Ollama)
- **Target:** Linux Desktop first, then Windows/macOS, Web, Mobile
- **Source of Truth:** `docs/VeracityBRD.md` - READ THIS FIRST
- **Architecture Decisions:** `docs/000X-*.md` (ADRs)

---

## Build / Lint / Test Commands

### Rust

```bash
cargo build                              # Build all crates
cargo test                               # Run all tests
cargo test test_name                     # Single test by name
cargo test test_name -- --nocapture      # With stdout
cargo test -p veracity-core              # Tests in specific crate
cargo clippy -- -D warnings              # Linting
cargo fmt                                # Format code
cargo fmt --check                        # CI format check
```

### Tauri Desktop

```bash
cargo tauri dev                          # Development mode
cargo tauri build                        # Production build
```

### Frontend (Svelte - crates/desktop/ui/)

```bash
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
├── Cargo.toml                 # Workspace manifest
├── docs/
│   ├── VeracityBRD.md         # Requirements spec
│   └── 000X-*.md              # ADRs
├── extension/                 # Browser extension (PUBLIC on GitHub)
│   ├── src/content/           # Content scripts
│   ├── src/popup/             # Extension popup
│   ├── src/background/        # Service worker
│   └── LICENSE                # Source-available license
├── api/                       # Cloudflare Worker API (PRIVATE)
└── crates/
    ├── core/                  # Shared Rust library (Truth Engine)
    │   └── src/
    │       ├── lib.rs
    │       ├── ingestion.rs   # RSS, web scraping
    │       ├── processor.rs   # De-fluffing, fallacy detection
    │       ├── hunter.rs      # Primary source tracking
    │       ├── storage.rs     # SQLite models
    │       └── narrative.rs   # Clustering & analysis
    ├── desktop/               # Tauri v2 app
    ├── server/                # Future Axum API
    └── frontend/              # Svelte UI
```

---

## Key Dependencies

**Rust:** `tokio`, `serde`, `sqlx`/`rusqlite`, `feed-rs`, `reqwest`, `scraper`, `ollama-rs`, `tauri` v2, `anyhow`/`thiserror`

**Frontend:** Svelte 5, TypeScript, Vite

---

## Database

Local-first SQLite. Key tables: `claims`, `evidence_chain`, `narratives`, `community_notes`, `subscriptions`. Schema in BRD Section 4.7.

---

## Git Workflow

- Branches: `feature/desc`, `fix/desc`, `docs/desc`
- Commits: Conventional format (`feat:`, `fix:`, `docs:`)
- Always run `cargo fmt && cargo clippy` before committing

### Remotes

This repo has two remotes:

| Remote | URL | Content |
|--------|-----|---------|
| `origin` | code.mahakalp.dev (private) | Full repo - all code |
| `github` | github.com/nishaantgoswami-rgb/veracity-extension | Extension only (public, source-available) |

### Publishing Extension to GitHub

The `extension/` folder is published to GitHub for transparency (clean, no history).

```bash
# After making changes to extension/
git push origin main                              # Push everything to private

# Sync to GitHub (fresh commit, no history):
rm -rf /tmp/veracity-extension
cp -r extension /tmp/veracity-extension
cd /tmp/veracity-extension && rm -rf dist node_modules .git
git init -b main && git add -A
git commit -m "Update: brief description of changes"
git remote add origin git@github.com:nishaantgoswami-rgb/veracity-extension.git
git push --force origin main
```

**IMPORTANT:**
- Only `extension/` folder is public - everything else stays private
- The extension is **source-available**, NOT open source (see `extension/LICENSE`)
- Always push to `origin` first, then sync to `github`
- GitHub repo has NO commit history (intentional - prevents leaking sensitive info)
- Never commit secrets/API keys to `extension/` folder

---

## Task Tracking

**Use Beads (`bd`) for all task management. Do NOT use TodoWrite.**

```bash
bd list                                  # List all tasks
bd add "Task description"                # Create new task
bd start <id>                            # Start working on task
bd done <id>                             # Mark task complete
bd show <id>                             # View task details
```

When starting work: `bd start <id>` immediately.
When discovering new work: `bd add "description"` with context.
When finishing: `bd done <id>` before moving on.

---

## Critical Rules for Agents

1. **Read BRD First:** `docs/VeracityBRD.md` before any implementation
2. **Check ADRs:** Architecture decisions in `docs/000X-*.md`
3. **Use `bd` for Tasks:** Never use TodoWrite; always use Beads CLI
4. **Local-First:** All processing local. No cloud dependencies for core features
5. **Privacy Critical:** No telemetry/data collection without explicit user consent
6. **Error Context:** Always use `.context()` with anyhow for meaningful errors
7. **Async I/O:** Use async/await for all I/O operations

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
- Use `ollama-rs` crate
- Default models: Qwen2.5-Coder-7B or Llama 3.2-3B
- All LLM calls must have timeout handling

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
