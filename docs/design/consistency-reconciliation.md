# PG↔TypeDB Consistency Reconciliation

**Status:** Draft
**Date:** 2026-03-11
**Addresses:** D-06 (architecture review finding)
**Relates to:** ADR-0008 (Knowledge Graph), docs/design/cdc-pipeline.md, docs/design/backup-recovery.md

---

## Overview

PostgreSQL and TypeDB must stay in sync. The CDC pipeline (docs/design/cdc-pipeline.md) is the mechanism that keeps them aligned, but it can fail silently in several ways:

- A transformer bug inserts the wrong data into TypeDB without raising an error.
- A CDC event is lost due to a Redis crash (before D-07 is fixed).
- A partial batch fails and the DLQ is not triaged promptly.
- A TypeDB schema migration causes inserts to succeed but not bind correctly.
- A delete event is not propagated (D-02 gap).
- A backfill after disaster recovery replays from the wrong cursor.

In all these cases, PostgreSQL and TypeDB diverge silently. The only way to detect this is active, scheduled comparison. Without it, inference rules run over stale or corrupted data and return wrong results — with no error visible to the user or operator.

**Design principle:** PostgreSQL is the source of truth. TypeDB is correct if and only if its content can be derived from PostgreSQL. Any discrepancy is resolved in PostgreSQL's favor.

---

## 1. Architecture

The reconciliation system is a standalone Rust CLI tool (`veracity-reconcile`) that connects to both databases and performs structured comparisons at three levels of depth. It can be run as a scheduled job (via cron or a systemd timer) or manually by an operator.

```
veracity-reconcile [OPTIONS] --mode=<count|id|hash|repair>

Options:
  --mode <mode>              Reconciliation depth (default: count)
  --entity-type <type>       Limit to a specific entity type (default: all)
  --user-id <uuid>           Limit to a specific user (default: all)
  --dry-run                  Report divergence but do not repair
  --alert-threshold <pct>    Divergence % that triggers alert (default: 0.1)
  --page-threshold <pct>     Divergence % that triggers page (default: 1.0)
  --output <json|text>       Output format (default: text)
  --pg-url <url>             PostgreSQL connection string
  --typedb-host <host>       TypeDB server host (default: localhost:1729)
  --typedb-database <name>   TypeDB database name (default: veracity)
```

**Source of truth for entity counts:** PostgreSQL `extracted_entities`, `claims`, `entity_links`, `articles`, and `workspaces` tables. TypeDB entity and relation type counts queried via TypeQL `match $e isa <type>; count;`.

---

## 2. Count Reconciliation

**Depth:** Shallow — compares total counts only, not individual entities.
**Schedule:** Hourly (fast, low cost).
**Purpose:** Detect bulk divergence quickly. A count mismatch proves something went wrong. A count match does not prove everything is correct (IDs may differ).

### 2.1 Entity Count Queries

**PostgreSQL query per entity type:**

```sql
-- Person count
SELECT count(*) FROM extracted_entities WHERE entity_type = 'person';

-- Organization count
SELECT count(*) FROM extracted_entities WHERE entity_type IN ('organization');

-- Event count
SELECT count(*) FROM extracted_entities WHERE entity_type = 'event';

-- Concept count
SELECT count(*) FROM extracted_entities WHERE entity_type IN ('concept', 'idea');

-- Catch-all (extracted-entity)
SELECT count(*) FROM extracted_entities
  WHERE entity_type NOT IN ('person', 'organization', 'location', 'geo_location', 'event', 'concept', 'idea');

-- Source document count
SELECT count(*) FROM articles;

-- Claim count
SELECT count(*) FROM claims;

-- Entity link count
SELECT count(*) FROM entity_links;

-- Workspace count
SELECT count(*) FROM workspaces;
```

**TypeDB query per entity type:**

```typeql
# Person count
match $e isa person; count;

# Organization count
match $e isa organization; count;

# Source document count
match $e isa source-document; count;

# Claim count
match $e isa claim; count;

# Entity link count
match $r isa entity-link; count;

# Workspace count
match $e isa workspace; count;
```

