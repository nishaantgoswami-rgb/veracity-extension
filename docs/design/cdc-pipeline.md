# CDC Pipeline Design: PostgreSQL → TypeDB

**Status:** Draft (updated — addresses architecture review findings D-01, D-02, D-05, D-07, O-02, O-04)
**Date:** 2026-03-11
**Relates to:** ADR-0008 (Knowledge Graph), ADR-0009 (Research Engine Pipeline)
**Proven pattern:** Yantra project (`src/storage/sync/` — C11)

---

## Overview

The CDC pipeline syncs extracted knowledge artifacts from PostgreSQL into TypeDB, maintaining the Evidence Graph as the authoritative knowledge store. This is the execution path for Phase 3 of the research pipeline (ADR-0009): after the extraction service writes entities, claims, and relations to PostgreSQL, they flow through CDC into TypeDB where inference rules activate and structural analysis becomes queryable.

**PostgreSQL** holds operational data: raw article content, extraction job state, user accounts, workspace metadata, subscriptions. **TypeDB** holds knowledge data: entities, relations, claims, lifecycle states, working theories, reasoning chains. The CDC pipeline is the bridge between ingestion and reasoning.

The pipeline is not a secondary concern — it is the mechanism that makes the knowledge graph live. A bug in this path means extracted entities never become queryable, inference rules never fire, and structural analysis produces no results.

---

## 1. Trigger Mechanism

> **[UPDATED — D-05]** LISTEN/NOTIFY has been replaced by Redis Streams as the primary trigger. LISTEN/NOTIFY is lossy during API restarts and connection drops, creating silent sync gaps on every deployment. The design below uses a PG staging table + publisher process to bridge writes into Redis Streams durably.

### Decision: Redis Streams as the primary trigger (not LISTEN/NOTIFY)

**LISTEN/NOTIFY is no longer the primary mechanism.** It is retained only as a local developer convenience and is not used in any environment where durability matters.

**The problem with LISTEN/NOTIFY:** PostgreSQL NOTIFY events are delivered only to currently connected listeners. If the CDC service restarts, is deploying, or loses its database connection for any reason, all NOTIFY events emitted during that window are silently discarded. Every API deployment created a CDC sync gap with no indication that events were lost. On a busy extraction node, this means extracted entities never reach TypeDB and the knowledge graph silently diverges from PostgreSQL.

**The solution: PG staging table + dedicated publisher → Redis Streams.**

The write path works as follows:

1. The extraction service writes extracted artifacts to their target tables (e.g., `extracted_entities`, `claims`).
2. In the same database transaction, a PostgreSQL trigger writes a lightweight row to `cdc_staging_events` (a durable staging table).
3. A dedicated publisher process (`event_publisher.rs`) polls `cdc_staging_events` continuously (short-polling, 100ms interval), reads unprocessed rows, publishes them to Redis Streams (`veracity:cdc:events`), and marks them processed in the staging table.
4. The CDC consumer reads from Redis Streams as before.

**This ensures events survive any restart:** if the publisher crashes, unprocessed rows remain in `cdc_staging_events`. When the publisher restarts, it resumes from the last unprocessed row. If Redis crashes, see Section 10 (Redis persistence). No events are lost to a connection drop.

**Alternative: PG logical replication slot → Redis Streams bridge.** A logical replication slot (using `pgoutput`) can be tailed to produce a durable WAL-based event stream, fed into Redis Streams by a bridge process. This is strictly more durable than the staging table approach (survives even publisher crashes that occur between staging-table write and Redis publish), but it introduces WAL slot management risk (unbounded WAL retention if the bridge falls behind). The staging table approach is chosen for operational simplicity at current scale. Revisit if write volume requires WAL-level capture.

**The `cdc_staging_events` table:**

```sql
CREATE TABLE cdc_staging_events (
    id          BIGSERIAL PRIMARY KEY,
    event_type  TEXT NOT NULL,                  -- 'extraction_batch_ready', 'article_inserted', etc.
    source_table TEXT NOT NULL,                 -- 'extracted_entities', 'claims', 'entity_links'
    batch_id    UUID NOT NULL,
    user_id     UUID NOT NULL,
    workspace_id UUID,
    row_count   INTEGER,
    min_created_at TIMESTAMPTZ,
    max_created_at TIMESTAMPTZ,
    published   BOOLEAN NOT NULL DEFAULT FALSE, -- set to TRUE after Redis publish
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX cdc_staging_events_unpublished ON cdc_staging_events (id)
    WHERE published = FALSE;
```

**The PostgreSQL trigger (example for `extracted_entities`):**

```sql
CREATE OR REPLACE FUNCTION notify_cdc_staging() RETURNS TRIGGER AS $$
BEGIN
    INSERT INTO cdc_staging_events (
        event_type, source_table, batch_id, user_id, workspace_id, row_count,
        min_created_at, max_created_at
    )
    SELECT
        'extraction_batch_ready',
        TG_TABLE_NAME,
        NEW.batch_id,
        NEW.user_id,
        NEW.workspace_id,
        COUNT(*),
        MIN(created_at),
        MAX(created_at)
    FROM extracted_entities
    WHERE batch_id = NEW.batch_id;
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;
```

**Redis Streams event payload** (written by the publisher process):

```json
{
    "event_type": "extraction_batch_ready",
    "source_table": "extracted_entities",
    "batch_id": "uuid",
    "user_id": "uuid",
    "workspace_id": "uuid",
    "row_count": 47,
    "min_created_at": "2026-03-11T09:00:00Z",
    "max_created_at": "2026-03-11T09:01:00Z"
}
```

The event carries the batch ID and row range, not the full rows. The CDC service fetches actual rows from PostgreSQL to build TypeQL operations. This keeps stream payloads lightweight and avoids any size limits.

**Alternatives rejected:**

- **LISTEN/NOTIFY (original design):** Lossy during connection drops and restarts. Every deployment creates a silent sync gap. Rejected in favor of the durable staging table approach.
- **Polling without a staging table:** Polling the source tables directly for new rows works but requires careful cursor management per table, and the cursor state is lost if Redis crashes. The staging table provides an explicit event log that is easier to reason about.
- **Application-level direct write:** Having the extraction service write directly to TypeDB skips PostgreSQL as the write path entirely. Rejected: PostgreSQL remains the authoritative record of extracted artifacts.

---

## 2. Data Flow

### Source tables (PostgreSQL) → TypeDB entity/relation types

The following PostgreSQL tables feed TypeDB. Tables not listed (subscriptions, topics, user accounts, payments, settings) are operational data that stay in PostgreSQL only.

#### articles → source-document

**PostgreSQL table:** `articles`
**TypeDB entity:** `source-document`

