//! # Media Module
//!
//! Video/image forensics for detecting timeline mismatches and media provenance.
//!
//! ## Overview
//!
//! This module provides tools to:
//! - Detect video URLs embedded in articles (YouTube, Twitter, TikTok, etc.)
//! - Extract metadata from videos (upload date, duration, uploader, etc.)
//! - Detect timeline mismatches (e.g., old footage presented as "breaking news")
//!
//! ## Architecture
//!
//! ```text
//! ┌─────────────────────────────────────────────────────────┐
//! │                     Article HTML                         │
//! └─────────────────────────┬───────────────────────────────┘
//!                           │
//!                           ▼
//! ┌─────────────────────────────────────────────────────────┐
//! │                   UrlResolver                            │
//! │  - Detects video URLs (iframes, embeds, links)          │
//! │  - Identifies platform (YouTube, Twitter, etc.)          │
//! │  - Extracts video IDs                                    │
//! └─────────────────────────┬───────────────────────────────┘
//!                           │
//!                           ▼
//! ┌─────────────────────────────────────────────────────────┐
//! │                  MediaExtractor                          │
//! │  - Uses yt-dlp for platform videos                       │
//! │  - Uses ffprobe for direct video URLs                    │
//! │  - Extracts: upload_date, duration, uploader, etc.       │
//! └─────────────────────────┬───────────────────────────────┘
//!                           │
//!                           ▼
//! ┌─────────────────────────────────────────────────────────┐
//! │                TimelineMismatch                          │
//! │  - Compares video upload date vs article publish date    │
//! │  - Flags old footage presented as recent                 │
//! └─────────────────────────────────────────────────────────┘
//! ```
//!
//! ## Example
//!
//! ```rust,ignore
//! use veracity_core::media::{MediaExtractor, UrlResolver, TimelineMismatch};
//! use url::Url;
//!
//! // Detect video URLs in HTML
//! let html = r#"<iframe src="https://www.youtube.com/embed/dQw4w9WgXcQ"></iframe>"#;
//! let base_url = Url::parse("https://example.com/article").unwrap();
//! let video_urls = extract_media_urls_from_html(html, &base_url);
//!
//! // Extract metadata
//! let extractor = MediaExtractor::new();
//! let artifact = extractor.extract(&video_urls[0]).await?;
//!
//! // Check for timeline mismatch
//! if let Some(mismatch) = TimelineMismatch::detect(
//!     artifact.id,
//!     article_id,
//!     artifact.upload_date.unwrap(),
//!     article_publish_date,
//! ) {
//!     println!("Warning: {}", mismatch.explanation);
//! }
//! ```
//!
//! ## Requirements
//!
//! - `yt-dlp` must be installed for platform video metadata extraction
//! - `ffprobe` (from ffmpeg) is optional, used for direct video URLs

mod extractor;
mod types;
mod url_resolver;

pub use extractor::MediaExtractor;
pub use types::{
    MediaArtifact, MediaMetadata, MediaPlatform, MediaType, MismatchSeverity, TimelineMismatch,
};
pub use url_resolver::{extract_media_urls_from_html, ResolvedMedia, UrlResolver};
