//! Media metadata extraction using yt-dlp and ffprobe.

use std::process::Command;

use anyhow::{Context, Result};
use chrono::{DateTime, NaiveDate, Utc};
use serde::Deserialize;
use url::Url;

use super::types::{MediaArtifact, MediaMetadata, MediaPlatform};
use super::url_resolver::UrlResolver;

/// Timeout for yt-dlp operations (30 seconds).
const YTDLP_TIMEOUT_SECS: u64 = 30;

/// Timeout for ffprobe operations (10 seconds).
const FFPROBE_TIMEOUT_SECS: u64 = 10;

/// Media metadata extractor using external tools.
pub struct MediaExtractor {
    /// Path to yt-dlp binary (default: "yt-dlp")
    ytdlp_path: String,
    /// Path to ffprobe binary (default: "ffprobe")
    ffprobe_path: String,
}

impl Default for MediaExtractor {
    fn default() -> Self {
        Self::new()
    }
}

impl MediaExtractor {
    /// Create a new extractor with default paths.
    pub fn new() -> Self {
        Self {
            ytdlp_path: "yt-dlp".to_string(),
            ffprobe_path: "ffprobe".to_string(),
        }
    }

    /// Create an extractor with custom binary paths.
    pub fn with_paths(ytdlp_path: impl Into<String>, ffprobe_path: impl Into<String>) -> Self {
        Self {
            ytdlp_path: ytdlp_path.into(),
            ffprobe_path: ffprobe_path.into(),
        }
    }

