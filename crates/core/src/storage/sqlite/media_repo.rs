//! SQLite repository for media artifact storage.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::Row;
use uuid::Uuid;

use super::SqlitePool;
use crate::media::{
    MediaArtifact, MediaMetadata, MediaPlatform, MediaType, MismatchSeverity, TimelineMismatch,
};
use crate::storage::traits::MediaRepository;
use crate::CoreResult;

/// SQLite-backed media artifact repository.
#[derive(Clone)]
pub struct SqliteMediaRepository {
    pool: SqlitePool,
}

impl SqliteMediaRepository {
    /// Create a new repository with the given connection pool.
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    /// Save a media artifact.
    pub async fn insert(&self, artifact: &MediaArtifact) -> CoreResult<()> {
        let tags_json =
            serde_json::to_string(&artifact.metadata.tags).unwrap_or_else(|_| "[]".to_string());

        sqlx::query(
            r#"
            INSERT INTO media_artifacts (
                id, url, platform, media_type, upload_date,
                title, description, duration_secs, uploader, uploader_url,
                view_count, like_count, thumbnail_url, resolution,
                video_codec, audio_codec, format, tags,
                article_id, detected_at, raw_metadata
            )
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(id) DO UPDATE SET
                upload_date = excluded.upload_date,
                title = excluded.title,
                description = excluded.description,
                duration_secs = excluded.duration_secs,
                uploader = excluded.uploader,
                view_count = excluded.view_count,
                like_count = excluded.like_count,
                raw_metadata = excluded.raw_metadata
            "#,
        )
        .bind(artifact.id.to_string())
        .bind(artifact.url.as_str())
        .bind(format!("{:?}", artifact.platform).to_lowercase())
        .bind(format!("{:?}", artifact.media_type).to_lowercase())
        .bind(artifact.upload_date.map(|dt| dt.to_rfc3339()))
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
        .bind(artifact.article_id.map(|id| id.to_string()))
        .bind(artifact.detected_at.to_rfc3339())
        .bind(&artifact.raw_metadata)
        .execute(self.pool.pool())
        .await
        .map_err(|e| crate::CoreError::Storage(format!("Failed to save media artifact: {e}")))?;

        Ok(())
    }

    /// Get a media artifact by ID.
    pub async fn get_by_id(&self, id: Uuid) -> CoreResult<Option<MediaArtifact>> {
        let row = sqlx::query(
            r#"
            SELECT id, url, platform, media_type, upload_date,
                   title, description, duration_secs, uploader, uploader_url,
                   view_count, like_count, thumbnail_url, resolution,
                   video_codec, audio_codec, format, tags,
                   article_id, detected_at, raw_metadata
            FROM media_artifacts
            WHERE id = ?
            "#,
        )
        .bind(id.to_string())
        .fetch_optional(self.pool.pool())
        .await
        .map_err(|e| crate::CoreError::Storage(format!("Failed to fetch media artifact: {e}")))?;

        match row {
            Some(row) => Ok(Some(self.row_to_artifact(row)?)),
            None => Ok(None),
        }
    }

    /// Get a media artifact by URL.
    pub async fn get_by_url(&self, url: &str) -> CoreResult<Option<MediaArtifact>> {
        let row = sqlx::query(
            r#"
            SELECT id, url, platform, media_type, upload_date,
                   title, description, duration_secs, uploader, uploader_url,
                   view_count, like_count, thumbnail_url, resolution,
                   video_codec, audio_codec, format, tags,
                   article_id, detected_at, raw_metadata
            FROM media_artifacts
            WHERE url = ?
            "#,
        )
        .bind(url)
        .fetch_optional(self.pool.pool())
        .await
        .map_err(|e| {
            crate::CoreError::Storage(format!("Failed to fetch media artifact by URL: {e}"))
        })?;

        match row {
            Some(row) => Ok(Some(self.row_to_artifact(row)?)),
            None => Ok(None),
        }
    }