### 2.2 Count Reconciliation Report

```
=== Count Reconciliation — 2026-03-11T10:00:00Z ===

Entity Type         PG Count    TypeDB Count    Delta    Delta%    Status
person              12,847      12,843          -4       -0.031%   WARNING
organization        8,412       8,412           0        0.000%    OK
event               3,201       3,201           0        0.000%    OK
source-document     45,332      45,332          0        0.000%    OK
claim               89,201      89,197          -4       -0.004%   WARNING
entity-link         34,567      34,567          0        0.000%    OK
workspace           1,204       1,204           0        0.000%    OK

Overall divergence: 0.005%
Alert threshold: 0.1% — NOT triggered
Page threshold: 1.0% — NOT triggered
```

### 2.3 Alert Thresholds

| Divergence | Action |
|---|---|
| 0% | OK — no action |
| > 0 but < 0.1% | Log warning; no alert |
| >= 0.1% | Alert (Slack/webhook) — investigate |
| >= 1.0% | Page on-call operator — immediate investigation |
| >= 10% | Critical — CDC pipeline likely broken; halt new deployments |

---

## 3. ID Reconciliation

**Depth:** Medium — compares entity ID sets, finding entities present in one system but not the other.
**Schedule:** Daily at 05:00 UTC (after backup window).
**Purpose:** Find specific orphaned or missing entities that count reconciliation misses.

### 3.1 ID Set Extraction

**PostgreSQL — extract all entity IDs:**

```sql
-- All entity IDs (streamed, ordered for merge comparison)
SELECT id::text AS entity_id, entity_type, user_id, created_at
FROM extracted_entities
ORDER BY id;

-- All document IDs
SELECT id::text AS document_id, user_id, created_at
FROM articles
ORDER BY id;

-- All claim IDs
SELECT id::text AS claim_id, user_id, created_at
FROM claims
ORDER BY id;
```

**TypeDB — extract all entity IDs:**

```typeql
# All entity IDs (evidence-entity covers all subtypes polymorphically)
match
  $e isa evidence-entity, has entity-id $id;
fetch
  $id;

# All document IDs
match
  $d isa source-document, has document-id $id;
fetch
  $id;

# All claim IDs
match
  $c isa claim, has claim-id $id;
fetch
  $id;
```

### 3.2 Set Difference Computation

The reconciler streams both ID sets sorted by ID, performs a merge-join comparison, and identifies:

1. **PG-only (missing from TypeDB):** Entity exists in PostgreSQL but not TypeDB. CDC event was dropped or not yet processed.
2. **TypeDB-only (orphaned in TypeDB):** Entity exists in TypeDB but not PostgreSQL. This should not happen — PostgreSQL is the write authority for the Evidence Graph. This indicates a CDC bug that wrote to TypeDB without a corresponding PG row, or a hard delete in PG that was not propagated to TypeDB (D-02 gap).

**Report format:**

```
=== ID Reconciliation — 2026-03-11T05:00:00Z ===

Entity Type: person
  PG count:     12,847
  TypeDB count: 12,843
  PG-only:      4 entities (missing from TypeDB)
    - entity_id: a3f7c...   created_at: 2026-03-10T22:41:13Z   user_id: u-001
    - entity_id: b8e2d...   created_at: 2026-03-10T23:15:07Z   user_id: u-001
    - entity_id: c1a9f...   created_at: 2026-03-11T00:03:44Z   user_id: u-002
    - entity_id: d4b6e...   created_at: 2026-03-11T01:29:55Z   user_id: u-003
  TypeDB-only:  0 entities (orphaned in TypeDB)

Repair recommendation: re-trigger CDC for 4 PG-only entities
```

### 3.3 Large-Scale ID Reconciliation

For databases with millions of entities, fetching all IDs into memory is impractical. The reconciler uses a streaming merge approach:

