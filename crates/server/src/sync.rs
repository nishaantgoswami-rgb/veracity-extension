//! TSV sync worker for downloading and importing Community Notes data.
//!
//! Downloads data from X Community Notes public data repository:
//! https://communitynotes.x.com/guide/en/under-the-hood/download-data
//!
//! The files are ZIP archives containing TSV files, updated daily.

use std::io::{Cursor, Read};
use std::sync::Arc;

use anyhow::{Context, Result};
use tokio::sync::Mutex;
use tracing::{error, info, warn};
use zip::ZipArchive;

use veracity_core::community::{normalize_url, NoteParser};

use crate::db::Database;

/// Base URL for Community Notes public data.
const CN_DATA_BASE: &str = "https://ton.twimg.com/birdwatch-public-data";

/// Sync worker for downloading and importing Community Notes data.
pub struct SyncWorker {
    db: Arc<Database>,
    http: reqwest::Client,
    /// Lock to prevent concurrent sync operations
    sync_lock: Arc<Mutex<()>>,
}

/// Statistics from a sync operation.
#[derive(Debug, Clone, serde::Serialize)]
pub struct SyncStats {
    pub notes_processed: usize,
    pub notes_inserted: usize,
    pub notes_updated: usize,
    pub errors: usize,
    pub duration_secs: f64,
}

impl SyncWorker {
    /// Create a new sync worker.
    pub fn new(db: Arc<Database>) -> Self {
        let http = reqwest::Client::builder()
            .gzip(true)
            .timeout(std::time::Duration::from_secs(300)) // 5 min timeout for large files
            .build()
            .expect("Failed to create HTTP client");

        Self {
            db,
            http,
            sync_lock: Arc::new(Mutex::new(())),
        }
    }

    /// Run a full sync of Community Notes data.
    ///
    /// Downloads the latest notes TSV file, parses it, and upserts to database.
    /// Returns sync statistics.
    pub async fn sync(&self, date: Option<&str>) -> Result<SyncStats> {
        // Try to acquire lock - if another sync is running, fail fast
        let _lock = self
            .sync_lock
            .try_lock()
            .map_err(|_| anyhow::anyhow!("Another sync operation is already in progress"))?;

        let start = std::time::Instant::now();
        let mut stats = SyncStats {
            notes_processed: 0,
            notes_inserted: 0,
            notes_updated: 0,
            errors: 0,
            duration_secs: 0.0,
        };

        // Use provided date or get today's date
        let date_str = date
            .map(|s| s.to_string())
            .unwrap_or_else(|| chrono::Utc::now().format("%Y/%m/%d").to_string());

        info!(date = %date_str, "Starting Community Notes sync");

        // Download and process notes file (ZIP format as of Jan 2026)
        let notes_url = format!("{}/{}/notes/notes-00000.zip", CN_DATA_BASE, date_str);
        info!(url = %notes_url, "Downloading notes ZIP");

        match self.download_and_parse_notes(&notes_url).await {
            Ok(notes) => {
                info!(
                    count = notes.len(),
                    "Downloaded notes, importing to database"
                );
                stats.notes_processed = notes.len();

                for note in notes {
                    let normalized = normalize_url(&note.target_url);
                    match self.db.upsert_note(&note, &normalized).await {
                        Ok(()) => stats.notes_inserted += 1,
                        Err(e) => {
                            warn!(note_id = %note.note_id, error = %e, "Failed to upsert note");
                            stats.errors += 1;
                        }
                    }
                }
            }
            Err(e) => {
                error!(error = %e, "Failed to download or parse notes");
                return Err(e);
            }
        }

        stats.duration_secs = start.elapsed().as_secs_f64();
        info!(
            processed = stats.notes_processed,
            inserted = stats.notes_inserted,
            errors = stats.errors,
            duration = format!("{:.2}s", stats.duration_secs),
            "Sync completed"
        );

        Ok(stats)
    }

