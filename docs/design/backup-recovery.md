# Backup and Recovery Strategy: Polyglot Persistence Layer

**Status:** Draft
**Date:** 2026-03-11
**Addresses:** D-04 (architecture review finding)
**Relates to:** ADR-0008 (Knowledge Graph), docs/design/cdc-pipeline.md

---

## Overview

The Veracity persistence layer comprises three systems with fundamentally different backup semantics:

- **PostgreSQL** — source of truth for all operational data and extracted artifacts. WAL-based PITR available. Standard pg_dump logical backup.
- **TypeDB** — derived knowledge graph (Evidence Graph + Research Graph). Can always be rebuilt from PostgreSQL via CDC backfill, but a rebuild takes hours. Full export only in TypeDB 3.x.
- **Redis** — ephemeral messaging layer. CDC event stream, pending queue state, sync cursors. RDB snapshot + AOF available.

**Design principle:** PostgreSQL is the authoritative source of truth. TypeDB and Redis are derivatives. Any failure scenario that loses PostgreSQL data is a data loss event. TypeDB and Redis failures are availability events — the graph can be rebuilt, the queues can be replayed. This asymmetry drives the entire backup strategy.

**TypeDB 3.x note:** TypeDB 3.x (the Rust-based rewrite) provides full database export to TypeQL format. As of the current release, incremental export is not supported — each backup is a complete dump of the database. This is documented in the TypeDB 3.x release notes and is a known limitation. Until incremental export is available, daily full exports are the only TypeDB backup mechanism.

---

## 1. PostgreSQL Backup

### 1.1 Continuous WAL Archiving (Primary)

WAL archiving provides continuous protection and point-in-time recovery (PITR) to any moment within the retention window.

**Configuration:**

```
# postgresql.conf
wal_level = replica
archive_mode = on
archive_command = 'aws s3 cp %p s3://veracity-backups/wal/%f'
archive_timeout = 60   # Force WAL segment rotation every 60 seconds
```

**Archive destination:** Object storage (S3-compatible). WAL segments are uploaded immediately on completion. The 60-second `archive_timeout` bounds the maximum data loss window to 60 seconds in a crash scenario — acceptable for investigative research data where write volume is modest.

**WAL retention:** 7 days of WAL in object storage. Combined with daily base backups (below), this allows PITR to any second within the last 7 days.

### 1.2 Daily Base Backup (pg_basebackup)

WAL archiving alone is not sufficient — PITR requires a base backup as the starting point. A daily base backup anchors each recovery.

**Schedule:** Daily at 02:00 UTC (low-traffic window).

**Command:**

```bash
pg_basebackup \
  --host=$PG_HOST \
  --username=$PG_BACKUP_USER \
  --format=tar \
  --gzip \
  --compress=9 \
  --wal-method=fetch \
  --checkpoint=fast \
  --label="daily-$(date +%Y%m%d)" \
  --pgdata=- | \
  aws s3 cp - s3://veracity-backups/pg-base/$(date +%Y%m%d).tar.gz
```

**Retention:** 30 days of daily base backups. Together with 7 days of WAL, any point in the last 7 days is recoverable. For older recovery, the corresponding daily base backup is the restore target (no WAL replay beyond the base).

### 1.3 Logical Backup (pg_dump, Secondary)

A weekly `pg_dump` provides a portable, schema-version-stable snapshot that can be restored into any PostgreSQL version without binary compatibility concerns.

**Schedule:** Weekly on Sunday at 03:00 UTC.

**Command:**

```bash
pg_dump \
  --host=$PG_HOST \
  --username=$PG_BACKUP_USER \
  --format=custom \
  --compress=9 \
  --no-password \
  veracity | \
  aws s3 cp - s3://veracity-backups/pg-logical/$(date +%Y%m%d).pgdump
```

**Retention:** 30 days (4 weekly snapshots minimum always available).

### 1.4 PostgreSQL Backup Summary

| Backup type | Frequency | Retention | Recovery target |
|---|---|---|---|
| WAL archiving | Continuous | 7 days | Any second in last 7 days |
| Base backup (pg_basebackup) | Daily | 30 days | Daily anchor for PITR |
| Logical dump (pg_dump) | Weekly | 30 days | Schema-version portable restore |

---

## 2. TypeDB Backup

### 2.1 Full Database Export (Primary and Only)

