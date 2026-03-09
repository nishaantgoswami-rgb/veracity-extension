//! Media artifact types for video/image forensics.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use url::Url;
use uuid::Uuid;

/// The platform/source where the media was found.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MediaPlatform {
    /// YouTube video
    YouTube,
    /// Twitter/X video
    Twitter,
    /// TikTok video
    TikTok,
    /// Instagram video/reel
    Instagram,
    /// Facebook video
    Facebook,
    /// Vimeo video
    Vimeo,
    /// Reddit video
    Reddit,
    /// Rumble video
    Rumble,
    /// Direct video URL (.mp4, .webm, etc.)
    Direct,
    /// Unknown platform
    Unknown,
}

impl std::fmt::Display for MediaPlatform {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MediaPlatform::YouTube => write!(f, "YouTube"),
            MediaPlatform::Twitter => write!(f, "Twitter/X"),
            MediaPlatform::TikTok => write!(f, "TikTok"),
            MediaPlatform::Instagram => write!(f, "Instagram"),
            MediaPlatform::Facebook => write!(f, "Facebook"),
            MediaPlatform::Vimeo => write!(f, "Vimeo"),
            MediaPlatform::Reddit => write!(f, "Reddit"),
            MediaPlatform::Rumble => write!(f, "Rumble"),
            MediaPlatform::Direct => write!(f, "Direct URL"),
            MediaPlatform::Unknown => write!(f, "Unknown"),
        }
    }
}

/// Type of media content.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MediaType {
    /// Video content
    Video,
    /// Audio content (podcast, etc.)
    Audio,
    /// Image content
    Image,
    /// Unknown type
    Unknown,
}

/// Extracted metadata from a media artifact.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MediaMetadata {
    /// Title of the media
    pub title: Option<String>,
    /// Description/caption
    pub description: Option<String>,
    /// Duration in seconds (for video/audio)
    pub duration_secs: Option<f64>,
    /// Uploader/creator name
    pub uploader: Option<String>,
    /// Uploader channel/profile URL
    pub uploader_url: Option<String>,
    /// View count (if available)
    pub view_count: Option<u64>,
    /// Like count (if available)
    pub like_count: Option<u64>,
    /// Thumbnail URL
    pub thumbnail_url: Option<String>,
    /// Resolution (e.g., "1920x1080")
    pub resolution: Option<String>,
    /// Video codec
    pub video_codec: Option<String>,
    /// Audio codec
    pub audio_codec: Option<String>,
    /// File format
    pub format: Option<String>,
    /// Tags/keywords
    pub tags: Vec<String>,
}

/// A media artifact extracted from an article.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaArtifact {
    /// Unique identifier
    pub id: Uuid,
    /// Owner user ID (None for single-user desktop, Some for multi-tenant web)
    pub user_id: Option<Uuid>,
    /// Original URL of the media
    pub url: Url,
    /// Platform where the media is hosted
    pub platform: MediaPlatform,
    /// Type of media
    pub media_type: MediaType,
    /// When the media was uploaded/created (from platform metadata)
    pub upload_date: Option<DateTime<Utc>>,
    /// Extracted metadata
    pub metadata: MediaMetadata,
    /// Article ID this media was found in
    pub article_id: Option<Uuid>,
    /// When we detected this media
    pub detected_at: DateTime<Utc>,
    /// Raw JSON response from yt-dlp (for debugging/future use)
    pub raw_metadata: Option<String>,
}

impl MediaArtifact {
    /// Create a new media artifact with minimal info.
    pub fn new(url: Url, platform: MediaPlatform) -> Self {
        Self {
            id: Uuid::new_v4(),
            user_id: None,
            url,
            platform,
            media_type: MediaType::Video,
            upload_date: None,
            metadata: MediaMetadata::default(),
            article_id: None,
            detected_at: Utc::now(),
            raw_metadata: None,
        }
    }

    /// Set the article this media was found in.
    pub fn with_article(mut self, article_id: Uuid) -> Self {
        self.article_id = Some(article_id);
        self
    }

    /// Set the upload date.
    pub fn with_upload_date(mut self, date: DateTime<Utc>) -> Self {
        self.upload_date = Some(date);
        self
    }
}

