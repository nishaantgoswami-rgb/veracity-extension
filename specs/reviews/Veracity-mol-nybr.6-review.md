## Review: Block 3f — Consumer Retry DLQ Backfill
### Status: NEEDS_CHANGES

---

### Critical Issues (must fix)

- [ ] **`read_messages()` is a stub returning empty vec** — `crates/cdc-worker/src/consumer/handler.rs:140-142`

  Body is `Ok(vec![])`. XREADGROUP is never called. The entire consumer loop processes no messages. Fix: implement XREADGROUP using `redis::AsyncCommands` with `StreamReadOptions::new().group(&group, &consumer_id).count(batch_size).block(timeout_ms)`.

- [ ] **`parse_batch()` fabricates events instead of deserializing stream fields** — `crates/cdc-worker/src/consumer/handler.rs:144-173`

  Every StreamMessage is constructed with `user_id: uuid::Uuid::nil()`, `event_type: "unknown"`, `staging_id: 0`, and all optional fields as `None`. Real field values from `stream_id.map` are never read. Fix: extract field values from the `HashMap<String, redis::Value>` in each `StreamId` using the same keys `StagingPublisher::build_event_fields()` writes.

- [ ] **XACK is never called after successful TypeDB commit** — `crates/cdc-worker/src/consumer/handler.rs:119-121`

  `process_batch` returns `acked_ids` but the caller discards them (`Ok(_acked_ids)`). No `xack` call exists anywhere. Messages stay in the PEL indefinitely and will be repeatedly reclaimed. Spec acceptance criterion "Consumer ACKs messages only after successful TypeDB write transaction commit" is not met. Fix: after `process_batch` returns `Ok(acked_ids)`, call `redis.xack(&stream_key, &consumer_group, &acked_ids).await?`.

- [ ] **`execute_op()` never returns `OpResult::DependencyMissing` — pending queue is dead code** — `crates/cdc-worker/src/consumer/handler.rs:276-304`

  `execute_op` maps `DependencyNotFound` to `Err(CdcError::DependencyNotFound{...})`, which propagates to the `Err(e)` arm (line 252-255), setting `last_error` and aborting the batch. The `Ok(OpResult::DependencyMissing{...})` match arm (line 227-236) is unreachable. Ops with missing dependencies go to a fatal batch error instead of the pending queue. Fix: catch `CdcError::DependencyNotFound` inside `execute_op` and return `Ok(OpResult::DependencyMissing { wait_for: TypedbRef::new(...) })`.

- [ ] **`execute_op()` calls `.is_ok()` on a `QueryAnswer` enum** — `crates/cdc-worker/src/consumer/handler.rs:295`

  `query_raw` returns `Result<typedb_driver::answer::QueryAnswer>`. After `?`, `answer` is a `QueryAnswer` (`ConceptRowStream / ConceptDocumentStream / Ok`). `QueryAnswer` does not implement `.is_ok()` (a `Result` method) — this likely does not compile. Even if it did, the commit should be unconditional after a successful query, not gated on answer type. Fix: remove the `if answer.is_ok()` guard; call `typedb.commit().await.map_err(...)?` unconditionally.

- [ ] **Per-op exponential backoff retry is never applied** — `crates/cdc-worker/src/consumer/handler.rs:209-256`

  `execute_op` is called once with no retry loop. `ExponentialBackoff::for_per_op()` (3 attempts, 1s/2s/4s) exists but is never used in the handler. Spec acceptance criterion "Transient errors retry with 1s / 2s / 4s backoff, up to 3 attempts per op" is not met. Fix: wrap the `execute_op` call in a retry loop using `ExponentialBackoff::for_per_op()`, sleeping the returned delay between attempts; on exhaustion escalate to batch-level retry or DLQ.

- [ ] **ACK ID tracking always pushes the first stream ID, not the originating message's ID** — `crates/cdc-worker/src/consumer/handler.rs:225`

  `acked_ids.push(stream_ids.first().cloned().unwrap_or_default())` is called on every successful op, pushing the same (first) stream ID multiple times. The `acked_ids.len() == stream_ids.len()` comparison at line 264 can be satisfied even when later messages failed. Fix: track which ops originate from which stream message and only mark a message ID as acked when all its ops succeed.

- [ ] **XAUTOCLAIM (stale message recovery) is never called** — `crates/cdc-worker/src/consumer/handler.rs:111-114`

  When `read_messages` returns empty, the loop sleeps 100ms and continues. The spec requires calling XAUTOCLAIM (`min-idle-time=60000`, `start="0-0"`, limit 10) at this point. No `xautoclaim` call exists anywhere in the codebase. Fix: on empty `read_messages` result, call `claim_stale_pending_messages` before sleeping.

