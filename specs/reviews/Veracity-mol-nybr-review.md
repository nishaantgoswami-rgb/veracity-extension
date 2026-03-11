## Review: CDC Pipeline (Block 3) — Wave 3

### Status: NEEDS_CHANGES

---

### Critical Issues (must fix)

- [ ] **`QueryBuilder::for_user().query()` does not exist — will not compile** — `consumer/handler.rs:177`. The `QueryBuilder` API exposes `match_query()`, `insert_query()`, `delete_query()`, `fetch_query()` — there is no `.query()` method. Additionally, the raw TypeQL strings embed `has user-id "..."` literals directly instead of using `has user-id $uid` placeholders, so `QueryBuilder`'s `inject_uid_binding` will prepend a dangling `$uid == "..."` binding, producing malformed TypeQL. **Fix**: Transformer must emit `has user-id $uid` patterns; consumer must call the typed builder method (`insert_query`, `delete_query`, etc.) matching the op type.

- [ ] **`transform_claims` filters on wrong column — fetches zero rows** — `transformer/mod.rs:288-301`. `WHERE c.id = $1` uses the claim PK instead of `WHERE c.batch_id = $1`. Compare with `transform_entities` (line 198) and `transform_links` (line 421) which correctly use `batch_id`. Copy-paste error: the claims transformer will return zero rows on every invocation.

- [ ] **Invalid `links` keyword in hard-delete TypeQL — TypeDB 3.x syntax error** — `transformer/mod.rs:587-593`. `$rel isa relation, links (subject: $e);` uses `links` which does not exist in TypeDB 3.x TypeQL. This query will be rejected at runtime. **Fix**: Use `$rel ($e) isa relation;` or the appropriate role-player pattern syntax.

- [ ] **`QueryBuilder::for_user()` panics on invalid UUID — kills async worker silently** — `consumer/handler.rs:177`. `event.user_id` is a raw `String` deserialized from Redis without UUID validation. A malformed user_id causes an uncaught panic in the tokio task, silently killing the consumer without triggering error handling, retry, or DLQ routing. **Fix**: Use `QueryBuilder::for_user_result()` and propagate via `?`.

- [ ] **`match/delete/insert` compound query is invalid in TypeDB 3.x** — `transformer/mod.rs:719-738` (lifecycle negation) and `transformer/mod.rs:626-633` (soft-delete). TypeDB 3.x does not support combined `delete` and `insert` blocks in a single query. Attribute replacement requires two separate queries (delete old, insert new) within the same transaction.

---

### Warnings (should fix)

- [ ] **`staging_id` field in `CdcEvent` is assigned but never used** — `transformer/mod.rs:41`. Dead code with unclear intent; `transform_article` queries on `batch_id` instead. Remove or use it correctly.

- [ ] **Backfill scanner fetches rows but never publishes to Redis — initial sync is a no-op** — `backfill/scanner.rs:67-103`. `redis_client` field is stored but never called. The scanner advances the cursor without generating CDC events for unsynced rows. Spec Component 5 requires backfill to publish events into the pipeline.

- [ ] **Advisory lock number `42` is a magic constant — silent collision risk** — `staging/publisher.rs:35-37,66`. If any other component uses `42`, the publisher fails to acquire its lock and exits the polling loop with no error. Use a named constant with a documented, unique integer.

- [ ] **`get_cursor` uses panicking `r.get()` instead of `r.try_get()`** — `backfill/scanner.rs:325`. All other row accesses use `try_get()`. This will panic at runtime if the `cdc_sync_cursors` schema changes (e.g., column rename).

- [ ] **`notify_waiters()` on shutdown is non-persistent — signal can be lost** — `main.rs:113-121`. If all worker tasks are mid-processing (not yet awaiting `notified()`) when the 30-second timeout fires, the notification is dropped and workers never stop. Use `CancellationToken` from `tokio-util` or `notify_one()` with a permit.

- [ ] **`TypeDbError::Query` mapped to `CdcError::TypeDbTransaction` — bad retry behavior** — `error.rs:102`. Query rejections (permanent errors) will be retried as transient transaction errors instead of being routed to DLQ immediately.

---

### Notes (optional improvements)

- `transformer/mod.rs:683`: `let transition_type = transition_type;` is a no-op rebinding — remove it.
- `transformer/mod.rs:752`: `format_datetime` uses `%H:%M:%SZ` with literal `Z` but no sub-second precision (`%.3f`). Verify against TypeDB 3.8.1 ISO-8601 datetime requirements.
- Sub-transformer files (`transformer/articles.rs`, `transformer/claims.rs`, etc.) are all stubs (`// Placeholder - core logic in mod.rs`). The spec requires logic split across these files; `mod.rs` is a monolith. Not a correctness blocker but diverges from spec architecture.
