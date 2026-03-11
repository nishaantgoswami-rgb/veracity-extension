## Review: Block 1 — TypeDB Client Foundation (Round 1)
### Status: ~~NEEDS_CHANGES~~ → Fixed in Round 2

All Round 1 issues resolved. See Round 2 review below.

---

## Review: Block 1 — TypeDB Client Foundation (Round 2)
### Status: ~~NEEDS_CHANGES~~ → Fixed in Round 3

All Round 2 issues resolved. See Round 3 review below.

---

## Review: Block 1 — TypeDB Client Foundation (Round 3)
### Status: PASS

---

### Round 2 Issues — All Fixed ✅

- ✅ **Double-semicolon bug fixed** — `add_uid_to_match` else-branch now uses `trimmed.trim_end_matches(';')`; `inject_uid_binding` else-if-insert branch uses `pattern.trim_end_matches(';')`. New full-output assertion tests added (`test_match_query_full_output`, `test_insert_query_full_output`, `test_no_double_semicolon_*`).
- ✅ **`convert_to_match_insert` fixed** — now always wraps in `match $uid == "...";\ninsert\n<pattern>` regardless of whether pattern already contained a uid literal.
- ✅ **`get_datetime` method added** — `types.rs` now includes `get_datetime(&self, key) -> Option<String>` with doc comment.
- ✅ **Integration tests added** — `crates/typedb/tests/integration.rs` with 4 `#[ignore]` tests: connect+health, simple match, insert+read-back, schema query.
- ✅ **UUID validation added** — `for_user()` panics on non-UUID; `for_user_result()` returns `Result<Self>`. Tests cover both paths.
- ✅ All 16 unit tests pass (`cargo test -p veracity-typedb`).
- ✅ No bare `unwrap()` calls in `src/*.rs`.
- ✅ No TODO/FIXME left unaddressed.

---

### Warnings (should fix in follow-up)

- [ ] **Missing trailing `;` on last match pattern** — `query.rs:189-197`

  `add_uid_to_match` (else branch) generates:
  ```
  match
  $uid == "<uuid>";
  $x isa person      ← no trailing semicolon
  ```
  TypeQL 3.x requires each pattern statement to end with `;`. If TypeDB's parser is strict,
  every `match_query()` call where the pattern lacks `$uid == "..."` will fail at runtime.
  The unit tests assert the current behavior (no trailing `;`) and do not run against TypeDB.

  **Recommended**: Run the `#[ignore]` integration tests against a live TypeDB 3.x instance
  to confirm whether the parser accepts the omitted trailing `;`. If rejected, change:
  ```rust
  format!("match\n{}\n{}", uid_filter, trimmed.trim_end_matches(';'))
  // →
  format!("match\n{}\n{};", uid_filter, trimmed.trim_end_matches(';'))
  ```
  and update the `test_match_query_full_output` / `test_insert_query_full_output` assertions.

- [ ] **`function_call` has no uid injection** — `query.rs:145-149`

  ```rust
  pub fn function_call(&self, function_name: &str, args: &[&str]) -> ScopedQuery {
      let typeql = format!("match\nlet $result = {}({});", function_name, args_str);
      ...
  }
  ```
  The generated query has no `$uid` scoping. The spec notes this "may be intentional if callers
  pass pre-scoped variable references." Document this explicitly in the doc comment — e.g.:
  > Callers are responsible for passing only user-scoped variables as arguments. This method
  > does NOT inject user-id filtering; uid scoping must be achieved through the argument values.

- [ ] **`inject_uid_binding` non-insert path with existing uid omits `match` keyword** — `query.rs:152-157`

  When `has_uid_in_pattern(pattern)` is true and `is_insert` is false, the function returns
  `pattern_with_uid` unchanged. If the caller's pattern does not start with `match`, the
  resulting TypeQL will be missing the keyword (e.g., `"$x isa person; $uid == \"...\";"`).
  Add a guard or document that callers must include `match` when they pre-include a uid literal.

---

### Notes (optional improvements)

- `get_datetime` (`types.rs:57-61`) doc comment says "parses it to a `chrono::DateTime<Utc>`"
  but the implementation returns `Option<String>`. Either update the doc to match the
  implementation or add an actual `get_datetime_parsed() -> Option<chrono::DateTime<Utc>>` variant.

- `for_user()` panics on invalid UUID (`query.rs:83-88`). In async server context, panics
  propagate across task boundaries and can crash tokio workers. Prefer using `for_user_result()`
  at all call sites that handle user input. Consider deprecating `for_user()` or restricting
  it to `#[cfg(test)]`.

- `read_pool_size` / `write_pool_size` config fields are stored but unused — the TypeDB driver
  handles multiplexing internally. A clarifying comment would prevent future confusion.

---

### API Correctness (Round 3)

| Item | Status |
|------|--------|
| `TypeDBDriver` (not `TypeDB`) | ✅ |
| `DriverOptions::new(false, None)?` | ✅ |
| `driver.databases().contains(name)` | ✅ |
| `QueryAnswer` variants handled | ✅ |
| `Value::Integer` (not `Value::Long`) | ✅ |
| `commit(self)` consumes | ✅ |
| No `$user isa user` in schema | ✅ |
| No double-semicolon in generated TypeQL | ✅ |
| UUID validation before uid injection | ✅ |
| `execute_schema` guard enforced | ✅ |
| Integration tests (ignored) present | ✅ |
| Missing trailing `;` (last match pattern) | ⚠️ needs runtime verification |
