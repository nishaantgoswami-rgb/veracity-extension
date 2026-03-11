## Review: Block 3f - Consumer, Retry, DLQ & Backfill

### Status: NEEDS_CHANGES

### Critical Issues (must fix)

- [ ] **Missing multi-tenancy filtering in TypeQL queries** (`crates/cdc-worker/src/consumer/handler.rs:350-365`)
  
  The spec explicitly requires all queries to include user-id filtering:
  > All queries include `$thing has user-id $uid; $uid == $user_id;` for multi-tenancy
  
  Looking at `assemble_query()` in `handler.rs`, the method only assembles queries based on `delete_clause` and `insert_clause` but does NOT inject any user-id filtering. This is a **security vulnerability** that could lead to data leakage between users.
  
  The `user_id` is available in the `CdcEvent` (parsed at line 224-248), but it's never used to filter TypeQL queries. The handler needs to inject user-id constraints into every query.

- [ ] **Transformer has unimplemented placeholder functions** (`crates/cdc-worker/src/transformer/mod.rs:419-474`)
  
  The transformer module contains `todo!()` placeholders for all per-table transformers:
  - `articles::transform_article`
  - `entities::transform_entities`
  - `claims::transform_claims`
  - `entity_links::transform_links`
  - `workspaces::transform_workspace`
  - `lifecycle::transform_lifecycle`
  
  The spec states:
  > No stubs or placeholder implementations returning dummy data
  
  These `todo!()` macros will panic at runtime if any CDC event is processed. Either these should return empty vectors (allowing the consumer to skip these event types gracefully), or this block should not be merged until the transformers are implemented.

### Warnings (should fix)

- [ ] **PendingQueue removes all entries for a key on resolve** (`crates/cdc-worker/src/retry/pending_queue.rs:54`)
  
  Current behavior: `self.inner.remove(&key)` removes ALL pending ops for that dependency key.
  
  The spec's `resolve()` description is ambiguous about whether multiple ops for the same dependency should all be resolved at once. Current implementation is correct per the spec but could be improved to track individual pending operations more precisely.

- [ ] **Staging publisher writes to DLQ with hardcoded consumer_id** (`crates/cdc-worker/src/staging/publisher.rs:180`)
  
  Uses `&self.config.consumer_id` but should use a distinct identifier like "staging-publisher" for better traceability in DLQ entries.

### Notes (optional improvements)

- **Code organization**: The single `handler.rs` file contains multiple modules (backoff, pending_queue, DLQ) concatenated together. While this works, it's unusual for Rust codebases. Consider splitting into separate files under `consumer/handler.rs`.

- **Test coverage**: The unit tests for `ExponentialBackoff` and `PendingQueue` are good. Consider adding integration tests for the consumer loop with mocked Redis/TypeDB.

- **Graceful shutdown**: The consumer respects SIGTERM and drains in-flight batches (max 30s) as specified. Implementation looks correct.

- **Health monitor**: All required Prometheus metrics and endpoints are implemented. The metrics use global atomics which is simple but may have issues in multi-instance deployments.

- **Backfill**: Cursor-based pagination is implemented correctly with proper table ordering (workspaces → articles → extracted_entities → claims → entity_links → evidence_lifecycle_events).

- **Error handling**: The `CdcError` enum uses `thiserror` correctly and implements proper classification for transient vs permanent errors. The `error_class()` method maps errors to appropriate categories.
