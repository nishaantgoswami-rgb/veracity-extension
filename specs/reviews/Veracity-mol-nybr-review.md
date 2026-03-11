## Review: CDC Pipeline (Block 3) — Wave 3

### Status: NEEDS_CHANGES

---

### Critical Issues (must fix)

- [ ] **All TypeQL ops routed through `insert_query()` regardless of operation type** — `consumer/handler.rs:181`. Delete ops and compound match-delete-insert ops all call `QueryBuilder::for_user(&event.user_id).insert_query(&op.typeql)`. The `inject_uid_binding` logic for inserts will corrupt delete queries by injecting a `$uid == "..."` clause into the match and possibly appending to the insert block, producing malformed TypeQL. Delete operations must use `delete_query()` and compound ops must use whichever typed method is appropriate. This single call site is responsible for all TypeDB writes — every write is affected.

- [ ] **Transformer hardcodes `has user-id "..."` literals instead of `has user-id $uid`** — `transformer/mod.rs` throughout (e.g., lines 78–79, 235, 323, 467). The `QueryBuilder` contract requires callers to include `has user-id $uid` on entities so that `inject_uid_binding` can bind `$uid == "...";` in the match. The transformer instead hardcodes the literal UUID (e.g., `has user-id "{user_id_str}"`). The result is a dangling `$uid == "...";` binding that is declared but never referenced in the query body. TypeDB may reject queries with unbound variables, and even if it does not, the multi-tenancy guarantee from `QueryBuilder` is bypassed — user isolation is entirely dependent on the event payload, not the security layer.

- [ ] **`links` keyword is invalid TypeDB 3.x syntax — runtime rejection** — `transformer/mod.rs:581–582`. `$rel isa relation, links (subject: $e);` uses `links` which does not exist in TypeDB 3.x TypeQL. The correct syntax for role-player patterns uses `($role: $e) isa relation-type`. This query will be rejected by TypeDB at runtime. Every hard-delete event will fail.

- [ ] **`$s of $e` attribute-delete syntax is TypeDB 2.x — invalid in TypeDB 3.x** — `transformer/mod.rs:622` (soft-delete), `transformer/mod.rs:715` (lifecycle negation). TypeDB 3.x syntax for removing attribute ownership is `delete $e has attribute-type $s;`. The `$s of $e;` form is TypeDB 2.x only and will be rejected. Every soft-delete and lifecycle negation event will fail at runtime.

- [ ] **`QueryBuilder::for_user()` panics on invalid UUID, silently killing the consumer task** — `consumer/handler.rs:181`. `event.user_id` is a raw `String` deserialized from Redis without UUID format validation. `QueryBuilder::for_user()` calls `panic!()` on an invalid UUID. A panic inside a `tokio::spawn` task silently kills the consumer without triggering retry, DLQ routing, or error logging. The only sign of failure is an abrupt loop exit. **Fix**: validate `event.user_id` as a UUID before calling `for_user()` and map the error to `CdcError::Transformation`, routing to DLQ.

- [ ] **Backfill scanner never publishes to Redis — initial sync is a complete no-op** — `backfill/scanner.rs`. The `redis_client` field is stored in the struct but is never called. The scan loops query PostgreSQL rows and advance the cursor without generating any CDC events for the rows found. Per spec Component 5, backfill must publish events into the Redis stream so the consumer can write rows to TypeDB. As implemented, running backfill leaves TypeDB unchanged.

---

### Warnings (should fix)

- [ ] **`transform_delete` fetches all unprocessed deletes for the user — not scoped to the current event** — `transformer/mod.rs:549–561`. The query filters by `user_id` and `processed = FALSE` without constraining to the specific entity id from the CDC event. On every delete event for user X, all unprocessed `cdc_delete_log` rows for user X are re-fetched and processed. If multiple delete events arrive, rows are processed multiple times until they are marked processed — but there is no code in this transformer that marks rows as processed (the `processed` column is never updated). This will cause unbounded duplicate processing.

- [ ] **`TypeDbError::Query` is mapped to `CdcError::TypeDbTransaction` — permanent failures retry forever** — `error.rs:102`. `TypeDbError::Query` represents TypeDB rejecting a query (permanent error), but the mapping puts it in the same variant as `TypeDbTransaction` which `is_transient()` returns `true` for. Events with structurally invalid TypeQL will be retried indefinitely instead of being routed to DLQ.

- [ ] **Non-deterministic JOIN in `transform_claims` — duplicate ops when multiple entities share a name** — `transformer/mod.rs:286–288`. `LEFT JOIN extracted_entities ee ON ee.name = c.subject AND ee.user_id = c.user_id` matches on entity name, which is not unique. If two entities share the same name, the join produces two rows per claim, generating duplicate `claim-about` relations in TypeDB and potentially duplicate `claim` insert ops.

- [ ] **`notify_waiters()` on shutdown loses the signal if tasks are not yet awaiting** — `main.rs:125–127`. `Notify::notify_waiters()` only wakes tasks currently suspended on `notified()`. If a worker task is mid-processing when the notification fires, it misses the signal and never terminates. Use `CancellationToken` from `tokio-util` or store the notification as a persistent flag.

- [ ] **Advisory lock key `42` is a magic constant — silent collision risk** — `staging/publisher.rs:35–37,66`. If any other crate or future component uses `pg_try_advisory_lock(42)`, the publisher fails to acquire its lock and exits the polling loop silently. Define a named constant with a documented value specific to this component.

- [ ] **`backfill/scanner.rs:325` uses panicking `.get()` instead of `.try_get()`** — All other row reads in the file use `try_get()`. A schema change to `cdc_sync_cursors` (e.g., column rename) will cause a panic in `get_cursor` rather than a graceful error.

- [ ] **Backfill runs synchronously on the main task before health monitor starts** — `main.rs:94–103`. For large databases, `run_full_backfill()` blocks the main task for minutes or hours. The health monitor is not spawned until after backfill completes. Backfill should be spawned as a task so the health endpoint is reachable during the scan.

---

### Notes (optional improvements)

- `transformer/mod.rs:675`: `let transition_type = transition_type;` is a no-op rebinding — remove it.
- `transformer/mod.rs:744`: `format_datetime` uses `%H:%M:%SZ` with a literal `Z` suffix. Verify this satisfies TypeDB 3.8.1 ISO-8601 datetime requirements; sub-second precision (`%.3f`) may be required.
- Sub-transformer files (`transformer/articles.rs`, `transformer/claims.rs`, `transformer/entities.rs`, etc.) are empty stubs. The spec expects logic split across these files; all logic is in `mod.rs`. Not a correctness blocker but diverges from the spec's file structure.
- `consumer/handler.rs`: failed events that error in `process_event` are logged but not ACKed and not routed to DLQ. They will be reclaimed by `XAUTOCLAIM` after 60 seconds and retried indefinitely. Consider routing to DLQ after `max_retries`.
- Previous Wave 3 review Issue 2 was incorrect: the `transform_claims` query uses `WHERE c.batch_id = $1` (not `WHERE c.id = $1`) — this is correct. Previous review Issue 5 ("TypeDB 3.x does not support combined delete and insert") is also inaccurate; TypeDB 3.x does support match-delete-insert in a single query. The problem with those queries is the `$s of $e` syntax (TypeDB 2.x), not the combination.
