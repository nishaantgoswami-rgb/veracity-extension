## Review: Block 1 — TypeDB Client Foundation
### Status: NEEDS_CHANGES

---

### Critical Issues (must fix)

- [ ] **`$user isa user` entity does not exist in schema — QueryBuilder redesign needed** — `query.rs:108-136`

  There is NO `entity user` in `schemas/typedb/veracity-schema.tql`. The `user-id` attribute is owned directly by entities like `claim`, `workspace`, `evidence-entity`, etc. The pattern `$user isa user, has user-id $uid` will FAIL at runtime.

  **REQUIRED FIX**: Change the QueryBuilder's approach. Instead of injecting a fake `$user isa user` match, the builder should:

  1. **Bind the `$uid` variable** to the user's ID value: add `$uid == "<user_id>";` to the match clause
  2. **Require callers to include `has user-id $uid`** on the appropriate entity variable in their patterns
  3. The security guarantee becomes: every `ScopedQuery` has `$uid` bound to a specific user ID

  Example of what the caller writes:
  ```rust
  let builder = QueryBuilder::for_user("user-123");
  // Caller includes "has user-id $uid" on the entity they're querying
  let query = builder.match_query("$claim isa claim, has user-id $uid, has claim-text $text;");
  // Builder adds: $uid == "user-123";
  ```

  The resulting TypeQL:
  ```typeql
  match
  $claim isa claim, has user-id $uid, has claim-text $text;
  $uid == "user-123";
  ```

  **Changes needed:**
  - Remove `has_user_filter()`, `convert_to_match_insert()`, and `add_user_filter_to_match()` entirely
  - Replace with `inject_uid_binding()` that appends `$uid == "<user_id>";` to the query
  - The `has_user_filter` check becomes: verify pattern contains `$uid` (the variable, not the value)
  - For insert queries: `match $uid == "<user_id>"; insert <pattern>;`
  - Update ALL tests to use the new pattern
  - Update the `ScopedQuery::to_typeql()` to reflect the new structure

- [ ] **`execute_schema` callable on write transactions — bypasses ScopedQuery scoping** — `transaction.rs:79-86`: `execute_schema` accepts raw `SchemaQuery` and is publicly callable on write transactions. Add guard: `if !self.is_schema { return Err(TypeDbError::Transaction("execute_schema requires a schema transaction".into())) }`.

- [ ] **`typedb-driver` not added to workspace `[dependencies]`** — root `Cargo.toml`: Spec requires adding `typedb-driver = "3.8.1"` to workspace dependencies. It is only in `crates/typedb/Cargo.toml` as a crate-local dep.

- [ ] **`veracity-typedb` not added to `crates/api/Cargo.toml`** — Spec requires this dependency.

- [ ] **`unwrap()` on `Regex::new` in hot path** — `query.rs:101`: Use `std::sync::LazyLock` to compile the regex once:
  ```rust
  use std::sync::LazyLock;
  static USER_FILTER_RE: LazyLock<regex::Regex> = LazyLock::new(|| {
      regex::Regex::new(r#"..."#).expect("valid regex")
  });
  ```

---

### Warnings (should fix)

- [ ] **`execute_one` returns the last row, not the first** — `transaction.rs:70-72`: `result.rows.pop()` removes the _last_ element. Change to `result.rows.into_iter().next()`.

- [ ] **`rollback` should consume `self`** — `transaction.rs:100`: Spec defines `rollback(self) -> Result<()>`. Match `commit` which correctly takes `self`.

- [ ] **Hardcoded default password** — `config.rs:26`: `TYPEDB_PASSWORD` falls back to `"password"`. At minimum emit `tracing::warn!("Using default TypeDB password")` when the fallback fires.

- [ ] **No doc comments on public items** — All `src/` files: Spec acceptance criterion requires "Doc comments on all public items". Add `///` comments.

- [ ] **`futures` and `regex` not workspace-managed** — `crates/typedb/Cargo.toml`: Lift to workspace deps per project convention.

---

### API Quick Reference

Read `docs/reference/typedb-driver-3.8.1-api.md` BEFORE making changes.

| WRONG | CORRECT |
|-------|---------|
| `TypeDB` | `TypeDBDriver` |
| `TypeDB::new(addr, Some(creds))` | `TypeDBDriver::new(addr, creds, driver_options)` |
| `DriverOptions::default()` | `DriverOptions::new(false, None)?` |
| `db.exists()` | `driver.databases().contains(name)` |
| `Answer` | `QueryAnswer` |
| `Value::Long` | `Value::Integer` |
| `$user isa user, has user-id $uid` | `$uid == "<user_id>";` (callers add `has user-id $uid` on target entity) |