TypeDB 3.x does not support incremental export. The only backup mechanism is a full export of the database to TypeQL format, which can be replayed against a fresh TypeDB instance to reconstruct the graph exactly.

**Export command:**

```bash
typedb database export \
  --server=localhost:1729 \
  --database=veracity \
  --output=/tmp/typedb-export-$(date +%Y%m%d).tql.gz
```

The export produces a TypeQL script containing `insert` statements for every entity, relation, and attribute in the database. On a restored TypeDB instance, this is replayed to rebuild the graph.

**Schedule:** Daily at 03:30 UTC (after PostgreSQL base backup completes, before the coordinated backup window — see Section 4).

**Retention:** 30 days of daily exports.

**Export duration:** Export time scales with graph size. For a graph with 1 million entities and 5 million relations, expect 15-30 minutes. This should be measured and monitored; if exports approach 4 hours, the daily schedule must be revisited.

**Upload:**

```bash
aws s3 cp /tmp/typedb-export-$(date +%Y%m%d).tql.gz \
  s3://veracity-backups/typedb/$(date +%Y%m%d).tql.gz
rm /tmp/typedb-export-$(date +%Y%m%d).tql.gz
```

### 2.2 Rebuild from PostgreSQL (Secondary, Disaster Recovery)

Because TypeDB is a derived store — all evidence-graph content originates from PostgreSQL via CDC — the graph can always be rebuilt from PostgreSQL by running the CDC backfill scanner (see `cdc-pipeline.md`, Phase E). This is slower than restoring from an export but eliminates dependency on TypeDB backup freshness.

For the Research Graph (user-generated content: theories, reasoning chains, annotations), there is no PostgreSQL source to replay from. Research Graph data exists only in TypeDB. A TypeDB export is the only backup for Research Graph content — this backup must not be skipped.

**Rebuild estimate:** At 100 events/second CDC throughput (conservative), rebuilding 1 million entities from scratch takes approximately 3 hours. Plan recovery timelines accordingly.

### 2.3 TypeDB Backup Summary

| Backup type | Frequency | Retention | Notes |
|---|---|---|---|
| Full export (TypeQL) | Daily | 30 days | Only mechanism in TypeDB 3.x |
| Rebuild from PG via CDC | On demand | — | Evidence Graph only; Research Graph requires export |

---

## 3. Redis Backup

### 3.1 RDB Snapshots

Redis RDB snapshots provide point-in-time snapshots with low I/O overhead. For CDC event streams, a snapshot that is a few minutes old is acceptable — unprocessed events can be replayed from PostgreSQL.

**Configuration:**

```
# redis.conf
save 3600 1     # Snapshot if at least 1 key changed in 3600s
save 300 100    # Snapshot if at least 100 keys changed in 300s
save 60 10000   # Snapshot if at least 10000 keys changed in 60s

rdbcompression yes
rdbchecksum yes
dbfilename dump.rdb
dir /var/lib/redis
```

**Schedule:** RDB snapshots are triggered by Redis automatically per the `save` configuration. Additionally, a forced `BGSAVE` is triggered at the start of the coordinated backup window (see Section 4).

**Upload:** A cron job uploads the RDB file hourly:

```bash
redis-cli BGSAVE
sleep 5  # Allow background save to complete
aws s3 cp /var/lib/redis/dump.rdb \
  s3://veracity-backups/redis/rdb-$(date +%Y%m%dT%H).rdb
```

**Retention:** 24 hours of hourly RDB snapshots (24 files).

### 3.2 Append-Only File (AOF)

AOF logs every write operation, providing sub-second durability. This is the primary Redis durability mechanism for the CDC pipeline (addresses D-07).

**Configuration:**

```
# redis.conf
appendonly yes
appendfilename "appendonly.aof"
appendfsync everysec     # fsync every second — balance between durability and I/O
auto-aof-rewrite-percentage 100
auto-aof-rewrite-min-size 64mb
aof-rewrite-incremental-fsync yes
```

`appendfsync everysec` means at most 1 second of writes can be lost in a crash. This is acceptable: any events lost from the stream can be re-published from the PostgreSQL `cdc_sync_cursors` table and the staging event log.

**AOF upload:** AOF files are not uploaded continuously (they are large and grow constantly). Instead, after each AOF rewrite, the current AOF is backed up:

```bash
# Triggered after AOF rewrite completes (redis BGREWRITEAOF notification)
aws s3 cp /var/lib/redis/appendonly.aof \
  s3://veracity-backups/redis/aof-$(date +%Y%m%dT%H%M).aof.gz
```