1. Query PostgreSQL with a server-side cursor, yielding IDs in sorted batches of 10,000.
2. Query TypeDB with paginated `offset/limit` fetches, yielding IDs in sorted batches of 10,000.
3. Merge both sorted streams, emitting differences as they are found.
4. Memory usage: O(batch size) = O(10,000 IDs) regardless of total count.

For very large databases (> 10 million entities), ID reconciliation can be limited to a specific user or entity type using the `--entity-type` and `--user-id` flags to scope the comparison.

---

## 4. Hash Reconciliation

**Depth:** Deep — computes an attribute hash for each entity in both systems and compares.
**Schedule:** Weekly on Sunday at 06:00 UTC.
**Purpose:** Detect attribute corruption — cases where an entity exists in both systems but has different attribute values (wrong data written by transformer bug, partial attribute update, etc.).

### 4.1 Hash Computation

For each entity, compute a canonical hash of its key attributes. The hash must be computed identically in both Rust (for PostgreSQL) and TypeQL (for TypeDB).

**Hash function:** SHA-256 of a canonical JSON representation of key attributes, sorted alphabetically by key.

**PostgreSQL hash for a person:**

```sql
SELECT
  id::text AS entity_id,
  encode(
    sha256(
      (json_build_object(
        'entity_id', id::text,
        'entity_type', entity_type,
        'name', name,
        'lifecycle_state', lifecycle_state,
        'user_id', user_id::text
      )::text)::bytea
    ),
    'hex'
  ) AS attr_hash
FROM extracted_entities
WHERE entity_type = 'person'
ORDER BY id;
```

**TypeDB hash for a person:**

```typeql
match
  $e isa person,
    has entity-id $id,
    has name $name,
    has lifecycle-state $state,
    has user-id $uid;
fetch
  $id; $name; $state; $uid;
```

The Rust reconciler receives the TypeDB attributes, sorts them canonically, and computes the same SHA-256 hash for comparison.

### 4.2 Hash Reconciliation Scope

Full hash reconciliation over all entities is expensive (requires reading every attribute from both databases). The weekly run uses sampling:

- **Random 1% sample** of all entity IDs for broad coverage.
- **100% of entities modified in the last 7 days** (high-risk window, catches recent transformer bugs).
- **All entities flagged by a previous ID reconciliation** (PG-only entities that were repaired).

### 4.3 Critical Entities

Certain entities are always hash-reconciled regardless of sampling, because their correctness is critical to inference:

- Entities involved in active lifecycle transitions (negation, retraction) in the last 7 days.
- Entities linked to theories marked `high-confidence` by any user.
- Any entity where the previous week's hash reconciliation found a mismatch.

---

## 5. Repair Strategy

The reconciler supports a `--mode=repair` flag that automatically fixes detected divergences. The repair strategy always defers to PostgreSQL as the source of truth.

### 5.1 PG has entity, TypeDB does not (missing from TypeDB)

**Cause:** CDC event was dropped (Redis crash, DLQ not triaged) or CDC backfill was incomplete.

**Repair action:** Re-trigger CDC for the missing entity IDs. The reconciler inserts a synthetic CDC event into the Redis stream for each missing entity, as if the original extraction had just occurred. The CDC worker processes these events normally.

```rust
// Reconciler repair: re-trigger CDC for missing entity
let event = CdcEvent {
    event_type: "extraction_batch_ready",
    source_table: "extracted_entities",
    entity_ids: missing_ids,
    user_id: entity.user_id,
    reconciliation_triggered: true,  // Flag for audit trail
};
redis.xadd("veracity:cdc:events", "*", &event).await?;
```

**Idempotency:** The CDC transformer uses `not { ... }` guards for all inserts — re-triggering a CDC event for an entity that already exists in TypeDB produces no effect.

### 5.2 TypeDB has entity, PG does not (orphaned in TypeDB)