| PostgreSQL column | TypeDB attribute | Notes |
|---|---|---|
| `id` (UUID) | `document-id` @key | String form of UUID |
| `user_id` (UUID) | `user-id` | Multi-tenancy scope |
| `url` | `url` | |
| `title` | `title` | |
| `author` | `author` | Multiple values allowed |
| `published_at` | `published-at` | |
| `fetched_at` | `ingested-at` | |
| `source_feed` | `publisher` | |
| — | `document-type` | Derived: 'article', 'report', etc. |
| — | `lifecycle-state` | Default: 'active' |
| — | `created-at` | From `created_at` |

**Trigger:** On INSERT to `articles` (new article ingested).
**Not synced on UPDATE:** Article content edits do not invalidate the knowledge graph — the extracted artifacts remain valid unless a re-extraction is explicitly triggered.

#### extracted_entities → evidence-entity subtypes

**PostgreSQL table:** `extracted_entities` (to be created; currently `claims` stores structured assertions)
**TypeDB entities:** `person`, `organization`, `geo-location`, `event`, `concept`, `extracted-entity`

| PostgreSQL column | TypeDB attribute | Notes |
|---|---|---|
| `id` (UUID) | `entity-id` @key | |
| `user_id` | `user-id` | |
| `name` | `name` | |
| `aliases` (JSONB array) | `alias` | Multi-valued |
| `description` | `description` | |
| `entity_type` | — | Used to select TypeDB subtype |
| `lifecycle_state` | `lifecycle-state` | Default: 'active' |
| `created_at` | `created-at` | |

**Entity type mapping:**

| `entity_type` value | TypeDB subtype |
|---|---|
| `person` | `person` |
| `organization` | `organization` |
| `location`, `geo_location` | `geo-location` |
| `event` | `event` |
| `concept`, `idea` | `concept` |
| anything else | `extracted-entity` (with `entity-type` attribute) |

**Trigger:** On INSERT to `extracted_entities` after extraction batch completes.

#### claims → claim + claim-source + claim-about

**PostgreSQL table:** `claims`
**TypeDB:** `claim` entity + `claim-source` relation (claim → article) + `claim-about` relation (claim → entity)

| PostgreSQL column | TypeDB construct | Notes |
|---|---|---|
| `id` | `claim-id` @key on `claim` entity | |
| `user_id` | `user-id` on `claim` | |
| `subject` (text) | `claim-about` relation target | Resolved to `extracted-entity` if matched |
| `predicate + object` | `claim-text` on `claim` | Concatenated as assertion |
| `confidence_score` | `confidence` on `claim-source` relation | |
| `article_id` | `claim-source` relation to `source-document` | FK → article |
| `is_hearsay` | `claim-type` attribute | 'hearsay' or 'direct' |
| `created_at` | `created-at` on `claim` | |

**This requires three TypeQL operations per claim:**
1. Insert the `claim` entity.
2. Insert `claim-source` relation linking `claim` → `source-document`.
3. Insert `claim-about` relation linking `claim` → entity (if subject resolves to a known entity).

**Ordering constraint:** `claim-source` requires the `source-document` to exist in TypeDB first. `claim-about` requires the entity to exist first. See Section 3.

#### entity_links (extracted relationships) → entity-link + provenance

**PostgreSQL table:** `entity_links` (to be created)
**TypeDB:** `entity-link` relation + `provenance` hyper-relation

| PostgreSQL column | TypeDB construct | Notes |
|---|---|---|
| `id` | `link-id` @key on `entity-link` | |
| `subject_entity_id` | `entity-link:subject` role | FK to extracted_entities |
| `object_entity_id` | `entity-link:object` role | FK to extracted_entities |
| `link_type` | `link-type` attribute | |
| `user_id` | `user-id` | |
| `lifecycle_state` | `lifecycle-state` | |
| `created_at` | `created-at` | |
| `article_id` | `provenance` relation source | |
| `source_location` | `source-location` on provenance | Paragraph/sentence reference |
| `extraction_method` | `extraction-method` on provenance | 'ner' or 'llm' |
| `confidence` | `confidence` on provenance | |
| `extracted_at` | `extracted-at` on provenance | |

**This requires two TypeQL operations per entity link:**
1. Insert `entity-link` relation (match subjects and objects first).
2. Insert `provenance` hyper-relation linking `entity-link` → `source-document`.

**Ordering constraint:** Both entity endpoints must exist in TypeDB before the link can be inserted. See Section 3.

#### workspaces → workspace (anchor node)

**PostgreSQL table:** `workspaces`
**TypeDB entity:** `workspace`

| PostgreSQL column | TypeDB attribute | Notes |
|---|---|---|
| `id` | `workspace-id` @key | |
| `user_id` | `user-id` | |

Workspace metadata (name, description, topics, status) remains in PostgreSQL. TypeDB holds only the anchor node for structural graph connectivity. Sync on INSERT; no updates needed.

#### Lifecycle transitions → supersession, negation, retraction, etc.

**PostgreSQL table:** `evidence_lifecycle_events` (to be created)
**TypeDB:** `supersession`, `negation`, `retraction`, `fabrication-marker`, `recontextualization` relations

When the system or user marks evidence as negated, retracted, etc., a row is inserted into `evidence_lifecycle_events`. The CDC pipeline creates the corresponding TypeDB lifecycle relation and updates the `lifecycle-state` attribute on the affected entity.

These are high-value events — they trigger cascading inference (ADR-0008: "Cascading negation blast radius"). The pipeline must process them promptly.

---

## 3. Ordering Guarantees

### The dependency graph

TypeDB enforces referential integrity through `match-insert`: inserting a relation whose role-players don't exist fails at execution time. The pipeline must guarantee:

1. `source-document` is inserted **before** any `claim-source` or `provenance` relations that reference it.
2. `evidence-entity` subtypes are inserted **before** any `entity-link`, `claim-about`, or lifecycle relations that reference them.
3. `entity-link` is inserted **before** the `provenance` hyper-relation that references it.
4. `workspace` is inserted **before** any `workspace-evidence-ref` relations.

### Mechanism: within-batch topological sort

Each extraction batch produces a dependency graph. Before sending operations to TypeDB, the transformer performs a topological sort (Kahn's algorithm — proven in Yantra's `TypeQLTransformer.topologicalSort()`):

1. Entity inserts have no dependencies → sorted first.
2. Claim inserts depend only on attribute data (no relations) → sorted with entities.
3. `claim-source` relations depend on `claim` + `source-document` → sorted after both.
4. `entity-link` relations depend on subject + object entities → sorted after entities.
5. `provenance` hyper-relations depend on `entity-link` + `source-document` → sorted last.

The topological sort resolves intra-batch ordering. The batch is then executed as a single TypeDB write transaction, which is atomic — all operations succeed or all fail.

### Cross-batch ordering: idempotent match-insert

