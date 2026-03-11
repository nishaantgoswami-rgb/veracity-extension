# Block 2c: TypeDB Schema Operations (`typedb_ops.rs`)

## Overview

Implement `crates/migrate/src/typedb_ops.rs` — the module that wraps `veracity-typedb` (Block 1) for all schema-level TypeDB operations. This includes applying schema DDL (define/redefine/undefine), managing the `schema-metadata` singleton entity, and checking database emptiness. Getting the transaction types right is the single most important concern in this module.

## Prerequisites

- Block 1 (`crates/typedb` / `veracity-typedb`) must be present and compiling.
- Block 2a must be complete: `crates/migrate` crate compiles, `error.rs` types exist.

## Files to Create

```
crates/migrate/src/typedb_ops.rs
```

## Files to Modify

```
crates/migrate/src/main.rs   — add `pub mod typedb_ops;` declaration
```

## CRITICAL: Transaction Type Rules

This is the most important constraint in this module. TypeDB 3.x strictly separates DDL and DML into different transaction types. Using the wrong type is a **runtime error**.

| Function | Transaction Type | Accepts | Rejects |
|---|---|---|---|
| `apply_schema_tql` | **Schema** (`TransactionType::Schema`) | `define`, `redefine`, `undefine` | `insert`, `delete`, `match` |
| `apply_fresh_schema` | **Schema** (`TransactionType::Schema`) | `define`, `redefine`, `undefine` | `insert`, `delete`, `match` |
| `schema_metadata_exists` | **Data Read** (`read_transaction()`) | `match` | `define`, `insert`, `delete` |
| `create_schema_metadata` | **Data Write** (`write_transaction()`) | `match`, `insert`, `delete` | `define`, `redefine` |
| `update_schema_metadata` | **Data Write** (`write_transaction()`) | `match`, `insert`, `delete` | `define`, `redefine` |
| `read_schema_version` | **Data Read** (`read_transaction()`) | `match` | `define`, `insert`, `delete` |
| `is_database_empty` | **Data Read** (`read_transaction()`) | `match` | `define`, `insert`, `delete` |

## CRITICAL: Schema Metadata is NOT User-Scoped

The `schema-metadata` entity is a **global singleton** — it has no `user-id` attribute. Do NOT use `QueryBuilder::for_user()` or `ScopedQuery` for any schema-metadata operations. Instead, use raw read/write transactions directly from the pool.

## CRITICAL: TypeQL Datetime Syntax

All datetime literals in TypeQL 3.x MUST use the `datetime()` function wrapper. Bare ISO 8601 strings are NOT valid syntax.

```typeql
# WRONG — will cause parse error
$m has schema-applied-at 2026-03-11T04:00:00;

# CORRECT
$m has schema-applied-at datetime("2026-03-11T04:00:00");
```

When generating the timestamp in Rust, format it as: `datetime("{}")` where `{}` is `chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S")`.

## Implementation Details

### 1. Full API

```rust
use veracity_typedb::TypeDbPool;
use crate::error::Result;

/// Apply a TypeQL schema statement (define/redefine/undefine) to the database.
/// Opens a SCHEMA transaction, executes the statement, commits.
/// This is for DDL only — do NOT pass insert/delete/match statements.
pub async fn apply_schema_tql(
    pool: &TypeDbPool,
    typeql: &str,
) -> Result<()>;

/// Apply the full canonical schema file and functions file to an empty database.
/// Uses SCHEMA transactions. Used by `fresh` command.
/// Applies schema first, then functions, each in its own schema transaction.
pub async fn apply_fresh_schema(
    pool: &TypeDbPool,
    schema_tql: &str,
    functions_tql: &str,
) -> Result<()>;

/// Check if the schema-metadata entity type is defined AND an instance exists.
/// Uses a DATA read transaction (not schema).
/// Returns Ok(false) if the entity type doesn't exist yet (catches TypeDB
/// "type does not exist" errors and maps them to false).
/// Do NOT use QueryBuilder::for_user() — this is not user-scoped.
pub async fn schema_metadata_exists(
    pool: &TypeDbPool,
) -> Result<bool>;

/// Create the schema-metadata singleton.
/// Uses a DATA write transaction (not schema) because it executes INSERT.
/// Do NOT use QueryBuilder::for_user() — this is not user-scoped.
pub async fn create_schema_metadata(
    pool: &TypeDbPool,
    version: u32,
) -> Result<()>;

/// Update schema-metadata to the new version.
/// Uses a DATA write transaction. Matches the existing singleton,
/// deletes old version/timestamp attributes, inserts new ones.
/// Do NOT use QueryBuilder::for_user() — this is not user-scoped.
pub async fn update_schema_metadata(
    pool: &TypeDbPool,
    version: u32,
) -> Result<()>;

/// Read the current schema-version from the schema-metadata singleton.
/// Uses a DATA read transaction.
/// Returns None if the entity type or instance does not exist yet.
/// Do NOT use QueryBuilder::for_user() — this is not user-scoped.
pub async fn read_schema_version(
    pool: &TypeDbPool,
) -> Result<Option<u32>>;

/// Verify the database is empty (no entities of any type).
/// Uses a DATA read transaction.
pub async fn is_database_empty(
    pool: &TypeDbPool,
) -> Result<bool>;
```