**Retention:** 24 hours of AOF backups.

### 3.3 Redis Backup Summary

| Backup type | Frequency | Retention | Notes |
|---|---|---|---|
| RDB snapshot | Hourly (forced) + auto | 24 hours | Fast restore; some data loss possible |
| AOF | Continuous (1s fsync) | 24 hours | Durability layer; full replay possible |

---

## 4. Coordinated Backup

Getting a consistent snapshot across all three systems requires coordination. A naive approach (backup each system independently) risks capturing PostgreSQL after CDC events are emitted but before TypeDB has processed them, resulting in a backup set that requires repair on restore.

### 4.1 Consistency Window Strategy

The coordinated backup uses a **pause-snapshot-resume** approach. The consistency window is the time between CDC pause and resume — during this window, new extraction events are not processed (they accumulate in Redis Streams as normal, but TypeDB is not updated). This window should be as short as possible.

**Coordinated backup sequence:**

```
04:00 UTC — Coordinated backup begins
  1. Signal CDC worker: pause TypeDB sync (stop consuming from Redis Streams)
     - In-flight batch: complete it (max 30 seconds)
     - CDC worker enters "paused" state; new events queue in Redis Streams

  2. PostgreSQL PITR anchor:
     - Record current WAL LSN: SELECT pg_current_wal_lsn()
     - Run: SELECT pg_checkpoint() to flush dirty pages
     - Record LSN in backup manifest: backup_lsn, backup_at
     - pg_basebackup is already complete (ran at 02:00); WAL archiving is continuous

  3. TypeDB export (already complete from 03:30 run):
     - Verify export file exists and checksum matches
     - Record TypeDB export timestamp in backup manifest

  4. Redis consistent snapshot:
     - redis-cli BGSAVE (foreground wait)
     - Copy /var/lib/redis/dump.rdb to coordinated-backup location
     - Record Redis snapshot timestamp in backup manifest

  5. Write backup manifest:
     {
       "backup_id": "coordinated-20260311T0400",
       "pg_wal_lsn": "0/1A3BC40",
       "pg_base_backup": "s3://veracity-backups/pg-base/20260311.tar.gz",
       "typedb_export": "s3://veracity-backups/typedb/20260311.tql.gz",
       "redis_rdb": "s3://veracity-backups/redis/coordinated/20260311.rdb",
       "pg_backup_at": "2026-03-11T02:00:00Z",
       "typedb_export_at": "2026-03-11T03:30:00Z",
       "redis_snapshot_at": "2026-03-11T04:01:30Z",
       "consistency_note": "TypeDB export and PG base from same calendar day. Redis snapshot taken while CDC paused — no in-flight events between export and snapshot."
     }

  6. Resume CDC worker: resume consuming from Redis Streams
     - Events queued during pause are processed immediately
```

**Consistency window duration:** Steps 1–5 take approximately 2-3 minutes (pg_checkpoint + Redis BGSAVE are the limiting factors). TypeDB export is pre-completed. CDC is paused for less than 5 minutes.

**Consistency guarantee:** After restore, TypeDB and PostgreSQL may differ by at most the events that were in-flight during the pause window (which was empty, since the batch completed before pausing) plus any events processed between the TypeDB export (03:30) and the coordinated snapshot (04:00). This 30-minute gap means TypeDB lags PG by up to 30 minutes of CDC processing in the restored state. The recovery procedure accounts for this (see Section 5.4 — full disaster recovery).

### 4.2 Backup Manifest

Every coordinated backup produces a manifest uploaded to `s3://veracity-backups/manifests/YYYYMMDD.json`. The manifest is the authoritative record for restore operations. It references the exact backup artifacts and records the consistency state. The manifest is the first thing consulted in any recovery scenario.

---

## 5. Recovery Scenarios

### 5.1 PostgreSQL Crash (Primary Recovery)

**Scenario:** PostgreSQL data directory is corrupted or lost. TypeDB and Redis are healthy.

**Impact:** All operational data and extracted artifacts are inaccessible. Depending on crash timing, up to 60 seconds of data loss (WAL archive interval).

**Recovery procedure:**

