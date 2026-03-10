//! Community Notes sync worker for downloading and importing data.
//!
//! Downloads data from X Community Notes public data repository:
//! https://communitynotes.x.com/guide/en/under-the-hood/download-data

use std::io::{Cursor, Read};
use std::sync::Arc;

use anyhow::{Context, Result};
use chrono::TimeZone;
use tokio::sync::Mutex;
use tracing::{error, info};
use zip::ZipArchive;

use veracity_core::community::normalize_url;

use crate::community_db::Database as NotesDatabase;

const CN_DATA_BASE: &str = "https://ton.twimg.com/birdwatch-public-data";

pub struct SyncWorker {
    db: Arc<NotesDatabase>,
    http: reqwest::Client,
    sync_lock: Arc<Mutex<()>>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct SyncStats {
    pub notes_processed: usize,
    pub notes_inserted: usize,
    pub notes_updated: usize,
    pub errors: usize,
    pub duration_secs: f64,
}

impl SyncWorker {
    pub fn new(db: Arc<NotesDatabase>) -> Self {
        let http = reqwest::Client::builder()
            .brotli(true)
            .gzip(true)
            .zstd(true)
            .timeout(std::time::Duration::from_secs(300))
            .build()
            .expect("Failed to create HTTP client");

        Self {
            db,
            http,
            sync_lock: Arc::new(Mutex::new(())),
        }
    }

    pub async fn sync(&self, date: Option<&str>) -> Result<SyncStats> {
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

        let date_str = date
            .map(|s| s.to_string())
            .unwrap_or_else(|| chrono::Utc::now().format("%Y/%m/%d").to_string());

        info!(date = %date_str, "Starting Community Notes sync");

        let notes_url = format!("{}/{}/notes/notes-00000.zip", CN_DATA_BASE, date_str);
        info!(url = %notes_url, "Downloading notes ZIP");

        match self.download_and_import_chunked(&notes_url).await {
            Ok((processed, inserted, errors)) => {
                stats.notes_processed = processed;
                stats.notes_inserted = inserted;
                stats.errors = errors;
                info!(
                    processed = processed,
                    inserted = inserted,
                    errors = errors,
                    "Notes import completed"
                );
            }
            Err(e) => {
                error!(error = %e, "Failed to download or import notes");
                return Err(e);
            }
        }

        let status_url = format!(
            "{}/{}/noteStatusHistory/noteStatusHistory-00000.zip",
            CN_DATA_BASE, date_str
        );
        info!(url = %status_url, "Downloading status history");

        match self.download_and_apply_status_chunked(&status_url).await {
            Ok(updated) => {
                stats.notes_updated = updated;
                info!(updated = updated, "Status history applied");
            }
            Err(e) => {
                error!(error = %e, "Failed to apply status history (continuing)");
            }
        }

        stats.duration_secs = start.elapsed().as_secs_f64();
        info!(
            processed = stats.notes_processed,
            inserted = stats.notes_inserted,
            updated = stats.notes_updated,
            errors = stats.errors,
            duration = format!("{:.2}s", stats.duration_secs),
            "Sync completed"
        );

        Ok(stats)
    }