For inter-batch dependencies (where the article was synced in a prior batch and entities arrive in a later batch), the transformer generates `match-insert` statements that look up role-players by their key attribute (`entity-id`, `document-id`). If the prerequisite doesn't exist yet, the TypeQL match returns zero results and the insert does not execute. The operation is retried via the retry queue.

**Specifically for claim-about resolutions:** If the entity named in a claim's `subject` field hasn't been extracted as a known entity yet, the `claim-about` relation is deferred. A pending resolution queue tracks unresolved `claim-about` links. When new entities are synced, the queue is scanned for matches.

### Article-before-extraction ordering guarantee

The research pipeline (ADR-0009) writes articles to PostgreSQL in Phase 2, then runs extraction in Phase 3. The CDC pipeline receives the article NOTIFY before the extraction NOTIFY. The Redis Streams consumer group preserves message ordering — articles are always processed before their derived extraction events. This is the primary ordering guarantee.

---

## 4. Idempotency

### Key-based upsert pattern

All TypeDB inserts use the `@key` constraint on identity attributes (`entity-id`, `document-id`, `claim-id`, `link-id`). TypeDB enforces uniqueness on `@key` attributes — inserting an entity with a duplicate key fails. The pipeline converts this to an upsert:

```typeql
# Idempotent insert for source-document
match
  $doc isa source-document, has document-id "uuid-here";
insert
  $doc has title "...", has ingested-at 2026-03-11T00:00:00;
```

If the entity already exists (the match succeeds), attributes are updated. If it does not exist, a plain insert is used. The transformer selects between match-update and insert based on whether the event action is CREATE or UPDATE.

**For relations:** Relations in TypeDB are not keyed by their role-players alone — the same two entities can have multiple relations of the same type (multiple provenance instances = independent corroboration). Relations carry their own `@key` attributes (`link-id`, etc.). Before inserting, the transformer checks for an existing relation with the same key:

```typeql
# Idempotent entity-link insert
match
  $subject isa evidence-entity, has entity-id "subject-uuid";
  $object isa evidence-entity, has entity-id "object-uuid";
  not { $rel isa entity-link, has link-id "link-uuid"; };
insert
  (subject: $subject, object: $object) isa entity-link,
    has link-id "link-uuid",
    has link-type "...",
    has user-id "...",
    has lifecycle-state "active",
    has created-at 2026-03-11T00:00:00;
```

The `not { ... }` guard makes the insert idempotent — if the link already exists, the match block succeeds (not-exists fails), and the insert does not execute.

### Event deduplication at the stream level

Each CDC event carries a unique event ID (UUID generated at NOTIFY time). Redis Streams message IDs are monotonically increasing and globally unique. The consumer group tracks acknowledged message IDs. A redelivered message (after consumer restart) has the same stream ID and is detected as a duplicate via the pending entries list. The TypeQL idempotency guards above provide the second layer of defense if a duplicate event does reach TypeDB.

### Backfill idempotency

The polling backfill scanner uses a cursor-based approach: it reads PostgreSQL rows ordered by `created_at ASC` and tracks the last-processed cursor in a Redis key. On restart, it resumes from the cursor. All TypeQL operations are idempotent, so re-scanning an already-synced range produces no net effect.

---

## 5. Error Handling

### Error taxonomy

| Error class | Example | Strategy |
|---|---|---|
| **Transient** | TypeDB connection refused, network timeout | Retry with exponential backoff |
| **Semantic / dependency** | Entity not found for `entity-link` subject | Defer to pending queue, retry after delay |
| **Transformation** | Malformed extraction record, bad encoding | Dead letter queue (permanent failure) |
| **TypeDB rejection** | Schema violation, type mismatch | Dead letter queue (requires investigation) |
| **Data integrity** | Missing `user-id` on event (tenant isolation) | Dead letter queue, alert immediately |

### Retry strategy

Transient errors use exponential backoff starting at 1 second, doubling per attempt, capped at 5 minutes:

```
Attempt 1: 1s
Attempt 2: 2s
Attempt 3: 4s
Attempt 4: 8s (max 3 retries per operation within a batch)
```

After 3 per-operation retries, the event is promoted to the batch-level retry queue. The batch-level retry queue allows up to 5 additional attempts before promoting to the dead letter queue. Total maximum retry window before DLQ: approximately 10 minutes.

**Dependency errors** (entity not found) use a separate deferred retry mechanism: the operation is placed in a pending queue indexed by the missing prerequisite ID. When the prerequisite is successfully synced, the pending queue is scanned and deferred operations are re-queued. The pending queue has a maximum wait time of 1 hour; after that, the event goes to DLQ with reason `dependency_timeout`.

### Dead letter queue

> **[UPDATED — O-04]** The DLQ has been moved from Redis to a PostgreSQL table. Storing the DLQ in Redis exposes it to the same durability risk as the event stream: a Redis crash with insufficient persistence wipes both unprocessed events and the DLQ simultaneously, leaving no audit trail. A PostgreSQL-backed DLQ survives Redis crashes and participates in PostgreSQL's own backup and PITR strategy.

Permanently failed events are written to the `cdc_dead_letter_queue` PostgreSQL table:

```sql
CREATE TABLE cdc_dead_letter_queue (
    id              BIGSERIAL PRIMARY KEY,
    event_id        TEXT NOT NULL,          -- original Redis Streams message ID
    event_type      TEXT NOT NULL,
    source_table    TEXT NOT NULL,
    payload         JSONB NOT NULL,         -- full original CDC event payload
    error_message   TEXT NOT NULL,
    error_class     TEXT NOT NULL,          -- 'transient', 'transformation', 'schema_violation', 'dependency_timeout', 'data_integrity'
    stack_trace     TEXT,
    retry_count     INTEGER NOT NULL DEFAULT 0,
    first_failed_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    last_failed_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    consumer_id     TEXT NOT NULL,
    resolved        BOOLEAN NOT NULL DEFAULT FALSE,
    resolved_at     TIMESTAMPTZ,
    resolution_note TEXT
);

CREATE INDEX cdc_dlq_unresolved ON cdc_dead_letter_queue (first_failed_at)
    WHERE resolved = FALSE;
CREATE INDEX cdc_dlq_event_type ON cdc_dead_letter_queue (event_type, resolved);
```

Each DLQ entry preserves:
- Full original CDC event payload (JSONB)
- Error message, error class, and stack trace
- Retry count and failure timeline
- Original Redis Streams message ID
- Consumer identity

**Admin API endpoints:**

| Endpoint | Method | Description |
|---|---|---|
| `/internal/cdc/dead-letter` | `GET` | List unresolved DLQ entries (paginated) |
| `/internal/cdc/dead-letter/:id` | `GET` | Inspect a single DLQ entry |
| `/internal/cdc/dead-letter/:id/reprocess` | `POST` | Re-publish event to main CDC stream |
| `/internal/cdc/dead-letter/:id/discard` | `POST` | Mark resolved with a discard note |
| `/internal/cdc/dead-letter/stats` | `GET` | Counts by error class, age histogram |

