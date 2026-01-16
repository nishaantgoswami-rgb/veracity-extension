//! URL resolver for detecting video/media URLs and their platforms.

use url::Url;

use super::types::{MediaPlatform, MediaType};

/// Result of resolving a media URL.
#[derive(Debug, Clone)]
pub struct ResolvedMedia {
    /// The original URL
    pub url: Url,
    /// Detected platform
    pub platform: MediaPlatform,
    /// Detected media type
    pub media_type: MediaType,
    /// Platform-specific video ID (if extractable)
    pub video_id: Option<String>,
}

/// Resolves URLs to determine their media platform and type.
pub struct UrlResolver;

impl UrlResolver {
    /// Check if a URL points to media content.
    pub fn is_media_url(url: &Url) -> bool {
        Self::resolve(url).is_some()
    }

    /// Resolve a URL to determine its platform and extract video ID.
    pub fn resolve(url: &Url) -> Option<ResolvedMedia> {
        let host = url.host_str()?;

        // YouTube
        if Self::is_youtube(host) {
            return Self::resolve_youtube(url);
        }

        // Twitter/X
        if Self::is_twitter(host) {
            return Self::resolve_twitter(url);
        }

        // TikTok
        if Self::is_tiktok(host) {
            return Self::resolve_tiktok(url);
        }

        // Instagram
        if Self::is_instagram(host) {
            return Self::resolve_instagram(url);
        }

        // Facebook
        if Self::is_facebook(host) {
            return Self::resolve_facebook(url);
        }

        // Vimeo
        if Self::is_vimeo(host) {
            return Self::resolve_vimeo(url);
        }

        // Reddit
        if Self::is_reddit(host) {
            return Self::resolve_reddit(url);
        }

        // Rumble
        if Self::is_rumble(host) {
            return Self::resolve_rumble(url);
        }

        // Direct video URLs
        if Self::is_direct_video(url) {
            return Some(ResolvedMedia {
                url: url.clone(),
                platform: MediaPlatform::Direct,
                media_type: MediaType::Video,
                video_id: None,
            });
        }

        None
    }

    // Platform detection helpers

    fn is_youtube(host: &str) -> bool {
        host == "youtube.com"
            || host == "www.youtube.com"
            || host == "m.youtube.com"
            || host == "youtu.be"
            || host == "youtube-nocookie.com"
            || host == "www.youtube-nocookie.com"
    }

    fn is_twitter(host: &str) -> bool {
        host == "twitter.com"
            || host == "www.twitter.com"
            || host == "x.com"
            || host == "www.x.com"
            || host == "mobile.twitter.com"
            || host == "mobile.x.com"
    }

    fn is_tiktok(host: &str) -> bool {
        host == "tiktok.com"
            || host == "www.tiktok.com"
            || host == "vm.tiktok.com"
            || host == "m.tiktok.com"
    }

    fn is_instagram(host: &str) -> bool {
        host == "instagram.com" || host == "www.instagram.com" || host == "instagr.am"
    }

    fn is_facebook(host: &str) -> bool {
        host == "facebook.com"
            || host == "www.facebook.com"
            || host == "m.facebook.com"
            || host == "fb.watch"
            || host == "fb.com"
    }

    fn is_vimeo(host: &str) -> bool {
        host == "vimeo.com" || host == "www.vimeo.com" || host == "player.vimeo.com"
    }

    fn is_reddit(host: &str) -> bool {
        host == "reddit.com"
            || host == "www.reddit.com"
            || host == "old.reddit.com"
            || host == "v.redd.it"
    }

    fn is_rumble(host: &str) -> bool {
        host == "rumble.com" || host == "www.rumble.com"
    }

    fn is_direct_video(url: &Url) -> bool {
        let path = url.path().to_lowercase();
        path.ends_with(".mp4")
            || path.ends_with(".webm")
            || path.ends_with(".mov")
            || path.ends_with(".avi")
            || path.ends_with(".mkv")
            || path.ends_with(".m3u8")
            || path.ends_with(".m4v")
    }

    // Platform-specific resolvers

    fn resolve_youtube(url: &Url) -> Option<ResolvedMedia> {
        let video_id = Self::extract_youtube_id(url);

        Some(ResolvedMedia {
            url: url.clone(),
            platform: MediaPlatform::YouTube,
            media_type: MediaType::Video,
            video_id,
        })
    }