    async fn download_and_import_chunked(&self, url: &str) -> Result<(usize, usize, usize)> {
        use std::io::{BufRead, BufReader};

        const CHUNK_SIZE: usize = 50_000;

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

        let cursor = Cursor::new(bytes.as_ref());
        let mut archive = ZipArchive::new(cursor).context("Failed to open ZIP archive")?;

        if archive.is_empty() {
            anyhow::bail!("ZIP archive is empty");
        }

        let (file_name, tsv_data) = {
            let mut tsv_file = archive
                .by_index(0)
                .context("Failed to read first file in ZIP")?;
            let file_name = tsv_file.name().to_string();
            info!(file_name = %file_name, "Extracting and processing TSV in chunks");

            let mut tsv_data = Vec::new();
            tsv_file
                .read_to_end(&mut tsv_data)
                .context("Failed to extract TSV from ZIP")?;
            (file_name, tsv_data)
        };
        let _ = file_name;

        info!(
            tsv_size = tsv_data.len(),
            "TSV extracted, processing in chunks"
        );

        let mut total_processed = 0usize;
        let mut total_inserted = 0usize;
        let mut total_errors = 0usize;
        let mut chunk_num = 0usize;

        let reader = BufReader::new(Cursor::new(&tsv_data));
        let mut current_chunk: Vec<(veracity_core::community::CommunityNote, String)> =
            Vec::with_capacity(CHUNK_SIZE);
        let mut is_header = true;

        for line in reader.lines() {
            let line = line.context("Failed to read TSV line")?;

            if is_header && line.starts_with("noteId") {
                is_header = false;
                continue;
            }
            is_header = false;

            if line.trim().is_empty() {
                continue;
            }

            if let Some(note) = self.parse_note_line(&line) {
                let normalized = normalize_url(&note.target_url);
                current_chunk.push((note, normalized));
                total_processed += 1;

                if current_chunk.len() >= CHUNK_SIZE {
                    chunk_num += 1;
                    info!(
                        chunk = chunk_num,
                        size = current_chunk.len(),
                        total_processed = total_processed,
                        "Importing chunk"
                    );

                    match self.db.bulk_upsert_notes(&current_chunk).await {
                        Ok(stats) => {
                            total_inserted += stats.inserted;
                            total_errors += stats.errors;
                        }
                        Err(e) => {
                            error!(chunk = chunk_num, error = %e, "Chunk import failed");
                            total_errors += current_chunk.len();
                        }
                    }

                    current_chunk.clear();
                }
            }
        }

        if !current_chunk.is_empty() {
            chunk_num += 1;
            info!(
                chunk = chunk_num,
                size = current_chunk.len(),
                total_processed = total_processed,
                "Importing final chunk"
            );

            match self.db.bulk_upsert_notes(&current_chunk).await {
                Ok(stats) => {
                    total_inserted += stats.inserted;
                    total_errors += stats.errors;
                }
                Err(e) => {
                    error!(chunk = chunk_num, error = %e, "Final chunk import failed");
                    total_errors += current_chunk.len();
                }
            }
        }

        info!(
            chunks = chunk_num,
            processed = total_processed,
            inserted = total_inserted,
            errors = total_errors,
            "All chunks imported"
        );

        Ok((total_processed, total_inserted, total_errors))
    }

    fn parse_note_line(&self, line: &str) -> Option<veracity_core::community::CommunityNote> {
        let fields: Vec<&str> = line.split('\t').collect();

        if fields.len() < 5 {
            return None;
        }

        let note_id = fields[0].to_string();
        if note_id.is_empty() {
            return None;
        }

        let tweet_id = fields.get(3).unwrap_or(&"").to_string();
        if tweet_id.is_empty() {
            return None;
        }

        let target_url = format!("https://x.com/i/status/{}", tweet_id);

        let created_at = fields
            .get(2)
            .and_then(|s| s.parse::<i64>().ok())
            .and_then(|ms| chrono::Utc.timestamp_millis_opt(ms).single())
            .unwrap_or_else(chrono::Utc::now);

        let classification = fields.get(4).map(|s| s.to_string());

        let note_text = fields.get(21).unwrap_or(&"").to_string();

        let mut note = veracity_core::community::CommunityNote::new(note_id, target_url, note_text);
        note.classification = classification;
        note.created_at = created_at;

        Some(note)
    }

