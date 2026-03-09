//! PostgreSQL implementation of the MediaRepository trait.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::Row;
use uuid::Uuid;

use crate::media::{
    MediaArtifact, MediaMetadata, MediaPlatform, MediaType, MismatchSeverity, TimelineMismatch,
};
use crate::storage::traits::MediaRepository;
use crate::CoreResult;

use super::connection::PgPool;

/// PostgreSQL-backed media artifact repository.
pub struct PgMediaRepository {
    pool: PgPool,
}

impl PgMediaRepository {
    /// Create a new PostgreSQL media repository.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl MediaRepository for PgMediaRepository {
    async fn save(&self, artifact: &MediaArtifact) -> CoreResult<()> {
        let tags_json = serde_json::to_value(&artifact.metadata.tags)
            .map_err(|e| crate::CoreError::Storage(format!("Failed to serialize media tags: {e}")))?;

        let platform_str = format!("{:?}", artifact.platform).to_lowercase();
        let media_type_str = format!("{:?}", artifact.media_type).to_lowercase();

        sqlx::query(
            r#"
            INSERT INTO media_artifacts (
                id, user_id, url, platform, media_type, upload_date,
                title, description, duration_secs, uploader, uploader_url,
                view_count, like_count, thumbnail_url, resolution,
                video_codec, audio_codec, format, tags,
                article_id, detected_at, raw_metadata
            ) VALUES (
                $1, $2, $3, $4, $5, $6,
                $7, $8, $9, $10, $11,
                $12, $13, $14, $15,
                $16, $17, $18, $19,
                $20, $21, $22
            )
            ON CONFLICT (id) DO UPDATE SET
                upload_date   = EXCLUDED.upload_date,
                title         = EXCLUDED.title,
                description   = EXCLUDED.description,
                duration_secs = EXCLUDED.duration_secs,
                uploader      = EXCLUDED.uploader,
                view_count    = EXCLUDED.view_count,
                like_count    = EXCLUDED.like_count,
                raw_metadata  = EXCLUDED.raw_metadata
            "#,
        )
        .bind(artifact.id)
        .bind(artifact.user_id)
        .bind(artifact.url.as_str())
        .bind(&platform_str)
        .bind(&media_type_str)
        .bind(artifact.upload_date)
        .bind(&artifact.metadata.title)
        .bind(&artifact.metadata.description)
        .bind(artifact.metadata.duration_secs)
        .bind(&artifact.metadata.uploader)
        .bind(&artifact.metadata.uploader_url)
        .bind(artifact.metadata.view_count.map(|v| v as i64))
        .bind(artifact.metadata.like_count.map(|v| v as i64))
        .bind(&artifact.metadata.thumbnail_url)
        .bind(&artifact.metadata.resolution)
        .bind(&artifact.metadata.video_codec)
        .bind(&artifact.metadata.audio_codec)
        .bind(&artifact.metadata.format)
        .bind(&tags_json)
        .bind(artifact.article_id)
        .bind(artifact.detected_at)
        .bind(&artifact.raw_metadata)
        .execute(self.pool.pool())
        .await
        .map_err(|e| crate::CoreError::Storage(format!("Failed to save media artifact: {e}")))?;

        Ok(())
    }

    async fn find_by_id(&self, id: Uuid) -> CoreResult<Option<MediaArtifact>> {
        let row = sqlx::query(
            r#"
            SELECT id, user_id, url, platform, media_type, upload_date,
                   title, description, duration_secs, uploader, uploader_url,
                   view_count, like_count, thumbnail_url, resolution,
                   video_codec, audio_codec, format, tags,
                   article_id, detected_at, raw_metadata
            FROM media_artifacts
            WHERE id = $1
            "#,
        )
        .bind(id)
        .fetch_optional(self.pool.pool())
        .await
        .map_err(|e| crate::CoreError::Storage(format!("Failed to find media artifact: {e}")))?;

        match row {
            Some(row) => Ok(Some(row_to_artifact(&row)?)),
            None => Ok(None),
        }
    }

    async fn find_by_url(&self, url: &str) -> CoreResult<Option<MediaArtifact>> {
        let row = sqlx::query(
            r#"
            SELECT id, user_id, url, platform, media_type, upload_date,
                   title, description, duration_secs, uploader, uploader_url,
                   view_count, like_count, thumbnail_url, resolution,
                   video_codec, audio_codec, format, tags,
                   article_id, detected_at, raw_metadata
            FROM media_artifacts
            WHERE url = $1
            "#,
        )
        .bind(url)
        .fetch_optional(self.pool.pool())
        .await
        .map_err(|e| {
            crate::CoreError::Storage(format!("Failed to find media artifact by URL: {e}"))
        })?;

        match row {
            Some(row) => Ok(Some(row_to_artifact(&row)?)),
            None => Ok(None),
        }
    }

    async fn find_by_article(&self, article_id: Uuid) -> CoreResult<Vec<MediaArtifact>> {
        let rows = sqlx::query(
            r#"
            SELECT id, user_id, url, platform, media_type, upload_date,
                   title, description, duration_secs, uploader, uploader_url,
                   view_count, like_count, thumbnail_url, resolution,
                   video_codec, audio_codec, format, tags,
                   article_id, detected_at, raw_metadata
            FROM media_artifacts
            WHERE article_id = $1
            ORDER BY detected_at DESC
            "#,
        )
        .bind(article_id)
        .fetch_all(self.pool.pool())
        .await
        .map_err(|e| {
            crate::CoreError::Storage(format!("Failed to find media artifacts by article: {e}"))
        })?;

        rows.iter()
            .map(row_to_artifact)
            .collect()
    }