- [ ] **`run_full_backfill()` fetches only one batch per table — pagination loop is absent** — `crates/cdc-worker/src/backfill/scanner.rs:46-60`

  `scan_table` does a single `SELECT ... LIMIT $2` query and returns. For tables with more rows than `backfill_batch_size` (500), remaining rows are silently skipped. Spec requires cursor-based pagination until no rows are returned. Fix: replace the single `scan_table` call with a loop that continues until `scan_table` returns fewer rows than the batch size.

- [ ] **Backfill is never triggered from `main.rs` even when `CDC_BACKFILL_ENABLED=true`** — `crates/cdc-worker/src/main.rs`

  `config.backfill_enabled` is never checked. `BackfillScanner` is never instantiated. Spec acceptance criterion "`CDC_BACKFILL_ENABLED=true` starts full-table backfill on startup" is not met. Fix: after consumer initialization, check `config.backfill_enabled` and spawn `BackfillScanner::run_full_backfill()`.

- [ ] **`trigger_alert()` only logs — webhook POST is not implemented** — `crates/cdc-worker/src/dlq/postgres_dlq.rs:208-220`

  The alert body is a `tracing::error!` call followed by `Ok(())`. The spec requires a POST to `CDC_ALERT_WEBHOOK_URL` (if set) for `data_integrity` errors. Fix: accept `alert_webhook_url: Option<String>` in `DlqManager::new()` and send an HTTP POST using `reqwest` when set and `error_class == "data_integrity"`.

- [ ] **`start_backfill_handler` is a stub** — `crates/cdc-worker/src/health/monitor.rs:238-245`

  Returns `"backfill_started"` immediately without triggering a backfill. `POST /internal/cdc/backfill/start` is not functional.

- [ ] **Missing unit test: `PendingQueue::resolve()` returns blocked ops when prerequisite is provided** — `crates/cdc-worker/src/retry/pending_queue.rs`

  No `#[cfg(test)]` block exists in `pending_queue.rs`. Spec acceptance criterion requires this test.

- [ ] **Missing integration test (marked `#[ignore]`): full pipeline — insert PG row, verify TypeDB entity created**

  No such test exists in the codebase. Spec acceptance criterion requires it.

---

### Warnings (should fix)

- [ ] **`unwrap()` on `TcpListener::bind` and `axum::serve` panics on port conflict** — `crates/cdc-worker/src/health/monitor.rs:94-95`

  Panics at runtime if the port is already bound. Change `start(&self)` to `async fn start(&self) -> Result<()>` and propagate errors with `?`.

- [ ] **Prometheus `/metrics` endpoint returns hardcoded zeros** — `crates/cdc-worker/src/health/monitor.rs:113-158`

  All 8 metrics are static strings with value 0. No actual counters/gauges are incremented. Wire up real instruments.

- [ ] **`DependencyNotFound` detection relies on fragile string heuristic** — `crates/cdc-worker/src/consumer/handler.rs:285-289`

  Checks `e.to_string().contains("concept") && e.to_string().contains("not")`. False positives possible for schema errors. Map on a more specific TypeDB error message or code.

- [ ] **`DlqManager` has no access to `alert_webhook_url`** — `crates/cdc-worker/src/dlq/postgres_dlq.rs`

  Fixing the alert webhook requires threading `alert_webhook_url: Option<String>` into `DlqManager::new()`.

---

### Notes (optional improvements)

- `StreamReadOptions` is imported in handler.rs but currently unused — dead import generating a compiler warning until `read_messages` is implemented.

- `process_batch` conflates stream message IDs with op-level success. A cleaner design tracks `(stream_id, Vec<TypeqlOp>)` pairs so per-message ACK decisions are based on whether all ops from that message succeeded.

- `BackfillScanner` owns `MultiplexedConnection` by value rather than `Arc<RwLock<...>>`, making it incompatible with the connection owned by `StreamConsumer`. Backfill should create its own Redis connection or adopt the same shared-connection pattern.

- `drain_timed_out_pending` fires after every batch. At high throughput a 60-second interval timer would be more appropriate than per-batch execution.

---

### Summary

The implementation has correct architectural scaffolding: module layout matches the spec, `ExponentialBackoff` struct and math are correct, `PendingQueue` data structures are correct, `DlqManager` SQL queries are correct and parameterized, and `assemble_query()` correctly follows the clause-based assembly table from the spec.

However, the consumer handler's three core execution paths — reading messages (XREADGROUP), deserializing messages (parse_batch), and acknowledging messages (XACK) — are all stubs or broken. Additionally: dependency routing to the pending queue is defeated by a return-type mismatch in `execute_op`; per-op retry is never applied; backfill pagination is incomplete; backfill startup is absent; and the alert webhook is not implemented. The code as written would process zero events and never ACK anything.
