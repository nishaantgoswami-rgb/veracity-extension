//! PostgreSQL-based migration tracker.
//! Records which migrations have been applied, when, by whom, and with what checksum.

use chrono::{DateTime, Utc};
use sqlx::postgres::{PgPool, PgRow};
use sqlx::Row;

use crate::error::Result;
use crate::migration::MigrationFile;

/// PostgreSQL-backed migration tracker.
/// Tracks which migrations have been applied with metadata.
pub struct Tracker {
    pool: PgPool,
}

/// A recorded migration in the tracking table.
#[derive(Debug, Clone)]
pub struct AppliedMigration {
    /// Migration version number.
    pub version: u32,
    /// Migration description from filename.
    pub description: String,
    /// When the migration was applied.
    pub applied_at: DateTime<Utc>,
    /// Hostname or username who applied the migration.
    pub applied_by: String,
    /// SHA-256 checksum of the migration content.
    pub checksum: String,
    /// How long the migration took to apply (milliseconds).
    pub duration_ms: Option<i32>,
    /// Whether this is an undo migration.
    pub is_undo: bool,
}

impl Tracker {
    /// Connect to PostgreSQL and return a Tracker instance.
    /// Does NOT call ensure_table() automatically — the caller must do that.
    pub async fn connect(pg_url: &str) -> Result<Self> {
        let pool = PgPool::connect(pg_url).await?;
        Ok(Self { pool })
    }

    /// Create the tracking table if it does not exist (idempotent DDL).
    pub async fn ensure_table(&self) -> Result<()> {
        let create_table = r#"
            CREATE TABLE IF NOT EXISTS typedb_schema_migrations (
                version        INTEGER PRIMARY KEY,
                description    TEXT NOT NULL,
                applied_at     TIMESTAMPTZ NOT NULL DEFAULT NOW(),
                applied_by     TEXT NOT NULL,
                checksum       TEXT NOT NULL,
                duration_ms    INTEGER,
                is_undo        BOOLEAN NOT NULL DEFAULT FALSE,
                notes          TEXT
            );
        "#;

        let create_index = r#"
            CREATE INDEX IF NOT EXISTS idx_typedb_schema_migrations_applied_at
            ON typedb_schema_migrations (applied_at DESC);
        "#;

        sqlx::query(create_table).execute(&self.pool).await?;
        sqlx::query(create_index).execute(&self.pool).await?;

        Ok(())
    }

    /// Return all applied migration records, ordered by version ascending.
    pub async fn applied(&self) -> Result<Vec<AppliedMigration>> {
        let rows = sqlx::query(
            r#"
            SELECT version, description, applied_at, applied_by, checksum, duration_ms, is_undo
            FROM typedb_schema_migrations
            ORDER BY version ASC
            "#,
        )
        .fetch_all(&self.pool)
        .await?;

        let migrations: Vec<AppliedMigration> = rows
            .into_iter()
            .map(|row: PgRow| AppliedMigration {
                version: row.get::<i32, _>("version") as u32,
                description: row.get("description"),
                applied_at: row.get("applied_at"),
                applied_by: row.get("applied_by"),
                checksum: row.get("checksum"),
                duration_ms: row.get("duration_ms"),
                is_undo: row.get("is_undo"),
            })
            .collect();

        Ok(migrations)
    }

    /// Return the highest applied version number, or 0 if none.
    pub async fn current_version(&self) -> Result<u32> {
        let row = sqlx::query(
            r#"SELECT COALESCE(MAX(version), 0) as version FROM typedb_schema_migrations"#,
        )
        .fetch_one(&self.pool)
        .await?;

        let version: i32 = row.get("version");
        Ok(version as u32)
    }

    /// Get the hostname to record as the applier.
    fn get_applied_by() -> String {
        if std::env::var("CI").is_ok() {
            std::env::var("CI_APPLIED_BY").unwrap_or_else(|_| "ci".to_string())
        } else {
            hostname::get()
                .map(|h| h.to_string_lossy().to_string())
                .unwrap_or_else(|_| "unknown".to_string())
        }
    }

    /// Record a successfully applied migration.
    pub async fn record_applied(&self, migration: &MigrationFile, duration_ms: u64) -> Result<()> {
        let applied_by = Self::get_applied_by();
        let is_undo = false;

        sqlx::query(
            r#"
            INSERT INTO typedb_schema_migrations 
                (version, description, applied_by, checksum, duration_ms, is_undo)
            VALUES ($1, $2, $3, $4, $5, $6)
            "#,
        )
        .bind(migration.version as i32)
        .bind(&migration.description)
        .bind(applied_by)
        .bind(&migration.checksum)
        .bind(duration_ms as i32)
        .bind(is_undo)
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    /// Remove a migration record (used by rollback).
    pub async fn remove(&self, version: u32) -> Result<()> {
        sqlx::query("DELETE FROM typedb_schema_migrations WHERE version = $1")
            .bind(version as i32)
            .execute(&self.pool)
            .await?;

        Ok(())
    }

    /// Mark a migration as applied without re-executing it (repair).
    pub async fn repair(
        &self,
        version: u32,
        description: &str,
        checksum: &str,
        notes: Option<&str>,
    ) -> Result<()> {
        let applied_by = Self::get_applied_by();

        sqlx::query(
            r#"
            INSERT INTO typedb_schema_migrations 
                (version, description, applied_by, checksum, notes)
            VALUES ($1, $2, $3, $4, $5)
            ON CONFLICT (version) DO UPDATE SET 
                checksum = EXCLUDED.checksum, 
                notes = EXCLUDED.notes
            "#,
        )
        .bind(version as i32)
        .bind(description)
        .bind(applied_by)
        .bind(checksum)
        .bind(notes)
        .execute(&self.pool)
        .await?;

        Ok(())
    }
}
