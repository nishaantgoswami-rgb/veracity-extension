## Review: TypeDB Client Foundation (Block 1)
### Status: NEEDS_CHANGES

### Critical Issues (must fix)

- [ ] `query.rs:11` — `ScopedQuery::new()` is `pub` but MUST be `pub(crate)`. This is the security boundary: external crates must only create queries via `QueryBuilder::for_user()`. Fix: change `pub fn new` to `pub(crate) fn new`.

- [ ] `pool.rs:20-27` — Hardcoded credentials `"admin"/"password"` in `TypeDBDriver::new_with_description()`. Add `username` and `password` fields to `TypeDbConfig`, read from `TYPEDB_USERNAME`/`TYPEDB_PASSWORD` env vars.

- [ ] `query.rs:57-62` — `inject_user_filter()` checks `pattern.contains("$user")` but this matches substrings like `$users`, `$username`, `$user_profile`. Fix: check for `$user isa user` or use word-boundary matching.

- [ ] `query.rs:70-73` — `insert_query()` generates bare `insert $user isa user, has id '...'; ...` which tries to CREATE a new user entity. TypeDB 3.x requires `match $user isa user, has user-id $uid; $uid == "..."; insert ...;` pattern. The user must be matched first, then the insert references it.

- [ ] `query.rs:76-79` — `delete_query()` generates `match ... delete` with no delete body. TypeDB 3.x requires `match ...; delete $var;` — you must specify what to delete. See `docs/reference/typedb-3x-syntax-guide.md` DELETE section.

- [ ] `query.rs:88-92` — `function_call()` generates `function: name(args)` which is NOT valid TypeQL. TypeDB 3.x functions are called with `let $result = function-name($arg);` inside a match block. See `docs/reference/typedb-skill.md` §Functions.

- [ ] No `SchemaQuery` type exists. The spec requires a separate `SchemaQuery` type for define/redefine operations that don't need user-id scoping. Add `SchemaQuery` alongside `ScopedQuery`.

- [ ] No `schema_transaction()` method on `TypeDbPool`. The spec requires read/write/schema transaction separation. TypeDB 3.x uses `TransactionType::Schema` for schema operations. `execute_schema()` in transaction.rs is unusable without this.

### Warnings (should fix)

- [ ] `health.rs:20-22` — `db.schema().await` result is ignored; `schema_loaded` always returns `true`. Check the result and set `schema_loaded` accordingly.

- [ ] `pool.rs:11` — Uses internal path `typedb_driver::driver::TypeDBDriver`. Use the public re-export `typedb_driver::TypeDBDriver` instead.

- [ ] `types.rs` — `concept_to_json()` silently drops `Value::Decimal`, `Value::DatetimeTZ`, `Value::Duration`, `Value::Struct` as `null`. At minimum log a warning for unhandled types.

### Notes

- The file structure and overall architecture match the spec well
- Error types and config patterns are good
- Unit tests exist but test the broken query generation — they'll need updating
- Read `docs/reference/typedb-3x-syntax-guide.md` and `docs/reference/typedb-skill.md` BEFORE making changes
