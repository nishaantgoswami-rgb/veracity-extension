//! Integration tests for the CDC worker pipeline.
//!
//! These tests require live infrastructure (PostgreSQL, Redis, TypeDB) and are
//! therefore gated with `#[ignore]`.  Run them with:
//!
//! ```sh
//! cargo test -p cdc-worker --test integration -- --ignored
//! ```
//!
//! Prerequisites:
//!   DATABASE_URL  — PostgreSQL connection string pointing to a test database
//!   REDIS_URL     — Redis connection string
//!   TYPEDB_HOST   — TypeDB server host
//!   TYPEDB_PORT   — TypeDB server port (default 1729)
//!   TYPEDB_DATABASE — TypeDB database name (will be created if absent)

/// Full pipeline smoke test: insert a PostgreSQL row, verify that the CDC
/// worker produces a corresponding TypeDB entity.
///
/// Spec requirement (Block 3f acceptance criteria):
///   "Integration test (marked `#[ignore]`): full pipeline — insert PG row,
///    verify TypeDB entity created."
///
/// Implementation notes (Block 3d / 3e dependency):
///   The transformer stubs (`transform_article`, `transform_entities`, …) are
///   `todo!()` until Block 3d merges.  Once those are implemented this test
///   should be updated to:
///     1. Connect to the test databases using env vars above.
///     2. Insert a row into `articles` (or another CDC-tracked table).
///     3. Publish a synthetic CDC event to the Redis stream used by the worker.
///     4. Start a `StreamConsumer` instance pointed at the test infra.
///     5. Let it process one batch (or use a one-shot helper).
///     6. Query TypeDB and assert the expected `source-document` entity exists.
///     7. Clean up the inserted rows and TypeDB entities.
#[tokio::test]
#[ignore = "requires live PostgreSQL + Redis + TypeDB; enable once Block 3d transformers are implemented"]
async fn test_full_pipeline_insert_pg_row_creates_typedb_entity() {
    todo!(
        "Block 3d dependency: implement transformer stubs before wiring up this test. \
         See integration.rs module doc for the required setup steps."
    )
}