/// Timeline mismatch detection result.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimelineMismatch {
    /// The media artifact
    pub media_id: Uuid,
    /// The article it was found in
    pub article_id: Uuid,
    /// When the video was uploaded
    pub media_upload_date: DateTime<Utc>,
    /// When the article was published
    pub article_publish_date: DateTime<Utc>,
    /// Age difference in days (positive = video is older)
    pub age_difference_days: i64,
    /// Severity of the mismatch
    pub severity: MismatchSeverity,
    /// Human-readable explanation
    pub explanation: String,
}

/// Severity of a timeline mismatch.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MismatchSeverity {
    /// Minor: video is 7-30 days older than article
    Minor,
    /// Moderate: video is 30-90 days older than article
    Moderate,
    /// Major: video is 90-365 days older than article
    Major,
    /// Critical: video is more than 1 year older than article
    Critical,
}

impl MismatchSeverity {
    /// Determine severity from age difference in days.
    pub fn from_days(days: i64) -> Option<Self> {
        if days < 7 {
            None // Not significant
        } else if days < 30 {
            Some(Self::Minor)
        } else if days < 90 {
            Some(Self::Moderate)
        } else if days < 365 {
            Some(Self::Major)
        } else {
            Some(Self::Critical)
        }
    }

    /// Get a human-readable description.
    pub fn description(&self) -> &'static str {
        match self {
            Self::Minor => "Video is slightly older than the article claims",
            Self::Moderate => "Video is significantly older than the article",
            Self::Major => "Video is much older than the article - possible reuse",
            Self::Critical => "Video is over a year old - likely recycled footage",
        }
    }
}

impl TimelineMismatch {
    /// Create a timeline mismatch if the video is significantly older.
    pub fn detect(
        media_id: Uuid,
        article_id: Uuid,
        media_upload_date: DateTime<Utc>,
        article_publish_date: DateTime<Utc>,
    ) -> Option<Self> {
        let duration = article_publish_date.signed_duration_since(media_upload_date);
        let age_difference_days = duration.num_days();

        // Only flag if video is older than article by more than threshold
        let severity = MismatchSeverity::from_days(age_difference_days)?;

        let explanation = format!(
            "This video was uploaded {} days before the article was published. {}",
            age_difference_days,
            severity.description()
        );

        Some(Self {
            media_id,
            article_id,
            media_upload_date,
            article_publish_date,
            age_difference_days,
            severity,
            explanation,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;

    #[test]
    fn test_media_platform_display() {
        assert_eq!(MediaPlatform::YouTube.to_string(), "YouTube");
        assert_eq!(MediaPlatform::Twitter.to_string(), "Twitter/X");
    }

    #[test]
    fn test_mismatch_severity_from_days() {
        assert_eq!(MismatchSeverity::from_days(5), None);
        assert_eq!(
            MismatchSeverity::from_days(10),
            Some(MismatchSeverity::Minor)
        );
        assert_eq!(
            MismatchSeverity::from_days(45),
            Some(MismatchSeverity::Moderate)
        );
        assert_eq!(
            MismatchSeverity::from_days(200),
            Some(MismatchSeverity::Major)
        );
        assert_eq!(
            MismatchSeverity::from_days(500),
            Some(MismatchSeverity::Critical)
        );
    }

    #[test]
    fn test_timeline_mismatch_detection() {
        let now = Utc::now();
        let old_video_date = now - Duration::days(100);

        let mismatch =
            TimelineMismatch::detect(Uuid::new_v4(), Uuid::new_v4(), old_video_date, now);

        assert!(mismatch.is_some());
        let m = mismatch.unwrap();
        assert_eq!(m.severity, MismatchSeverity::Major);
        assert_eq!(m.age_difference_days, 100);
    }

    #[test]
    fn test_no_mismatch_for_recent_video() {
        let now = Utc::now();
        let recent_video_date = now - Duration::days(2);

        let mismatch =
            TimelineMismatch::detect(Uuid::new_v4(), Uuid::new_v4(), recent_video_date, now);

        assert!(mismatch.is_none());
    }
}
