//! Veracity TypeDB Client
//!
//! A wrapper around the official `typedb-driver` crate that provides Veracity-specific
//! abstractions: connection pooling, a typed query builder that mandatorily injects
//! user-id into every query, transaction helpers, and health checks.

pub mod config;
pub mod error;
pub mod health;
pub mod pool;
pub mod query;
pub mod transaction;
pub mod types;

pub use config::TypeDbConfig;
pub use error::{Result, TypeDbError};
pub use health::{check_health, HealthStatus};
pub use pool::TypeDbPool;
pub use query::{QueryBuilder, SchemaQuery, SchemaQueryBuilder, ScopedQuery};
pub use transaction::TypeDbTransaction;
pub use types::{QueryResult, QueryRow};