```bash
# 1. Stop all services (API, CDC worker)
systemctl stop veracity-api veracity-cdc

# 2. Restore base backup from S3
aws s3 cp s3://veracity-backups/pg-base/$(date +%Y%m%d).tar.gz /tmp/pg-base.tar.gz
mkdir -p /var/lib/postgresql/data
tar -xzf /tmp/pg-base.tar.gz -C /var/lib/postgresql/data

# 3. Configure WAL recovery
cat > /var/lib/postgresql/data/recovery.conf << EOF
restore_command = 'aws s3 cp s3://veracity-backups/wal/%f %p'
recovery_target_time = '$(date -u +%Y-%m-%dT%H:%M:%SZ)'  # or specific PITR target
recovery_target_action = 'promote'
EOF

# 4. Start PostgreSQL — it will replay WAL automatically
systemctl start postgresql

# 5. Verify data integrity
psql -c "SELECT count(*) FROM articles; SELECT count(*) FROM extracted_entities;"

# 6. Restart API server
systemctl start veracity-api

# 7. TypeDB health check
# TypeDB is healthy — no action needed. CDC worker can resume.
systemctl start veracity-cdc
```

**TypeDB state after PG recovery:** TypeDB may be ahead of the recovered PostgreSQL state if WAL replay did not reach the crash point. Verify by comparing entity counts (see Section 5 of consistency-reconciliation.md). If TypeDB is ahead, run reconciliation in repair mode to remove orphaned entities.

**Recovery time objective (RTO):** 30-60 minutes (base restore + WAL replay).
**Recovery point objective (RPO):** 60 seconds maximum.

### 5.2 TypeDB Crash (Derived Store Recovery)

**Scenario:** TypeDB data directory is corrupted or lost. PostgreSQL and Redis are healthy.

**Impact:** Knowledge graph and inference unavailable. Graph queries and structural analysis fail. CDC worker is healthy but has no target.

**Option A: Restore from TypeDB export (preferred, faster):**

```bash
# 1. Stop CDC worker (prevent writes during restore)
systemctl stop veracity-cdc

# 2. Drop and recreate TypeDB database
typedb database delete --server=localhost:1729 --database=veracity
typedb database create --server=localhost:1729 --database=veracity

# 3. Apply schema
typedb database schema set --server=localhost:1729 --database=veracity \
  --file=schemas/typedb/veracity-schema.tql

# 4. Import latest export
aws s3 cp s3://veracity-backups/typedb/$(date +%Y%m%d).tql.gz /tmp/typedb-restore.tql.gz
gunzip /tmp/typedb-restore.tql.gz
typedb database import --server=localhost:1729 --database=veracity \
  --file=/tmp/typedb-restore.tql

# 5. Resume CDC worker — it will replay any events since the export
systemctl start veracity-cdc
```

**Option B: Full rebuild from PostgreSQL (slower, always available):**

```bash
# 1. Stop CDC worker
systemctl stop veracity-cdc

# 2. Drop and recreate TypeDB database
typedb database delete --server=localhost:1729 --database=veracity
typedb database create --server=localhost:1729 --database=veracity

# 3. Apply schema
typedb database schema set --server=localhost:1729 --database=veracity \
  --file=schemas/typedb/veracity-schema.tql

# 4. Run CDC backfill scanner from beginning (cursor = 0)
redis-cli DEL veracity:cdc:cursors  # Reset all cursors to force full replay
systemctl start veracity-cdc
# The backfill scanner replays all PostgreSQL rows in dependency order
# Monitor progress via /internal/cdc/health
```

**Recovery time objective:** Option A: 30-90 minutes. Option B: 2-8 hours depending on data volume.
**Recovery point objective:** Option A: at most 24 hours (last export). Option B: current (full rebuild).

**Important:** The Research Graph (theories, reasoning chains, annotations) can only be restored from Option A. Option B can only rebuild the Evidence Graph from PostgreSQL. If Research Graph data matters, Option A must be used or the research graph data is lost.

### 5.3 Redis Crash (Queue Recovery)

**Scenario:** Redis data is lost. PostgreSQL and TypeDB are healthy.

**Impact:** CDC event stream is gone. Pending events, sync cursors, DLQ entries, and `waitForSync` state are lost.

**Recovery procedure:**

