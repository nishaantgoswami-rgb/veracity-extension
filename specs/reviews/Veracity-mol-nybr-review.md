## Review: Block 3 — CDC Pipeline (`crates/cdc-worker`)

### Status: NEEDS_CHANGES

---

> **Review History**:
> - Wave 3: Fixed TypeDB 2.x syntax, wrong QueryBuilder method, panic on invalid UUID, backfill not publishing to Redis
> - Wave 4: Fixed `cdc_delete_log` not marked processed, `claims.user_id`/`batch_id` schema mismatch, TypeQL injection via hand-rolled escape, `split_typeql_delete` substring split, inverted `drain_timed_out`, health monitor spawned after backfill, backfill endpoint stub
> - Wave 5: Consumer group creation, article batch_id mismatch, hard-delete subject-only, lifecycle incomplete, XAUTOCLAIM type panic, PendingQueue not wired, SyncCheckpoint not called
> - Wave 6 (current): QueryBuilder destroys idempotency guards, missing PostgreSQL trigger DDL, advisory_lock magic number, datetime Z suffix

---

### Critical Issues (must fix)

- [ ] **Consumer group not created on startup — stream reads fail permanently** — `src/consumer/handler.rs:50–73`:
  The spec (Component 7) mandates an `XGROUP CREATE ... MKSTREAM` call on startup with `BUSYGROUP` error suppressed. Without this, XREADGROUP returns "NOGROUP No such consumer group" on every poll iteration. The consumer loop starts but silently fails every iteration, processing zero events. Fix: call `XGROUP CREATE <stream_key> <consumer_group> $ MKSTREAM` before entering the run loop and suppress `BUSYGROUP` errors. Confidence: 92.

- [ ] **Article transformer binds `batch_id` string to UUID article ID column — query always returns empty** — `src/transformer/mod.rs:54–64`:
  `transform_article` binds `&event.batch_id` to `WHERE a.id = $1`. The staging trigger writes `gen_random_uuid()` as `batch_id` per Component 2, not the article's actual UUID. So the lookup never matches and articles are never synced to TypeDB. The backfill passes the actual article `id` correctly. Fix: the trigger must write the article's actual `id` as `batch_id`, or the transformer must look up via `staging_id` rather than `batch_id`. Confidence: 80.

- [ ] **Hard-delete only removes `entity-link` relations where entity is in `subject` role** — `src/transformer/mod.rs:617–635`:
  The match clause `$rel (subject: $e) isa entity-link` leaves intact all relations where the deleted entity is in the `object` role. TypeDB refuses to delete an entity that still participates in a relation, so the subsequent entity delete op fails and the event routes to DLQ. Fix: add a second delete op covering `(object: $e) isa entity-link`, or use a disjunction in the match clause. Confidence: 95.

- [ ] **Hard-delete runs entity and relation deletes in a single TypeDB transaction** — `src/transformer/mod.rs:622–655`:
  The spec (Component 14) requires relation deletion and entity deletion in **separate** TypeDB write transactions in that order. The current code runs both in one `tx.commit()` call, which TypeDB 3.x may reject due to within-transaction consistency requirements when deleting relations that reference the same entity being deleted. Confidence: 85.

- [ ] **`transform_lifecycle()` only implements `"negated"` — four relation types are silently dropped** — `src/transformer/mod.rs:717–778`:
  The spec and schema define five lifecycle transition types: `supersession`, `negation`, `retraction`, `fabrication-marker`, `recontextualization`. Only `negated` produces TypeQL ops; all others log a warning and produce nothing. Those TypeDB relations are never written. Confidence: 90.

- [ ] **`XAUTOCLAIM` return type will panic on deserialization** — `src/consumer/handler.rs:150–160`:
  Redis Streams `XAUTOCLAIM` returns `[next-id, claimed-entries, deleted-ids]` where `claimed-entries` is a list of full stream entries (`[id, [field, value, ...]]`), not a flat `Vec<String>`. The type annotation `(String, Vec<String>, Vec<String>)` will panic on every empty-poll cycle. Fix: use `redis::Value` or the `redis::streams` typed `XAUTOCLAIM` support. Confidence: 85.

