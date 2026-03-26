---
name: rust-validation
description: Validates Rust code by running cargo check, enforces conventions like thiserror for errors, tracing for logging, no unwrap in production code, and async correctness. Use when implementing or reviewing Rust code in crates/.
---

# Rust Validation

Run these commands in order. If any FAIL, stop and report the failure.

```bash
cargo check --workspace 2>&1 | tail -20   # Must pass — no compile errors
```

## Rules

- No `unwrap()` or `expect()` on fallible operations in production code (tests are OK)
- Error types use `thiserror`
- Logging uses `tracing` macros (`info!`, `warn!`, `error!`, `debug!`)
- No hardcoded credentials or connection strings