    /// Download and parse a ZIP-compressed TSV file.
    ///
    /// As of January 2026, Community Notes data is distributed as ZIP archives
    /// containing TSV files (previously was gzip-compressed TSV directly).
    async fn download_and_parse_notes(
        &self,
        url: &str,
    ) -> Result<Vec<veracity_core::community::CommunityNote>> {
        let response = self
            .http
            .get(url)
            .send()
            .await
            .context("Failed to download ZIP file")?;

        if !response.status().is_success() {
            anyhow::bail!(
                "Failed to download ZIP: HTTP {} - {}",
                response.status(),
                url
            );
        }

        let bytes = response
            .bytes()
            .await
            .context("Failed to read response body")?;

        info!(size_bytes = bytes.len(), "Downloaded ZIP file, extracting");

        // Extract TSV from ZIP archive
        let cursor = Cursor::new(bytes.as_ref());
        let mut archive = ZipArchive::new(cursor).context("Failed to open ZIP archive")?;

        // The ZIP contains a single TSV file (e.g., notes-00000.tsv)
        if archive.is_empty() {
            anyhow::bail!("ZIP archive is empty");
        }

        let mut tsv_file = archive
            .by_index(0)
            .context("Failed to read first file in ZIP")?;
        let file_name = tsv_file.name().to_string();
        info!(file_name = %file_name, "Extracting TSV from ZIP");

        let mut tsv_data = Vec::new();
        tsv_file
            .read_to_end(&mut tsv_data)
            .context("Failed to extract TSV from ZIP")?;

        info!(
            zip_size = bytes.len(),
            tsv_size = tsv_data.len(),
            "Extracted TSV data"
        );

        // Parse TSV
        let parser = NoteParser::new();
        let cursor = Cursor::new(tsv_data);
        let notes = parser.parse_notes(cursor).context("Failed to parse TSV")?;

        Ok(notes)
    }

    /// Download and apply status history to update note statuses.
    #[allow(dead_code)] // Will be used when we implement full sync with status
    async fn download_and_apply_status(
        &self,
        notes: &mut [veracity_core::community::CommunityNote],
        date: &str,
    ) -> Result<()> {
        let status_url = format!(
            "{}/{}/noteStatusHistory/noteStatusHistory-00000.zip",
            CN_DATA_BASE, date
        );

        let response = self.http.get(&status_url).send().await?;

        if !response.status().is_success() {
            warn!(status = %response.status(), "Status history file not available");
            return Ok(());
        }

        let bytes = response.bytes().await?;

        // Extract TSV from ZIP archive
        let cursor = Cursor::new(bytes.as_ref());
        let mut archive = ZipArchive::new(cursor)?;

        if archive.is_empty() {
            warn!("Status history ZIP is empty");
            return Ok(());
        }

        let mut tsv_file = archive.by_index(0)?;
        let mut tsv_data = Vec::new();
        tsv_file.read_to_end(&mut tsv_data)?;

        let parser = NoteParser::new();
        let cursor = Cursor::new(tsv_data);
        parser.parse_status_history(cursor, notes)?;

        Ok(())
    }

    /// Get the current count of notes in the database.
    pub async fn note_count(&self) -> Result<i64> {
        self.db.count().await
    }

    /// Try to find the latest available data date.
    ///
    /// Community Notes data is published daily but may have a 1-2 day lag.
    pub async fn find_latest_date(&self) -> Result<String> {
        let today = chrono::Utc::now();

        // Try today, then go back up to 7 days
        for days_ago in 0..7 {
            let date = today - chrono::Duration::days(days_ago);
            let date_str = date.format("%Y/%m/%d").to_string();
            let url = format!("{}/{}/notes/notes-00000.zip", CN_DATA_BASE, date_str);

            let response = self.http.head(&url).send().await?;
            if response.status().is_success() {
                info!(date = %date_str, "Found latest available data");
                return Ok(date_str);
            }
        }

        anyhow::bail!("Could not find any available Community Notes data in the last 7 days")
    }
}

/// Spawn a background sync task that runs on a schedule.
pub fn spawn_scheduled_sync(db: Arc<Database>, interval_hours: u64) -> tokio::task::JoinHandle<()> {
    let worker = SyncWorker::new(db);

    tokio::spawn(async move {
        let interval = std::time::Duration::from_secs(interval_hours * 3600);

        // Initial delay - wait a bit before first sync
        tokio::time::sleep(std::time::Duration::from_secs(60)).await;

        loop {
            info!("Running scheduled Community Notes sync");

            // Find and sync latest available data
            match worker.find_latest_date().await {
                Ok(date) => {
                    if let Err(e) = worker.sync(Some(&date)).await {
                        error!(error = %e, "Scheduled sync failed");
                    }
                }
                Err(e) => {
                    error!(error = %e, "Failed to find latest data date");
                }
            }

            tokio::time::sleep(interval).await;
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sync_stats_default() {
        let stats = SyncStats {
            notes_processed: 0,
            notes_inserted: 0,
            notes_updated: 0,
            errors: 0,
            duration_secs: 0.0,
        };
        assert_eq!(stats.notes_processed, 0);
    }
}
