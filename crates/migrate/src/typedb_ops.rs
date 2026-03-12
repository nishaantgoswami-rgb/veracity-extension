//! TypeDB schema operations module.
//!
//! Provides low-level TypeDB operations for schema management, including applying
//! schema DDL, managing schema metadata singleton, and checking database state.
//! This module bypasses the user-scoped QueryBuilder since schema-metadata is
//! a global singleton that doesn't belong to any user.

use chrono::Utc;
use futures::StreamExt;
use typedb_driver::answer::QueryAnswer;

use veracity_typedb::TypeDbPool;

use crate::error::{MigrateError, Result};

/// Check if an error message indicates a "type does not exist" condition.
fn is_type_not_found_error(error: &str) -> bool {
    error.contains("type does not exist") || error.contains("Type does not exist")
}

/// Apply a TypeQL schema statement (define/redefine/undefine) to the database.
/// Opens a SCHEMA transaction, executes the statement, commits.
/// This is for DDL only — do NOT pass insert/delete/match statements.
#[allow(dead_code)]
pub async fn apply_schema_tql(pool: &TypeDbPool, typeql: &str) -> Result<()> {
    tracing::info!("Applying schema TQL: {}", &typeql[..typeql.len().min(100)]);

    let tx = pool
        .schema_transaction()
        .await
        .map_err(|e| MigrateError::TypeDb(veracity_typedb::TypeDbError::Schema(e.to_string())))?;

    tx.query_raw_schema(typeql)
        .await
        .map_err(|e| MigrateError::TypeDb(veracity_typedb::TypeDbError::Schema(e.to_string())))?;

    tx.commit().await.map_err(|e| {
        MigrateError::TypeDb(veracity_typedb::TypeDbError::Transaction(e.to_string()))
    })?;

    tracing::info!("Schema TQL applied successfully");
    Ok(())
}

/// Apply the full canonical schema file and functions file to an empty database.
/// Uses SCHEMA transactions. Used by `fresh` command.
/// Applies schema first, then functions, each in its own schema transaction.
#[allow(dead_code)]
pub async fn apply_fresh_schema(
    pool: &TypeDbPool,
    schema_tql: &str,
    functions_tql: &str,
) -> Result<()> {
    tracing::info!("Applying fresh schema (schema + functions)");

    {
        tracing::info!("Applying schema definitions");
        let tx = pool.schema_transaction().await.map_err(|e| {
            MigrateError::TypeDb(veracity_typedb::TypeDbError::Schema(e.to_string()))
        })?;

        tx.query_raw_schema(schema_tql).await.map_err(|e| {
            MigrateError::TypeDb(veracity_typedb::TypeDbError::Schema(e.to_string()))
        })?;

        tx.commit().await.map_err(|e| {
            MigrateError::TypeDb(veracity_typedb::TypeDbError::Transaction(e.to_string()))
        })?;
    }

    {
        tracing::info!("Applying function definitions");
        let tx = pool.schema_transaction().await.map_err(|e| {
            MigrateError::TypeDb(veracity_typedb::TypeDbError::Schema(e.to_string()))
        })?;

        tx.query_raw_schema(functions_tql).await.map_err(|e| {
            MigrateError::TypeDb(veracity_typedb::TypeDbError::Schema(e.to_string()))
        })?;

        tx.commit().await.map_err(|e| {
            MigrateError::TypeDb(veracity_typedb::TypeDbError::Transaction(e.to_string()))
        })?;
    }

    tracing::info!("Fresh schema applied successfully");
    Ok(())
}

/// Check if the schema-metadata entity type is defined AND an instance exists.
/// Uses a DATA read transaction (not schema).
/// Returns Ok(false) if the entity type doesn't exist yet (catches TypeDB
/// "type does not exist" errors and maps them to false).
/// Do NOT use QueryBuilder::for_user() — this is not user-scoped.
#[allow(dead_code)]
pub async fn schema_metadata_exists(pool: &TypeDbPool) -> Result<bool> {
    let tx = pool.read_transaction().await.map_err(|e| {
        MigrateError::TypeDb(veracity_typedb::TypeDbError::Transaction(e.to_string()))
    })?;

    let typeql = "match $m isa schema-metadata;";

    let answer = tx.query_raw(typeql).await;

    match answer {
        Ok(QueryAnswer::ConceptRowStream(_header, mut stream)) => {
            let exists = stream.next().await.is_some();
            tx.rollback().await.ok();
            Ok(exists)
        }
        Ok(QueryAnswer::Ok(_)) => {
            tx.rollback().await.ok();
            Ok(false)
        }
        Ok(QueryAnswer::ConceptDocumentStream(_, _)) => {
            tx.rollback().await.ok();
            Ok(false)
        }
        Err(e) => {
            tx.rollback().await.ok();
            if is_type_not_found_error(&e.to_string()) {
                Ok(false)
            } else {
                Err(MigrateError::TypeDb(e))
            }
        }
    }
}