### 2. TypeQL Patterns — Use These Exactly

```typeql
# schema_metadata_exists — DATA read transaction
match $m isa schema-metadata;

# create_schema_metadata — DATA write transaction
insert
  $m isa schema-metadata,
    has schema-version 1,
    has schema-applied-at datetime("2026-03-11T04:00:00");

# update_schema_metadata — DATA write transaction
match
  $m isa schema-metadata,
    has schema-version $old_v,
    has schema-applied-at $old_ts;
delete
  $m has $old_v, has $old_ts;
insert
  $m has schema-version 7,
    has schema-applied-at datetime("2026-03-11T04:00:00");

# read_schema_version — DATA read transaction
match $m isa schema-metadata, has schema-version $v;

# is_database_empty — DATA read transaction
match $e isa entity;
```

### 3. Function Implementation Notes

#### `apply_schema_tql`
1. Obtain a **schema transaction** from the pool (e.g., `pool.schema_transaction()` or equivalent from the Block 1 API).
2. Execute the TypeQL string.
3. Commit the transaction.
4. Map any TypeDB error to `MigrateError::TypeDb`.

#### `apply_fresh_schema`
1. Apply `schema_tql` in one schema transaction (define all types).
2. Apply `functions_tql` in a second schema transaction (define all functions).
3. Each transaction: open, execute, commit. If either fails, propagate the error.

#### `schema_metadata_exists`
1. Open a **data read transaction**.
2. Execute: `match $m isa schema-metadata;`
3. If the query returns any result, return `true`.
4. If TypeDB returns a "type does not exist" error (the `schema-metadata` entity type hasn't been defined by any migration yet), catch that error and return `Ok(false)`.
5. All other errors propagate.

#### `create_schema_metadata`
1. Open a **data write transaction**.
2. Format the current timestamp: `let now = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S");`
3. Execute:
   ```
   insert
     $m isa schema-metadata,
       has schema-version {version},
       has schema-applied-at datetime("{now}");
   ```
4. Commit the transaction.

#### `update_schema_metadata`
1. Open a **data write transaction**.
2. Format the current timestamp.
3. Execute:
   ```
   match
     $m isa schema-metadata,
       has schema-version $old_v,
       has schema-applied-at $old_ts;
   delete
     $m has $old_v, has $old_ts;
   insert
     $m has schema-version {version},
       has schema-applied-at datetime("{now}");
   ```
4. Commit the transaction.

#### `read_schema_version`
1. Open a **data read transaction**.
2. Execute: `match $m isa schema-metadata, has schema-version $v;`
3. If a result is returned, extract the integer value of `$v` and return `Some(version)`.
4. If no results or "type does not exist" error, return `Ok(None)`.

#### `is_database_empty`
1. Open a **data read transaction**.
2. Execute: `match $e isa entity;`
3. If any result is returned, the database is not empty — return `false`.
4. If no results, return `true`.
5. If the "type does not exist" error occurs (no entity types defined at all), return `true` — an empty schema means an empty database.

## Acceptance Criteria

- [ ] `cargo check -p veracity-migrate` passes with `typedb_ops.rs` included
- [ ] `apply_schema_tql` uses a Schema transaction (not Data)
- [ ] `apply_fresh_schema` applies schema and functions in separate Schema transactions
- [ ] `create_schema_metadata` uses a Data Write transaction with INSERT
- [ ] `update_schema_metadata` uses a Data Write transaction with match/delete/insert
- [ ] `read_schema_version` uses a Data Read transaction
- [ ] `schema_metadata_exists` catches "type does not exist" errors and returns false
- [ ] `is_database_empty` returns true for databases with no entities
- [ ] No function uses `QueryBuilder::for_user()` or `ScopedQuery`
- [ ] All datetime literals use the `datetime("...")` wrapper syntax
- [ ] All public items have doc comments
