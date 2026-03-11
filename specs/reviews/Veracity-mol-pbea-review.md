## Review: Block 1 — TypeDB Client Foundation (Round 1)
### Status: ~~NEEDS_CHANGES~~ → Fixed in Round 2

All Round 1 issues resolved. See Round 2 review below.

---

## Review: Block 1 — TypeDB Client Foundation (Round 2)
### Status: NEEDS_CHANGES

---

### Round 1 Issues — All Fixed ✅

- ✅ QueryBuilder redesigned: uses `$uid == "<user_id>";` binding (no fake `$user isa user`)
- ✅ `execute_schema` guard enforced — schema transactions only
- ✅ `typedb-driver = "3.8.1"` in workspace `Cargo.toml`
- ✅ `veracity-typedb` in `crates/api/Cargo.toml`
- ✅ `LazyLock` for regex — no hot-path `unwrap()`
- ✅ `execute_one` uses `.into_iter().next()` (returns first row)
- ✅ `rollback` consumes `self`
- ✅ Default password logs `tracing::warn!`
- ✅ Doc comments on all public items
- ✅ `futures` and `regex` lifted to workspace deps

---

### Critical Issues (must fix)

- [ ] **Double-semicolon bug corrupts all generated TypeQL** — `query.rs:162-165` and `query.rs:131`

  `add_uid_to_match` (line 157) builds:
  ```rust
  format!("match\n{}\n{};", uid_filter, trimmed)
  ```
  where `uid_filter` ends with `;` and `trimmed` already ends with `;`. Example:
  ```
  builder.match_query("$x isa person;")
  → "match\n$uid == \"user-456\";\n$x isa person;;"   ← INVALID TypeQL
  ```

  The same occurs in the `else if is_insert` branch (line 131):
  ```rust
  format!("match $uid == \"{}\";\ninsert\n{};", self.user_id, pattern)
  // pattern = "$x isa claim, has claim-text \"test\";"
  // → "match $uid == \"user-789\";\ninsert\n$x isa claim, has claim-text \"test\";;"
  ```

  This affects **all** `match_query()` and `insert_query()` calls where the pattern doesn't
  already contain `$uid == "..."` — the most common usage path. TypeQL `;;` (empty statement)
  is likely rejected by the TypeDB parser, causing runtime failures for all user-data queries.

  Unit tests only assert string containment and pass despite the bug.

  **Required fix**: Strip trailing `;` from `trimmed`/`pattern` before appending:
  ```rust
  // add_uid_to_match else branch:
  format!("match\n{}\n{}", uid_filter, trimmed.trim_end_matches(';'))

  // inject_uid_binding else-if-is_insert branch (line 131):
  format!("match $uid == \"{}\";\ninsert\n{}", self.user_id, pattern.trim_end_matches(';'))
  ```
  Add at least one test asserting the full generated TypeQL string (not just containment).

---

### Warnings (should fix)

- [ ] **`convert_to_match_insert` returns raw pattern without match/insert structure** — `query.rs:148-155`

  When an insert pattern already contains `$uid == "..."`, the function detects the uid
  substring and returns the pattern unchanged — without wrapping in `match ... insert ...`:
  ```rust
  // Caller passes: "$person isa person, has user-id $uid; $uid == \"wrong\";"
  // After replace_uid_value: "$person isa person, has user-id $uid; $uid == \"user-123\";"
  // convert_to_match_insert returns it as-is — no match/insert wrapping → invalid TypeQL
  ```
  The early-return condition `if pattern.contains(uid_pattern) { return pattern }` is wrong.
  The function should ensure `match ... insert ...` structure regardless.

- [ ] **Missing `get_datetime` method on `QueryRow`** — `types.rs`

  Spec requirement: provide `get_string`, `get_datetime`, `get_double`, etc. The implementation
  has `get_string`, `get_i64`, `get_f64`, `get_bool` but omits `get_datetime`. TypeDB returns
  `Value::Datetime` / `Value::DatetimeTZ`; these are currently serialized as strings in
  `value_to_json`. A `get_datetime` method should parse them back to `chrono::DateTime` or
  return the string representation.

- [ ] **No integration tests** — `crates/typedb/src/`

  Spec requires integration tests marked `#[ignore]`:
  - Connect to TypeDB, create database, verify health check
  - Execute a simple match query
  - Insert and read back an entity

  Without these, the double-semicolon bug above and other query generation issues won't be
  caught before the service runs.

- [ ] **`user_id` interpolated into TypeQL without validation** — `query.rs:131,142,158,164`

  All uid injection paths use raw `format!()`:
  ```rust
  format!("$uid == \"{}\";", self.user_id)
  ```
  If `user_id` contains `"` or TypeQL metacharacters, the security boundary is broken —
  a malformed user_id could escape the uid binding and alter query semantics (TypeQL injection).

  **Minimum fix**: validate in `QueryBuilder::for_user()` that `user_id` matches a safe
  pattern (e.g., UUID `[0-9a-f-]{36}`) and return `Result<Self, TypeDbError>` on invalid input.
  Document the constraint clearly in the doc comment.

---

### Notes (optional improvements)

- `function_call` (`query.rs:116-120`) generates `match\nlet $result = fn(args);` with no
  uid scoping in the match clause. May be intentional if callers pass pre-scoped variable
  references, but should be documented explicitly as a deliberate exception.

- `read_pool_size` / `write_pool_size` config fields are parsed and stored but unused in
  `TypeDbPool` (TypeDB driver handles multiplexing internally). Add a comment clarifying
  this is for future use or documentation purposes only.

---

### API Correctness (Round 2)

| Item | Status |
|------|--------|
| `TypeDBDriver` (not `TypeDB`) | ✅ |
| `DriverOptions::new(false, None)?` | ✅ |
| `driver.databases().contains(name)` | ✅ |
| `QueryAnswer` variants handled | ✅ |
| `Value::Integer` (not `Value::Long`) | ✅ |
| `commit(self)` consumes | ✅ |
| No `$user isa user` in schema | ✅ |
| TypeQL syntax validity (semicolons) | ❌ double-semicolon bug |
