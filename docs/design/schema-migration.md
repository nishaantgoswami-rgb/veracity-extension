# TypeDB Schema Migration Strategy

**Status:** Draft
**Date:** 2026-03-11
**Addresses:** D-08 (architecture review finding)
**Relates to:** ADR-0008 (Knowledge Graph), docs/design/cdc-pipeline.md, docs/design/backup-recovery.md

---

## Overview

TypeDB 3.x schema changes require issuing `define`, `redefine`, or `undefine` statements against a live database. Unlike SQL `ALTER TABLE`, TypeDB does not support partial schema changes with row-level effects — schema changes apply to the entire database and affect all queries immediately. A schema change that removes an attribute type used by thousands of entities requires a data migration first.

This design document specifies:
1. A file-based migration format analogous to Flyway/Alembic.
2. A PostgreSQL-backed tracker to record applied migrations.
3. A Rust CLI tool (`veracity-migrate`) to apply and verify migrations.
4. Classification of safe vs unsafe operations with required procedures for each.
5. CI integration for syntax validation.
6. A rollback strategy for a system that has no built-in rollback.

**Why is this needed?** The Veracity schema (`schemas/typedb/veracity-schema.tql`) will change as the product evolves. New entity types are added when the extraction pipeline learns to identify new categories. Relations gain new attributes as inference rules are refined. Architecture review findings S-01 through S-06 are themselves schema changes waiting to happen. Without versioning and tooling, schema changes are applied by hand, with no record of what was applied, no ordering guarantee, and no ability to reproduce a schema state from source.

---

## 1. Migration File Format

### 1.1 Directory Layout

```
schemas/
└── typedb/
    ├── veracity-schema.tql          # Canonical full schema (always current)
    ├── veracity-functions.tql       # Inference functions (always current)
    └── migrations/
        ├── 0001-initial-schema.tql
        ├── 0002-add-theory-addresses-question.tql
        ├── 0003-typed-entity-link-subrelations.tql
        ├── 0004-source-document-as-evidence-entity.tql
        ├── 0005-add-valid-from-valid-to-lifecycle.tql
        ├── 0006-user-id-on-all-relations.tql
        └── 0007-add-schema-metadata-entity.tql
```

The canonical `veracity-schema.tql` is always the complete, current schema — it is what you apply to a fresh database. The `migrations/` directory contains the ordered incremental changes. Both must be kept in sync: every schema change must be expressed both as an update to the canonical file and as a numbered migration.

### 1.2 Migration File Naming

```
NNNN-description.tql
```

- `NNNN` — zero-padded 4-digit integer. Sequential. Never reused. Gaps are not allowed — the tool refuses to apply if there are gaps in the sequence.
- `description` — kebab-case description of the change. Used only for human readability.
- `.tql` — TypeQL file extension.

**Examples:**
```
0001-initial-schema.tql
0002-add-theory-addresses-question.tql
0003-typed-entity-link-subrelations.tql
```

### 1.3 Migration File Structure

Each migration file contains one or more TypeQL statements. The file may contain `define`, `redefine`, and `undefine` blocks. Comments are required explaining the purpose and any associated data migration.

**Example — adding a new relation type (safe):**

```typeql
# Migration 0002: Add theory-addresses-question relation
# Purpose: Fixes S-01 — connects research questions to the theories formed to answer them.
# Safety: SAFE — adds new type, no existing data affected.
# Paired data migration: None required.
# Rollback: 0002-undo-theory-addresses-question.tql

define

  theory-addresses-question sub relation,
    relates addressing-theory,
    relates addressed-question,
    owns user-id,
    owns workspace-id,
    owns created-at;

  theory plays theory-addresses-question:addressing-theory;
  question plays theory-addresses-question:addressed-question;
```

**Example — redefining an existing type (unsafe, requires data migration):**