    async fn download_and_apply_status_chunked(&self, url: &str) -> Result<usize> {
        use std::io::{BufRead, BufReader};

        const CHUNK_SIZE: usize = 50_000;

        let response = self
            .http
            .get(url)
            .send()
            .await
            .context("Failed to download status ZIP")?;

        if !response.status().is_success() {
            anyhow::bail!(
                "Failed to download status ZIP: HTTP {} - {}",
                response.status(),
                url
            );
        }

        let bytes = response
            .bytes()
            .await
            .context("Failed to read response body")?;

        info!(
            size_bytes = bytes.len(),
            "Downloaded status ZIP, extracting"
        );

        let cursor = Cursor::new(bytes.as_ref());
        let mut archive = ZipArchive::new(cursor).context("Failed to open ZIP archive")?;

        if archive.is_empty() {
            anyhow::bail!("Status ZIP archive is empty");
        }

        let tsv_data = {
            let mut tsv_file = archive
                .by_index(0)
                .context("Failed to read first file in ZIP")?;
            let mut data = Vec::new();
            tsv_file
                .read_to_end(&mut data)
                .context("Failed to extract TSV from ZIP")?;
            data
        };

        info!(
            tsv_size = tsv_data.len(),
            "Status TSV extracted, processing in chunks"
        );

        let mut total_updated = 0usize;
        let mut chunk_num = 0usize;

        let reader = BufReader::new(Cursor::new(&tsv_data));
        let mut current_chunk: Vec<(String, String)> = Vec::with_capacity(CHUNK_SIZE);
        let mut is_header = true;

        for line in reader.lines() {
            let line = line.context("Failed to read status TSV line")?;

            if is_header && line.starts_with("noteId") {
                is_header = false;
                continue;
            }
            is_header = false;

            if line.trim().is_empty() {
                continue;
            }

            if let Some((note_id, status)) = self.parse_status_line(&line) {
                if status != "NEEDS_MORE_RATINGS" {
                    current_chunk.push((note_id, status));
                }

                if current_chunk.len() >= CHUNK_SIZE {
                    chunk_num += 1;
                    match self.db.bulk_update_status(&current_chunk).await {
                        Ok(count) => total_updated += count,
                        Err(e) => {
                            error!(chunk = chunk_num, error = %e, "Status update chunk failed");
                        }
                    }
                    current_chunk.clear();
                }
            }
        }

        if !current_chunk.is_empty() {
            chunk_num += 1;
            match self.db.bulk_update_status(&current_chunk).await {
                Ok(count) => total_updated += count,
                Err(e) => {
                    error!(chunk = chunk_num, error = %e, "Final status chunk failed");
                }
            }
        }

        info!(
            chunks = chunk_num,
            updated = total_updated,
            "Status history applied"
        );

        Ok(total_updated)
    }

    fn parse_status_line(&self, line: &str) -> Option<(String, String)> {
        let fields: Vec<&str> = line.split('\t').collect();

        if fields.len() < 7 {
            return None;
        }

        let note_id = fields[0].to_string();
        if note_id.is_empty() {
            return None;
        }

        let status = fields.get(6).unwrap_or(&"").to_string();
        if status.is_empty() {
            return None;
        }

        Some((note_id, status))
    }

    pub async fn note_count(&self) -> Result<i64> {
        self.db.count().await
    }

    pub async fn find_latest_date(&self) -> Result<String> {
        let today = chrono::Utc::now();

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

/// Spawn a background sync task that runs daily at a specific UTC hour.
///
/// Default sync time is 02:00 UTC, right after X typically publishes new data.
pub fn spawn_scheduled_sync(
    worker: Arc<SyncWorker>,
    interval_hours: u64,
) -> tokio::task::JoinHandle<()> {
    const SYNC_HOUR_UTC: u32 = 2; // 02:00 UTC

    tokio::spawn(async move {
        let interval = std::time::Duration::from_secs(interval_hours * 3600);

        let initial_delay = calculate_delay_until_hour(SYNC_HOUR_UTC);
        info!(
            delay_secs = initial_delay.as_secs(),
            sync_hour_utc = SYNC_HOUR_UTC,
            "Waiting until scheduled sync time"
        );
        tokio::time::sleep(initial_delay).await;

        loop {
            info!("Running scheduled Community Notes sync");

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

fn calculate_delay_until_hour(target_hour: u32) -> std::time::Duration {
    use chrono::{Timelike, Utc};

    let now = Utc::now();
    let current_hour = now.hour();
    let current_minute = now.minute();
    let current_second = now.second();

    let hours_until = if current_hour < target_hour {
        target_hour - current_hour
    } else if current_hour == target_hour && current_minute == 0 && current_second == 0 {
        0
    } else {
        24 - current_hour + target_hour
    };

    let seconds_until = if hours_until == 0 {
        0
    } else {
        (hours_until as u64 * 3600)
            .saturating_sub(current_minute as u64 * 60)
            .saturating_sub(current_second as u64)
    };

    std::time::Duration::from_secs(seconds_until)
}
