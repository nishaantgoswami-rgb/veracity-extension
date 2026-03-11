//! CDC Worker error types.

use thiserror::Error;

#[derive(Error, Debug)]
#[allow(dead_code)]
pub enum CdcError {
    #[error("TypeDB connection failed: {0}")]
    TypeDbConnection(String),

    #[error("TypeDB transaction failed: {0}")]
    TypeDbTransaction(String),

    #[error("Redis error: {0}")]
    Redis(String),

    #[error("PostgreSQL error: {0}")]
    Postgres(String),

    #[error("Network timeout: {0}")]
    Timeout(String),

    #[error("Dependency not found in TypeDB: {kind} id={id}")]
    DependencyNotFound { kind: String, id: String },

    #[error("Dependency wait timeout: {kind} id={id} waited={waited_secs}s")]
    DependencyTimeout {
        kind: String,
        id: String,
        waited_secs: u64,
    },

    #[error("Transformation failed for {table} id={id}: {reason}")]
    Transformation {
        table: String,
        id: String,
        reason: String,
    },

    #[error("Missing required field {field} in {table} row id={id}")]
    MissingField {
        table: String,
        id: String,
        field: String,
    },

    #[error("TypeDB rejected query (schema violation): {0}")]
    SchemaViolation(String),

    #[error("Missing user-id on CDC event from {source_table} batch={batch_id}")]
    MissingUserId {
        source_table: String,
        batch_id: String,
    },

    #[error("Missing required env var: {0}")]
    Config(String),
}

impl Clone for CdcError {
    fn clone(&self) -> Self {
        match self {
            CdcError::TypeDbConnection(s) => CdcError::TypeDbConnection(s.clone()),
            CdcError::TypeDbTransaction(s) => CdcError::TypeDbTransaction(s.clone()),
            CdcError::Redis(s) => CdcError::Redis(s.clone()),
            CdcError::Postgres(s) => CdcError::Postgres(s.clone()),
            CdcError::Timeout(s) => CdcError::Timeout(s.clone()),
            CdcError::DependencyNotFound { kind, id } => CdcError::DependencyNotFound {
                kind: kind.clone(),
                id: id.clone(),
            },
            CdcError::DependencyTimeout {
                kind,
                id,
                waited_secs,
            } => CdcError::DependencyTimeout {
                kind: kind.clone(),
                id: id.clone(),
                waited_secs: *waited_secs,
            },
            CdcError::Transformation { table, id, reason } => CdcError::Transformation {
                table: table.clone(),
                id: id.clone(),
                reason: reason.clone(),
            },
            CdcError::MissingField { table, id, field } => CdcError::MissingField {
                table: table.clone(),
                id: id.clone(),
                field: field.clone(),
            },
            CdcError::SchemaViolation(s) => CdcError::SchemaViolation(s.clone()),
            CdcError::MissingUserId {
                source_table,
                batch_id,
            } => CdcError::MissingUserId {
                source_table: source_table.clone(),
                batch_id: batch_id.clone(),
            },
            CdcError::Config(s) => CdcError::Config(s.clone()),
        }
    }
}

impl From<sqlx::Error> for CdcError {
    fn from(err: sqlx::Error) -> Self {
        CdcError::Postgres(err.to_string())
    }
}

impl From<redis::RedisError> for CdcError {
    fn from(err: redis::RedisError) -> Self {
        CdcError::Redis(err.to_string())
    }
}

impl CdcError {
    #[allow(dead_code)]
    pub fn is_transient(&self) -> bool {
        matches!(
            self,
            CdcError::TypeDbConnection(_)
                | CdcError::TypeDbTransaction(_)
                | CdcError::Redis(_)
                | CdcError::Postgres(_)
                | CdcError::Timeout(_)
        )
    }

    #[allow(dead_code)]
    pub fn is_dependency_error(&self) -> bool {
        matches!(self, CdcError::DependencyNotFound { .. })
    }

