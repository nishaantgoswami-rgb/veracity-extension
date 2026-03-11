## QA Review: Block 3f — Consumer, Retry, DLQ & Backfill

### Status: NEEDS_CHANGES

---

### Critical Issues (must fix before merge)

- [ ] **Missing batch-level retry tier** — `handler.rs:450-454`
  The spec requires: *"After 3 per-op retries, event is promoted to batch-level retry (up to 5 attempts)."*
  `ExponentialBackoff::for_batch()` exists but is **never called**. When `execute_op_with_retry` exhausts per-op retries it returns `Ok(OpResult::PermanentFailure { error: e })`, which `process_batch` routes directly to DLQ. The batch-level retry tier is completely absent. `CDC_MAX_BATCH_RETRIES` config field (`max_batch_retries`) is loaded from env but never consumed.

- [ ] **ACK ID tracking bug** — `handler.rs:302-336`
  `event_to_stream_id` is keyed by `m.event.batch_id.to_string()` (line 303), but the lookup at line 329 uses `op.source.row_id` — a PostgreSQL row ID UUID, not a batch UUID. These will never match. Every lookup falls through to `stream_ids.first().cloned()`, meaning **all op failures are unconditionally attributed to the first stream message in the batch**. In a multi-message batch:
  - If message #2's ops fail, message #1's stream ID gets marked failed → message #1 is not ACKed even though it succeeded.
  - Message #2's stream ID stays `true` → message #2 is incorrectly ACKed despite failure.
  Fix: key `event_to_stream_id` by something that matches `op.source.row_id`, or carry the stream ID through the transformer into `OpSource`.

- [ ] **Config env vars `CDC_MAX_OP_RETRIES` / `CDC_MAX_BATCH_RETRIES` silently ignored** — `backoff.rs:31-36`, `config.rs:124-126`
  `CdcConfig` reads `max_per_op_retries` and `max_batch_retries` from env vars, but `ExponentialBackoff::for_per_op()` and `for_batch()` hardcode `3` and `5` respectively. Operators setting `CDC_MAX_OP_RETRIES=5` see no effect.

- [ ] **Missing integration test** — Spec criterion: *"Integration test (marked `#[ignore]`): full pipeline — insert PG row, verify TypeDB entity created."*
  No `tests/` directory, no `#[cfg(test)]` integration test with `#[ignore]` exists anywhere in the crate. This is an explicit acceptance criterion.

---

### Warnings (should fix)

- [ ] **DLQ'd events not ACKed → potential duplicate DLQ entries**
  When an op is written to DLQ (permanent failure), `process_batch` returns `Err(last_error)`. In `run()` the non-transient error branch logs and does NOT ACK (correct per spec for transient, but this is permanent). The message stays in PEL. XAUTOCLAIM will reclaim it after 60s and reprocess it, producing a second DLQ entry for the same event. Solution: ACK messages after a successful DLQ write so XAUTOCLAIM doesn't reclaim them.

- [ ] **Prometheus metric counters never incremented** — `monitor.rs:121-153`
  `increment_events_processed()`, `increment_events_failed()`, `increment_typeql_operations()`, `set_sync_lag()`, `set_consumer_pending()` are defined but never called from the consumer loop. `GET /metrics` will always report 0 for these values. Only `dlq_depth` and `stream_depth` are populated (by the health handler on each request).

- [ ] **`cdc_batch_duration_seconds` histogram always outputs zeros** — `monitor.rs:213-218`
  Histogram buckets are hardcoded to `0`. No timing instrumentation exists in the consumer loop. The spec lists this metric as required.

---

### Spec Compliance