The DLQ is not a discard bin — it is an inbox for investigation. Each entry should be triaged: transformation errors indicate extraction bugs, schema violations indicate schema drift between PostgreSQL and TypeDB, dependency timeouts indicate extraction pipeline ordering issues. Resolved entries are marked with a resolution note and retained for audit purposes; they are not deleted.

### Alerting

Alert thresholds (configurable via environment):

| Condition | Threshold | Severity |
|---|---|---|
| Sync lag | > 60s | Warning |
| Sync lag | > 300s | Critical |
| DLQ depth | > 100 events | Warning |
| DLQ depth | > 1000 events | Critical |
| Error rate | > 1% of processed events | Warning |
| Consumer stalled | Idle > 120s with pending > 100 | Warning |
| Sync handler stopped unexpectedly | Any | Critical |

Critical alerts must wake an operator. Implementation: POST to a webhook (Slack, PagerDuty) via the `onAlert` callback on the health monitor.

### Graceful shutdown

On SIGTERM, the CDC consumer:
1. Stops accepting new events from the stream.
2. Finishes processing the current in-flight batch (maximum 30 seconds).
3. Flushes pending DLQ writes.
4. ACKs successfully processed messages.
5. Exits.

Unfinished events remain in the Redis Streams pending entries list and are claimed by another consumer (or the restarted consumer) via `XAUTOCLAIM`.

---

## 6. Backpressure

### When TypeDB is slower than the write rate

The pipeline uses Redis Streams as a buffer between the PostgreSQL write path and the TypeDB sync path. This decouples extraction throughput from TypeDB ingestion throughput — the extraction service is never blocked by TypeDB latency.

**Backpressure signals:**

1. **Stream depth:** If `XLEN veracity:cdc:events` exceeds 100,000 events, the health monitor emits a stream-length warning. At 500,000 events, the alert becomes critical.
2. **Consumer lag:** `XPENDING` shows how many unacknowledged messages each consumer group holds. Lag growing monotonically indicates the consumer cannot keep up.
3. **Sync lag seconds:** Time between newest event in stream and last successfully synced timestamp, exposed by the health monitor.

**Response to backpressure:**

1. **Automatic:** The TypeDB sync handler batches events (configurable batch size, default 100; batch timeout 5 seconds). Under load, batches fill before the timeout fires, which improves throughput by amortizing TypeDB transaction overhead.
2. **Manual scaling:** The CDC consumer is stateless — multiple consumer instances can run in the same Redis Streams consumer group. Under sustained backpressure, add consumer replicas. Each replica picks up unclaimed messages automatically.
3. **Adaptive batch sizing:** If the consumer lag grows beyond the warning threshold, the health monitor emits an event. An operator can dynamically increase batch size (up to 500) to trade per-event latency for throughput.
4. **Pause ingestion:** If TypeDB is completely unavailable (not just slow), the health monitor can signal the research pipeline to pause Phase 3 writes. This is an operator-triggered action, not automatic, to avoid hiding deeper failures.

**Stream retention:** Redis Streams are trimmed to a maximum length (`MAXLEN ~ 1000000`). Events older than 48 hours are also trimmed by a maintenance job. If the stream depth hits the maximum before consumers catch up, the oldest events are evicted. This is a data loss scenario — prevented by timely alerting and consumer scaling.

**TypeDB write optimization:** TypeDB performs best with moderate-sized write transactions (50-200 operations). The batch processor accumulates events and issues them in a single TypeDB write transaction. Very large batches (> 500 operations) should be split into multiple transactions to avoid lock contention.

---

## 7. Schema Mapping (TypeQL Examples)

### Article ingestion → source-document insert

**PostgreSQL event:** INSERT on `articles` where `id = 'art-uuid'`

```typeql
insert
  $doc isa source-document,
    has document-id "art-uuid",
    has user-id "user-uuid",
    has url "https://example.com/article",
    has title "Article Title",
    has author "Jane Smith",
    has published-at 2026-03-10T14:00:00,
    has ingested-at 2026-03-11T09:00:00,
    has publisher "example.com",
    has document-type "article",
    has lifecycle-state "active",
    has created-at 2026-03-11T09:00:00;
```

### Entity extraction → person insert

**PostgreSQL event:** INSERT on `extracted_entities` with `entity_type = 'person'`

```typeql
insert
  $e isa person,
    has user-id "user-uuid",
    has entity-id "ent-uuid",
    has name "John Doe",
    has alias "J. Doe",
    has alias "Doe, John",
    has lifecycle-state "active",
    has created-at 2026-03-11T09:01:00;
```

### Claim extraction → claim + claim-source + claim-about

**PostgreSQL event:** INSERT on `claims` referencing article and entity

Step 1 — Insert claim:
```typeql
insert
  $c isa claim,
    has user-id "user-uuid",
    has claim-id "clm-uuid",
    has claim-text "John Doe was appointed CEO of Acme Corp in 2024",
    has claim-type "direct",
    has lifecycle-state "active",
    has extracted-at 2026-03-11T09:01:00,
    has created-at 2026-03-11T09:01:00;
```

Step 2 — Link claim to source document:
```typeql
match
  $c isa claim, has claim-id "clm-uuid";
  $doc isa source-document, has document-id "art-uuid";
insert
  (asserted-claim: $c, source-doc: $doc) isa claim-source,
    has source-location "paragraph 3",
    has extraction-method "llm",
    has extracted-at 2026-03-11T09:01:00;
```

Step 3 — Link claim to entity (if subject resolves):
```typeql
match
  $c isa claim, has claim-id "clm-uuid";
  $e isa evidence-entity, has entity-id "ent-uuid";
insert
  (asserting-claim: $c, about-entity: $e) isa claim-about;
```

### Entity link + provenance hyper-relation

**PostgreSQL event:** INSERT on `entity_links`

Step 1 — Insert entity-link (idempotent guard):
```typeql
match
  $subj isa evidence-entity, has entity-id "ent-uuid-1";
  $obj isa evidence-entity, has entity-id "ent-uuid-2";
  not { $l isa entity-link, has link-id "link-uuid"; };
insert
  $l (subject: $subj, object: $obj) isa entity-link,
    has link-id "link-uuid",
    has link-type "employed_by",
    has user-id "user-uuid",
    has lifecycle-state "active",
    has created-at 2026-03-11T09:01:00;
```

Step 2 — Insert provenance hyper-relation:
```typeql
match
  $l isa entity-link, has link-id "link-uuid";
  $doc isa source-document, has document-id "art-uuid";
insert
  (evidenced-claim: $l, source: $doc) isa provenance,
    has source-location "paragraph 4, sentence 2",
    has extraction-method "llm",
    has extracted-at 2026-03-11T09:01:00,
    has confidence 0.87;
```