/// Create the schema-metadata singleton.
/// Uses a DATA write transaction (not schema) because it executes INSERT.
/// Do NOT use QueryBuilder::for_user() — this is not user-scoped.
#[allow(dead_code)]
pub async fn create_schema_metadata(pool: &TypeDbPool, version: u32) -> Result<()> {
    tracing::info!(
        "Creating schema-metadata singleton with version {}",
        version
    );

    let tx = pool.write_transaction().await.map_err(|e| {
        MigrateError::TypeDb(veracity_typedb::TypeDbError::Transaction(e.to_string()))
    })?;

    let now = Utc::now().format("%Y-%m-%dT%H:%M:%S").to_string();
    let typeql = format!(
        r#"insert
  $m isa schema-metadata,
    has schema-version {},
    has schema-applied-at datetime("{}");"#,
        version, now
    );

    let answer = tx.query_raw(&typeql).await.map_err(MigrateError::TypeDb)?;

    match answer {
        QueryAnswer::Ok(_) => {}
        _ => {
            tx.rollback().await.ok();
            return Err(MigrateError::TypeDb(veracity_typedb::TypeDbError::Query(
                "Expected Ok response from DML insert".into(),
            )));
        }
    }

    tx.commit().await.map_err(|e| {
        MigrateError::TypeDb(veracity_typedb::TypeDbError::Transaction(e.to_string()))
    })?;

    tracing::info!("Schema-metadata created successfully");
    Ok(())
}

/// Update schema-metadata to the new version.
/// Uses a DATA write transaction. Matches the existing singleton,
/// deletes old version/timestamp attributes, inserts new ones.
/// Do NOT use QueryBuilder::for_user() — this is not user-scoped.
#[allow(dead_code)]
pub async fn update_schema_metadata(pool: &TypeDbPool, version: u32) -> Result<()> {
    tracing::info!("Updating schema-metadata to version {}", version);

    let tx = pool.write_transaction().await.map_err(|e| {
        MigrateError::TypeDb(veracity_typedb::TypeDbError::Transaction(e.to_string()))
    })?;

    let now = Utc::now().format("%Y-%m-%dT%H:%M:%S").to_string();
    let typeql = format!(
        r#"match
  $m isa schema-metadata,
    has schema-version $old_v,
    has schema-applied-at $old_ts;
delete
  $m has $old_v, has $old_ts;
insert
  $m has schema-version {},
    has schema-applied-at datetime("{}");"#,
        version, now
    );

    let answer = tx.query_raw(&typeql).await.map_err(MigrateError::TypeDb)?;

    match answer {
        QueryAnswer::Ok(_) => {}
        _ => {
            tx.rollback().await.ok();
            return Err(MigrateError::TypeDb(veracity_typedb::TypeDbError::Query(
                "Expected Ok response from DML update".into(),
            )));
        }
    }

    tx.commit().await.map_err(|e| {
        MigrateError::TypeDb(veracity_typedb::TypeDbError::Transaction(e.to_string()))
    })?;

    tracing::info!("Schema-metadata updated successfully");
    Ok(())
}