```typeql
# Migration 0004: Make source-document a subtype of evidence-entity
# Purpose: Fixes S-03 — documents should participate in evidence hierarchy.
# Safety: UNSAFE — redefines type hierarchy. Requires data migration script.
# Data migration: scripts/data-migrations/0004-migrate-source-document.sh
# Pre-migration backup: REQUIRED (see migration tool procedure)
# Rollback: 0004-undo-source-document-evidence-entity.tql

# Step 1: Redefine source-document to extend evidence-entity
redefine
  source-document sub evidence-entity;

# Step 2: Define unified entity-id on source-document
#         (was document-id; evidence-entity uses entity-id)
define
  source-document owns entity-id;
```

### 1.4 Paired Undo Files

Every migration that is classified as unsafe must have a paired undo file:

```
0004-source-document-as-evidence-entity.tql
0004-undo-source-document-as-evidence-entity.tql
```

The undo file contains the inverse operations to reverse the migration. For `define` operations, the undo is `undefine`. For `redefine` operations, the undo is the original `define` or `redefine` that restores the previous state.

**Important:** Undo files for data-loss operations cannot recover lost data — they only restore the schema. If attributes were removed and the data was deleted by a paired data migration, the undo file cannot restore that data. This is why backups before unsafe migrations are mandatory.

---

## 2. Migration Tracker

### 2.1 PostgreSQL Table

Applied migrations are tracked in PostgreSQL, not in TypeDB. PostgreSQL is the operational source of truth; tracking migration state there is durable, queryable with standard tooling, and unaffected by TypeDB crashes or restores.

```sql
CREATE TABLE typedb_schema_migrations (
    version        INTEGER PRIMARY KEY,
    description    TEXT NOT NULL,
    applied_at     TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    applied_by     TEXT NOT NULL,       -- hostname or 'ci' or operator username
    checksum       TEXT NOT NULL,       -- SHA-256 of migration file content
    duration_ms    INTEGER,             -- How long the migration took
    is_undo        BOOLEAN NOT NULL DEFAULT FALSE,
    notes          TEXT                 -- Optional operator notes
);

CREATE INDEX idx_typedb_schema_migrations_applied_at
  ON typedb_schema_migrations (applied_at DESC);
```

**Checksum:** The SHA-256 of the migration file content is stored at apply time. On subsequent runs, if a migration file's checksum has changed (someone edited an already-applied migration), the tool halts with an error. Applied migrations are immutable — changes must be expressed as new migrations.

### 2.2 Schema Version in TypeDB

In addition to the PostgreSQL tracker, the current schema version is stored inside TypeDB as an attribute on a singleton `schema-metadata` entity. This allows TypeDB queries to self-report their schema version and enables version checks at connection time.

**Schema definition (part of migration 0007):**

```typeql
define
  schema-metadata sub entity,
    owns schema-version,
    owns schema-applied-at;

  schema-version sub attribute, value long;
  schema-applied-at sub attribute, value datetime;
```

**Setting schema version after each migration:**

```typeql
# Update schema-metadata singleton after migration N is applied
match
  $m isa schema-metadata;
delete
  $m has schema-version $v;
  $m has schema-applied-at $t;
insert
  $m has schema-version 7;
  $m has schema-applied-at 2026-03-11T04:00:00;
```

If the singleton does not exist yet (first migration), insert it:

```typeql
insert
  $m isa schema-metadata,
    has schema-version 1,
    has schema-applied-at 2026-03-11T04:00:00;
```

---

## 3. Migration Tool (`veracity-migrate`)

### 3.1 CLI Interface