```bash
# 1. Stop CDC worker
systemctl stop veracity-cdc

# Option A: Restore from AOF (minimal data loss)
aws s3 cp s3://veracity-backups/redis/aof-latest.aof.gz /tmp/redis.aof.gz
gunzip /tmp/redis.aof.gz
cp /tmp/redis.aof /var/lib/redis/appendonly.aof
systemctl start redis

# Option B: Restore from RDB (fast, up to 1 hour loss)
aws s3 cp s3://veracity-backups/redis/rdb-$(date +%Y%m%dT%H).rdb /var/lib/redis/dump.rdb
systemctl start redis

# 2. Identify events that were in-flight at crash time
# The CDC worker uses the cdc_sync_cursors PostgreSQL table to track
# what has been successfully synced. Query it:
psql -c "SELECT table_name, last_synced_id, last_synced_at FROM cdc_sync_cursors;"

# 3. Re-publish unprocessed events from PG staging table
# Events after last_synced_id were not processed — trigger backfill from that cursor:
redis-cli HSET veracity:cdc:cursors articles <last_synced_id>
redis-cli HSET veracity:cdc:cursors extracted_entities <last_synced_id>
# ... for each table

# 4. Start CDC worker — backfill scanner picks up from cursors
systemctl start veracity-cdc
```

**DLQ recovery:** DLQ entries stored in Redis are lost in a Redis crash. This is addressed by O-04 (DLQ should be stored in PostgreSQL). Until O-04 is implemented, accept that DLQ entries may be lost in a Redis crash. The events can be reprocessed from PostgreSQL — they were not lost, only the DLQ metadata is gone.

**Recovery time objective:** 10-20 minutes (Redis restart + cursor reconciliation).
**Recovery point objective:** At most 1 second (AOF with everysec) for queue state; underlying data in PG and TypeDB is unaffected.

### 5.4 Full Disaster Recovery

**Scenario:** All three systems are lost (datacenter failure, catastrophic corruption). Restoring from coordinated backup.

**Recovery order:** PostgreSQL must be restored first (source of truth). TypeDB second. Redis last.

```bash
# Step 1: Identify the recovery target
# Download and inspect the backup manifest
BACKUP_DATE="20260311"  # or whichever date
aws s3 cp s3://veracity-backups/manifests/${BACKUP_DATE}.json /tmp/manifest.json
cat /tmp/manifest.json

# Step 2: Restore PostgreSQL (per Section 5.1)
# Use the base backup referenced in the manifest, replay WAL to manifest.pg_wal_lsn

# Step 3: Restore TypeDB from export referenced in manifest
TYPEDB_EXPORT=$(jq -r .typedb_export /tmp/manifest.json)
aws s3 cp $TYPEDB_EXPORT /tmp/typedb-restore.tql.gz
typedb database delete --server=localhost:1729 --database=veracity
typedb database create --server=localhost:1729 --database=veracity
typedb database schema set --server=localhost:1729 --database=veracity \
  --file=schemas/typedb/veracity-schema.tql
gunzip -c /tmp/typedb-restore.tql.gz | typedb database import \
  --server=localhost:1729 --database=veracity --file=-

# Step 4: Restore Redis from coordinated RDB snapshot referenced in manifest
REDIS_RDB=$(jq -r .redis_rdb /tmp/manifest.json)
aws s3 cp $REDIS_RDB /var/lib/redis/dump.rdb
systemctl start redis

# Step 5: Gap remediation
# The TypeDB export (03:30) predates the coordinated snapshot (04:00).
# Up to 30 minutes of CDC events may have been processed between the export and the snapshot.
# The CDC worker re-processes these events automatically once it starts:
# - Redis Streams will be empty (restored from snapshot before the gap)
# - The backfill scanner will detect the gap via cdc_sync_cursors and re-emit events

# Step 6: Start all services
systemctl start veracity-api
systemctl start veracity-cdc

# Step 7: Run reconciliation to verify consistency
veracity-reconcile --mode=count --alert-threshold=1.0
```

**Recovery time objective:** 2-4 hours (PG WAL replay + TypeDB import + gap remediation).
**Recovery point objective:** At most 1 hour (coordinated backup window).

---

## 6. Backup Verification and Restore Drills

### 6.1 Automated Backup Verification

Every backup must be verified — an unverified backup is not a backup. The following checks run automatically after each backup job:

**PostgreSQL:**
```bash
# Verify WAL archive is current (last segment < 5 minutes old)
LATEST_WAL=$(aws s3 ls s3://veracity-backups/wal/ | sort | tail -1 | awk '{print $4}')
LATEST_TS=$(aws s3 ls s3://veracity-backups/wal/$LATEST_WAL --recursive | awk '{print $1" "$2}')
# Alert if > 5 minutes old

# Verify base backup integrity
aws s3 cp s3://veracity-backups/pg-base/$(date +%Y%m%d).tar.gz - | tar -tzf - > /dev/null
echo "PG base backup: OK"
```