    fn extract_youtube_id(url: &Url) -> Option<String> {
        let host = url.host_str()?;

        // youtu.be/VIDEO_ID format
        if host == "youtu.be" {
            let path = url.path();
            if path.len() > 1 {
                return Some(path[1..].split('?').next()?.to_string());
            }
        }

        // youtube.com/watch?v=VIDEO_ID format
        if let Some(v) = url.query_pairs().find(|(k, _)| k == "v") {
            return Some(v.1.to_string());
        }

        // youtube.com/embed/VIDEO_ID format
        // youtube.com/v/VIDEO_ID format
        // youtube.com/shorts/VIDEO_ID format
        let path = url.path();
        for prefix in &["/embed/", "/v/", "/shorts/", "/live/"] {
            if let Some(stripped) = path.strip_prefix(prefix) {
                let id = stripped.split('/').next()?;
                let id = id.split('?').next()?;
                if !id.is_empty() {
                    return Some(id.to_string());
                }
            }
        }

        None
    }

    fn resolve_twitter(url: &Url) -> Option<ResolvedMedia> {
        let path = url.path();

        // Check if it's a status/tweet URL with video
        // Format: /username/status/tweet_id
        if path.contains("/status/") {
            let parts: Vec<&str> = path.split('/').collect();
            if let Some(idx) = parts.iter().position(|&p| p == "status") {
                if let Some(tweet_id) = parts.get(idx + 1) {
                    return Some(ResolvedMedia {
                        url: url.clone(),
                        platform: MediaPlatform::Twitter,
                        media_type: MediaType::Video,
                        video_id: Some(tweet_id.to_string()),
                    });
                }
            }
        }

        // Generic Twitter URL (might be video)
        Some(ResolvedMedia {
            url: url.clone(),
            platform: MediaPlatform::Twitter,
            media_type: MediaType::Unknown,
            video_id: None,
        })
    }

    fn resolve_tiktok(url: &Url) -> Option<ResolvedMedia> {
        let path = url.path();

        // Format: /@username/video/VIDEO_ID
        if path.contains("/video/") {
            let parts: Vec<&str> = path.split('/').collect();
            if let Some(idx) = parts.iter().position(|&p| p == "video") {
                if let Some(video_id) = parts.get(idx + 1) {
                    return Some(ResolvedMedia {
                        url: url.clone(),
                        platform: MediaPlatform::TikTok,
                        media_type: MediaType::Video,
                        video_id: Some(video_id.to_string()),
                    });
                }
            }
        }

        // Short URL format (vm.tiktok.com)
        Some(ResolvedMedia {
            url: url.clone(),
            platform: MediaPlatform::TikTok,
            media_type: MediaType::Video,
            video_id: None,
        })
    }

    fn resolve_instagram(url: &Url) -> Option<ResolvedMedia> {
        let path = url.path();

        // Reel: /reel/CODE/
        // Post with video: /p/CODE/
        // TV: /tv/CODE/
        for prefix in &["/reel/", "/p/", "/tv/"] {
            if let Some(stripped) = path.strip_prefix(prefix) {
                let code = stripped.trim_end_matches('/');
                let code = code.split('/').next()?;
                if !code.is_empty() {
                    return Some(ResolvedMedia {
                        url: url.clone(),
                        platform: MediaPlatform::Instagram,
                        media_type: MediaType::Video,
                        video_id: Some(code.to_string()),
                    });
                }
            }
        }

        None
    }

    fn resolve_facebook(url: &Url) -> Option<ResolvedMedia> {
        let path = url.path();
        let host = url.host_str()?;

        // fb.watch short URLs
        if host == "fb.watch" {
            let code = path.trim_start_matches('/').trim_end_matches('/');
            if !code.is_empty() {
                return Some(ResolvedMedia {
                    url: url.clone(),
                    platform: MediaPlatform::Facebook,
                    media_type: MediaType::Video,
                    video_id: Some(code.to_string()),
                });
            }
        }

        // /watch/?v=VIDEO_ID
        if path.starts_with("/watch") {
            if let Some(v) = url.query_pairs().find(|(k, _)| k == "v") {
                return Some(ResolvedMedia {
                    url: url.clone(),
                    platform: MediaPlatform::Facebook,
                    media_type: MediaType::Video,
                    video_id: Some(v.1.to_string()),
                });
            }
        }

        // /videos/VIDEO_ID
        if path.contains("/videos/") {
            let parts: Vec<&str> = path.split('/').collect();
            if let Some(idx) = parts.iter().position(|&p| p == "videos") {
                if let Some(video_id) = parts.get(idx + 1) {
                    let video_id = video_id.trim_end_matches('/');
                    if !video_id.is_empty() {
                        return Some(ResolvedMedia {
                            url: url.clone(),
                            platform: MediaPlatform::Facebook,
                            media_type: MediaType::Video,
                            video_id: Some(video_id.to_string()),
                        });
                    }
                }
            }
        }

        // /reel/REEL_ID
        if path.contains("/reel/") {
            let parts: Vec<&str> = path.split('/').collect();
            if let Some(idx) = parts.iter().position(|&p| p == "reel") {
                if let Some(reel_id) = parts.get(idx + 1) {
                    return Some(ResolvedMedia {
                        url: url.clone(),
                        platform: MediaPlatform::Facebook,
                        media_type: MediaType::Video,
                        video_id: Some(reel_id.to_string()),
                    });
                }
            }
        }

        None
    }

