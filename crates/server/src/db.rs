//! Database connection and operations for Community Notes.

use std::path::Path;

use anyhow::{Context, Result};
use sqlx::{sqlite::SqlitePoolOptions, SqlitePool};
use tracing::info;
use veracity_core::community::{CommunityNote, NoteStatus};

/// Database connection wrapper.
pub struct Database {
    pool: SqlitePool,
}

impl Database {
    /// Connect to SQLite database, creating it if necessary.
    pub async fn connect(path: &Path) -> Result<Self> {
        // Ensure parent directory exists
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).context("Failed to create database directory")?;
        }

        let url = format!("sqlite:{}?mode=rwc", path.display());

        let pool = SqlitePoolOptions::new()
            .max_connections(5)
            .connect(&url)
            .await
            .context("Failed to connect to database")?;

        // Enable WAL mode for better concurrent read performance
        sqlx::query("PRAGMA journal_mode = WAL")
            .execute(&pool)
            .await?;

        Ok(Self { pool })
    }

    /// Run database migrations.
    pub async fn run_migrations(&self) -> Result<()> {
        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS community_notes (
                note_id TEXT PRIMARY KEY,
                target_url TEXT NOT NULL,
                normalized_url TEXT NOT NULL,
                note_text TEXT NOT NULL,
                status TEXT NOT NULL DEFAULT 'NeedsMoreRatings',
                helpful_count INTEGER NOT NULL DEFAULT 0,
                not_helpful_count INTEGER NOT NULL DEFAULT 0,
                helpful_ratio REAL NOT NULL DEFAULT 0.0,
                is_bridging INTEGER NOT NULL DEFAULT 0,
                classification TEXT,
                created_at TEXT NOT NULL,
                updated_at TEXT,
                summary TEXT
            );

            CREATE INDEX IF NOT EXISTS idx_notes_normalized_url 
                ON community_notes(normalized_url);

            CREATE INDEX IF NOT EXISTS idx_notes_status 
                ON community_notes(status);
            "#,
        )
        .execute(&self.pool)
        .await
        .context("Failed to run migrations")?;

        info!("Database migrations complete");
        Ok(())
    }

    /// Find notes by normalized URL.
    pub async fn find_by_url(&self, normalized_url: &str) -> Result<Vec<CommunityNote>> {
        let rows = sqlx::query_as::<_, NoteRow>(
            r#"
            SELECT 
                note_id, target_url, normalized_url, note_text, status,
                helpful_count, not_helpful_count, helpful_ratio, is_bridging,
                classification, created_at, updated_at, summary
            FROM community_notes
            WHERE normalized_url = ?
            ORDER BY helpful_ratio DESC
            "#,
        )
        .bind(normalized_url)
        .fetch_all(&self.pool)
        .await?;

        Ok(rows.into_iter().map(|r| r.into()).collect())
    }

    /// Insert or update a community note.
    pub async fn upsert_note(&self, note: &CommunityNote, normalized_url: &str) -> Result<()> {
        sqlx::query(
            r#"
            INSERT INTO community_notes (
                note_id, target_url, normalized_url, note_text, status,
                helpful_count, not_helpful_count, helpful_ratio, is_bridging,
                classification, created_at, updated_at, summary
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(note_id) DO UPDATE SET
                target_url = excluded.target_url,
                normalized_url = excluded.normalized_url,
                note_text = excluded.note_text,
                status = excluded.status,
                helpful_count = excluded.helpful_count,
                not_helpful_count = excluded.not_helpful_count,
                helpful_ratio = excluded.helpful_ratio,
                is_bridging = excluded.is_bridging,
                classification = excluded.classification,
                updated_at = excluded.updated_at,
                summary = excluded.summary
            "#,
        )
        .bind(&note.note_id)
        .bind(&note.target_url)
        .bind(normalized_url)
        .bind(&note.note_text)
        .bind(format!("{:?}", note.status))
        .bind(note.helpful_count as i64)
        .bind(note.not_helpful_count as i64)
        .bind(note.helpful_ratio as f64)
        .bind(note.is_bridging)
        .bind(&note.classification)
        .bind(note.created_at.to_rfc3339())
        .bind(note.updated_at.map(|dt| dt.to_rfc3339()))
        .bind(&note.summary)
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    /// Get total count of notes.
    pub async fn count(&self) -> Result<i64> {
        let row: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM community_notes")
            .fetch_one(&self.pool)
            .await?;
        Ok(row.0)
    }

    /// Get count of notes with helpful status.
    pub async fn count_helpful(&self) -> Result<i64> {
        let row: (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM community_notes WHERE status = 'CurrentlyRatedHelpful'",
        )
        .fetch_one(&self.pool)
        .await?;
        Ok(row.0)
    }

    /// Bulk update note statuses from status history data.
    ///
    /// Takes pairs of (note_id, status) and updates the status column.
    /// Returns the number of notes updated.
    pub async fn bulk_update_status(&self, updates: &[(String, String)]) -> Result<usize> {
        if updates.is_empty() {
            return Ok(0);
        }

        let mut tx = self.pool.begin().await?;
        let mut updated = 0usize;

        for (note_id, status) in updates {
            let result = sqlx::query(
                "UPDATE community_notes SET status = ?, updated_at = ? WHERE note_id = ?",
            )
            .bind(status)
            .bind(chrono::Utc::now().to_rfc3339())
            .bind(note_id)
            .execute(&mut *tx)
            .await;

            if let Ok(r) = result {
                if r.rows_affected() > 0 {
                    updated += 1;
                }
            }
        }

        tx.commit().await?;
        Ok(updated)
    }

    /// Bulk upsert notes using batch INSERT statements within a single transaction.
    ///
    /// This is much faster than individual upserts because:
    /// 1. Single transaction = single fsync at the end
    /// 2. Batch INSERT reduces SQL parsing overhead (1 statement per 2000 rows vs 1 per row)
    /// 3. SQLite can optimize multi-row inserts
    ///
    /// Batch size of 2000 rows chosen because:
    /// - 13 params per row × 2000 = 26,000 params (under SQLite's 32,766 limit)
    /// - Provides good balance between SQL parsing overhead and memory usage
    ///
    /// For 2.3M notes, this reduces sync time from ~48 min to ~2-3 min.
    pub async fn bulk_upsert_notes(
        &self,
        notes: &[(CommunityNote, String)],
    ) -> Result<BulkUpsertStats> {
        const BATCH_SIZE: usize = 2000;

        let mut stats = BulkUpsertStats::default();
        let mut tx = self.pool.begin().await?;

        for chunk in notes.chunks(BATCH_SIZE) {
            match self.execute_batch_upsert(&mut tx, chunk).await {
                Ok(count) => stats.inserted += count,
                Err(e) => {
                    // If batch fails, fall back to individual inserts for this chunk
                    tracing::warn!(error = %e, "Batch insert failed, falling back to individual inserts");
                    for (note, normalized_url) in chunk {
                        match self
                            .execute_single_upsert(&mut tx, note, normalized_url)
                            .await
                        {
                            Ok(()) => stats.inserted += 1,
                            Err(e) => {
                                tracing::warn!(note_id = %note.note_id, error = %e, "Failed to upsert note");
                                stats.errors += 1;
                            }
                        }
                    }
                }
            }
        }

        tx.commit().await?;
        Ok(stats)
    }

    /// Execute a batch INSERT statement for multiple notes.
    async fn execute_batch_upsert(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
        notes: &[(CommunityNote, String)],
    ) -> Result<usize> {
        if notes.is_empty() {
            return Ok(0);
        }

        // Build the VALUES clause with placeholders: (?, ?, ...), (?, ?, ...), ...
        let placeholders: Vec<String> = notes
            .iter()
            .map(|_| "(?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)".to_string())
            .collect();

        let sql = format!(
            r#"
            INSERT INTO community_notes (
                note_id, target_url, normalized_url, note_text, status,
                helpful_count, not_helpful_count, helpful_ratio, is_bridging,
                classification, created_at, updated_at, summary
            ) VALUES {}
            ON CONFLICT(note_id) DO UPDATE SET
                target_url = excluded.target_url,
                normalized_url = excluded.normalized_url,
                note_text = excluded.note_text,
                status = excluded.status,
                helpful_count = excluded.helpful_count,
                not_helpful_count = excluded.not_helpful_count,
                helpful_ratio = excluded.helpful_ratio,
                is_bridging = excluded.is_bridging,
                classification = excluded.classification,
                updated_at = excluded.updated_at,
                summary = excluded.summary
            "#,
            placeholders.join(", ")
        );

        let mut query = sqlx::query(&sql);

        // Bind all parameters in order
        for (note, normalized_url) in notes {
            query = query
                .bind(&note.note_id)
                .bind(&note.target_url)
                .bind(normalized_url)
                .bind(&note.note_text)
                .bind(format!("{:?}", note.status))
                .bind(note.helpful_count as i64)
                .bind(note.not_helpful_count as i64)
                .bind(note.helpful_ratio as f64)
                .bind(note.is_bridging)
                .bind(&note.classification)
                .bind(note.created_at.to_rfc3339())
                .bind(note.updated_at.map(|dt| dt.to_rfc3339()))
                .bind(&note.summary);
        }

        query.execute(&mut **tx).await?;
        Ok(notes.len())
    }

    /// Execute a single INSERT statement for one note (fallback).
    async fn execute_single_upsert(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
        note: &CommunityNote,
        normalized_url: &str,
    ) -> Result<()> {
        sqlx::query(
            r#"
            INSERT INTO community_notes (
                note_id, target_url, normalized_url, note_text, status,
                helpful_count, not_helpful_count, helpful_ratio, is_bridging,
                classification, created_at, updated_at, summary
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(note_id) DO UPDATE SET
                target_url = excluded.target_url,
                normalized_url = excluded.normalized_url,
                note_text = excluded.note_text,
                status = excluded.status,
                helpful_count = excluded.helpful_count,
                not_helpful_count = excluded.not_helpful_count,
                helpful_ratio = excluded.helpful_ratio,
                is_bridging = excluded.is_bridging,
                classification = excluded.classification,
                updated_at = excluded.updated_at,
                summary = excluded.summary
            "#,
        )
        .bind(&note.note_id)
        .bind(&note.target_url)
        .bind(normalized_url)
        .bind(&note.note_text)
        .bind(format!("{:?}", note.status))
        .bind(note.helpful_count as i64)
        .bind(note.not_helpful_count as i64)
        .bind(note.helpful_ratio as f64)
        .bind(note.is_bridging)
        .bind(&note.classification)
        .bind(note.created_at.to_rfc3339())
        .bind(note.updated_at.map(|dt| dt.to_rfc3339()))
        .bind(&note.summary)
        .execute(&mut **tx)
        .await?;
        Ok(())
    }
}

/// Statistics from a bulk upsert operation.
#[derive(Debug, Default)]
pub struct BulkUpsertStats {
    pub inserted: usize,
    pub errors: usize,
}

/// Row type for SQLite queries.
#[derive(sqlx::FromRow)]
struct NoteRow {
    note_id: String,
    target_url: String,
    #[allow(dead_code)]
    normalized_url: String,
    note_text: String,
    status: String,
    helpful_count: i64,
    not_helpful_count: i64,
    helpful_ratio: f64,
    is_bridging: bool,
    classification: Option<String>,
    created_at: String,
    updated_at: Option<String>,
    summary: Option<String>,
}

impl From<NoteRow> for CommunityNote {
    fn from(row: NoteRow) -> Self {
        Self {
            note_id: row.note_id,
            target_url: row.target_url,
            note_text: row.note_text,
            status: NoteStatus::parse(&row.status),
            helpful_count: row.helpful_count as u32,
            not_helpful_count: row.not_helpful_count as u32,
            helpful_ratio: row.helpful_ratio as f32,
            is_bridging: row.is_bridging,
            classification: row.classification,
            created_at: chrono::DateTime::parse_from_rfc3339(&row.created_at)
                .map(|dt| dt.with_timezone(&chrono::Utc))
                .unwrap_or_else(|_| chrono::Utc::now()),
            updated_at: row.updated_at.and_then(|s| {
                chrono::DateTime::parse_from_rfc3339(&s)
                    .map(|dt| dt.with_timezone(&chrono::Utc))
                    .ok()
            }),
            summary: row.summary,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[tokio::test]
    async fn test_database_connect_and_migrate() {
        let temp_dir = TempDir::new().unwrap();
        let db_path = temp_dir.path().join("test.db");

        let db = Database::connect(&db_path).await.unwrap();
        db.run_migrations().await.unwrap();

        let count = db.count().await.unwrap();
        assert_eq!(count, 0);
    }

    #[tokio::test]
    async fn test_upsert_and_find() {
        let temp_dir = TempDir::new().unwrap();
        let db_path = temp_dir.path().join("test.db");

        let db = Database::connect(&db_path).await.unwrap();
        db.run_migrations().await.unwrap();

        let note = CommunityNote::new(
            "note123",
            "https://example.com/article",
            "This is a test note",
        );

        db.upsert_note(&note, "example.com/article").await.unwrap();

        let found = db.find_by_url("example.com/article").await.unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].note_id, "note123");
    }

    #[tokio::test]
    async fn test_bulk_upsert() {
        let temp_dir = TempDir::new().unwrap();
        let db_path = temp_dir.path().join("test.db");

        let db = Database::connect(&db_path).await.unwrap();
        db.run_migrations().await.unwrap();

        // Create 100 test notes
        let notes: Vec<_> = (0..100)
            .map(|i| {
                let note = CommunityNote::new(
                    format!("note{}", i),
                    format!("https://x.com/status/{}", i),
                    format!("Test note {}", i),
                );
                let normalized = format!("x.com/status/{}", i);
                (note, normalized)
            })
            .collect();

        let stats = db.bulk_upsert_notes(&notes).await.unwrap();
        assert_eq!(stats.inserted, 100);
        assert_eq!(stats.errors, 0);

        let count = db.count().await.unwrap();
        assert_eq!(count, 100);
    }
}