- [ ] **`PendingQueue` is constructed but `enqueue()`/`resolve()` are never called** — `src/consumer/handler.rs`, `src/retry/pending_queue.rs`:
  The dependency-wait logic from the spec is entirely absent. Events with unsatisfied TypeDB dependencies fail and route to DLQ rather than being held for retry. Confidence: 88.

- [ ] **`SyncCheckpoint::publish_completion()` is defined but never called** — `src/sync_checkpoint/checkpoint.rs`:
  The sync-complete signal that downstream extraction consumers rely on to know when TypeDB has accepted their data never fires. This is a complete omission of the sync checkpoint protocol from the spec. Confidence: 88.

- [ ] **`QueryBuilder::convert_to_match_insert` destroys embedded `not{...}` idempotency guards** — `src/transformer/mod.rs:87-115`, `crates/typedb/src/query.rs:171-218`:
  The transformer passes full compound TypeQL strings (with embedded `match`/`not{}`/`insert` keywords) to `insert_query`. `QueryBuilder` then wraps the entire string inside another `match...insert` envelope, producing invalid TypeQL and losing the `not { ... }` idempotency guards that prevent duplicate TypeDB nodes. The transformer must pass only the match body and insert body separately, not the full combined statement. Confidence: 88.

- [ ] **PostgreSQL trigger DDL entirely missing** — `schema.sql`, migrations:
  The `cdc_notify_insert()` trigger function and all associated per-table triggers (articles, claims, entities, etc.) are absent from `schema.sql` and every migration file. Without these triggers, `cdc_staging_events` is never populated by normal application writes. The staging publisher has nothing to publish, making the entire CDC pipeline inoperative in production. Confidence: 95.

---

### Warnings (should fix)

- [ ] **Hardcoded default password `"password"` for TypeDB** — `src/config.rs:49`:
  `TYPEDB_PASSWORD` silently falls back to `"password"` if unset. Fix: return a config error if `TYPEDB_PASSWORD` is not set, consistent with how `DATABASE_URL` and `REDIS_URL` are required. Confidence: 85.

- [ ] **Insert ops not topologically sorted before execution** — `src/consumer/handler.rs:184–198`:
  `topological_sort()` is only called from `transform_delete()`. Insert ops from `transform_extraction_batch` are executed in return order without sorting by `layer`. If entity-link ops (layer 1) precede entity ops (layer 0), the match finds nothing and the insert silently skips. Fix: call `topological_sort()` on all ops in `process_event()` before execution. Confidence: 82.

- [ ] **`advisory_lock(42)` is a magic number with no documentation** — `src/staging/publisher.rs:35-44`:
  If any other PostgreSQL client uses `pg_advisory_lock(42)`, the CDC publisher silently waits, mistaking another lock holder for a running publisher instance. Should be a named constant with a comment documenting the convention and collision risk. Confidence: 82.

- [ ] **`format_datetime` includes `Z` suffix — TypeDB may reject** — `src/transformer/mod.rs:739`:
  TypeDB 3.8.1 datetime literals use ISO 8601 without timezone (`2026-03-11T09:00:00`). The `Z` suffix may cause parse errors. Verify or strip the suffix and confirm sub-second precision requirements. Confidence: 78.

- [ ] **`POST /internal/cdc/backfill/start` is unauthenticated** — `src/health/monitor.rs:262–286`:
  Any process reaching the health port (default 9090) can trigger a full backfill. Should be gated with a shared secret or explicitly documented as intentionally open. Confidence: 82.

