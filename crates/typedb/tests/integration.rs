//! Integration tests for the TypeDB client.
//!
//! These tests require a running TypeDB instance and are marked with `#[ignore]`
//! by default. Run with: `cargo test --package veracity-typedb -- --ignored`

use veracity_typedb::{QueryBuilder, SchemaQueryBuilder, TypeDbConfig, TypeDbPool};

const TEST_UUID: &str = "550e8400-e29b-41d4-a716-446655440000";

#[tokio::test]
#[ignore]
async fn test_connect_and_health_check() {
    let config = TypeDbConfig::from_env();
    let pool = TypeDbPool::connect(&config)
        .await
        .expect("Failed to connect to TypeDB");

    let health = pool.health_check().await.expect("Health check failed");
    assert!(health.connected, "Should be connected");
    assert!(health.database_exists, "Database should exist");

    pool.health_check().await.unwrap();
}

#[tokio::test]
#[ignore]
async fn test_simple_match_query() {
    let config = TypeDbConfig::from_env();
    let pool = TypeDbPool::connect(&config)
        .await
        .expect("Failed to connect to TypeDB");

    let tx = pool
        .read_transaction()
        .await
        .expect("Failed to start read transaction");

    let query = QueryBuilder::for_user(TEST_UUID).match_query("$e isa evidence-entity;");

    let result = tx.execute(&query).await.expect("Query failed");
    assert!(!result.is_empty());

    tx.rollback().await.unwrap();
}

#[tokio::test]
#[ignore]
async fn test_insert_and_read_back() {
    let config = TypeDbConfig::from_env();
    let pool = TypeDbPool::connect(&config)
        .await
        .expect("Failed to connect to TypeDB");

    let tx = pool
        .write_transaction()
        .await
        .expect("Failed to start write transaction");

    let query = QueryBuilder::for_user(TEST_UUID).insert_query(&format!(
        "$e isa evidence-entity, has user-id $uid, has name \"test-entity-{}\";",
        TEST_UUID
    ));

    let result = tx.execute(&query).await;
    assert!(result.is_ok(), "Insert should succeed");

    tx.commit().await.expect("Failed to commit");

    let tx = pool
        .read_transaction()
        .await
        .expect("Failed to start read transaction");

    let query = QueryBuilder::for_user(TEST_UUID).match_query(&format!(
        "$e isa evidence-entity, has user-id $uid, has name \"test-entity-{}\";",
        TEST_UUID
    ));

    let result = tx.execute(&query).await.expect("Query failed");
    assert!(!result.is_empty(), "Should find the inserted entity");

    tx.rollback().await.unwrap();
}

#[tokio::test]
#[ignore]
async fn test_schema_query() {
    let config = TypeDbConfig::from_env();
    let pool = TypeDbPool::connect(&config)
        .await
        .expect("Failed to connect to TypeDB");

    let tx = pool
        .schema_transaction()
        .await
        .expect("Failed to start schema transaction");

    let query = SchemaQueryBuilder::define("entity test-entity;");

    let result = tx.execute_schema(&query).await;
    assert!(result.is_ok(), "Schema define should succeed");

    tx.commit().await.expect("Failed to commit");
}
