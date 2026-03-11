//! Media forensics service operations.

use crate::error::{ServiceError, ServiceResult};
use crate::state::ServiceState;
use crate::types::{MediaArtifactInfo, TimelineMismatchInfo, YtdlpStatus};
use url::Url;
use uuid::Uuid;
use veracity_core::media::{
    extract_media_urls_from_html, MediaExtractor, TimelineMismatch as CoreTimelineMismatch,
};

/// Extract video URLs from HTML content.
pub async fn extract_media_from_html(html: &str, base_url: &str) -> ServiceResult<Vec<String>> {
    let parsed_url = Url::parse(base_url)
        .map_err(|e| ServiceError::InvalidUrl(format!("{}: {}", base_url, e)))?;

    let urls = extract_media_urls_from_html(html, &parsed_url);

    tracing::info!(base_url = %base_url, count = urls.len(), "Extracted media URLs from HTML");
    Ok(urls.into_iter().map(|u| u.to_string()).collect())
}

/// Extract metadata from a video URL.
pub async fn extract_video_metadata(url: &str) -> ServiceResult<MediaArtifactInfo> {
    let parsed_url =
        Url::parse(url).map_err(|e| ServiceError::InvalidUrl(format!("{}: {}", url, e)))?;

    let extractor = MediaExtractor::new();
    let artifact = extractor.extract(&parsed_url).await.map_err(|e| {
        ServiceError::ContentScrape(format!("Failed to extract video metadata: {}", e))
    })?;

    tracing::info!(url = %url, platform = %artifact.platform, "Extracted video metadata");
    Ok(MediaArtifactInfo::from(artifact))
}

/// Check for timeline mismatches between a video and an article.
pub async fn check_timeline_mismatch(
    video_url: &str,
    article_publish_date: &str,
) -> ServiceResult<Option<TimelineMismatchInfo>> {
    let parsed_url = Url::parse(video_url)
        .map_err(|e| ServiceError::InvalidUrl(format!("{}: {}", video_url, e)))?;

    let article_date = chrono::DateTime::parse_from_rfc3339(article_publish_date)
        .map_err(|e| ServiceError::InvalidInput(format!("Invalid date format: {}", e)))?
        .with_timezone(&chrono::Utc);

    let extractor = MediaExtractor::new();
    let artifact = extractor.extract(&parsed_url).await.map_err(|e| {
        ServiceError::ContentScrape(format!("Failed to extract video metadata: {}", e))
    })?;

    let mismatch = artifact.upload_date.and_then(|upload_date| {
        CoreTimelineMismatch::detect(artifact.id, Uuid::new_v4(), upload_date, article_date)
    });

    if let Some(ref m) = mismatch {
        tracing::warn!(
            video_url = %video_url,
            age_days = m.age_difference_days,
            severity = ?m.severity,
            "Timeline mismatch detected!"
        );
    }

    Ok(mismatch.map(TimelineMismatchInfo::from))
}

/// Get media artifacts for an article.
pub async fn get_article_media(
    state: &ServiceState,
    article_id: &str,
) -> ServiceResult<Vec<MediaArtifactInfo>> {
    let uuid = Uuid::parse_str(article_id)
        .map_err(|e| ServiceError::InvalidInput(format!("Invalid article ID: {}", e)))?;

    let artifacts = state
        .media
        .find_by_article(uuid)
        .await
        .map_err(|e| ServiceError::Storage(format!("Failed to fetch article media: {}", e)))?;

    Ok(artifacts.into_iter().map(MediaArtifactInfo::from).collect())
}

/// Get timeline mismatches for an article.
pub async fn get_article_mismatches(
    state: &ServiceState,
    article_id: &str,
) -> ServiceResult<Vec<TimelineMismatchInfo>> {
    let uuid = Uuid::parse_str(article_id)
        .map_err(|e| ServiceError::InvalidInput(format!("Invalid article ID: {}", e)))?;

    let mismatches = state
        .media
        .find_mismatches_by_article(uuid)
        .await
        .map_err(|e| ServiceError::Storage(format!("Failed to fetch mismatches: {}", e)))?;

    Ok(mismatches
        .into_iter()
        .map(TimelineMismatchInfo::from)
        .collect())
}

/// Check if yt-dlp is available on the system.
pub async fn check_ytdlp_status() -> ServiceResult<YtdlpStatus> {
    let extractor = MediaExtractor::new();
    let available = extractor.ytdlp_available();
    Ok(YtdlpStatus {
        available,
        message: if available {
            "yt-dlp is installed and ready".to_string()
        } else {
            "yt-dlp not found. Install it for video metadata extraction.".to_string()
        },
    })
}