```
veracity-migrate [COMMAND] [OPTIONS]

Commands:
  status        Show applied and pending migrations
  apply         Apply all pending migrations (or a specific version)
  validate      Validate migration files without applying (CI mode)
  rollback      Apply an undo migration for the most recent version
  repair        Mark a migration as applied without executing it (for manual fixes)

Options:
  --version <N>          Apply/rollback a specific migration version
  --dry-run              Print TypeQL that would be executed; do not apply
  --no-backup            Skip pre-migration backup (unsafe operations only; requires confirmation)
  --pg-url <url>         PostgreSQL connection string
  --typedb-host <host>   TypeDB server host (default: localhost:1729)
  --typedb-database <N>  TypeDB database name (default: veracity)
  --migrations-dir <dir> Path to migrations directory (default: schemas/typedb/migrations/)
```

### 3.2 `status` Command

```bash
$ veracity-migrate status

TypeDB Schema Migration Status
Database: veracity @ localhost:1729
Tracker: PostgreSQL @ localhost/veracity

Applied migrations:
  0001  initial-schema                              2026-03-01T00:00:00Z  OK
  0002  add-theory-addresses-question               2026-03-05T14:23:11Z  OK
  0003  typed-entity-link-subrelations              2026-03-08T10:00:00Z  OK

Pending migrations:
  0004  source-document-as-evidence-entity          [UNSAFE — backup required]
  0005  add-valid-from-valid-to-lifecycle           [SAFE]
  0006  user-id-on-all-relations                    [SAFE]
  0007  add-schema-metadata-entity                  [SAFE]

TypeDB schema version: 3 (via schema-metadata entity)
PostgreSQL migration tracker version: 3
Status: CONSISTENT
```

### 3.3 `apply` Command

The apply command executes pending migrations in order. For unsafe migrations, it takes a mandatory backup before proceeding (unless `--no-backup` is explicitly passed).

**Apply algorithm:**

```
1. Load migration files from --migrations-dir. Sort by version number.
2. Query PostgreSQL typedb_schema_migrations for applied versions.
3. Identify pending migrations (in files but not in tracker).
4. Check for sequence gaps — error if any.
5. Check for modified applied migrations (checksum mismatch) — error if any.
6. For each pending migration in order:
   a. Read migration file and parse metadata header (safety classification).
   b. If UNSAFE:
      - Print warning and migration description.
      - Require operator confirmation (unless running in CI with --confirm flag).
      - Trigger backup (call veracity-backup or equivalent) unless --no-backup.
      - Wait for backup to complete before proceeding.
   c. If --dry-run: print TypeQL statements and stop.
   d. Open TypeDB schema session.
   e. Execute TypeQL statements in the migration file.
   f. On TypeDB success:
      - If migration includes schema-metadata version update: execute it.
      - Record migration in PostgreSQL typedb_schema_migrations.
   g. On TypeDB error:
      - Do NOT record in tracker.
      - Print error and halt. Do not attempt subsequent migrations.
      - The database may be in a partially migrated state — see Section 7.
7. Print summary of applied migrations.
```

**Example apply run:**

```bash
$ veracity-migrate apply

Applying pending migrations...

[0004] source-document-as-evidence-entity
  Classification: UNSAFE
  Reason: redefines type hierarchy; data migration required
  ⚠️  This migration modifies existing type structure.
  Data migration script: scripts/data-migrations/0004-migrate-source-document.sh
  Taking backup before proceeding...
  Backup complete: s3://veracity-backups/typedb/pre-migration-0004-20260311.tql.gz
  Applying schema change...  OK (1,240ms)
  Running paired data migration...  OK (3,421ms)
  Updated schema-metadata: version 4
  Recorded in migration tracker

[0005] add-valid-from-valid-to-lifecycle
  Classification: SAFE
  Applying...  OK (234ms)
  Updated schema-metadata: version 5
  Recorded in migration tracker

Migrations applied: 2
Schema version: 5
```

### 3.4 `validate` Command (CI Mode)

The validate command applies migrations to a temporary TypeDB database and verifies that the resulting schema is valid. It does not require a production TypeDB instance.