    /// Get all media artifacts for an article.
    pub async fn get_by_article(&self, article_id: Uuid) -> CoreResult<Vec<MediaArtifact>> {
        let rows = sqlx::query(
            r#"
            SELECT id, url, platform, media_type, upload_date,
                   title, description, duration_secs, uploader, uploader_url,
                   view_count, like_count, thumbnail_url, resolution,
                   video_codec, audio_codec, format, tags,
                   article_id, detected_at, raw_metadata
            FROM media_artifacts
            WHERE article_id = ?
            ORDER BY detected_at DESC
            "#,
        )
        .bind(article_id.to_string())
        .fetch_all(self.pool.pool())
        .await
        .map_err(|e| {
            crate::CoreError::Storage(format!("Failed to fetch article media artifacts: {e}"))
        })?;

        let artifacts = rows
            .into_iter()
            .filter_map(|row| self.row_to_artifact(row).ok())
            .collect();

        Ok(artifacts)
    }

    /// Get recent media artifacts across all articles.
    pub async fn get_recent(&self, limit: u32) -> CoreResult<Vec<MediaArtifact>> {
        let rows = sqlx::query(
            r#"
            SELECT id, url, platform, media_type, upload_date,
                   title, description, duration_secs, uploader, uploader_url,
                   view_count, like_count, thumbnail_url, resolution,
                   video_codec, audio_codec, format, tags,
                   article_id, detected_at, raw_metadata
            FROM media_artifacts
            ORDER BY detected_at DESC
            LIMIT ?
            "#,
        )
        .bind(limit)
        .fetch_all(self.pool.pool())
        .await
        .map_err(|e| crate::CoreError::Storage(format!("Failed to fetch recent media: {e}")))?;

        let artifacts = rows
            .into_iter()
            .filter_map(|row| self.row_to_artifact(row).ok())
            .collect();

        Ok(artifacts)
    }

    /// Save a timeline mismatch.
    pub async fn insert_mismatch(&self, mismatch: &TimelineMismatch) -> CoreResult<()> {
        let id = Uuid::new_v4();

        sqlx::query(
            r#"
            INSERT INTO timeline_mismatches (
                id, media_id, article_id, media_upload_date, article_publish_date,
                age_difference_days, severity, explanation
            )
            VALUES (?, ?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(id.to_string())
        .bind(mismatch.media_id.to_string())
        .bind(mismatch.article_id.to_string())
        .bind(mismatch.media_upload_date.to_rfc3339())
        .bind(mismatch.article_publish_date.to_rfc3339())
        .bind(mismatch.age_difference_days)
        .bind(format!("{:?}", mismatch.severity).to_lowercase())
        .bind(&mismatch.explanation)
        .execute(self.pool.pool())
        .await
        .map_err(|e| crate::CoreError::Storage(format!("Failed to save timeline mismatch: {e}")))?;

        Ok(())
    }

    /// Get timeline mismatches for an article.
    pub async fn get_mismatches_by_article(
        &self,
        article_id: Uuid,
    ) -> CoreResult<Vec<TimelineMismatch>> {
        let rows = sqlx::query(
            r#"
            SELECT media_id, article_id, media_upload_date, article_publish_date,
                   age_difference_days, severity, explanation
            FROM timeline_mismatches
            WHERE article_id = ?
            ORDER BY age_difference_days DESC
            "#,
        )
        .bind(article_id.to_string())
        .fetch_all(self.pool.pool())
        .await
        .map_err(|e| {
            crate::CoreError::Storage(format!("Failed to fetch article mismatches: {e}"))
        })?;

        let mismatches = rows
            .into_iter()
            .filter_map(|row| self.row_to_mismatch(row).ok())
            .collect();

        Ok(mismatches)
    }

    /// Get all critical/major mismatches (for alerts).
    pub async fn get_severe_mismatches(&self, limit: u32) -> CoreResult<Vec<TimelineMismatch>> {
        let rows = sqlx::query(
            r#"
            SELECT media_id, article_id, media_upload_date, article_publish_date,
                   age_difference_days, severity, explanation
            FROM timeline_mismatches
            WHERE severity IN ('critical', 'major')
            ORDER BY age_difference_days DESC
            LIMIT ?
            "#,
        )
        .bind(limit)
        .fetch_all(self.pool.pool())
        .await
        .map_err(|e| {
            crate::CoreError::Storage(format!("Failed to fetch severe mismatches: {e}"))
        })?;

        let mismatches = rows
            .into_iter()
            .filter_map(|row| self.row_to_mismatch(row).ok())
            .collect();

        Ok(mismatches)
    }

    /// Count media artifacts.
    pub async fn count(&self) -> CoreResult<i64> {
        let row = sqlx::query("SELECT COUNT(*) as count FROM media_artifacts")
            .fetch_one(self.pool.pool())
            .await
            .map_err(|e| crate::CoreError::Storage(format!("Failed to count media: {e}")))?;

        Ok(row.get::<i64, _>("count"))
    }

    /// Count timeline mismatches.
    pub async fn count_mismatches(&self) -> CoreResult<i64> {
        let row = sqlx::query("SELECT COUNT(*) as count FROM timeline_mismatches")
            .fetch_one(self.pool.pool())
            .await
            .map_err(|e| crate::CoreError::Storage(format!("Failed to count mismatches: {e}")))?;

        Ok(row.get::<i64, _>("count"))
    }

    /// Convert a database row to a MediaArtifact.
    fn row_to_artifact(&self, row: sqlx::sqlite::SqliteRow) -> CoreResult<MediaArtifact> {
        let id: String = row.get("id");
        let id = Uuid::parse_str(&id)
            .map_err(|e| crate::CoreError::Storage(format!("Invalid artifact ID: {e}")))?;

        let url: String = row.get("url");
        let url = url::Url::parse(&url)
            .map_err(|e| crate::CoreError::Storage(format!("Invalid artifact URL: {e}")))?;

        let platform: String = row.get("platform");
        let platform = parse_platform(&platform);

        let media_type: String = row.get("media_type");
        let media_type = parse_media_type(&media_type);

        let upload_date: Option<String> = row.get("upload_date");
        let upload_date = upload_date
            .and_then(|s| DateTime::parse_from_rfc3339(&s).ok())
            .map(|dt| dt.with_timezone(&Utc));

        let detected_at: String = row.get("detected_at");
        let detected_at = DateTime::parse_from_rfc3339(&detected_at)
            .map(|dt| dt.with_timezone(&Utc))
            .unwrap_or_else(|_| Utc::now());

        let article_id: Option<String> = row.get("article_id");
        let article_id = article_id.and_then(|s| Uuid::parse_str(&s).ok());

        let tags_json: String = row.get("tags");
        let tags: Vec<String> = serde_json::from_str(&tags_json).unwrap_or_default();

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
            id,
            user_id: None,
            url,
            platform,
            media_type,
            upload_date,
            metadata,
            article_id,
            detected_at,
            raw_metadata: row.get("raw_metadata"),
        })
    }

