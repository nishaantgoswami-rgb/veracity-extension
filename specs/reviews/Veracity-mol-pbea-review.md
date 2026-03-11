## Review: TypeDB Client Foundation (Block 1)
### Status: NEEDS_CHANGES

### Critical Issues (must fix)

- [ ] `pool.rs` — Uses `TypeDB` struct (does not exist). The correct struct name is `TypeDBDriver`. Import: `use typedb_driver::TypeDBDriver;`

- [ ] `pool.rs` — `TypeDB::new(&address, Some(credentials))` is WRONG. Correct signature:
  ```rust
  TypeDBDriver::new(
      address: impl AsRef<str>,
      credentials: Credentials,       // NOT Option-wrapped
      driver_options: DriverOptions,   // REQUIRED third argument
  ) -> Result<Self>
  ```
  Fix: `TypeDBDriver::new(&address, credentials, driver_options).await?`

- [ ] `pool.rs` — `DriverOptions` must be constructed explicitly. `DriverOptions::new(false, None)?` returns `Result<Self>`, NOT a plain value. There is no `DriverOptions::default()`.

- [ ] `pool.rs:28` — `databases.get(&config.database).await?.exists().await` is WRONG. `Database` has NO `exists()` method. Use `databases.contains(&config.database).await?` instead.

- [ ] `transaction.rs` — Uses non-existent `Answer` type. The correct type is `QueryAnswer`. Import: `use typedb_driver::answer::QueryAnswer;`

- [ ] `transaction.rs` — `QueryAnswer` is an enum with variants: `Ok(QueryType)`, `ConceptRowStream(header, stream)`, `ConceptDocumentStream(header, stream)`. Handle via pattern matching or use `.into_rows()` / `.into_documents()`.

- [ ] `transaction.rs` — `Transaction::query()` returns `impl Promise<'static, Result<QueryAnswer>>`. In async context, use `.await?` to get `QueryAnswer`. Do NOT call `.execute()` or `.run()` — these methods do not exist.

- [ ] `transaction.rs` — `commit()` takes `self` (consumes the transaction). `rollback()` takes `&self` (borrows). Both return `impl Promise` — resolve with `.await?`.

- [ ] `types.rs` — Uses `Value::Long`. WRONG. TypeDB 3.x renamed `long` to `integer`. Correct: `Value::Integer(i64)`. Also `ValueType::Integer`, NOT `ValueType::Long`.

- [ ] `query.rs:100-105` — `has_user_filter()` checks `pattern.contains("$user isa user")` which is better than the first attempt but still fragile. The actual patterns used are `$user isa user,` and `$user isa user`. These checks are acceptable for now.

- [ ] `query.rs:78-82` — `function_call()` generates `match\nlet $result = fn($args);` which is TypeQL syntax. Verify this compiles with the actual TypeDB 3.x server. The `let` keyword IS valid in TypeQL 3.x match blocks for function calls.

### Warnings (should fix)

- [ ] `pool.rs` — `health_check()` calls `db.schema().await` and `schema.get_entity_types().await` — but `Database::schema()` returns `Result<String>` (the schema text as a TypeQL define query string), NOT a structured object. You cannot call `.get_entity_types()` on a String. To check if schema is loaded, check if the returned string is non-empty.

- [ ] `types.rs` — `concept_to_json()` should handle ALL `Value` variants. The complete list is: `Boolean`, `Integer`, `Double`, `Decimal`, `String`, `Date`, `Datetime`, `DatetimeTZ`, `Duration`, `Struct(Struct, String)`. Use `value.to_string()` as a safe fallback for complex types.

### API Quick Reference

Read `docs/reference/typedb-driver-3.8.1-api.md` BEFORE making any changes. Key corrections:

| WRONG | CORRECT |
|-------|---------|
| `TypeDB` | `TypeDBDriver` |
| `TypeDB::new(addr, Some(creds))` | `TypeDBDriver::new(addr, creds, driver_options)` |
| `DriverOptions::default()` | `DriverOptions::new(false, None)?` |
| `db.exists()` | `driver.databases().contains(name)` |
| `Answer` | `QueryAnswer` |
| `Value::Long` | `Value::Integer` |
| `tx.execute(q)` | `tx.query(q).await?` |
| `tx.commit()` borrow | `tx.commit()` takes `self` (moves) |