```bash
$ veracity-migrate validate --dry-run

# Or with a throwaway TypeDB instance (CI):
$ veracity-migrate validate --typedb-host=localhost:1730

Validating migration files...

Scanning migrations/: found 7 files
Checking sequence integrity: 0001-0007 — OK (no gaps)
Checking checksum registry: all files have valid checksums — OK

Applying to validation database (fresh)...
  0001  initial-schema                    OK
  0002  add-theory-addresses-question     OK
  0003  typed-entity-link-subrelations    OK
  0004  source-document-as-evidence       OK
  0005  add-valid-from-valid-to-lifecycle OK
  0006  user-id-on-all-relations          OK
  0007  add-schema-metadata-entity        OK

Comparing against canonical schema (veracity-schema.tql)...
  Schema hash after all migrations: a3f7c8...
  Canonical schema hash:            a3f7c8...
  MATCH — migrations produce the canonical schema

Validation: PASSED
```

The final schema hash check verifies that applying all migrations from scratch produces the same schema as `veracity-schema.tql`. This catches the common mistake of updating the canonical file without writing the migration, or writing the migration without updating the canonical file.

---

## 4. Safe Operations

Safe operations add new definitions without modifying existing ones. No existing data is affected.

| Operation | TypeQL verb | Safe? | Notes |
|---|---|---|---|
| Add new entity type | `define` | Yes | Existing entities unaffected |
| Add new relation type | `define` | Yes | Existing relations unaffected |
| Add new attribute type | `define` | Yes | Existing attributes unaffected |
| Add new attribute to existing entity (optional) | `define` | Yes | No existing entity gains/loses data |
| Add new role to new relation | `define` | Yes | |
| Add new inference function | `define` | Yes | Functions are purely derived |
| Add new subtype of existing type | `define` | Yes | Existing instances unaffected |
| Rename attribute type (add alias) | `define` | Yes* | *Must keep old name until all queries updated |

Safe operations can be applied without a backup, without a maintenance window, and without paired data migration scripts. CI may apply them automatically in a continuous deployment pipeline.

---

## 5. Unsafe Operations

Unsafe operations modify or remove existing definitions. They may invalidate existing data or require data transformation before the schema change can be applied.

| Operation | TypeQL verb | Unsafe reason | Required procedure |
|---|---|---|---|
| Remove entity type | `undefine` | Deletes all instances | Export instances, verify 0 remain, then undefine |
| Remove attribute type | `undefine` | Deletes attribute from all entities | Data migration to drop attribute first |
| Remove relation type | `undefine` | Deletes all relation instances | Export relations, then undefine |
| Change entity type hierarchy | `redefine` | May require re-inserting entities | Data migration script required |
| Change attribute value type | `redefine` | Existing values may be incompatible | Export, transform, re-import |
| Remove role from relation | `redefine` | Existing role-players lose role | Verify no instances play that role |
| Change `@key` attribute | `redefine` | Key constraint changes | Verify no duplicate new-key values first |
| Change cardinality constraint | `redefine` | Existing data may violate new cardinality | Verify compliance before applying |

### 5.1 Unsafe Operation Procedure

For every unsafe migration:

1. **Write the paired data migration script** (`scripts/data-migrations/NNNN-*.sh` or `.sql`). This script must run before the schema change for removal operations, or after for additive changes.
2. **Take a backup** (`veracity-migrate apply` does this automatically).
3. **Run the data migration** (automatically invoked by `veracity-migrate apply` when the migration header declares `data-migration: <script>`).
4. **Apply the schema change**.
5. **Verify** with count + ID reconciliation.

**Migration file header for unsafe operations:**

```
# Migration NNNN: [description]
# Safety: UNSAFE
# Reason: [why it's unsafe]
# Data migration: scripts/data-migrations/NNNN-description.sh
# Undo: schemas/typedb/migrations/NNNN-undo-description.tql
# Tested on: [date, TypeDB version]
```

The migration tool reads these header comments and enforces the declared procedure — if `Safety: UNSAFE` and no `Data migration:` is declared, the tool halts with an error.