### Lifecycle transition → negation relation

**PostgreSQL event:** INSERT on `evidence_lifecycle_events` with `transition_type = 'negated'`

```typeql
match
  $negating isa evidence-entity, has entity-id "ent-uuid-new";
  $negated isa evidence-entity, has entity-id "ent-uuid-old";
insert
  (negating-evidence: $negating, negated-evidence: $negated) isa negation,
    has transitioned-at 2026-03-11T10:00:00,
    has transition-reason "Contradicted by independent primary source",
    has user-id "user-uuid";

# Update lifecycle-state on negated entity
match
  $e isa evidence-entity, has entity-id "ent-uuid-old", has lifecycle-state $s;
delete
  $e has lifecycle-state $s;
insert
  $e has lifecycle-state "negated";
```

---

## 8. Batch vs Streaming

### Tradeoff analysis

| Dimension | Pure streaming (1 event/transaction) | Batching (N events/transaction) |
|---|---|---|
| Latency per event | Minimal (< 1s) | Up to batch timeout (5s default) |
| TypeDB throughput | Low (transaction overhead per event) | High (amortized overhead) |
| Failure blast radius | 1 event per failure | Up to batch size per failure |
| Ordering enforcement | Trivial | Requires topological sort |
| TypeDB connection pressure | High (many open transactions) | Low |
| Backpressure response | Cannot absorb spikes | Batches absorb spike burst |

### Recommendation: batching with configurable timeout

**Batch size:** 100 events (default). Fills quickly during active extraction; triggers automatically without waiting for timeout.

**Batch timeout:** 5 seconds. Events accumulate for up to 5 seconds; at 5 seconds the partial batch fires. This bounds worst-case latency at 5 seconds, which is acceptable given ADR-0009's note that "CDC sync between PostgreSQL and TypeDB introduces eventual consistency."

**Transaction boundary:** One TypeDB write transaction per batch, after topological sort. The transaction is atomic — partial batch failure is handled at the operation level (per-operation retry within the transaction attempt).

**Lifecycle events exception:** Lifecycle transition events (negation, retraction, fabrication markers) are processed immediately, not buffered with the batch. These trigger cascading inference that downstream queries depend on. They are issued as single-operation transactions with the standard retry logic.

**Phase 3→4 synchronization:** ADR-0009 identifies the CDC lag between Phase 3 (extraction writes) and Phase 4 (structural analysis queries) as a known risk. The pipeline provides a `waitForSync(batchId)` primitive: after completing an extraction batch, Phase 3 calls this endpoint to block until all events from that batch are acknowledged in TypeDB. Phase 4 waits for this signal before querying. See Section 11 for the full design of this mechanism.

---

## 9. Monitoring

### Health indicators

The pipeline exposes health data at three levels:

**1. Pipeline health endpoint** (`GET /internal/cdc/health`):
```json
{
  "healthy": true,
  "sync_lag_seconds": 4,
  "stream_depth": 847,
  "consumer_group": "typedb-sync",
  "consumers": [
    {
      "id": "worker-1",
      "pending_count": 12,
      "idle_ms": 200,
      "healthy": true
    }
  ],
  "processing_rate_per_second": 23.4,
  "error_rate": 0.001,
  "last_sync_at": "2026-03-11T09:15:43Z",
  "dead_letter_depth": 2,
  "alerts": []
}
```

**2. Prometheus metrics** (scraped by existing monitoring stack):

| Metric | Type | Labels | Description |
|---|---|---|---|
| `cdc_sync_lag_seconds` | Gauge | `consumer_group` | Current sync lag |
| `cdc_stream_depth` | Gauge | `stream_key` | Events pending in stream |
| `cdc_events_processed_total` | Counter | `table`, `action` | Events successfully synced |
| `cdc_events_failed_total` | Counter | `table`, `error_class` | Events that failed permanently |
| `cdc_batch_duration_seconds` | Histogram | `consumer_group` | Batch processing latency |
| `cdc_typeql_operations_total` | Counter | `operation_type` | TypeQL operations issued |
| `cdc_dead_letter_depth` | Gauge | `stream_key` | Events in DLQ |
| `cdc_consumer_pending` | Gauge | `consumer_id` | Pending messages per consumer |

**3. Structured log events** (indexed by Loki or equivalent):

Every batch produces a structured log entry:
```json
{
  "level": "info",
  "event": "batch_processed",
  "batch_id": "uuid",
  "event_count": 94,
  "successful": 94,
  "failed": 0,
  "dead_lettered": 0,
  "duration_ms": 412,
  "typeql_operations": 287,
  "tables": {"articles": 3, "extracted_entities": 67, "claims": 24}
}
```

### Lag measurement

Sync lag is computed as:

```
lag_seconds = (now - last_successfully_synced_event_timestamp) / 1000
```

This measures how far behind the consumer is relative to real time, not the age of events in the stream. A lag of 0 means TypeDB reflects the current state of PostgreSQL within the batch timeout window.

The `last_successfully_synced_event_timestamp` is updated after each batch ACK. It is stored in Redis (`veracity:cdc:last_sync_ts`) for persistence across consumer restarts.

### Operational runbook triggers

| Signal | Action |
|---|---|
| Lag > 5 min sustained | Add consumer replica; check TypeDB write latency |
| DLQ depth growing | Inspect DLQ entries; identify error pattern; fix at source |
| Consumer stalled | Check TypeDB connectivity; restart consumer |
| Stream depth > 500k | Urgent: add consumers or TypeDB is unavailable |
| All consumers stopped | Check Redis Streams availability; check TypeDB health |

---

## 10. Implementation Plan

### New PostgreSQL tables required

The current schema (`crates/core/src/storage/postgres/schema.sql`) needs these additions to support CDC:

1. **`extracted_entities`** — Structured entity records from extraction (currently entities are implicit in claims).
2. **`entity_links`** — Structured entity relationships from extraction.
3. **`evidence_lifecycle_events`** — Explicit transition records for supersession, negation, retraction, etc.
4. **`cdc_staging_events`** — Durable staging table; the trigger mechanism that replaces LISTEN/NOTIFY (see Section 1).
5. **`cdc_sync_cursors`** — Tracks backfill cursor position per table for disaster recovery.
6. **`cdc_dead_letter_queue`** — PostgreSQL-backed DLQ for permanently failed events (see Section 5).

### New Rust crates/modules

The pipeline lives in `crates/core/src/sync/` (or a new `crates/sync/` crate for isolation):

