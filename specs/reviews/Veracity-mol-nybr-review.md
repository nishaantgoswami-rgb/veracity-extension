## Review: Block 3 — CDC Pipeline (`crates/cdc-worker`)

### Status: NEEDS_CHANGES

---

> **Review History**: Wave 3 critical issues (TypeDB 2.x syntax, wrong QueryBuilder method,
> panic on invalid UUID, backfill not publishing to Redis) were fixed in the last commit.
> This review covers the remaining issues in the current code.

---

### Critical Issues (must fix)

- [ ] **`cdc_delete_log` rows never marked `processed = TRUE`** — `transformer/mod.rs:549–637`:
  `transform_delete` queries `WHERE processed = FALSE` but never calls `UPDATE cdc_delete_log SET processed = TRUE, processed_at = NOW() WHERE id = $1` after processing. Every invocation for a user will re-process all their unprocessed deletes. On the next CDC event for that user, the same deletes are picked up again, causing repeated deletion attempts against TypeDB. The `processed_at` column in the schema DDL confirms this was intended to be updated.

- [ ] **`claims.user_id` and `claims.batch_id` do not exist in schema** — `transformer/mod.rs:277–291` vs `crates/core/src/storage/postgres/schema.sql:29–45`:
  `transform_claims` queries `SELECT c.id, c.user_id, ... FROM claims c WHERE c.batch_id = $1`. The existing `claims` table has neither a `user_id` nor a `batch_id` column. This will fail with a PostgreSQL column-not-found error for every `claims_inserted` event. All claims will fail to sync to TypeDB.

- [ ] **TypeQL injection via hand-rolled `escape_typeql_string`** — `transformer/mod.rs:742–744`, used at lines 69–96, 217–253, 307–308, 457–503, 671–692:
  User-controlled strings from PostgreSQL rows (title, url, author, name, description, claim text, link_type, transition_reason, etc.) are interpolated into TypeQL query strings via `format!()` after only escaping `\` and `"`. This is the wrong architectural pattern — the `veracity-typedb` `QueryBuilder` is the designated security boundary and should be generating queries, not receiving pre-built strings. The current `escape_typeql_string` does not handle TypeQL newline sequences or other special contexts. If `QueryBuilder` does not support typed parameter binding, at minimum the escape function must cover all TypeQL string special characters and be audited against the TypeDB 3.8.1 parser spec.

- [ ] **`split_typeql_delete` splits on substring `"delete"`, not keyword** — `consumer/handler.rs:218`:
  `typeql.splitn(2, "delete")` splits on the first occurrence of the four characters `d-e-l-e-t-e` anywhere in the string. If any attribute value in the match clause happens to contain the substring "delete" (e.g., a workspace name, transition reason, or any other text field), the split occurs at the wrong position, misrouting the match and delete portions and producing a malformed query. Fix: store match and delete strings separately in `TypeqlOp` rather than concatenating and re-splitting.

---

### Warnings (should fix)

- [ ] **`drain_timed_out` partition predicate is inverted** — `retry/pending_queue.rs:52–54`:
  The predicate `d <= timeout` returns `true` for items that have NOT yet timed out. These are assigned to `timed` and extended into `timed_out`. Items that have actually exceeded the timeout (where `d > timeout`) go into `remaining` and stay in the queue. The function returns fresh items as "timed out" and retains genuinely timed-out items indefinitely. Fix: invert to `d > timeout`.

- [ ] **Health monitor spawned AFTER synchronous backfill** — `main.rs:94–106`:
  `scanner.run_full_backfill().await` is awaited directly on the main task. `tokio::spawn(health_monitor.serve())` is not called until after backfill returns. For large tables, a full backfill can take minutes or hours — during which the health endpoint at `config.health_port` is not reachable. Kubernetes liveness/readiness probes will observe the pod as unhealthy and may restart it. Fix: spawn backfill as a task alongside the health monitor.

- [ ] **No unit tests for any critical path** — entire `crates/cdc-worker/src/`:
  The transformer (TypeQL generation, delete orchestration), the retry queue, and the checkpoint module have no unit tests. The inverted `drain_timed_out` predicate and the `processed = FALSE` update gap would both have been caught by tests. The spec review checklist requires tests for critical paths.

- [ ] **`/internal/cdc/backfill/start` endpoint is a non-functional stub** — `health/monitor.rs:262–267`:
  The handler accepts requests and returns `202 Accepted` but ignores all query parameters (`table`, `since`) and does not trigger a backfill. This deviates from the spec's intent for this endpoint.

- [ ] **`source-document` idempotency guard checks `document-id` but `@key` is on `entity-id`** — `transformer/mod.rs:72–98`:
  The idempotency pattern `not { $doc isa source-document, has document-id "..."; }` uses `document-id` as the uniqueness check, but `entity-id` is the `@key` attribute on `evidence-entity` (per `veracity-schema.tql`). If TypeDB enforces the `@key` constraint before evaluating `not { }`, a duplicate insert with the same `entity-id` will raise a key constraint error rather than being gracefully skipped. Fix: guard on `entity-id` since that is the declared identity key.

---

### Notes (optional improvements)

- `format_datetime` at `transformer/mod.rs:739` formats as `%Y-%m-%dT%H:%M:%SZ` (second precision, literal `Z`). Verify this satisfies TypeDB 3.8.1's ISO-8601 datetime requirements — sub-second precision (`%.3f`) may be required for some attribute types.
- `transformer/mod.rs:675`: `let transition_type = transition_type;` is a no-op rebinding; remove it.
- Sub-transformer files (`transformer/articles.rs`, `transformer/claims.rs`, etc.) contain only `// Placeholder - core logic in mod.rs`. The spec intended logic split across these files; the current layout diverges from spec structure but is not a correctness issue.
- `staging/publisher.rs:100,106–147`: `user_id` is modeled as `Option<uuid::Uuid>` despite `NOT NULL` in the schema DDL. The `user_id.is_none()` DLQ path at line 106 is unreachable dead code given the DB constraint.

---

### Resolved Since Last Review (Wave 3)

The following issues from the prior review wave were fixed in commit `770e8f9`:

- ~~`isa relation, links (subject: $e)` — TypeDB 2.x `links` keyword~~ — **FIXED**: now `$rel (subject: $e) isa entity-link`
- ~~`$s of $e` delete syntax — TypeDB 2.x~~ — **FIXED**: now `delete $e has lifecycle-state $s;`
- ~~`QueryBuilder::for_user()` panicking on invalid UUID~~ — **FIXED**: now uses `for_user_result()`
- ~~Delete ops routed through `insert_query()`~~ — **FIXED**: `delete_query()` used for delete ops
- ~~`has user-id "literal"` hardcoded in queries~~ — **FIXED**: now uses `has user-id $uid`
- ~~Backfill scanner not publishing to Redis~~ — **FIXED**: all table scanners now call `xadd()`