**Cause:** This should not happen in normal operation. Possible causes: CDC bug that wrote directly to TypeDB without a PG row, manual TypeDB intervention by an operator, or a PG hard delete that was not propagated (D-02 gap).

**Repair action:** Delete the orphaned entity from TypeDB. PostgreSQL is authoritative. An entity without a PG record has no legitimate provenance in the system.

```typeql
# Delete orphaned entity (and all its relations via TypeDB cascade)
match
  $e isa evidence-entity, has entity-id "orphan-uuid";
delete
  $e isa evidence-entity;
```

**Operator confirmation required:** Because deletion is destructive, `--mode=repair` for TypeDB-only entities requires an additional `--confirm-delete` flag. Without it, the repair run reports the orphans but does not delete them. This prevents accidental bulk deletion if the reconciler's PostgreSQL query is incorrectly scoped.

### 5.3 Attribute mismatch (hash differs)

**Cause:** Transformer bug wrote wrong attribute value, partial attribute update, or manual TypeDB edit.

**Repair action:** Update TypeDB attributes to match PostgreSQL.

```typeql
# Update person name from PostgreSQL value
match
  $e isa person, has entity-id "ent-uuid", has name $old-name;
delete
  $e has name $old-name;
insert
  $e has name "Correct Name From PG";
```

**Audit trail:** All repair operations are logged with the entity ID, what changed, old value, new value, and the reconciliation run ID. This log is written to the `reconciliation_repairs` PostgreSQL table for durability.

### 5.4 Repair Precedence Rules

When multiple repair actions are needed, apply in this order to avoid dependency violations:

1. Insert missing entities (entities first, so relations have role-players).
2. Insert missing relations.
3. Update mismatched attributes.
4. Delete orphaned relations (before deleting entities they depend on).
5. Delete orphaned entities.

---

## 6. Alerting

### 6.1 Alert Thresholds (configurable)

| Condition | Threshold | Severity | Action |
|---|---|---|---|
| Count divergence | > 0.1% of any entity type | Warning | Slack notification |
| Count divergence | > 1.0% of any entity type | Critical | Page on-call |
| ID reconciliation finds PG-only | > 0 entities older than 1 hour | Warning | Slack notification |
| ID reconciliation finds TypeDB-only | > 0 entities | Critical | Page on-call (should not happen) |
| Hash mismatch | > 0 entities | Warning | Slack notification |
| Hash mismatch | > 0.1% of sampled entities | Critical | Page on-call |
| Reconciliation job fails to complete | Any | Critical | Page on-call |

**Rationale for TypeDB-only criticality:** An entity in TypeDB with no PG record is a data integrity violation, not a sync lag. It should never occur under normal operation and always indicates a bug or unauthorized modification.

### 6.2 Alert Payload

```json
{
  "alert": "pg_typedb_count_divergence",
  "severity": "warning",
  "entity_type": "person",
  "pg_count": 12847,
  "typedb_count": 12843,
  "delta": -4,
  "delta_pct": -0.031,
  "threshold_pct": 0.1,
  "reconciliation_run_id": "rec-uuid",
  "timestamp": "2026-03-11T10:00:00Z",
  "runbook": "https://docs.veracity.internal/runbooks/cdc-divergence"
}
```

### 6.3 Reconciliation Run Tracking

Every reconciliation run is recorded in the `reconciliation_runs` PostgreSQL table:

```sql
CREATE TABLE reconciliation_runs (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    run_mode TEXT NOT NULL,           -- 'count', 'id', 'hash', 'repair'
    started_at TIMESTAMPTZ NOT NULL,
    completed_at TIMESTAMPTZ,
    status TEXT NOT NULL,             -- 'running', 'completed', 'failed'
    entity_types_checked TEXT[],
    total_pg_entities BIGINT,
    total_typedb_entities BIGINT,
    pg_only_count BIGINT DEFAULT 0,
    typedb_only_count BIGINT DEFAULT 0,
    hash_mismatch_count BIGINT DEFAULT 0,
    repairs_applied BIGINT DEFAULT 0,
    max_divergence_pct DOUBLE PRECISION,
    alert_fired BOOLEAN DEFAULT FALSE,
    error_message TEXT
);
```

