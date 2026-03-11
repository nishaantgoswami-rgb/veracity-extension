## Review: Block 3 — CDC Pipeline (`crates/cdc-worker`)

### Status: NEEDS_CHANGES

---

### Critical Issues (must fix)

- [ ] **TypeQL injection via string formatting** — `transformer/mod.rs` lines 83–99, 250–259, 312, 327, 476, 501–502, 657. User-controlled string values (titles, URLs, aliases, descriptions, claim text) are inserted into TypeQL queries using `push_str`/`format!` without escaping. A double-quote in any field terminates the TypeQL string literal. Fix: escape `\` → `\\` then `"` → `\"` for all string values before embedding.

- [ ] **Consumer is a non-functional stub** — `consumer/handler.rs` lines 50–64. `CdcConsumer::run` is an infinite sleep loop with dead `if false { break; }` code. It never reads from Redis Streams, never calls the transformer, never writes to TypeDB, never ACKs, never routes to DLQ. The entire pipeline does not function.

- [ ] **Article/workspace query binds `batch_id` as primary key** — `transformer/mod.rs` lines 48–57 (`WHERE id = $1` with `.bind(batch_id)`). The event's `batch_id` is a staging batch UUID, not the `articles.id`. The query returns zero rows on every invocation. Same issue in `transform_workspace` at lines 130–139.

- [ ] **Delete transform missing `user_id` filter — cross-tenant data access** — `transformer/mod.rs` lines 539–549. `cdc_delete_log` is queried without filtering by user. A delete event for user A processes user B's entities. TypeQL delete ops at lines 567–613 also have no `has user-id` guard in the match clause — any entity matching the `entity-id` across all tenants will be deleted.

- [ ] **Lifecycle transform ignores event — fetches arbitrary row** — `transformer/mod.rs` lines 633–643. The `event` parameter is never used. The query does `ORDER BY created_at DESC LIMIT 1` across the entire `evidence_lifecycle_events` table, fetching the most-recent row from any user. Both a correctness bug and a cross-tenant security violation.

- [ ] **Hard-delete TypeQL syntax invalid for TypeDB 3.x** — `transformer/mod.rs` lines 567–573. `$rel ($e) isa relation; delete $rel;` is TypeDB 2.x syntax. TypeDB 3.x requires role-scoped match with typed delete (`delete $rel isa <type>;`). Verify against TypeDB 3.8.1 API.

- [ ] **`source-document` insert missing required `entity-id @key`** — `transformer/mod.rs` lines 76–101. Schema defines `evidence-entity` with `entity-id @key`. The insert sets `document-id`, `user-id`, etc. but never `entity-id`. Every `source-document` insert will fail with a schema violation at runtime.

- [ ] **`unwrap()` on `user_id` after None-guard** — `staging/publisher.rs` line 118. `user_id.unwrap()` will panic if the `None` check at line 106–112 is bypassed or code is refactored. Additionally, when `None` and `continue` fires, the staging event's `published` column is never updated, causing a tight busy-loop on the next poll. Use `ok_or(CdcError::MissingUserId)` instead.

- [ ] **Backfill scanner infinite loop — cursor not advanced** — `backfill/scanner.rs` lines 70–103 (and all five scan methods). The paginated query always binds `since` (the original parameter), never `last_cursor`. When the table has more rows than `backfill_batch_size`, the same page is re-fetched indefinitely. Must bind `last_cursor` after the first page.

---

### Warnings (should fix)

- [ ] **`drain_timed_out` filter logic inverted** — `retry/pending_queue.rs` lines 46–69. The `filter` closure returns `true` for `elapsed > timeout`, retaining the timed-out ops and dropping the live ones. Use `partition` or invert the condition.

- [ ] **All health/DLQ handlers are stubs** — `health/monitor.rs` lines 88–160. `health_handler` always returns healthy/zero-metrics. All DLQ and backfill handlers return empty success without touching the DLQ. `PostgresDlq` is constructed in `main.rs` but never passed to `HealthMonitor`.

- [ ] **Shutdown signal never checked** — `consumer/handler.rs` line 57. `if false { break; }` — the consumer loop cannot be stopped gracefully even when shutdown is signaled.

- [ ] **SIGTERM not handled** — `main.rs` lines 109–113. Only `tokio::signal::ctrl_c()` (SIGINT) is handled. Kubernetes sends SIGTERM for pod termination. Add `tokio::signal::unix::signal(SignalKind::terminate())` to the select.

- [ ] **Claims join on non-unique `name` — duplicate TypeQL ops** — `transformer/mod.rs` lines 283–296. `LEFT JOIN extracted_entities ee ON ee.name = c.subject` produces multiple rows if multiple entities share a name, generating duplicate insert ops. Also, `c.id = $1` with `batch_id` bound has the same batch_id-vs-primary-key mismatch as Issue 3.

- [ ] **`format_datetime` drops timezone indicator** — `transformer/mod.rs` line 724. Format `"%Y-%m-%dT%H:%M:%S"` produces naive datetimes without timezone. TypeDB 3.8 may require `Z` suffix or sub-second precision. Verify; use `"%Y-%m-%dT%H:%M:%SZ"` at minimum.

- [ ] **`unwrap()` on epoch construction** — `backfill/scanner.rs` line 39. `Utc.with_ymd_and_hms(1970,1,1,0,0,0).unwrap()` — use `DateTime::UNIX_EPOCH` instead.

---

### Notes (optional improvements)

- `config.rs` silently falls back to defaults on parse failure (`parse().unwrap_or(1729)`). A misconfigured env var gives no error signal. Prefer explicit failure.

- Advisory lock uses hardcoded magic number `42` in `staging/publisher.rs` lines 35–46. Use a named constant or app-name hash to avoid collisions with other code sharing the database.

- `BackfillScanner` stores `redis_client` but never uses it in any scan method. Backfill events are never published to Redis — the spec requires them to be injected into the pipeline.
