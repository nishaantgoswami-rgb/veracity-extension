## Review: Block 2b — PostgreSQL Migration Tracker

### Status: PASS

### Critical Issues (must fix)

None.

### Warnings (should fix)

- [ ] **W1 — `repair` upsert silently ignores `description`/`applied_by` on conflict** (`crates/migrate/src/tracker.rs:167–173`): The `ON CONFLICT DO UPDATE SET` only updates `checksum` and `notes`, not `description` or `applied_by`. This means `repair` cannot fix a wrong `description` in an existing row. This matches the spec exactly, but the semantic is subtle — confirm this is intentional and document the limitation in the doc comment for `repair()`.

- [ ] **W2 — No tests for `Tracker` methods** (`crates/migrate/src/tracker.rs`): Zero `#[cfg(test)]` blocks exist. `migration.rs` from Block 2a has thorough unit tests. At minimum, the `get_applied_by()` helper (with CI env var branch logic) is unit-testable without a live database. The absence of tests is a gap relative to the testing standard set by the rest of the crate.

### Notes (optional improvements)

- **N1** — `pub mod tracker;` in `main.rs:9` is spec-correct but `pub` has no effect in a binary crate. Harmless, and will remain correct when Block 2c/2d reference `crate::tracker::Tracker`.

- **N2** — `duration_ms as i32` cast at `tracker.rs:137` is unchecked. Values above `i32::MAX` (~24.8 days) silently wrap negative. Spec acknowledges this as safe for migrations. Consider adding `debug_assert!(duration_ms <= i32::MAX as u64)` to make the assumption explicit.

- **N3** — `COALESCE(MAX(version), 0)` with non-macro sqlx at `tracker.rs:100–107` relies on runtime type inference. Correct today; if migrated to `query!` macro later, a live DB will be needed at compile time.

### Acceptance Criteria Verification

| Criterion | Status |
|---|---|
| `cargo check -p veracity-migrate` passes | Satisfied — no type errors |
| `Tracker::connect()` establishes connection pool | Correct (`tracker.rs:39–42`) |
| `Tracker::ensure_table()` creates table idempotently | Correct (`tracker.rs:45–68`, DDL matches spec) |
| `Tracker::applied()` returns records ordered by version ASC | Correct (`tracker.rs:71–96`) |
| `Tracker::current_version()` returns 0 when empty | Correct (`tracker.rs:99–108`) |
| `Tracker::record_applied()` inserts with hostname/CI detection | Correct (`tracker.rs:122–143`) |
| `Tracker::remove()` deletes by version | Correct (`tracker.rs:146–153`) |
| `Tracker::repair()` upserts a migration record | Correct (`tracker.rs:156–184`) |
| All public items have doc comments | Satisfied |