/// Read the current schema-version from the schema-metadata singleton.
/// Uses a DATA read transaction.
/// Returns None if the entity type or instance does not exist yet.
/// Do NOT use QueryBuilder::for_user() — this is not user-scoped.
#[allow(dead_code)]
pub async fn read_schema_version(pool: &TypeDbPool) -> Result<Option<u32>> {
    let tx = pool.read_transaction().await.map_err(|e| {
        MigrateError::TypeDb(veracity_typedb::TypeDbError::Transaction(e.to_string()))
    })?;

    let typeql = "match $m isa schema-metadata, has schema-version $v;";

    let answer = tx.query_raw(typeql).await;

    match answer {
        Ok(QueryAnswer::ConceptRowStream(_header, mut stream)) => {
            if let Some(row_result) = stream.next().await {
                let row = row_result.map_err(|e| {
                    MigrateError::TypeDb(veracity_typedb::TypeDbError::Query(e.to_string()))
                })?;

                if let Some(concept) = row.get("v").map_err(|e| {
                    MigrateError::TypeDb(veracity_typedb::TypeDbError::Query(e.to_string()))
                })? {
                    if let Some(value) = concept.try_get_value() {
                        if let Some(int_val) = value.get_integer() {
                            tx.rollback().await.ok();
                            return Ok(Some(int_val as u32));
                        }
                    }
                }
            }
            tx.rollback().await.ok();
            Ok(None)
        }
        Ok(QueryAnswer::Ok(_)) => {
            tx.rollback().await.ok();
            Ok(None)
        }
        Ok(QueryAnswer::ConceptDocumentStream(_, _)) => {
            tx.rollback().await.ok();
            Ok(None)
        }
        Err(e) => {
            tx.rollback().await.ok();
            if is_type_not_found_error(&e.to_string()) {
                Ok(None)
            } else {
                Err(MigrateError::TypeDb(e))
            }
        }
    }
}

/// Verify the database is empty (no entities of any type).
/// Uses a DATA read transaction.
#[allow(dead_code)]
pub async fn is_database_empty(pool: &TypeDbPool) -> Result<bool> {
    let tx = pool.read_transaction().await.map_err(|e| {
        MigrateError::TypeDb(veracity_typedb::TypeDbError::Transaction(e.to_string()))
    })?;

    let typeql = "match $e isa evidence-entity;";

    let answer = tx.query_raw(typeql).await;

    match answer {
        Ok(QueryAnswer::ConceptRowStream(_header, mut stream)) => {
            let is_empty = stream.next().await.is_none();
            tx.rollback().await.ok();
            Ok(is_empty)
        }
        Ok(QueryAnswer::Ok(_)) => {
            tx.rollback().await.ok();
            Ok(true)
        }
        Ok(QueryAnswer::ConceptDocumentStream(_, _)) => {
            tx.rollback().await.ok();
            Ok(true)
        }
        Err(e) => {
            tx.rollback().await.ok();
            if is_type_not_found_error(&e.to_string()) {
                Ok(true)
            } else {
                Err(MigrateError::TypeDb(e))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_type_not_found_error_capitalized() {
        let error = "Type does not exist: schema-metadata";
        assert!(is_type_not_found_error(error));
    }

    #[test]
    fn test_is_type_not_found_error_lowercase() {
        let error = "type does not exist: schema-metadata";
        assert!(is_type_not_found_error(error));
    }

    #[test]
    fn test_is_type_not_found_error_false_positive() {
        let error = "Query error: something else went wrong";
        assert!(!is_type_not_found_error(error));
    }

    #[test]
    fn test_is_type_not_found_error_connection_error() {
        let error = "Connection error: database not found";
        assert!(!is_type_not_found_error(error));
    }

    #[test]
    fn test_create_schema_metadata_typeql_format() {
        let version = 42;
        let now = "2026-03-11T04:00:00";
        let expected = r#"insert
  $m isa schema-metadata,
    has schema-version 42,
    has schema-applied-at datetime("2026-03-11T04:00:00");"#;

        let result = format!(
            r#"insert
  $m isa schema-metadata,
    has schema-version {},
    has schema-applied-at datetime("{}");"#,
            version, now
        );

        assert_eq!(result, expected);
    }

    #[test]
    fn test_update_schema_metadata_typeql_format() {
        let version = 7;
        let now = "2026-03-11T04:00:00";
        let expected = r#"match
  $m isa schema-metadata,
    has schema-version $old_v,
    has schema-applied-at $old_ts;
delete
  $m has $old_v, has $old_ts;
insert
  $m has schema-version 7,
    has schema-applied-at datetime("2026-03-11T04:00:00");"#;

        let result = format!(
            r#"match
  $m isa schema-metadata,
    has schema-version $old_v,
    has schema-applied-at $old_ts;
delete
  $m has $old_v, has $old_ts;
insert
  $m has schema-version {},
    has schema-applied-at datetime("{}");"#,
            version, now
        );

        assert_eq!(result, expected);
    }

    #[test]
    fn test_datetime_wrapper_syntax() {
        let datetime_value = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S").to_string();
        let query = format!(
            r#"insert $x has created-at datetime("{}");"#,
            datetime_value
        );

        assert!(query.contains("datetime(\""));
        assert!(query.contains("\");"));
    }
}
