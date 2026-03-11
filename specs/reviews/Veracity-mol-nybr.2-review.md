## Review: Block 3b — Staging Publisher (block-3b-staging)
## Review cycle: 2 (post-fix)

### Status: NEEDS_CHANGES

---

### Previously Reported Issues — Resolution Status

All five critical issues from cycle 1 have been addressed:
- ✅ Separate trigger functions for articles/workspaces/claims (no more column mismatches)
- ✅ `run()` outer loop correctly re-enters `run_poll_loop()` after standby returns
- ✅ DLQ path does NOT call `mark_published()` — rows stay unpublished for future recovery
- ✅ `UNIQUE (batch_id, source_table)` added + `ON CONFLICT DO UPDATE` in batch trigger
- ✅ Redis `MultiplexedConnection` acquired once per batch, reused across events

---

### Critical Issues (must fix)

- [ ] **`cdc_notify_claims_delete()` fails when `articles.user_id` is NULL, blocking all claim deletes for desktop-mode articles** (`0002_cdc_tables.sql:274–308`)

  `SELECT a.user_id INTO v_user_id FROM articles a WHERE a.id = OLD.article_id` returns NULL for
  desktop/single-user articles where `articles.user_id IS NULL` (schema.sql line 8: `user_id UUID`
  is nullable; comment: "NULL = desktop single-user"). The subsequent
  `INSERT INTO cdc_delete_log (... user_id NOT NULL)` then raises a NOT NULL violation. Because
  PostgreSQL trigger errors abort the parent statement, every `DELETE FROM claims WHERE ...`
  for a single-user article will fail at runtime after this migration is applied.

  Fix: skip or guard when `v_user_id IS NULL`:
  ```sql
  IF v_user_id IS NULL THEN RETURN OLD; END IF;
  ```
  or use a nil-UUID sentinel consistent with the rest of the schema
  (`'00000000-0000-0000-0000-000000000000'`).

---

### Warnings (should fix)

- [ ] **Advisory lock held on untracked pool connection** (`publisher.rs:81–87`)

  `pg_try_advisory_lock(42)` is a PostgreSQL session-level lock. It is acquired on whichever
  pooled connection sqlx happens to allocate. That connection is returned to the pool after the
  call. If the pool's idle-timeout evicts that connection (or PG kills idle backends), the lock is
  silently released while the publisher continues polling. A second instance would then acquire
  the lock and two publishers run concurrently.

  Fix: open a dedicated `PgConnection`, hold it for the lifetime of `run_poll_loop()`, and run
  both the advisory lock query and all poll queries on that connection.

- [ ] **`typedb_pool` created but unused — startup failure risk + wasted connections** (`main.rs:48–49`)

  A full TypeDB connection pool is opened at startup even though the staging publisher does not
  use TypeDB. If TypeDB is unavailable, the CDC worker refuses to start — even though the staging
  publisher can work fine without TypeDB. The `#[allow(unused_variables)]` lint suppression at
  `main.rs:3` masks this.

  Fix: remove TypeDB pool construction from this block (it belongs in the consumer/transformer
  blocks that will use it). If it must stay for future blocks, move it behind a feature flag or
  lazy-init.

- [ ] **No unit tests for critical paths**

  The publisher's most failure-prone paths — user_id validation + DLQ write, XADD → mark-published
  round trip, advisory lock acquisition — have no tests. These are the paths most likely to
  silently regress when the consumer/transformer blocks extend this code.

---

### Notes (optional improvements)

- Two trigger functions (`cdc_notify_articles_insert`, `cdc_notify_workspaces_insert`) instead of
  the spec's single `cdc_notify_insert()`. This is a valid and correct deviation since `articles`
  has no `workspace_id` column. A comment in the migration documenting the choice would help
  future maintainers.

- `ON CONFLICT DO UPDATE` (vs spec's `ON CONFLICT DO NOTHING`) combined with the added UNIQUE
  constraint is functionally better — aggregate counts stay current as rows are inserted.
  The per-row subquery scanning both tables for every insert is O(N) on batch size; this is
  acceptable for expected volumes but the spec's alternative (explicit post-batch INSERT from the
  extraction service) remains simpler and more predictable.

- `StagingEvent.batch_id` / `user_id` are typed as `String` instead of `uuid::Uuid`
  (`publisher.rs:17–24`). Works, but loses type safety available via sqlx's uuid feature.