    /// Convert a database row to a TimelineMismatch.
    fn row_to_mismatch(&self, row: sqlx::sqlite::SqliteRow) -> CoreResult<TimelineMismatch> {
        let media_id: String = row.get("media_id");
        let media_id = Uuid::parse_str(&media_id)
            .map_err(|e| crate::CoreError::Storage(format!("Invalid media ID: {e}")))?;

        let article_id: String = row.get("article_id");
        let article_id = Uuid::parse_str(&article_id)
            .map_err(|e| crate::CoreError::Storage(format!("Invalid article ID: {e}")))?;

        let media_upload_date: String = row.get("media_upload_date");
        let media_upload_date = DateTime::parse_from_rfc3339(&media_upload_date)
            .map(|dt| dt.with_timezone(&Utc))
            .map_err(|e| crate::CoreError::Storage(format!("Invalid media upload date: {e}")))?;

        let article_publish_date: String = row.get("article_publish_date");
        let article_publish_date = DateTime::parse_from_rfc3339(&article_publish_date)
            .map(|dt| dt.with_timezone(&Utc))
            .map_err(|e| crate::CoreError::Storage(format!("Invalid article publish date: {e}")))?;

        let severity: String = row.get("severity");
        let severity = parse_severity(&severity);

        Ok(TimelineMismatch {
            media_id,
            article_id,
            media_upload_date,
            article_publish_date,
            age_difference_days: row.get("age_difference_days"),
            severity,
            explanation: row.get("explanation"),
        })
    }
}

#[async_trait]
impl MediaRepository for SqliteMediaRepository {
    async fn save(&self, artifact: &MediaArtifact) -> CoreResult<()> {
        self.insert(artifact).await
    }