**TypeDB:**
```bash
# Verify export is non-empty and valid TypeQL
aws s3 cp s3://veracity-backups/typedb/$(date +%Y%m%d).tql.gz - | \
  gunzip | head -100 | grep -c "^insert" > /dev/null
echo "TypeDB export: entity count line present"

# Verify checksum matches stored value
STORED_CHECKSUM=$(aws s3 cp s3://veracity-backups/typedb/$(date +%Y%m%d).sha256 -)
ACTUAL_CHECKSUM=$(aws s3 cp s3://veracity-backups/typedb/$(date +%Y%m%d).tql.gz - | sha256sum | awk '{print $1}')
[ "$STORED_CHECKSUM" = "$ACTUAL_CHECKSUM" ] && echo "TypeDB checksum: OK"
```

**Redis:**
```bash
# Verify RDB file is valid
redis-check-rdb /tmp/latest-rdb.rdb && echo "Redis RDB: OK"
```

### 6.2 Restore Drills

Restore drills validate that the backup artifacts are actually usable. An automated drill runs weekly in a dedicated restore environment (separate from production).

**Weekly automated drill (PG):**
1. Provision fresh PostgreSQL instance.
2. Restore from latest base backup + WAL replay.
3. Run integrity checks: row counts per table match expected range.
4. Compare spot-check values against production (3 random articles, 10 random entities).
5. Record drill result and duration in the monitoring dashboard.
6. Tear down restore environment.

**Monthly manual drill (full stack):**
1. Operator follows the full disaster recovery procedure (Section 5.4) in the staging environment.
2. Validate that all three systems are consistent post-restore.
3. Run reconciliation tool (see consistency-reconciliation.md) to verify PG↔TypeDB consistency.
4. Document findings and update runbook if the procedure needed corrections.
5. Target: full restore complete in < 4 hours.

**Drill results are tracked.** If a drill fails, a P1 incident is filed and the backup procedure is corrected before the next production backup window.

---

## 7. Retention Policy

| System | Backup type | Retention |
|---|---|---|
| PostgreSQL | Daily base backup | 30 days |
| PostgreSQL | WAL archives | 7 days |
| PostgreSQL | Weekly logical dump | 30 days |
| TypeDB | Daily full export | 30 days |
| Redis | Hourly RDB snapshot | 24 hours |
| Redis | AOF backups | 24 hours |
| All | Coordinated backup manifests | 30 days |

**Storage cost estimate:** At 10 GB PostgreSQL, 5 GB TypeDB export, and 500 MB Redis RDB, 30 days of daily backups costs approximately 450 GB of object storage. WAL at 1 GB/day for 7 days adds 7 GB. Total: ~457 GB — well within standard S3 tiers at negligible cost.

**Lifecycle rules (S3):**

```json
{
  "Rules": [
    {
      "Prefix": "pg-base/",
      "Expiration": { "Days": 30 }
    },
    {
      "Prefix": "wal/",
      "Expiration": { "Days": 7 }
    },
    {
      "Prefix": "typedb/",
      "Expiration": { "Days": 30 }
    },
    {
      "Prefix": "redis/",
      "Expiration": { "Days": 1 }
    },
    {
      "Prefix": "manifests/",
      "Expiration": { "Days": 30 }
    }
  ]
}
```

---

## 8. Operational Responsibilities

| Task | Owner | Frequency |
|---|---|---|
| Monitor backup job success/failure | SRE (automated alert) | Continuous |
| Review backup verification results | SRE | Daily |
| Run automated restore drill (PG) | Automated (CI/cron) | Weekly |
| Run full-stack restore drill | Operator | Monthly |
| Review and rotate backup encryption keys | Security/SRE | Quarterly |
| Review retention policy vs storage costs | SRE | Quarterly |

**Backup failure alert:** If any backup job fails, the monitoring system fires a P2 alert. If two consecutive daily backups fail, the alert escalates to P1. A single missed backup does not trigger an incident as long as WAL archiving remains healthy.

---

*This document addresses architecture review finding D-04. It should be read alongside docs/design/cdc-pipeline.md for the CDC backfill recovery mechanism and docs/design/consistency-reconciliation.md for post-recovery verification.*