```
crates/core/src/sync/
├── mod.rs
├── staging_publisher.rs   # Polls cdc_staging_events, publishes to Redis Streams
├── event_publisher.rs     # Redis Streams publish helpers
├── typeql_transformer.rs  # PostgreSQL row → TypeQL operations
├── sync_handler.rs        # Consumes stream, executes TypeQL
├── dead_letter.rs         # DLQ management (PostgreSQL-backed)
├── health_monitor.rs      # Health checks and alerting
└── backfill.rs            # Polling backfill scanner (full-replay / recovery)
```

**Note:** `cdc_listener.rs` (the LISTEN/NOTIFY subscriber) is removed. `staging_publisher.rs` replaces it as the durable bridge from PostgreSQL to Redis Streams.

**Dependencies:** `tokio-postgres` (async PG client), `redis` crate (async, streams support), TypeDB Rust driver (official client).

### Phased rollout

> **[UPDATED — O-02]** The backfill scanner has been moved from Phase E to Phase A. It is the recovery mechanism — without it, any data loss event (Redis crash, TypeDB restore, schema migration) requires manual intervention. Building it first means every subsequent phase has a recovery path from day one.

**Phase A — Backfill scanner and durable trigger foundation:**

- Implement `backfill.rs`: cursor-based scanner that reads PostgreSQL rows and publishes to Redis Streams. Covers all entity types (articles, entities, claims, links, lifecycle events). This is the recovery path used after any data loss event.
- Create the `cdc_staging_events` table and PostgreSQL triggers on all source tables.
- Implement `staging_publisher.rs`: the polling publisher that bridges staging events to Redis Streams.
- Proves the full durable write path (PG trigger → staging table → publisher → Redis Streams) before building consumers.

**Phase B — Entity graph:**

- Add `extracted_entities` and `entity_links` PostgreSQL tables.
- Implement the CDC consumer (`sync_handler.rs`) and transformer for articles, workspaces, entities, and entity-links.
- Evidence Graph populates from extraction output.

**Phase C — Claims and provenance:**

- Implement claim syncing with `claim-source` and `claim-about` relations. Provenance hyper-relations.
- Dependency resolution for `claim-about` when entity isn't yet synced.

**Phase D — Lifecycle, reliability, and synchronization:**

- Implement `evidence_lifecycle_events` table and lifecycle transition syncing.
- Add PostgreSQL-backed DLQ (`cdc_dead_letter_queue`), health monitor, Prometheus metrics.
- Implement `waitForSync` primitive for Phase 3→4 coordination (see Section 11).
- Implement `sync_checkpoint` Redis key per batch (see Section 11).

---

## 11. waitForSync — Synchronization Primitive

> **[NEW — D-01]** This section designs the concrete mechanism that prevents the most visible UX problem: "I just added evidence — where is it in the graph?" The mechanism was referenced in Section 8 but was previously unspecified.

### Problem

The research pipeline (ADR-0009) has an explicit phase boundary: Phase 3 writes extraction artifacts to PostgreSQL, Phase 4 runs structural analysis queries against TypeDB. The CDC pipeline is the async bridge between them. Without a synchronization primitive, Phase 4 starts querying TypeDB before the CDC worker has finished syncing Phase 3's writes — producing empty or stale results. From the user's perspective: they add evidence, trigger analysis, and see a graph that doesn't include what they just added.

### Design: Redis sync checkpoint + SSE notification

The `waitForSync` mechanism uses a Redis key per batch to signal completion, and SSE to push that signal to the frontend.

**Sequence:**

```
Extraction pipeline (Phase 3)
  │
  ├─1─▶ Write extracted artifacts to PostgreSQL (entities, claims, links)
  │      └─▶ PG trigger fires: INSERT INTO cdc_staging_events
  │
  ├─2─▶ Return batch_id to caller
  │
  └─3─▶ (Optional) Call waitForSync(batch_id, timeout) to block until sync completes

CDC Worker
  │
  ├─4─▶ staging_publisher polls cdc_staging_events, publishes to Redis Streams
  │
  ├─5─▶ sync_handler reads from Redis Streams, transforms rows, executes TypeQL
  │
  ├─6─▶ TypeDB write transaction commits (all entities/claims/links from batch are live)
  │
  └─7─▶ CDC worker publishes completion event:
          XADD veracity:cdc:sync-checkpoints * batch_id <uuid> status completed
          SET veracity:cdc:sync:<batch_id> completed EX 3600

API layer (waitForSync handler)
  │
  ├─8─▶ SUBSCRIBE veracity:cdc:sync:<batch_id> (Redis keyspace notification)
  │      OR poll with short interval (100ms) up to timeout budget
  │
  ├─9─▶ When sync key appears: resolve the wait, return HTTP 200 to caller
  │
  └─10─▶ If timeout expires before sync completes:
           Return HTTP 503 with Retry-After header (retry in 5s)

Frontend (SSE path)
  │
  ├─11─▶ After triggering extraction, opens SSE connection to /api/cdc/sync-status?batch_id=<uuid>
  │
  ├─12─▶ API layer subscribes to the sync checkpoint and streams events to SSE connection
  │
  └─13─▶ Frontend receives "sync_complete" SSE event → refreshes graph view
```

**Full sequence diagram (text form):**

```
Extraction  PostgreSQL  Trigger  Staging Publisher  Redis Streams  CDC Worker  TypeDB  Redis Checkpoint  API Layer  Frontend SSE
    │            │         │             │                │              │          │          │               │           │
    ├─INSERT─────▶         │             │                │              │          │          │               │           │
    │            ├─TRIGGER─▶            │                │              │          │          │               │           │
    │            │         ├─INSERT cdc_staging_events──▶│              │          │          │               │           │
    │            │         │             │                │              │          │          │               │           │
    │            │         │             ├─poll unpublished rows         │          │          │               │           │
    │            │         │             ├─XADD veracity:cdc:events──────▶          │          │               │           │
    │            │         │             ├─mark published=TRUE──────────▶           │          │               │           │
    │            │         │             │                │              │          │          │               │           │
    │            │         │             │                ├─XREADGROUP───▶          │          │               │           │
    │            │         │             │                │              ├─SELECT rows from PG │               │           │
    │            │         │             │                │              ├─transform to TypeQL  │               │           │
    │            │         │             │                │              ├─COMMIT TypeDB txn───▶│               │           │
    │            │         │             │                │              │          │          │               │           │
    │            │         │             │                │              ├─SET sync:<batch_id> completed──────▶│           │
    │            │         │             │                │              ├─XACK veracity:cdc:events             │           │
    │            │         │             │                │              │          │          │               │           │
    │            │         │             │                │              │          │          ├─key set event─▶│           │
    │            │         │             │                │              │          │          │               ├─SSE event─▶│
    │            │         │             │                │              │          │          │               │     sync_complete
```

### API contract

**`GET /api/cdc/sync-status` (SSE endpoint)**

```
GET /api/cdc/sync-status?batch_id=<uuid>&timeout_ms=30000
Accept: text/event-stream
Authorization: Bearer <token>
```