- [x] Consumer creates consumer group with `XGROUP CREATE ... MKSTREAM` on startup (BUSYGROUP ignored) — `handler.rs:69-98` ✅
- [x] Consumer uses XREADGROUP with batch_size=100 and block timeout=5000ms — `config.rs:120-122`, `handler.rs:148-158` ✅
- [x] Consumer calls XAUTOCLAIM for stale pending messages (idle > 60s) — `handler.rs:162-187` ✅
- [x] Consumer ACKs messages only after successful TypeDB write transaction commit — `handler.rs:122-126` ✅ (logic correct, but ACK ID mapping is buggy per critical issue above)
- [x] Consumer does NOT ACK on transient errors — `handler.rs:128-130` ✅
- [x] Consumer handles SIGTERM gracefully (drain max 30s) — `main.rs:142-161` ✅
- [x] TypeqlOp execution uses clause-based assembly (never string-splits on "delete") — `handler.rs:510-536` ✅
- [x] Transient errors retry with 1s/2s/4s backoff, up to 3 attempts per op — `handler.rs:441-455`, `backoff.rs:38-48` ✅
- [ ] After 3 per-op retries, event promoted to batch-level retry (up to 5 attempts) — **NOT MET**: goes directly to DLQ
- [x] After retries exhausted, event written to `cdc_dead_letter_queue` — ✅ (skips batch retry tier)
- [x] `DependencyNotFound` errors go to pending queue (not DLQ) — `handler.rs:368-379` ✅
- [x] Pending ops older than 1 hour DLQ'd with `dependency_timeout` — `handler.rs:538-565` ✅
- [x] DLQ entries include full payload as JSONB, error_class, consumer_id, retry_count — `postgres_dlq.rs:89-112` ✅
- [x] `data_integrity` errors trigger immediate alert — `postgres_dlq.rs:115-118` ✅
- [x] `CDC_BACKFILL_ENABLED=true` starts full-table backfill on startup — `main.rs:92-112` ✅
- [x] Backfill processes tables in dependency order — `scanner.rs:25-32` ✅
- [x] Backfill uses cursor-based pagination, persists cursor to `cdc_sync_cursors` — `scanner.rs:278-292` ✅
- [x] All backfill inserts are idempotent — ✅ (relies on transformer `not { ... }` guards; scanner is pass-through)
- [x] After TypeDB commit, sync checkpoint key SET with 1-hour TTL — `checkpoint.rs:22` (`set_ex` with 3600s) ✅
- [x] `GET /health` returns JSON health status — `monitor.rs:155-170` ✅
- [x] `GET /metrics` returns Prometheus metrics — `monitor.rs:183-239` ✅ (but histogram always 0)
- [x] Unit test: `ExponentialBackoff::next_delay()` returns None after `max_attempts` — `backoff.rs:64-70` ✅
- [x] Unit test: `PendingQueue::resolve()` returns blocked ops when prerequisite provided — `pending_queue.rs:105-130` ✅
- [ ] Integration test (marked `#[ignore]`): full pipeline — **NOT MET**: no integration test exists

---

### Architecture Notes

- **Transformer stubs**: All `transform_*` functions are `todo!()` (Block 3d dependency) except `transform_delete` which returns `Err(...)`. This is expected — no functional issue for this block.

- **Multi-tenancy**: User-id validation in `parse_stream_id` (handler.rs:251-253) is correct — nil UUID events are silently dropped (no DLQ entry, no log warning). Consider logging a warning for observability.

- **`is_transient()` classification**: `TypeDbTransaction` errors are classified as transient (`error.rs:122`), which means TypeDB query errors (e.g. schema violations) will exhaust the retry budget before reaching DLQ. This is acceptable but means schema violations produce DLQ spam after retries.

- **Graceful shutdown drain**: `main.rs:152` sleeps 30s unconditionally after SIGTERM, then aborts tasks. The consumer loop checks `shutdown.borrow()` at the top of each iteration but is aborted after 30s regardless of whether the in-flight batch finished. For long batches this is correct behaviour per spec.

- **`cargo check` status**: Passes with 15 warnings (unused imports, dead code). No errors. Future-incompatibility notice present but not blocking.