- [ ] **`ExponentialBackoff` defined but unused — transient errors immediately drop events** — `src/retry/backoff.rs`, `src/consumer/handler.rs`:
  The spec (Component 7) mandates exponential backoff for transient errors and DLQ routing for non-retryable errors. `ExponentialBackoff` is injected into `CdcConsumer` but never called in `process_event`. Confidence: 88.

- [ ] **Backfill `run_full_backfill` ignores persisted cursors — floods stream on every startup** — `src/backfill/scanner.rs:29–48`:
  Uses `DateTime::UNIX_EPOCH` unconditionally; never calls `get_cursor` to resume from a checkpoint. Enabling `CDC_BACKFILL_ENABLED=true` re-publishes every row from the beginning of time on every restart, causing Redis stream memory issues and unnecessary TypeDB load. Confidence: 88.

- [ ] **`data.unwrap()` called after explicit `is_none()` check** — `src/consumer/handler.rs:113`:
  `data` is checked with `if data.is_none()` at line 107, then `data.unwrap()` is called at line 113. Use `if let Some(d) = data` to eliminate the unwrap. Confidence: 82.

- [ ] **Shutdown logic inverted — 30-second sleep fires before `notify_waiters()`** — `src/main.rs:115–129`:
  The sleep fires before shutdown signals are sent, providing no drain benefit. Spawned tasks are never joined after `notify_waiters()`, so the process may exit before tasks finish. Fix: send shutdown signals first, then await `JoinHandle`s or use a `CancellationToken` from `tokio-util`. Confidence: 82.

- [ ] **`user_id` typed as `Option<UUID>` despite `NOT NULL` DB constraint** — `src/staging/publisher.rs:100, 106–142`:
  `cdc_staging_events.user_id` is `UUID NOT NULL` per schema DDL. The `None` branch marks the event as `published = TRUE` while routing to DLQ — permanently hiding an event that can never actually be null. Fix: read as `uuid::Uuid` directly and remove the `is_none()` guard. Confidence: 90.

---

### Notes (optional improvements)

- `HealthResponse` struct (`health/monitor.rs:33–40`) is dead code — only `HealthResponseV2` is used.
- `health/monitor.rs` `serve()` returns `Box<dyn Error>` while the rest of the crate returns `crate::error::Result<()>` — minor inconsistency.
- `topological_sort()` in `topo_sort.rs` sorts non-delete ops by descending layer, which would put entity-links (layer 1) before entities (layer 0) if called on a mixed insert batch. Currently safe because it is only called on delete-only batches.
- Workspace and article insert ops discard `user_id` from the DB row; the entity gets tagged with the CDC event's `user_id` instead. Equivalent today but diverges if events are reprocessed with a different user context.
- `format_datetime` at `transformer/mod.rs:739` formats as `%Y-%m-%dT%H:%M:%SZ` (second precision, literal `Z`). Verify this satisfies TypeDB 3.8.1 ISO-8601 datetime requirements — sub-second precision (`%.3f`) may be required.
- `transform_delete` batches all unprocessed deletions for a user in one sweep. If two simultaneous delete events arrive for the same user, both pull the same `cdc_delete_log` rows. TypeQL idempotent guards prevent corruption but waste work; a row-level lock on `cdc_delete_log` would prevent this.

---

### Resolved Since Last Review (Wave 4)

- ~~`cdc_delete_log` rows never marked `processed = TRUE`~~ — **FIXED**
- ~~`claims.user_id` and `claims.batch_id` don't exist in schema~~ — **FIXED**
- ~~TypeQL injection via hand-rolled `escape_typeql_string`~~ — **FIXED**
- ~~`split_typeql_delete` splits on substring `"delete"` not keyword~~ — **FIXED**
- ~~`drain_timed_out` partition predicate inverted~~ — **FIXED**
- ~~Health monitor spawned after synchronous backfill~~ — **FIXED**
- ~~`/internal/cdc/backfill/start` is a non-functional stub~~ — **FIXED**
- ~~`source-document` idempotency guard checks `document-id` not `@key`~~ — **FIXED**
