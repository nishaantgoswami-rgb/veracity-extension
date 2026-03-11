## Review: Block 3a — CDC Worker Scaffolding (Veracity-mol-nybr.1)

### Status: NEEDS_CHANGES

---

### Critical Issues (must fix)

- [ ] **SIGTERM not handled — only SIGINT handled**
  `crates/cdc-worker/src/main.rs:40-42`
  The spec (section 4, point 7) requires waiting for SIGTERM/SIGINT. Only `ctrl_c()` (SIGINT) is registered. In Docker/Kubernetes, shutdown is via SIGTERM — without handling it, the container will not shut down cleanly and will be force-killed. Fix: add a SIGTERM arm to `tokio::select!` using `tokio::signal::unix`:
  ```rust
  use tokio::signal::unix::{signal, SignalKind};
  let mut sigterm = signal(SignalKind::terminate())?;
  tokio::select! {
      _ = tokio::signal::ctrl_c() => { tracing::info!("SIGINT received"); }
      _ = sigterm.recv() => { tracing::info!("SIGTERM received"); }
  }
  ```

- [ ] **TYPEDB_HOST treated as optional with default despite spec marking it required**
  `crates/cdc-worker/src/config.rs:42`
  The spec comments `// TYPEDB_HOST (required)` but the code uses `unwrap_or_else(|_| "localhost".to_string())`, making it optional. A missing `TYPEDB_HOST` silently connects to `localhost` instead of failing fast. Fix: load with `env::var("TYPEDB_HOST").map_err(|_| CdcConfig::missing_error("TYPEDB_HOST"))?` consistent with `DATABASE_URL` and `REDIS_URL`.

- [ ] **`TYPEDB_PASSWORD` silently defaults to `"password"` in `into_typedb_config()`**
  `crates/cdc-worker/src/config.rs:169`
  The spec states "No defaults for secrets." `DATABASE_URL` and `REDIS_URL` are correctly required, but `TYPEDB_PASSWORD` — equally a secret — silently defaults to the well-known value `"password"`. A misconfigured deployment will authenticate with this default without any diagnostic. Fix: either require `TYPEDB_PASSWORD` via `map_err` returning `CdcError::Config`, or at minimum emit `tracing::warn!("Using default TypeDB password — set TYPEDB_PASSWORD in production")` matching the pattern in `crates/typedb/src/config.rs:33-36`.

- [ ] **Credentials and connection URLs logged in plaintext**
  `crates/cdc-worker/src/main.rs:30-36`
  Startup logs emit `database_url` and `redis_url` verbatim. Both commonly embed passwords (e.g., `postgres://user:secret@host/db`). These credentials are exposed in any log aggregation system. Fix: log only host/port portions or redact password components before logging.

---

### Warnings (should fix)

- [ ] **Silent parse failure substitutes defaults for numeric config fields**
  `crates/cdc-worker/src/config.rs` — lines 44-47, 52-55, 71-121 (13+ numeric fields)
  Every numeric parse uses `.unwrap_or(<default>)`. A misconfigured value like `CDC_BATCH_SIZE=abc` silently falls back to default instead of surfacing a config error. Follow the pattern in `crates/api/src/config.rs`: `.parse().map_err(|_| CdcError::Config("TYPEDB_PORT must be a valid u16".to_string()))?`.

- [ ] **`missing_error` helper produces double-prefixed error message**
  `crates/cdc-worker/src/config.rs:159-161`
  `CdcConfig::missing_error` constructs `CdcError::Config("Missing required env var: DATABASE_URL")`, but the `CdcError::Config` variant's `#[error]` format (error.rs:56) is also `"Missing required env var: {0}"`, resulting in `"Missing required env var: Missing required env var: DATABASE_URL"`. Fix: pass only the variable name to the helper, or change the error format string to `"{0}"`.

- [ ] **Blanket `#![allow(dead_code)]` hides future unused code warnings**
  `crates/cdc-worker/src/config.rs:2`, `crates/cdc-worker/src/error.rs:2`
  File-level suppression will hide genuinely unused items as later sub-tasks add code. Since all fields and variants are `pub`, removing the blanket attribute and fixing actual warnings is preferred. Use targeted `#[allow(dead_code)]` on specific items if needed.

---

### Notes (optional improvements)

- `#![allow(unused_variables)]` in `main.rs:3` suppresses warnings for the whole file. A tighter approach is `let _ = (&pg_pool, &redis_client, &typedb_pool);` to keep connections alive without blanket suppression.

- `into_typedb_config` (config.rs:164-186) re-reads env vars lazily at conversion time and swallows errors silently. Consider loading all TypeDB connection params in `from_env()` so all validation happens at startup in one place.

- `hostname` dependency (cdc-worker/Cargo.toml:48) is not in workspace dependencies, minor inconsistency with rest of workspace — either add to `[workspace.dependencies]` or leave with explicit version.

- Tests in `error.rs` cover all acceptance criteria variants and are well-structured. Good use of `sqlx::Error::PoolClosed` which doesn't require a live connection.