---

## 6. CI Integration

### 6.1 CI Pipeline Steps

Every pull request that modifies any file under `schemas/typedb/` runs the schema validation job:

```yaml
# .github/workflows/schema-validate.yml (or equivalent CI config)
schema-validate:
  runs-on: ubuntu-latest
  services:
    typedb:
      image: typedb/typedb:3.8.0
      ports: ["1729:1729"]
  steps:
    - name: Checkout
      uses: actions/checkout@v4

    - name: Build veracity-migrate
      run: cargo build --release -p veracity-migrate

    - name: Validate migrations
      run: |
        ./target/release/veracity-migrate validate \
          --typedb-host=localhost:1729 \
          --migrations-dir=schemas/typedb/migrations/

    - name: Validate canonical schema matches migrations
      run: |
        # veracity-migrate validate already does this comparison
        # Fails the job if hashes differ
```

**What CI catches:**
- TypeQL syntax errors in migration files (TypeDB refuses to apply them).
- Missing migration files (sequence gaps).
- Modified applied migrations (checksum change).
- Divergence between migrations result and canonical schema file.
- Unsafe migrations declared as safe (tool checks the header vs TypeQL content).

**What CI does not catch:**
- Data loss from incorrect data migration scripts (integration test, not schema validation).
- Performance regression from new inference rules (load testing, not CI).
- Incorrect inference semantics (code review).

### 6.2 Branch Policy

- The `main` branch always has a valid, validated schema.
- No PR may merge that breaks `veracity-migrate validate`.
- Schema migration PRs require review from at least one person familiar with TypeDB.

---

## 7. Rollback Strategy

TypeDB has no built-in rollback. A `define` cannot be undone by cancelling the transaction — once committed, the schema change is permanent. This is fundamental to TypeDB's design. Rollback is achieved through one of two approaches:

### 7.1 Undo Migration (Preferred for Safe Operations)

For safe operations (`define` adding new types), the inverse is `undefine`. The paired undo file is applied using `veracity-migrate rollback`:

```bash
$ veracity-migrate rollback

Rolling back migration 0007 (add-schema-metadata-entity)...
Applying undo file: 0007-undo-add-schema-metadata-entity.tql
  OK (180ms)
Removed migration 0007 from tracker
Schema version: 6
```

**Limitation:** Undo migrations for `define` operations work cleanly if no data was written using the new types. If entities of the new type already exist, `undefine` will fail — TypeDB refuses to remove a type that has instances. The operator must either accept that rollback is not possible (and instead write a forward migration that fixes the issue) or manually delete all instances of the new type first.

### 7.2 Restore from Backup (Required for Unsafe Operations)

For unsafe operations, the undo migration may not be able to restore lost data. The only complete rollback is restoring the TypeDB export taken immediately before the migration:

```bash
# Stop all services
systemctl stop veracity-api veracity-cdc

# Drop current database
typedb database delete --server=localhost:1729 --database=veracity

# Restore pre-migration backup
aws s3 cp s3://veracity-backups/typedb/pre-migration-0004-20260311.tql.gz /tmp/restore.tql.gz
typedb database create --server=localhost:1729 --database=veracity
typedb database schema set --server=localhost:1729 --database=veracity \
  --file=schemas/typedb/veracity-schema.tql  # This is the PRE-migration canonical schema
gunzip -c /tmp/restore.tql.gz | typedb database import --server=localhost:1729 \
  --database=veracity --file=-

# Revert PostgreSQL migration tracker
psql -c "DELETE FROM typedb_schema_migrations WHERE version = 4;"

# Restart services
systemctl start veracity-api veracity-cdc
```

**Pre-migration backup naming:** The migration tool names pre-migration backups with the migration version number: `pre-migration-NNNN-YYYYMMDD.tql.gz`. This makes it unambiguous which backup corresponds to which rollback scenario.