Response (SSE stream):
```
data: {"status":"waiting","batch_id":"uuid","elapsed_ms":0}

data: {"status":"sync_complete","batch_id":"uuid","elapsed_ms":412}

```

On timeout:
```
data: {"status":"timeout","batch_id":"uuid","elapsed_ms":30000,"retry_after_ms":5000}

```

**`GET /api/cdc/sync-status` (polling variant)**

```
GET /api/cdc/sync-status?batch_id=<uuid>&poll=true
```

Returns `200 OK` with `{"status":"complete"}` when synced, or `503 Service Unavailable` with `Retry-After: 5` if not yet complete within the request window (default 10s blocking).

### Redis key schema

| Key | Type | TTL | Description |
|---|---|---|---|
| `veracity:cdc:sync:<batch_id>` | String | 1 hour | `"completed"` when batch is synced to TypeDB |
| `veracity:cdc:sync-checkpoints` | Stream | 48 hours | Ordered log of all batch completions |

**Timeout and degraded behavior:**

If the CDC worker is stalled (TypeDB unavailable, consumer crashed), `waitForSync` will not complete within the timeout budget. The API returns `503` with `Retry-After: 5`. The frontend displays a "sync pending" indicator rather than showing stale results as if they were current. This is the correct degraded behavior — it surfaces the pipeline problem rather than hiding it.

The timeout budget is configurable per call site. Phase 4 structural analysis has a budget of 30 seconds. Interactive graph queries that depend on just-added evidence have a budget of 10 seconds.

### CDC worker: publishing completion events

After a batch is fully committed to TypeDB, the sync handler:

```rust
// After successful TypeDB transaction commit
let batch_id = batch.batch_id.to_string();
redis.set_ex(
    format!("veracity:cdc:sync:{}", batch_id),
    "completed",
    3600, // 1 hour TTL
).await?;
redis.xadd(
    "veracity:cdc:sync-checkpoints",
    "*",
    &[("batch_id", &batch_id), ("status", "completed"), ("completed_at", &now_iso8601())],
).await?;
```

This is written inside the same logical "batch complete" handler that ACKs the Redis Streams messages, ensuring atomicity between TypeDB commit and sync signal.

---

## 12. DELETE Propagation

> **[NEW — D-02]** The original CDC design documented INSERT exhaustively but never addressed DELETE. Deleted PostgreSQL rows leave orphaned TypeDB entities that corrupt inference results and create GDPR compliance gaps. This section defines the full delete handling strategy.

### Delete taxonomy

| Delete type | Trigger | TypeDB action |
|---|---|---|
| **Soft delete** | User archives/removes evidence from workspace | Mark `lifecycle-state = "deleted"` on entity; do NOT remove |
| **Hard delete** | Admin-initiated content removal, copyright takedown | Issue TypeDB `delete` query for the entity + orphaned relations |
| **Account deletion** | User exercises GDPR right to erasure | Full purge of ALL TypeDB data for the user-id |

### Soft delete: lifecycle-state marking

Most user-initiated deletes are soft deletes. The extraction artifact remains in TypeDB for audit trail and provenance chain integrity, but is excluded from active inference queries. The CDC pipeline receives a DELETE event on the source table and issues a `lifecycle-state` update, not a data removal:

```typeql
# Soft delete: update lifecycle-state to "deleted"
match
  $e isa evidence-entity, has entity-id "ent-uuid", has lifecycle-state $s;
delete
  $e has lifecycle-state $s;
insert
  $e has lifecycle-state "deleted";
```

Lifecycle-state-aware inference functions already filter on `lifecycle-state != "deleted"` — no additional changes needed in the query layer.

**When to use soft delete:**
- User removes an article from their workspace
- User flags an entity as irrelevant
- User archives a claim

### Hard delete: data removal

Hard deletes physically remove entities and their relations from TypeDB. Used for:
- Admin-initiated content removal (copyright infringement, CSAM, illegal content)
- Automated extraction errors where the entity never should have been created
- Test data cleanup

**Cascade strategy:** Deleting an entity must remove its orphaned relations. A relation with a deleted role-player is an invalid graph state. The CDC worker issues the following sequence for a hard delete:

```typeql
# Step 1: Delete all relations where this entity plays a role
match
  $e isa evidence-entity, has entity-id "ent-uuid";
  $rel ($e) isa relation;
delete
  $rel isa relation;

# Step 2: Delete the entity itself
match
  $e isa evidence-entity, has entity-id "ent-uuid";
delete
  $e isa evidence-entity;
```

**Order matters:** Relations must be deleted before the entity, otherwise the match in step 2 may fail due to dangling relation role constraints in some TypeDB versions. The topological sort (Section 3) handles this for batch deletes — entities are sorted after their dependent relations when the event action is DELETE.

**Idempotency:** Hard delete operations use `match-delete` — if the entity doesn't exist, the match returns zero results and the delete is a no-op. Safe to retry.

### CDC DELETE event handling

PostgreSQL DELETE triggers emit a CDC staging event with `event_type = 'entity_deleted'` or `event_type = 'entity_hard_deleted'`. The staging table captures the entity ID and type from the `OLD` record before the row is gone:

```sql
CREATE OR REPLACE FUNCTION notify_cdc_delete() RETURNS TRIGGER AS $$
BEGIN
    INSERT INTO cdc_staging_events (
        event_type, source_table, batch_id, user_id, workspace_id,
        row_count, min_created_at, max_created_at
    ) VALUES (
        CASE
            WHEN OLD.lifecycle_state = 'deleted' THEN 'entity_soft_deleted'
            ELSE 'entity_hard_deleted'
        END,
        TG_TABLE_NAME,
        gen_random_uuid(),  -- each delete is its own "batch"
        OLD.user_id,
        OLD.workspace_id,
        1,
        OLD.created_at,
        OLD.created_at
    );
    -- Also store the entity ID for the CDC worker to look up
    -- (since the row will be gone from the source table)
    INSERT INTO cdc_delete_log (
        entity_id, entity_type, user_id, deleted_at, hard_delete
    ) VALUES (
        OLD.id,
        TG_TABLE_NAME,
        OLD.user_id,
        NOW(),
        OLD.lifecycle_state != 'deleted'
    );
    RETURN OLD;
END;
$$ LANGUAGE plpgsql;
```

A `cdc_delete_log` table captures the entity ID before deletion (since the row no longer exists in the source table when the CDC worker processes the event):

```sql
CREATE TABLE cdc_delete_log (
    id          BIGSERIAL PRIMARY KEY,
    entity_id   UUID NOT NULL,
    entity_type TEXT NOT NULL,      -- 'extracted_entities', 'claims', 'entity_links'
    user_id     UUID NOT NULL,
    deleted_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    hard_delete BOOLEAN NOT NULL DEFAULT FALSE,
    processed   BOOLEAN NOT NULL DEFAULT FALSE,
    processed_at TIMESTAMPTZ
);
```