    #[allow(dead_code)]
    pub fn error_class(&self) -> &'static str {
        match self {
            CdcError::TypeDbConnection(_) => "transient",
            CdcError::TypeDbTransaction(_) => "transient",
            CdcError::Redis(_) => "transient",
            CdcError::Postgres(_) => "transient",
            CdcError::Timeout(_) => "transient",
            CdcError::DependencyNotFound { .. } => "dependency",
            CdcError::DependencyTimeout { .. } => "dependency_timeout",
            CdcError::Transformation { .. } => "transformation",
            CdcError::MissingField { .. } => "transformation",
            CdcError::SchemaViolation(_) => "schema_violation",
            CdcError::MissingUserId { .. } => "data_integrity",
            CdcError::Config(_) => "config",
        }
    }
}

pub type Result<T> = std::result::Result<T, CdcError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_transient_returns_true_for_typedb_connection_error() {
        let err = CdcError::TypeDbConnection("connection refused".to_string());
        assert!(err.is_transient());
    }

    #[test]
    fn test_is_transient_returns_true_for_typedb_transaction_error() {
        let err = CdcError::TypeDbTransaction("transaction failed".to_string());
        assert!(err.is_transient());
    }

    #[test]
    fn test_is_transient_returns_true_for_redis_error() {
        let err = CdcError::Redis("connection refused".to_string());
        assert!(err.is_transient());
    }

    #[test]
    fn test_is_transient_returns_true_for_postgres_error() {
        let err = CdcError::Postgres("pool closed".to_string());
        assert!(err.is_transient());
    }

    #[test]
    fn test_is_transient_returns_true_for_timeout_error() {
        let err = CdcError::Timeout("connection timed out".to_string());
        assert!(err.is_transient());
    }

    #[test]
    fn test_is_transient_returns_false_for_transformation_error() {
        let err = CdcError::Transformation {
            table: "users".to_string(),
            id: "123".to_string(),
            reason: "invalid data".to_string(),
        };
        assert!(!err.is_transient());
    }

    #[test]
    fn test_is_transient_returns_false_for_dependency_not_found() {
        let err = CdcError::DependencyNotFound {
            kind: "user".to_string(),
            id: "123".to_string(),
        };
        assert!(!err.is_transient());
    }

    #[test]
    fn test_error_class_for_transformation() {
        let err = CdcError::Transformation {
            table: "users".to_string(),
            id: "123".to_string(),
            reason: "invalid data".to_string(),
        };
        assert_eq!(err.error_class(), "transformation");
    }

    #[test]
    fn test_error_class_for_transient() {
        let err = CdcError::TypeDbConnection("connection refused".to_string());
        assert_eq!(err.error_class(), "transient");
    }

    #[test]
    fn test_error_class_for_dependency() {
        let err = CdcError::DependencyNotFound {
            kind: "user".to_string(),
            id: "123".to_string(),
        };
        assert_eq!(err.error_class(), "dependency");
    }

    #[test]
    fn test_error_class_for_dependency_timeout() {
        let err = CdcError::DependencyTimeout {
            kind: "user".to_string(),
            id: "123".to_string(),
            waited_secs: 3600,
        };
        assert_eq!(err.error_class(), "dependency_timeout");
    }

    #[test]
    fn test_error_class_for_schema_violation() {
        let err = CdcError::SchemaViolation("invalid schema".to_string());
        assert_eq!(err.error_class(), "schema_violation");
    }

    #[test]
    fn test_error_class_for_data_integrity() {
        let err = CdcError::MissingUserId {
            source_table: "users".to_string(),
            batch_id: "batch1".to_string(),
        };
        assert_eq!(err.error_class(), "data_integrity");
    }

    #[test]
    fn test_error_class_for_config() {
        let err = CdcError::Config("missing env var".to_string());
        assert_eq!(err.error_class(), "config");
    }
}
