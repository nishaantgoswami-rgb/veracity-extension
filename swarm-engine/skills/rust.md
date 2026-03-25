### Rust Validation

Run these commands in order. If any FAIL, stop and report the failure.

```bash
cargo check --workspace        # Must pass — no compile errors
cargo test --workspace         # Must pass — no test failures
```

Rules:
- No `unwrap()` or `expect()` on fallible operations in production code (tests are OK)
- Error types use `thiserror`
- Logging uses `tracing` macros (`info!`, `warn!`, `error!`, `debug!`)
- No hardcoded credentials or connection strings
- Async correctness: no blocking calls in async context, proper `.await`
- If adding a database column: create a migration AND update ALL SELECT queries that map to the struct
