//! Query Router Error Types

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};

#[derive(Debug, thiserror::Error)]
pub enum QueryRouterError {
    #[error("PostgreSQL query failed: {0}")]
    Postgres(#[from] sqlx::Error),

    #[error("TypeDB query failed: {0}")]
    TypeDB(String),

    #[error("TypeDB unavailable — knowledge graph is offline")]
    TypeDBUnavailable,

    #[error("TypeDB inference timeout after {timeout_ms}ms")]
    InferenceTimeout { timeout_ms: u64 },

    #[error("Cache error: {0}")]
    Cache(String),

    #[error("Query classification failed: {0}")]
    Classification(String),

    #[error("Combined query: PostgreSQL succeeded but TypeDB failed: {typedb_error}")]
    PartialResult { typedb_error: String },

    #[error("Invalid query: {0}")]
    InvalidQuery(String),
}

impl QueryRouterError {
    pub fn http_status(&self) -> StatusCode {
        match self {
            Self::Postgres(_) => StatusCode::INTERNAL_SERVER_ERROR,
            Self::TypeDB(_) => StatusCode::BAD_GATEWAY,
            Self::TypeDBUnavailable => StatusCode::SERVICE_UNAVAILABLE,
            Self::InferenceTimeout { .. } => StatusCode::SERVICE_UNAVAILABLE,
            Self::Cache(_) => StatusCode::INTERNAL_SERVER_ERROR,
            Self::Classification(_) => StatusCode::BAD_REQUEST,
            Self::PartialResult { .. } => StatusCode::OK,
            Self::InvalidQuery(_) => StatusCode::BAD_REQUEST,
        }
    }
}

impl IntoResponse for QueryRouterError {
    fn into_response(self) -> Response {
        let status = self.http_status();
        let body = serde_json::json!({ "error": self.to_string() });
        (status, axum::Json(body)).into_response()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_postgres_error_returns_500() {
        let err = QueryRouterError::Postgres(sqlx::Error::PoolTimedOut);
        assert_eq!(err.http_status(), StatusCode::INTERNAL_SERVER_ERROR);
    }

    #[test]
    fn test_typedb_error_returns_502() {
        let err = QueryRouterError::TypeDB("connection failed".to_string());
        assert_eq!(err.http_status(), StatusCode::BAD_GATEWAY);
    }

    #[test]
    fn test_typedb_unavailable_returns_503() {
        let err = QueryRouterError::TypeDBUnavailable;
        assert_eq!(err.http_status(), StatusCode::SERVICE_UNAVAILABLE);
    }

    #[test]
    fn test_inference_timeout_returns_503() {
        let err = QueryRouterError::InferenceTimeout { timeout_ms: 15000 };
        assert_eq!(err.http_status(), StatusCode::SERVICE_UNAVAILABLE);
    }

    #[test]
    fn test_cache_error_returns_500() {
        let err = QueryRouterError::Cache("redis connection refused".to_string());
        assert_eq!(err.http_status(), StatusCode::INTERNAL_SERVER_ERROR);
    }

    #[test]
    fn test_classification_error_returns_400() {
        let err = QueryRouterError::Classification("invalid query type".to_string());
        assert_eq!(err.http_status(), StatusCode::BAD_REQUEST);
    }

    #[test]
    fn test_partial_result_returns_200() {
        let err = QueryRouterError::PartialResult {
            typedb_error: "timeout".to_string(),
        };
        assert_eq!(err.http_status(), StatusCode::OK);
    }
}