### 7.3 Rollback Decision Tree

```
Schema change went wrong. What to do?

Is any data written using the new schema?
├── No → Apply undo migration (Section 7.1)
└── Yes
    ├── Is the data migration reversible?
    │   ├── Yes → Write reverse data migration, then apply undo migration
    │   └── No → Restore from pre-migration backup (Section 7.2)
    │              Accept data loss for anything written since migration
    └── Is the schema change minor enough to fix forward?
        ├── Yes → Write a new migration (NNNN+1) that corrects the issue
        └── No → Restore from backup
```

---

## 8. Versioning and Consistency

### 8.1 Schema Version Sources

The schema version is tracked in two places. They must always agree:

| Source | Location | Updated by |
|---|---|---|
| PostgreSQL tracker | `typedb_schema_migrations` max `version` | `veracity-migrate apply` |
| TypeDB singleton | `schema-metadata` entity `schema-version` attribute | TypeQL in each migration |

The `veracity-migrate status` command compares both and reports if they diverge. Divergence between these two sources indicates a partial migration (TypeDB update succeeded but PG tracker write failed, or vice versa). The `repair` command resolves this:

```bash
# Mark migration as applied in tracker without re-executing (when TypeDB already has it)
veracity-migrate repair --version=4 --notes="Manual repair after PG connection failure during apply"
```

### 8.2 Startup Schema Version Check

The API server and CDC worker should verify the TypeDB schema version at startup against the version they were compiled to expect. This prevents the silent failure mode of deploying a new application version against a TypeDB database that still has an older schema.

```rust
// In API server startup (crates/api/src/main.rs)
let expected_schema_version: i64 = env!("EXPECTED_TYPEDB_SCHEMA_VERSION").parse()?;
let actual_version = typedb_client
    .query("match $m isa schema-metadata, has schema-version $v; fetch $v;")
    .await?
    .schema_version();

if actual_version != expected_schema_version {
    tracing::error!(
        expected = expected_schema_version,
        actual = actual_version,
        "TypeDB schema version mismatch — run veracity-migrate apply"
    );
    std::process::exit(1);
}
```

`EXPECTED_TYPEDB_SCHEMA_VERSION` is set as a build-time environment variable, bumped by the developer whenever the application code requires a specific schema version. This creates a hard linkage between application code and schema version.

---

## 9. Migration Checklist

Use this checklist for every schema migration PR:

**Before writing the migration:**
- [ ] Read the full type hierarchy in `veracity-schema.tql` to understand current state
- [ ] Check if existing entities need to be migrated (data migration required?)
- [ ] Classify the operation: SAFE or UNSAFE
- [ ] Check if existing inference functions in `veracity-functions.tql` need updating

**Writing the migration:**
- [ ] Migration file is named `NNNN-description.tql` with correct sequential number
- [ ] Migration file has the required comment header (purpose, safety, data migration, undo)
- [ ] For UNSAFE: paired undo file exists
- [ ] For UNSAFE: data migration script exists in `scripts/data-migrations/`
- [ ] Canonical `veracity-schema.tql` is updated to reflect the change
- [ ] If inference functions changed: `veracity-functions.tql` is updated

**Verification:**
- [ ] `veracity-migrate validate` passes locally
- [ ] CI schema validation passes
- [ ] For UNSAFE: data migration script tested in staging
- [ ] PR reviewed by someone familiar with TypeDB

**Deployment:**
- [ ] Pre-migration backup taken (automatic for UNSAFE migrations)
- [ ] Maintenance window scheduled if operation is disruptive
- [ ] Post-migration reconciliation run scheduled

---

*This document addresses architecture review finding D-08. It should be read alongside `schemas/typedb/veracity-schema.tql` (the canonical schema), docs/design/backup-recovery.md (pre-migration backup procedures), and docs/design/consistency-reconciliation.md (post-migration verification).*
