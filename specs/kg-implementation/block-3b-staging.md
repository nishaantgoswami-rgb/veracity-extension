# Block 3b: Staging Publisher (staging/publisher.rs)

## Overview

Implement the staging publisher that bridges PostgreSQL triggers and Redis Streams. It polls the `cdc_staging_events` table for unpublished rows and publishes them to the `veracity:cdc:events` Redis stream via XADD. This component also requires the PG migration that creates the CDC staging and infrastructure tables, plus the trigger functions.

No TypeDB interaction in this sub-task. This is purely PG polling + Redis XADD.

## References

- Parent spec: `specs/kg-implementation/block-3-cdc-pipeline.md` (Components 1, 2, 6)
- Redis Streams API: `redis` crate 0.27.x — `XADD` command
- PostgreSQL schema: `crates/core/src/storage/postgres/schema.sql`

## Files to Create

```
crates/cdc-worker/src/staging/
├── mod.rs
└── publisher.rs

crates/core/src/storage/postgres/migrations/
└── 0002_cdc_tables.sql
```

## Implementation Details

### 1. PG Migration: `0002_cdc_tables.sql`

This migration creates all CDC infrastructure tables plus the new extraction tables that the pipeline consumes. Include ALL of the following:

#### `extracted_entities` table

```sql
CREATE TABLE IF NOT EXISTS extracted_entities (
    id               UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id          UUID        NOT NULL,
    workspace_id     UUID        REFERENCES workspaces(id) ON DELETE SET NULL,
    batch_id         UUID        NOT NULL,
    name             TEXT        NOT NULL,
    aliases          JSONB       NOT NULL DEFAULT '[]',
    description      TEXT,
    entity_type      TEXT        NOT NULL,
    lifecycle_state  TEXT        NOT NULL DEFAULT 'active',
    created_at       TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_extracted_entities_user_id     ON extracted_entities(user_id);
CREATE INDEX IF NOT EXISTS idx_extracted_entities_batch_id    ON extracted_entities(batch_id);
CREATE INDEX IF NOT EXISTS idx_extracted_entities_entity_type ON extracted_entities(entity_type);
```

#### `entity_links` table

```sql
CREATE TABLE IF NOT EXISTS entity_links (
    id                 UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id            UUID        NOT NULL,
    workspace_id       UUID        REFERENCES workspaces(id) ON DELETE SET NULL,
    batch_id           UUID        NOT NULL,
    subject_entity_id  UUID        NOT NULL REFERENCES extracted_entities(id) ON DELETE CASCADE,
    object_entity_id   UUID        NOT NULL REFERENCES extracted_entities(id) ON DELETE CASCADE,
    link_type          TEXT        NOT NULL,
    article_id         UUID        REFERENCES articles(id) ON DELETE SET NULL,
    source_location    TEXT,
    extraction_method  TEXT        NOT NULL DEFAULT 'llm',
    confidence         REAL        NOT NULL DEFAULT 0.5,
    extracted_at       TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    lifecycle_state    TEXT        NOT NULL DEFAULT 'active',
    created_at         TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_entity_links_user_id           ON entity_links(user_id);
CREATE INDEX IF NOT EXISTS idx_entity_links_batch_id          ON entity_links(batch_id);
CREATE INDEX IF NOT EXISTS idx_entity_links_subject_entity_id ON entity_links(subject_entity_id);
CREATE INDEX IF NOT EXISTS idx_entity_links_object_entity_id  ON entity_links(object_entity_id);
```

#### `evidence_lifecycle_events` table

```sql
CREATE TABLE IF NOT EXISTS evidence_lifecycle_events (
    id               UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id          UUID        NOT NULL,
    transition_type  TEXT        NOT NULL,
    target_entity_id UUID,
    target_claim_id  UUID,
    target_link_id   UUID,
    actor_entity_id  UUID,
    transition_reason TEXT,
    transitioned_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    created_at       TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_lifecycle_events_user_id          ON evidence_lifecycle_events(user_id);
CREATE INDEX IF NOT EXISTS idx_lifecycle_events_target_entity_id ON evidence_lifecycle_events(target_entity_id);
CREATE INDEX IF NOT EXISTS idx_lifecycle_events_target_claim_id  ON evidence_lifecycle_events(target_claim_id);
CREATE INDEX IF NOT EXISTS idx_lifecycle_events_transition_type  ON evidence_lifecycle_events(transition_type);
```

#### `cdc_staging_events` table

```sql
CREATE TABLE IF NOT EXISTS cdc_staging_events (
    id             BIGSERIAL   PRIMARY KEY,
    event_type     TEXT        NOT NULL,
    source_table   TEXT        NOT NULL,
    batch_id       UUID        NOT NULL,
    user_id        UUID        NOT NULL,
    workspace_id   UUID,
    row_count      INTEGER,
    min_created_at TIMESTAMPTZ,
    max_created_at TIMESTAMPTZ,
    published      BOOLEAN     NOT NULL DEFAULT FALSE,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS cdc_staging_events_unpublished
    ON cdc_staging_events (id)
    WHERE published = FALSE;
```

#### `cdc_dead_letter_queue` table

