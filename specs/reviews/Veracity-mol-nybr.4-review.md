## Review: Block 3d — Per-Table Transformers

### Status: PASS

---

### Critical Issues (must fix)

None. The implementation correctly addresses all critical requirements from the spec.

---

### Warnings (should fix)

- **[W1] Test code has minor double semicolon issue in `claims.rs` test functions**
  File: `crates/cdc-worker/src/transformer/claims.rs:166,205,228`
  The test helper functions construct TypeQL with `format!("{}\ninsert\n  {};", ...)` where both match_clause and insert_clause already end with `;`, producing `;;`. This is only in test code and doesn't affect production, but could be cleaned up for consistency. Production code at line 70 is correct (insert_clause doesn't have trailing semicolon).

---

### Notes (optional improvements)

- **Positive: Idempotency guards correctly implemented**
  The `not { ... }` guard pattern is correctly used for all entity inserts (articles, entities, claims, entity_links, workspaces), matching the spec requirement. For relations like `claim-about`, the guard checks for existing relation before inserting.

- **Positive: User isolation enforced correctly**
  All queries properly handle user_id - both articles and workspaces use `.ok_or_else(|| CdcError::MissingUserId {...})` to return errors for missing user_id rather than inserting empty strings.

- **Positive: Dependency management correct**
  The code uses `with_dependencies(vec![...])` correctly for multi-dependency operations (claim-source depends on both claim and source-document).

- **Positive: Type mappings match spec exactly**
  Entity type mappings (person, organization, geo-location, event, concept) and link type mappings (affiliation, funding, participation, location-link, authorship, ownership, communication) match the spec table exactly.

- **Positive: Comprehensive test coverage**
  All acceptance criteria have corresponding unit tests:
  - Article transformer tests (optional fields, idempotent guard)
  - Entity type mapping tests (all 9 type mappings)
  - Claim tests (3 ops structure, hearsay handling)
  - Entity link tests (2 ops structure, typed subtypes)
  - Workspace tests (structure, idempotent guard, ref production)

- **Positive: Null handling follows spec**
  Nullable columns (author, published_at, source_feed) are correctly omitted when NULL, not inserted as empty strings.

- **Positive: All TypeQL includes `match` keyword**
  The generated TypeQL queries all correctly start with `match\n` as required for TypeDB 3.x syntax.

---

### Verification Summary

| Check | Status |
|-------|--------|
| Compiles (`cargo check`) | ✅ Pass |
| Tests pass (`cargo test -p cdc-worker`) | ✅ 74/74 Pass |
| TypeDB 3.x syntax | ✅ Correct |
| Multi-tenancy (user_id) | ✅ Enforced |
| Idempotency guards | ✅ Present |
| Dependency layers | ✅ Correct |
| Null handling | ✅ Correct |
| String escaping | ✅ Applied |
| Datetime formatting | ✅ ISO 8601 |
