//! Error types for the migration tool.

use thiserror::Error;

/// Error type for migration operations.
#[derive(Error, Debug)]
#[allow(dead_code)]
pub enum MigrateError {
    #[error("Migration sequence gap: expected {expected}, found {found}")]
    SequenceGap { expected: u32, found: u32 },

    #[error("Modified applied migration: {version} ({description}) checksum changed — applied migrations are immutable")]
    ChecksumMismatch { version: u32, description: String },

    #[error("Unsafe migration {version} missing required Data-migration header field")]
    MissingDataMigration { version: u32 }, // Validated in commands::apply

    #[error("Migration aborted by user")]
    Aborted,

    #[error("Migration file not found: {path}")]
    FileNotFound { path: String },

    #[error("Migration directory not found: {path}")]
    DirNotFound { path: String },

    #[error("TypeDB error: {0}")]
    TypeDb(#[from] veracity_typedb::TypeDbError),

    #[error("PostgreSQL error: {0}")]
    Postgres(#[from] sqlx::Error),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Database {name} already has data — use `apply` to migrate, or drop first")]
    DatabaseNotEmpty { name: String },

    #[error("Schema version inconsistency: PostgreSQL tracker says {pg_version}, TypeDB schema-metadata says {typedb_version}")]
    VersionInconsistency {
        pg_version: u32,
        typedb_version: u32,
    },

    #[error("Validation failed: schema mismatch")]
    ValidationMismatch {
        missing: Vec<String>,
        extra: Vec<String>,
    },

    #[error("Validation error: {0}")]
    ValidationError(String),

    #[error("TypeDB unreachable")]
    TypeDbUnreachable,
}

/// Result type alias for migration operations.
pub type Result<T> = std::result::Result<T, MigrateError>;