    fn resolve_vimeo(url: &Url) -> Option<ResolvedMedia> {
        let path = url.path();

        // Format: /VIDEO_ID or /channels/CHANNEL/VIDEO_ID
        let segments: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();

        // Try to find a numeric video ID
        for segment in segments.iter().rev() {
            if segment.chars().all(|c| c.is_ascii_digit()) {
                return Some(ResolvedMedia {
                    url: url.clone(),
                    platform: MediaPlatform::Vimeo,
                    media_type: MediaType::Video,
                    video_id: Some(segment.to_string()),
                });
            }
        }

        None
    }

    fn resolve_reddit(url: &Url) -> Option<ResolvedMedia> {
        let host = url.host_str()?;
        let path = url.path();

        // v.redd.it direct video
        if host == "v.redd.it" {
            let video_id = path.trim_start_matches('/').split('/').next()?;
            return Some(ResolvedMedia {
                url: url.clone(),
                platform: MediaPlatform::Reddit,
                media_type: MediaType::Video,
                video_id: Some(video_id.to_string()),
            });
        }

        // /r/subreddit/comments/POST_ID/...
        if path.contains("/comments/") {
            let parts: Vec<&str> = path.split('/').collect();
            if let Some(idx) = parts.iter().position(|&p| p == "comments") {
                if let Some(post_id) = parts.get(idx + 1) {
                    return Some(ResolvedMedia {
                        url: url.clone(),
                        platform: MediaPlatform::Reddit,
                        media_type: MediaType::Unknown, // Could be video or image
                        video_id: Some(post_id.to_string()),
                    });
                }
            }
        }

        None
    }

    fn resolve_rumble(url: &Url) -> Option<ResolvedMedia> {
        let path = url.path();

        // Format: /VIDEO_SLUG-VIDEO_ID.html
        if path.ends_with(".html") {
            let slug = path.trim_start_matches('/').trim_end_matches(".html");
            if !slug.is_empty() {
                return Some(ResolvedMedia {
                    url: url.clone(),
                    platform: MediaPlatform::Rumble,
                    media_type: MediaType::Video,
                    video_id: Some(slug.to_string()),
                });
            }
        }

        // /embed/VIDEO_ID
        if path.starts_with("/embed/") {
            let id = path.trim_start_matches("/embed/").split('/').next()?;
            if !id.is_empty() {
                return Some(ResolvedMedia {
                    url: url.clone(),
                    platform: MediaPlatform::Rumble,
                    media_type: MediaType::Video,
                    video_id: Some(id.to_string()),
                });
            }
        }

        None
    }
}