    async fn find_by_id(&self, id: Uuid) -> CoreResult<Option<MediaArtifact>> {
        self.get_by_id(id).await
    }

    async fn find_by_url(&self, url: &str) -> CoreResult<Option<MediaArtifact>> {
        self.get_by_url(url).await
    }

    async fn find_by_article(&self, article_id: Uuid) -> CoreResult<Vec<MediaArtifact>> {
        self.get_by_article(article_id).await
    }

    async fn save_mismatch(&self, mismatch: &TimelineMismatch) -> CoreResult<()> {
        self.insert_mismatch(mismatch).await
    }

    async fn find_mismatches_by_article(
        &self,
        article_id: Uuid,
    ) -> CoreResult<Vec<TimelineMismatch>> {
        self.get_mismatches_by_article(article_id).await
    }
}

/// Parse platform string to enum.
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

/// Parse media type string to enum.
fn parse_media_type(s: &str) -> MediaType {
    match s.to_lowercase().as_str() {
        "video" => MediaType::Video,
        "audio" => MediaType::Audio,
        "image" => MediaType::Image,
        _ => MediaType::Unknown,
    }
}

/// Parse severity string to enum.
fn parse_severity(s: &str) -> MismatchSeverity {
    match s.to_lowercase().as_str() {
        "minor" => MismatchSeverity::Minor,
        "moderate" => MismatchSeverity::Moderate,
        "major" => MismatchSeverity::Major,
        "critical" => MismatchSeverity::Critical,
        _ => MismatchSeverity::Minor,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;

    #[tokio::test]
    async fn test_media_artifact_crud() {
        let pool = SqlitePool::in_memory().await.unwrap();
        let repo = SqliteMediaRepository::new(pool);

        // Create
        let url = url::Url::parse("https://www.youtube.com/watch?v=test123").unwrap();
        let mut artifact = MediaArtifact::new(url.clone(), MediaPlatform::YouTube);
        artifact.metadata.title = Some("Test Video".to_string());
        artifact.metadata.duration_secs = Some(120.5);
        artifact.upload_date = Some(Utc::now() - Duration::days(30));

        repo.insert(&artifact).await.unwrap();

        // Read by ID
        let fetched = repo.find_by_id(artifact.id).await.unwrap();
        assert!(fetched.is_some());
        let fetched = fetched.unwrap();
        assert_eq!(fetched.metadata.title, Some("Test Video".to_string()));
        assert_eq!(fetched.platform, MediaPlatform::YouTube);

        // Read by URL
        let by_url = repo.find_by_url(url.as_str()).await.unwrap();
        assert!(by_url.is_some());

        // Count
        let count = repo.count().await.unwrap();
        assert_eq!(count, 1);
    }

    #[tokio::test]
    async fn test_timeline_mismatch_storage() {
        use crate::storage::sqlite::SqliteArticleRepository;
        use crate::storage::traits::ArticleRepository;
        use crate::storage::types::Article;

        let pool = SqlitePool::in_memory().await.unwrap();
        let article_repo = SqliteArticleRepository::new(pool.clone());
        let repo = SqliteMediaRepository::new(pool);

        // Create an article first (needed for foreign key)
        let article_url = url::Url::parse("https://example.com/article").unwrap();
        let article = Article::new(article_url, "Test Article", "Article content");
        article_repo.save(&article).await.unwrap();

        // Create a media artifact linked to the article
        let url = url::Url::parse("https://www.youtube.com/watch?v=old123").unwrap();
        let mut artifact = MediaArtifact::new(url, MediaPlatform::YouTube);
        let old_date = Utc::now() - Duration::days(200);
        artifact.upload_date = Some(old_date);
        artifact.article_id = Some(article.id);

        repo.insert(&artifact).await.unwrap();

        // Create a mismatch
        let mismatch =
            TimelineMismatch::detect(artifact.id, article.id, old_date, Utc::now()).unwrap();

        repo.insert_mismatch(&mismatch).await.unwrap();

        // Read mismatches
        let mismatches = repo.find_mismatches_by_article(article.id).await.unwrap();
        assert_eq!(mismatches.len(), 1);
        assert_eq!(mismatches[0].severity, MismatchSeverity::Major);

        // Count
        let count = repo.count_mismatches().await.unwrap();
        assert_eq!(count, 1);
    }
}
