//! Error types for TypeDB operations.

use thiserror::Error;

#[derive(Error, Debug)]
pub enum TypeDbError {
    #[error("TypeDB connection failed: {0}")]
    Connection(String),

    #[error("TypeDB query failed: {0}")]
    Query(String),

    #[error("TypeDB transaction failed: {0}")]
    Transaction(String),

    #[error("TypeDB schema error: {0}")]
    Schema(String),

    #[error("Missing user-id in query context")]
    MissingUserId,

    #[error("TypeDB health check failed: {0}")]
    HealthCheck(String),

    #[error("TypeDB driver error: {0}")]
    Driver(#[from] typedb_driver::Error),
}

pub type Result<T> = std::result::Result<T, TypeDbError>;