    async fn save_mismatch(&self, mismatch: &TimelineMismatch) -> CoreResult<()> {
        let severity_str = format!("{:?}", mismatch.severity).to_lowercase();
        let id = Uuid::new_v4();

        sqlx::query(
            r#"
            INSERT INTO timeline_mismatches (
                id, media_id, article_id, media_upload_date, article_publish_date,
                age_difference_days, severity, explanation
            ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            "#,
        )
        .bind(id)
        .bind(mismatch.media_id)
        .bind(mismatch.article_id)
        .bind(mismatch.media_upload_date)
        .bind(mismatch.article_publish_date)
        .bind(mismatch.age_difference_days)
        .bind(&severity_str)
        .bind(&mismatch.explanation)
        .execute(self.pool.pool())
        .await
        .map_err(|e| crate::CoreError::Storage(format!("Failed to save timeline mismatch: {e}")))?;

        Ok(())
    }

    async fn find_mismatches_by_article(
        &self,
        article_id: Uuid,
    ) -> CoreResult<Vec<TimelineMismatch>> {
        let rows = sqlx::query(
            r#"
            SELECT media_id, article_id, media_upload_date, article_publish_date,
                   age_difference_days, severity, explanation
            FROM timeline_mismatches
            WHERE article_id = $1
            ORDER BY age_difference_days DESC
            "#,
        )
        .bind(article_id)
        .fetch_all(self.pool.pool())
        .await
        .map_err(|e| {
            crate::CoreError::Storage(format!("Failed to find timeline mismatches: {e}"))
        })?;

        rows.iter()
            .map(row_to_mismatch)
            .collect()
    }
}

/// Convert a PostgreSQL row to a MediaArtifact.
fn row_to_artifact(row: &sqlx::postgres::PgRow) -> CoreResult<MediaArtifact> {
    let url_str: String = row.get("url");
    let url = url::Url::parse(&url_str)
        .map_err(|e| crate::CoreError::Storage(format!("Invalid media artifact URL: {e}")))?;

    let platform_str: String = row.get("platform");
    let platform = parse_platform(&platform_str);

    let media_type_str: String = row.get("media_type");
    let media_type = parse_media_type(&media_type_str);

    let tags_json: serde_json::Value = row.get("tags");
    let tags: Vec<String> = serde_json::from_value(tags_json).unwrap_or_default();

    let metadata = MediaMetadata {
        title: row.get("title"),
        description: row.get("description"),
        duration_secs: row.get("duration_secs"),
        uploader: row.get("uploader"),
        uploader_url: row.get("uploader_url"),
        view_count: row.get::<Option<i64>, _>("view_count").map(|v| v as u64),
        like_count: row.get::<Option<i64>, _>("like_count").map(|v| v as u64),
        thumbnail_url: row.get("thumbnail_url"),
        resolution: row.get("resolution"),
        video_codec: row.get("video_codec"),
        audio_codec: row.get("audio_codec"),
        format: row.get("format"),
        tags,
    };

    Ok(MediaArtifact {
        id: row.get("id"),
        user_id: row.get("user_id"),
        url,
        platform,
        media_type,
        upload_date: row.get::<Option<DateTime<Utc>>, _>("upload_date"),
        metadata,
        article_id: row.get::<Option<Uuid>, _>("article_id"),
        detected_at: row.get("detected_at"),
        raw_metadata: row.get("raw_metadata"),
    })
}

/// Convert a PostgreSQL row to a TimelineMismatch.
fn row_to_mismatch(row: &sqlx::postgres::PgRow) -> CoreResult<TimelineMismatch> {
    let severity_str: String = row.get("severity");
    let severity = parse_severity(&severity_str);

    Ok(TimelineMismatch {
        media_id: row.get("media_id"),
        article_id: row.get("article_id"),
        media_upload_date: row.get("media_upload_date"),
        article_publish_date: row.get("article_publish_date"),
        age_difference_days: row.get("age_difference_days"),
        severity,
        explanation: row.get("explanation"),
    })
}

/// Parse a platform string into a MediaPlatform enum.
fn parse_platform(s: &str) -> MediaPlatform {
    match s.to_lowercase().as_str() {
        "youtube" => MediaPlatform::YouTube,
        "twitter" => MediaPlatform::Twitter,
        "tiktok" => MediaPlatform::TikTok,
        "instagram" => MediaPlatform::Instagram,
        "facebook" => MediaPlatform::Facebook,
        "vimeo" => MediaPlatform::Vimeo,
        "reddit" => MediaPlatform::Reddit,
        "rumble" => MediaPlatform::Rumble,
        "direct" => MediaPlatform::Direct,
        _ => MediaPlatform::Unknown,
    }
}

/// Parse a media type string into a MediaType enum.
fn parse_media_type(s: &str) -> MediaType {
    match s.to_lowercase().as_str() {
        "video" => MediaType::Video,
        "audio" => MediaType::Audio,
        "image" => MediaType::Image,
        _ => MediaType::Unknown,
    }
}

/// Parse a severity string into a MismatchSeverity enum.
fn parse_severity(s: &str) -> MismatchSeverity {
    match s.to_lowercase().as_str() {
        "minor" => MismatchSeverity::Minor,
        "moderate" => MismatchSeverity::Moderate,
        "major" => MismatchSeverity::Major,
        "critical" => MismatchSeverity::Critical,
        _ => MismatchSeverity::Minor,
    }
}