/// Extract all media URLs from HTML content.
pub fn extract_media_urls_from_html(html: &str, base_url: &Url) -> Vec<Url> {
    use scraper::{Html, Selector};

    let document = Html::parse_document(html);
    let mut urls = Vec::new();

    // iframe src (embeds)
    if let Ok(selector) = Selector::parse("iframe[src]") {
        for element in document.select(&selector) {
            if let Some(src) = element.value().attr("src") {
                if let Ok(url) = base_url.join(src) {
                    if UrlResolver::is_media_url(&url) {
                        urls.push(url);
                    }
                }
            }
        }
    }

    // video src
    if let Ok(selector) = Selector::parse("video[src], video source[src]") {
        for element in document.select(&selector) {
            if let Some(src) = element.value().attr("src") {
                if let Ok(url) = base_url.join(src) {
                    urls.push(url);
                }
            }
        }
    }

    // Links to video platforms
    if let Ok(selector) = Selector::parse("a[href]") {
        for element in document.select(&selector) {
            if let Some(href) = element.value().attr("href") {
                if let Ok(url) = base_url.join(href) {
                    if UrlResolver::is_media_url(&url) {
                        urls.push(url);
                    }
                }
            }
        }
    }

    // Twitter/X embeds (data attributes)
    if let Ok(selector) = Selector::parse("[data-tweet-id], .twitter-tweet") {
        for element in document.select(&selector) {
            if let Some(tweet_id) = element.value().attr("data-tweet-id") {
                if let Ok(url) = Url::parse(&format!("https://twitter.com/i/status/{}", tweet_id)) {
                    urls.push(url);
                }
            }
        }
    }

    // Deduplicate
    urls.sort_by(|a, b| a.as_str().cmp(b.as_str()));
    urls.dedup();

    urls
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_youtube_standard_url() {
        let url = Url::parse("https://www.youtube.com/watch?v=dQw4w9WgXcQ").unwrap();
        let resolved = UrlResolver::resolve(&url).unwrap();

        assert_eq!(resolved.platform, MediaPlatform::YouTube);
        assert_eq!(resolved.video_id, Some("dQw4w9WgXcQ".to_string()));
    }

    #[test]
    fn test_youtube_short_url() {
        let url = Url::parse("https://youtu.be/dQw4w9WgXcQ").unwrap();
        let resolved = UrlResolver::resolve(&url).unwrap();

        assert_eq!(resolved.platform, MediaPlatform::YouTube);
        assert_eq!(resolved.video_id, Some("dQw4w9WgXcQ".to_string()));
    }

    #[test]
    fn test_youtube_embed_url() {
        let url = Url::parse("https://www.youtube.com/embed/dQw4w9WgXcQ").unwrap();
        let resolved = UrlResolver::resolve(&url).unwrap();

        assert_eq!(resolved.platform, MediaPlatform::YouTube);
        assert_eq!(resolved.video_id, Some("dQw4w9WgXcQ".to_string()));
    }

    #[test]
    fn test_youtube_shorts_url() {
        let url = Url::parse("https://www.youtube.com/shorts/abc123").unwrap();
        let resolved = UrlResolver::resolve(&url).unwrap();

        assert_eq!(resolved.platform, MediaPlatform::YouTube);
        assert_eq!(resolved.video_id, Some("abc123".to_string()));
    }

    #[test]
    fn test_twitter_status_url() {
        let url = Url::parse("https://twitter.com/user/status/1234567890").unwrap();
        let resolved = UrlResolver::resolve(&url).unwrap();

        assert_eq!(resolved.platform, MediaPlatform::Twitter);
        assert_eq!(resolved.video_id, Some("1234567890".to_string()));
    }

    #[test]
    fn test_x_com_url() {
        let url = Url::parse("https://x.com/user/status/1234567890").unwrap();
        let resolved = UrlResolver::resolve(&url).unwrap();

        assert_eq!(resolved.platform, MediaPlatform::Twitter);
        assert_eq!(resolved.video_id, Some("1234567890".to_string()));
    }

    #[test]
    fn test_tiktok_video_url() {
        let url = Url::parse("https://www.tiktok.com/@user/video/1234567890").unwrap();
        let resolved = UrlResolver::resolve(&url).unwrap();

        assert_eq!(resolved.platform, MediaPlatform::TikTok);
        assert_eq!(resolved.video_id, Some("1234567890".to_string()));
    }

    #[test]
    fn test_instagram_reel_url() {
        let url = Url::parse("https://www.instagram.com/reel/ABC123/").unwrap();
        let resolved = UrlResolver::resolve(&url).unwrap();

        assert_eq!(resolved.platform, MediaPlatform::Instagram);
        assert_eq!(resolved.video_id, Some("ABC123".to_string()));
    }

    #[test]
    fn test_vimeo_url() {
        let url = Url::parse("https://vimeo.com/123456789").unwrap();
        let resolved = UrlResolver::resolve(&url).unwrap();

        assert_eq!(resolved.platform, MediaPlatform::Vimeo);
        assert_eq!(resolved.video_id, Some("123456789".to_string()));
    }

    #[test]
    fn test_direct_mp4_url() {
        let url = Url::parse("https://example.com/video.mp4").unwrap();
        let resolved = UrlResolver::resolve(&url).unwrap();

        assert_eq!(resolved.platform, MediaPlatform::Direct);
        assert_eq!(resolved.media_type, MediaType::Video);
    }

    #[test]
    fn test_non_media_url() {
        let url = Url::parse("https://example.com/article").unwrap();
        let resolved = UrlResolver::resolve(&url);

        assert!(resolved.is_none());
    }

    #[test]
    fn test_facebook_watch_url() {
        let url = Url::parse("https://www.facebook.com/watch/?v=123456789").unwrap();
        let resolved = UrlResolver::resolve(&url).unwrap();

        assert_eq!(resolved.platform, MediaPlatform::Facebook);
        assert_eq!(resolved.video_id, Some("123456789".to_string()));
    }

    #[test]
    fn test_reddit_video_url() {
        let url = Url::parse("https://v.redd.it/abc123xyz").unwrap();
        let resolved = UrlResolver::resolve(&url).unwrap();

        assert_eq!(resolved.platform, MediaPlatform::Reddit);
        assert_eq!(resolved.video_id, Some("abc123xyz".to_string()));
    }
}
