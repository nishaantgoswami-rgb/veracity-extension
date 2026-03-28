# Remove TypeDB, CDC Worker, and Old Research Modules from Rust Codebase

## Bead: Veracity-nta

## Goal
Clean cut per ADR-0014. Remove all TypeDB-related code, the CDC worker, the migration tool, the old research pipeline, and the query router. Update Cargo workspace and docker-compose.yml. Ensure remaining crates compile cleanly.

## Files to Delete
- `crates/typedb/` — entire crate (TypeDB driver wrapper)
- `crates/cdc-worker/` — entire crate (PostgreSQL -> TypeDB CDC pipeline)
- `crates/migrate/` — entire crate (TypeDB schema deployment CLI)
- `crates/service/src/research/` — entire module (old single-pass research pipeline)
- `crates/api/src/query_router/` — entire module (TypeDB read/write queries)
- `crates/api/src/routes/api/research.rs` — old research routes
- `crates/api/src/routes/api/research_graph.rs` — old research graph routes
- `crates/api/src/routes/api/rg_write.rs` — old research graph write routes
- `crates/api/src/routes/api/graph.rs` — old graph routes
- `schemas/typedb/` — entire directory (TypeQL schema + functions + migrations)

## Files to Modify

### `Cargo.toml` (workspace root)
Remove from `[workspace] members`:
```toml
# DELETE these lines:
"crates/typedb",
"crates/migrate",
"crates/cdc-worker",
```

Remove from `[workspace.dependencies]`:
```toml
# DELETE this line:
typedb-driver = "3.8.1"
```

### `docker-compose.yml`
Remove the entire `typedb:` service block (lines 29-42).

Remove `typedb_data:` from the `volumes:` section.

Remove TypeDB environment variables from the `api:` service:
```yaml
# DELETE these lines from api.environment:
TYPEDB_HOST: ${TYPEDB_HOST:-typedb}
TYPEDB_PORT: ${TYPEDB_PORT:-1729}
TYPEDB_DATABASE: ${TYPEDB_DATABASE:-veracity}
```

Remove the `typedb: condition: service_healthy` dependency from the `api:` service.

### `crates/service/Cargo.toml`
Remove dependency on `veracity-typedb` if present.

### `crates/api/Cargo.toml`
Remove dependency on `veracity-typedb` if present.

### `crates/api/src/routes/api/mod.rs`
Remove `mod research;`, `mod research_graph;`, `mod rg_write;`, `mod graph;` declarations.
Remove their `.merge()` calls from the router function.

### `crates/service/src/lib.rs` or `crates/service/src/mod.rs`
Remove `pub mod research;` declaration.

### `crates/api/src/main.rs` or `crates/api/src/config.rs`
Remove TypeDB config fields (`typedb_host`, `typedb_port`, `typedb_database`).

### `crates/api/src/services/` (if any TypeDB service wiring exists)
Remove TypeDB service initialization.

## Requirements
1. Delete all listed directories and files using `rm -rf`
2. Update `Cargo.toml` workspace members and dependencies
3. Update `docker-compose.yml` to remove TypeDB service and references
4. Remove all `use` imports referencing deleted modules in remaining code
5. Remove route registrations for deleted routes
6. Remove service state fields for TypeDB connections
7. Run `cargo check --workspace` and fix all compilation errors
8. Fix any remaining references found via `rg "typedb\|TypeDB\|cdc.worker\|cdc_worker\|query_router\|research_graph\|rg_write" crates/`

## Acceptance Criteria
- [ ] `crates/typedb/`, `crates/cdc-worker/`, `crates/migrate/` directories deleted
- [ ] `crates/service/src/research/` directory deleted
- [ ] `crates/api/src/query_router/` directory deleted
- [ ] `schemas/typedb/` directory deleted
- [ ] `cargo check --workspace` passes with zero errors
- [ ] `docker compose config` validates without errors
- [ ] No remaining references to TypeDB, CDC worker, or query_router in Rust source (verified via rg)
- [ ] Git diff shows only deletions and cleanup edits (no new feature code)

## Reference
See `docs/0014-investigation-engine-cognee.md` section 6 for the full list of what gets removed.