```sql
CREATE TABLE IF NOT EXISTS cdc_dead_letter_queue (
    id              BIGSERIAL   PRIMARY KEY,
    event_id        TEXT        NOT NULL,
    event_type      TEXT        NOT NULL,
    source_table    TEXT        NOT NULL,
    payload         JSONB       NOT NULL,
    error_message   TEXT        NOT NULL,
    error_class     TEXT        NOT NULL,
    stack_trace     TEXT,
    retry_count     INTEGER     NOT NULL DEFAULT 0,
    first_failed_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    last_failed_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    consumer_id     TEXT        NOT NULL,
    resolved        BOOLEAN     NOT NULL DEFAULT FALSE,
    resolved_at     TIMESTAMPTZ,
    resolution_note TEXT
);

CREATE INDEX IF NOT EXISTS cdc_dlq_unresolved
    ON cdc_dead_letter_queue (first_failed_at)
    WHERE resolved = FALSE;
CREATE INDEX IF NOT EXISTS cdc_dlq_event_type
    ON cdc_dead_letter_queue (event_type, resolved);
```

#### `cdc_delete_log` and `cdc_sync_cursors` tables

```sql
CREATE TABLE IF NOT EXISTS cdc_delete_log (
    id           BIGSERIAL   PRIMARY KEY,
    entity_id    UUID        NOT NULL,
    entity_type  TEXT        NOT NULL,
    user_id      UUID        NOT NULL,
    deleted_at   TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    hard_delete  BOOLEAN     NOT NULL DEFAULT FALSE,
    processed    BOOLEAN     NOT NULL DEFAULT FALSE,
    processed_at TIMESTAMPTZ
);

CREATE INDEX IF NOT EXISTS idx_cdc_delete_log_unprocessed
    ON cdc_delete_log (deleted_at)
    WHERE processed = FALSE;
CREATE INDEX IF NOT EXISTS idx_cdc_delete_log_entity_id
    ON cdc_delete_log (entity_id);

CREATE TABLE IF NOT EXISTS cdc_sync_cursors (
    table_name   TEXT        PRIMARY KEY,
    last_cursor  TIMESTAMPTZ NOT NULL,
    updated_at   TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
```

#### Trigger functions

Include ALL triggers from the parent spec:
- `cdc_notify_insert()` — attached to `articles` and `workspaces`
- `cdc_notify_batch_insert()` — for batch-aware extraction tables
- `cdc_notify_delete()` — attached to `extracted_entities`, `claims`, `entity_links`
- `cdc_notify_lifecycle()` — attached to `evidence_lifecycle_events`

See parent spec Components 2 for exact SQL.

### 2. `staging/publisher.rs`

```rust
pub struct StagingPublisher {
    pg_pool: sqlx::PgPool,
    redis_client: redis::Client,
    config: CdcConfig,
}
```

**Key behaviors:**

1. Acquire `pg_try_advisory_lock(42)` on startup to prevent multi-instance races. If the lock cannot be acquired, log and stand by (retry periodically).

2. Poll loop on `config.poll_interval_ms` (default 100ms):
   ```sql
   SELECT id, event_type, source_table, batch_id, user_id, workspace_id,
          row_count, min_created_at, max_created_at
   FROM cdc_staging_events
   WHERE published = FALSE
   ORDER BY id
   LIMIT 100
   ```

3. For each row, validate `user_id` is non-empty. If empty, write a `data_integrity` DLQ entry and skip.

4. Call `XADD veracity:cdc:events *` with field-value pairs:

   | Field | Source |
   |---|---|
   | `event_type` | `cdc_staging_events.event_type` |
   | `source_table` | `cdc_staging_events.source_table` |
   | `batch_id` | UUID as string |
   | `user_id` | UUID as string |
   | `workspace_id` | UUID as string or empty string if NULL |
   | `row_count` | integer as string |
   | `min_created_at` | ISO 8601 |
   | `max_created_at` | ISO 8601 |
   | `staging_id` | BIGSERIAL as string |

5. After successful XADD, immediately mark published:
   ```sql
   UPDATE cdc_staging_events SET published = TRUE WHERE id = $1
   ```
   The UPDATE must happen immediately after each XADD (not batched) to prevent duplicate publishes on crash.

6. If XADD fails, log the error and continue — the row stays unpublished for the next cycle.

> **CRITICAL**: Assert `user_id` is non-empty before publishing. If `user_id` is NULL or empty, write a `data_integrity` DLQ entry and skip the row. Do not publish user-less events to the stream.

## Acceptance Criteria

- [ ] `cdc_staging_events` table exists with partial index on `published = FALSE`
- [ ] `cdc_dead_letter_queue` table exists with indexes on unresolved and event_type
- [ ] `cdc_delete_log` table exists
- [ ] `cdc_sync_cursors` table exists
- [ ] `extracted_entities` table exists with batch_id column
- [ ] `entity_links` table exists with subject/object FKs to extracted_entities
- [ ] `evidence_lifecycle_events` table exists
- [ ] PG trigger `cdc_articles_insert` fires on INSERT to articles
- [ ] PG trigger `cdc_workspaces_insert` fires on INSERT to workspaces
- [ ] PG trigger `cdc_notify_delete` fires on DELETE to extracted_entities, claims, entity_links
- [ ] PG trigger `cdc_lifecycle_events_insert` fires on INSERT to evidence_lifecycle_events
- [ ] Staging publisher polls `cdc_staging_events WHERE published = FALSE` on 100ms interval
- [ ] Publisher publishes events to `veracity:cdc:events` Redis stream via XADD
- [ ] Publisher marks rows `published = TRUE` after successful XADD
- [ ] Publisher rejects events with empty `user_id` (writes to DLQ, skips the row)
- [ ] Publisher acquires `pg_try_advisory_lock(42)` on startup to prevent multi-instance races