---

## 7. Implementation

### 7.1 Rust CLI (`veracity-reconcile`)

**Crate location:** `crates/reconcile/` (standalone binary, not part of the API server).

**Dependencies:**
- `tokio-postgres` — async PostgreSQL queries with server-side cursors.
- TypeDB Rust driver — async TypeDB queries.
- `sha2` — SHA-256 hashing.
- `clap` — CLI argument parsing.
- `serde_json` — canonical JSON serialization for hash computation.
- `reqwest` — webhook delivery for alerts.

**Crate structure:**

```
crates/reconcile/
├── main.rs                 # CLI entry point, argument parsing
├── pg.rs                   # PostgreSQL connection and queries
├── typedb.rs               # TypeDB connection and queries
├── count.rs                # Count reconciliation logic
├── id_set.rs               # ID set comparison (streaming merge)
├── hash.rs                 # Hash computation and comparison
├── repair.rs               # Repair action execution
├── alert.rs                # Alert dispatch (webhook/Slack)
└── report.rs               # Report formatting (text/JSON)
```

### 7.2 Scheduled Execution

**Cron schedule (in docker-compose or systemd):**

```
# Count reconciliation — hourly
0 * * * * /usr/local/bin/veracity-reconcile --mode=count --output=json >> /var/log/reconcile-count.log 2>&1

# ID reconciliation — daily at 05:00
0 5 * * * /usr/local/bin/veracity-reconcile --mode=id --output=json >> /var/log/reconcile-id.log 2>&1

# Hash reconciliation — weekly on Sunday at 06:00
0 6 * * 0 /usr/local/bin/veracity-reconcile --mode=hash --output=json >> /var/log/reconcile-hash.log 2>&1
```

**Post-repair verification:** After any `--mode=repair` run, automatically re-run `--mode=count` to verify the repair had the intended effect.

### 7.3 Manual Operator Workflow

**Investigating a divergence alert:**

```bash
# 1. Check count reconciliation details
veracity-reconcile --mode=count --output=json | jq .

# 2. Find specific missing entities
veracity-reconcile --mode=id --entity-type=person --output=json | jq .pg_only

# 3. Check attributes on a specific entity
veracity-reconcile --mode=hash --entity-type=person \
  --entity-ids=a3f7c...,b8e2d... --output=json

# 4. Dry-run repair to see what would be changed
veracity-reconcile --mode=repair --dry-run --output=json

# 5. Apply repair
veracity-reconcile --mode=repair --output=json

# 6. Verify repair was effective
veracity-reconcile --mode=count --output=json
```

**Scoping to a specific user (for support cases):**

```bash
veracity-reconcile --mode=id --user-id=u-001 --output=json
```

---

## 8. Relationship to Other Systems

**CDC Pipeline (cdc-pipeline.md):** Reconciliation detects failures in the CDC pipeline but does not replace it. If reconciliation repeatedly finds divergences that repair cannot keep up with, the root cause is in the CDC pipeline and must be fixed there.

**Backup Recovery (backup-recovery.md):** After any disaster recovery restore, run a full reconciliation before reopening the system to users. The restore procedure explicitly requires this verification step.

**TypeDB Schema Migration (schema-migration.md):** After any schema migration that changes entity or relation types, run a full count + ID reconciliation to verify the migration did not corrupt existing data.

**DELETE Propagation (D-02):** Until D-02 (delete event handling) is implemented, TypeDB-only orphans will accumulate whenever entities are deleted from PostgreSQL. The reconciler's TypeDB-only detection + repair path handles this as a compensating control. When D-02 is implemented, TypeDB-only entities should drop to zero.

---

*This document addresses architecture review finding D-06. See also docs/design/cdc-pipeline.md for the CDC pipeline this reconciles against, and docs/design/backup-recovery.md for post-restore verification procedures.*