### Account deletion: GDPR right-to-erasure

Account deletion requires purging ALL TypeDB data for a given `user-id` — every entity, every relation, every attribute that carries that user-id. This is a nuclear operation.

**Account deletion procedure:**

1. API layer receives account deletion request, initiates deactivation of the PG user record.
2. API enqueues a `user_account_deleted` CDC event via `cdc_staging_events`.
3. CDC worker detects `user_account_deleted` event and executes the full purge sequence:

```typeql
# Step 1: Delete all relations owned by this user
# (Must be done before deleting entities to avoid dangling role-players)
match
  $rel isa relation, has user-id "user-uuid";
delete
  $rel isa relation;

# Step 2: Delete all entities owned by this user
match
  $e isa entity, has user-id "user-uuid";
delete
  $e isa entity;
```

4. CDC worker marks the account deletion complete in a `user_purge_log` table.
5. API layer finalizes PostgreSQL account deletion (cascades via FK constraints).
6. API returns confirmation to the user (or deletion request system).

**Timing constraint:** The TypeDB purge (step 3) must complete before the PostgreSQL account is finalized (step 5), because the CDC worker needs the user-id to issue the TypeQL queries. If the TypeDB purge fails, the PostgreSQL deletion is not finalized and the account is marked `pending_erasure` for retry.

**Verification:** After purge, the CDC worker issues a verification query to confirm zero entities remain for the user-id:

```typeql
match $e isa entity, has user-id "user-uuid"; get $e; count;
```

Expected result: 0. If non-zero, the purge is retried and an alert is raised.

**GDPR timeline:** The full purge must complete within 30 days of the erasure request (GDPR Article 17). Target SLA: 24 hours. Alert if not complete within 48 hours.

### Relation orphan detection

A scheduled job (runs daily) scans TypeDB for relations with missing role-players — a symptom of failed cascade deletes or bugs in delete ordering. Any orphaned relations found are logged and added to the DLQ for investigation. This is a consistency guard, not the primary delete mechanism.

---

## 13. Redis Persistence Configuration

> **[NEW — D-07]** Redis crashes without persistence enabled lose all unprocessed CDC events. This silently diverges TypeDB from PostgreSQL with no indication that data was lost. The configuration below ensures events survive Redis restarts.

### Required persistence settings

Redis must be configured with both AOF (Append-Only File) and RDB snapshots. AOF provides durability for individual write operations; RDB provides fast point-in-time snapshots for recovery speed.

**Minimum required configuration (`redis.conf`):**

```ini
# AOF persistence — writes every second (fsync)
appendonly yes
appendfsync everysec
no-appendfsync-on-rewrite no
auto-aof-rewrite-percentage 100
auto-aof-rewrite-min-size 64mb

# RDB snapshots — snapshot if 1000+ keys changed in 60 seconds
save 60 1000
save 300 100
save 900 1

# Prevent silent data loss on low-memory write failures
stop-writes-on-bgsave-error yes

# AOF rewrite uses a fork — don't disable this
aof-use-rdb-preamble yes
```

**`appendfsync everysec` tradeoff:** This setting calls `fsync()` once per second. In the event of a crash, at most 1 second of writes are lost. This is acceptable for the CDC pipeline: events are also durable in `cdc_staging_events` (PostgreSQL), so any Redis-lost events can be replayed from the staging table. The backfill scanner (Phase A) is the recovery mechanism for this scenario.

**`appendfsync always` (stricter):** Calls `fsync()` after every write. Zero data loss on crash. Significant throughput reduction (typically 10-20x slower for write-heavy workloads). Not required given the PG staging table provides a secondary recovery path.

### docker-compose configuration

```yaml
services:
  redis:
    image: redis:7-alpine
    command: >
      redis-server
      --appendonly yes
      --appendfsync everysec
      --save 60 1000
      --save 300 100
      --save 900 1
      --stop-writes-on-bgsave-error yes
      --aof-use-rdb-preamble yes
      --maxmemory 2gb
      --maxmemory-policy noeviction
    volumes:
      - redis-data:/data
    restart: unless-stopped
    healthcheck:
      test: ["CMD", "redis-cli", "ping"]
      interval: 10s
      timeout: 5s
      retries: 5

volumes:
  redis-data:
    driver: local
```

**`maxmemory-policy noeviction`:** Critical. Redis must not silently evict CDC stream entries under memory pressure. With `noeviction`, Redis returns an error instead of evicting — this surfaces the problem rather than silently losing events. Monitor stream depth and add consumers or increase memory before hitting this limit.

### Recovery procedure after Redis restart

1. Redis starts and replays the AOF log. All stream entries, consumer group state, and pending entries lists are restored to their pre-crash state.
2. The CDC consumer resumes. Messages that were in-flight at crash time (claimed but not ACKed) appear in the pending entries list and are reclaimed via `XAUTOCLAIM` after the `min-idle-time` threshold.
3. Unprocessed stream events (not yet claimed) are picked up normally in the next `XREADGROUP` call.
4. If the AOF replay reveals the stream was trimmed before crash (MAXLEN eviction), those events are permanently lost from Redis. The `staging_publisher.rs` can detect this by comparing the last published staging event ID against the oldest stream entry ID. If a gap exists, it re-publishes the missing events from `cdc_staging_events` (which is still intact in PostgreSQL).

### Backup integration

Redis data directory (`/data` in the container) must be included in the infrastructure backup strategy. The RDB snapshot file (`dump.rdb`) and AOF file (`appendonly.aof`) together constitute a complete Redis backup. Back up with the same frequency as PostgreSQL: daily full + continuous AOF replication to a backup store. See finding D-04 for the broader PG + TypeDB + Redis coordinated backup strategy (to be designed separately).

---

## Appendix: Why Not a Message Broker (Kafka, NATS)?

A dedicated message broker is not needed at this stage. Redis Streams provides consumer groups, message persistence, delivery acknowledgment, pending entries recovery, and stream trimming — everything required for a reliable CDC pipeline. Redis is already in the infrastructure (ADR-0008 implies caching layer; ADR-0006 uses sessions). Adding Kafka would introduce a new operational dependency (brokers, Zookeeper/KRaft, topic management) for a write pattern that Redis Streams handles comfortably.

Revisit this decision if: (a) fan-out to many consumers is needed (more than 3-4 downstream consumers on the same event stream), or (b) event volume exceeds Redis throughput limits (typically > 100,000 events/second sustained, well above the projected extraction volume).

---

*This design is informed by the production CDC implementation in the Yantra project (`src/storage/sync/`), adapted for Veracity's PostgreSQL source and TypeDB evidence graph schema.*