    /// Check if yt-dlp is available on the system.
    pub fn ytdlp_available(&self) -> bool {
        Command::new(&self.ytdlp_path)
            .arg("--version")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    /// Check if ffprobe is available on the system.
    pub fn ffprobe_available(&self) -> bool {
        Command::new(&self.ffprobe_path)
            .arg("-version")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    /// Extract metadata from a media URL.
    ///
    /// This will:
    /// 1. Resolve the URL to determine the platform
    /// 2. Use yt-dlp for supported platforms (YouTube, Twitter, TikTok, etc.)
    /// 3. Fall back to ffprobe for direct video URLs
    pub async fn extract(&self, url: &Url) -> Result<MediaArtifact> {
        let resolved = UrlResolver::resolve(url)
            .ok_or_else(|| anyhow::anyhow!("URL is not a recognized media URL: {}", url))?;

        let mut artifact = MediaArtifact::new(url.clone(), resolved.platform.clone());

        match resolved.platform {
            MediaPlatform::Direct => {
                // Use ffprobe for direct video URLs
                if let Ok(metadata) = self.extract_with_ffprobe(url).await {
                    artifact.metadata = metadata;
                }
            }
            _ => {
                // Use yt-dlp for platform videos
                match self.extract_with_ytdlp(url).await {
                    Ok((metadata, upload_date, raw_json)) => {
                        artifact.metadata = metadata;
                        artifact.upload_date = upload_date;
                        artifact.raw_metadata = Some(raw_json);
                    }
                    Err(e) => {
                        tracing::warn!("yt-dlp extraction failed for {}: {}", url, e);
                        // Try ffprobe as fallback
                        if let Ok(metadata) = self.extract_with_ffprobe(url).await {
                            artifact.metadata = metadata;
                        }
                    }
                }
            }
        }

        Ok(artifact)
    }

    /// Extract metadata using yt-dlp.
    async fn extract_with_ytdlp(
        &self,
        url: &Url,
    ) -> Result<(MediaMetadata, Option<DateTime<Utc>>, String)> {
        let url_str = url.to_string();
        let ytdlp_path = self.ytdlp_path.clone();

        // Run in blocking task since we're shelling out
        let result = tokio::task::spawn_blocking(move || {
            let output = Command::new(&ytdlp_path)
                .args([
                    "--dump-json",
                    "--no-download",
                    "--no-warnings",
                    "--no-playlist",
                    "--socket-timeout",
                    &YTDLP_TIMEOUT_SECS.to_string(),
                    &url_str,
                ])
                .output()
                .context("Failed to execute yt-dlp")?;

            if !output.status.success() {
                let stderr = String::from_utf8_lossy(&output.stderr);
                anyhow::bail!("yt-dlp failed: {}", stderr);
            }

            let json_str =
                String::from_utf8(output.stdout).context("Invalid UTF-8 in yt-dlp output")?;

            Ok(json_str)
        })
        .await
        .context("yt-dlp task panicked")??;

        // Parse the JSON
        let info: YtDlpInfo =
            serde_json::from_str(&result).context("Failed to parse yt-dlp JSON")?;

        let metadata = MediaMetadata {
            title: info.title,
            description: info.description,
            duration_secs: info.duration,
            uploader: info.uploader.or(info.channel),
            uploader_url: info.uploader_url.or(info.channel_url),
            view_count: info.view_count,
            like_count: info.like_count,
            thumbnail_url: info.thumbnail,
            resolution: info.resolution,
            video_codec: info.vcodec,
            audio_codec: info.acodec,
            format: info.format,
            tags: info.tags.unwrap_or_default(),
        };

        // Parse upload date (format: YYYYMMDD)
        let upload_date = info.upload_date.and_then(|s| parse_upload_date(&s));

        Ok((metadata, upload_date, result))
    }

    /// Extract metadata using ffprobe (for direct video URLs).
    async fn extract_with_ffprobe(&self, url: &Url) -> Result<MediaMetadata> {
        let url_str = url.to_string();
        let ffprobe_path = self.ffprobe_path.clone();

        let result = tokio::task::spawn_blocking(move || {
            let output = Command::new(&ffprobe_path)
                .args([
                    "-v",
                    "quiet",
                    "-print_format",
                    "json",
                    "-show_format",
                    "-show_streams",
                    "-timeout",
                    &(FFPROBE_TIMEOUT_SECS * 1_000_000).to_string(), // microseconds
                    &url_str,
                ])
                .output()
                .context("Failed to execute ffprobe")?;

            if !output.status.success() {
                let stderr = String::from_utf8_lossy(&output.stderr);
                anyhow::bail!("ffprobe failed: {}", stderr);
            }

            let json_str =
                String::from_utf8(output.stdout).context("Invalid UTF-8 in ffprobe output")?;

            Ok(json_str)
        })
        .await
        .context("ffprobe task panicked")??;

        let info: FfprobeInfo =
            serde_json::from_str(&result).context("Failed to parse ffprobe JSON")?;

        let mut metadata = MediaMetadata::default();

        // Extract from format
        if let Some(format) = info.format {
            metadata.duration_secs = format.duration.and_then(|d| d.parse::<f64>().ok());
            metadata.format = format.format_long_name;
        }

        // Extract from streams
        for stream in info.streams.unwrap_or_default() {
            if stream.codec_type.as_deref() == Some("video") {
                metadata.video_codec = stream.codec_name.clone();
                if let (Some(w), Some(h)) = (stream.width, stream.height) {
                    metadata.resolution = Some(format!("{}x{}", w, h));
                }
            } else if stream.codec_type.as_deref() == Some("audio") {
                metadata.audio_codec = stream.codec_name;
            }
        }

        Ok(metadata)
    }
}

/// Parse upload date from yt-dlp format (YYYYMMDD).
fn parse_upload_date(date_str: &str) -> Option<DateTime<Utc>> {
    if date_str.len() != 8 {
        return None;
    }

    let year: i32 = date_str[0..4].parse().ok()?;
    let month: u32 = date_str[4..6].parse().ok()?;
    let day: u32 = date_str[6..8].parse().ok()?;

    let naive_date = NaiveDate::from_ymd_opt(year, month, day)?;
    let naive_datetime = naive_date.and_hms_opt(0, 0, 0)?;

    Some(DateTime::from_naive_utc_and_offset(naive_datetime, Utc))
}

/// Minimal yt-dlp JSON output structure.
#[derive(Debug, Deserialize)]
struct YtDlpInfo {
    title: Option<String>,
    description: Option<String>,
    duration: Option<f64>,
    uploader: Option<String>,
    uploader_url: Option<String>,
    channel: Option<String>,
    channel_url: Option<String>,
    view_count: Option<u64>,
    like_count: Option<u64>,
    thumbnail: Option<String>,
    resolution: Option<String>,
    vcodec: Option<String>,
    acodec: Option<String>,
    format: Option<String>,
    upload_date: Option<String>,
    tags: Option<Vec<String>>,
}

/// ffprobe JSON output structure.
#[derive(Debug, Deserialize)]
struct FfprobeInfo {
    format: Option<FfprobeFormat>,
    streams: Option<Vec<FfprobeStream>>,
}

#[derive(Debug, Deserialize)]
struct FfprobeFormat {
    duration: Option<String>,
    format_long_name: Option<String>,
}

#[derive(Debug, Deserialize)]
struct FfprobeStream {
    codec_type: Option<String>,
    codec_name: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_upload_date() {
        let date = parse_upload_date("20231225");
        assert!(date.is_some());

        let dt = date.unwrap();
        assert_eq!(dt.year(), 2023);
        assert_eq!(dt.month(), 12);
        assert_eq!(dt.day(), 25);
    }

    #[test]
    fn test_parse_upload_date_invalid() {
        assert!(parse_upload_date("invalid").is_none());
        assert!(parse_upload_date("2023").is_none());
        assert!(parse_upload_date("").is_none());
    }

    #[test]
    fn test_extractor_creation() {
        let extractor = MediaExtractor::new();
        assert_eq!(extractor.ytdlp_path, "yt-dlp");
        assert_eq!(extractor.ffprobe_path, "ffprobe");
    }

    #[test]
    fn test_extractor_with_custom_paths() {
        let extractor = MediaExtractor::with_paths("/usr/local/bin/yt-dlp", "/usr/bin/ffprobe");
        assert_eq!(extractor.ytdlp_path, "/usr/local/bin/yt-dlp");
        assert_eq!(extractor.ffprobe_path, "/usr/bin/ffprobe");
    }

    use chrono::Datelike;
}
