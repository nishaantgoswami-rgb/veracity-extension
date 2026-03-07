//! URL normalization and redirect resolution.
//!
//! Handles canonical URL extraction, redirect following, and URL normalization
//! for news aggregator sites like Google News, Bing News, etc.

use reqwest::Client;
use url::Url;

use crate::CoreResult;

const USER_AGENT: &str = "Mozilla/5.0 (X11; Linux x86_64; rv:128.0) Gecko/20100101 Firefox/128.0";

pub struct CanonicalUrl {
    client: Client,
}

impl CanonicalUrl {
    pub fn new() -> Self {
        let client = Client::builder()
            .user_agent(USER_AGENT)
            .timeout(std::time::Duration::from_secs(15))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .expect("Failed to create HTTP client");

        Self { client }
    }

    /// Resolve a URL to its canonical form, following redirects.
    ///
    /// This method:
    /// 1. Makes a HEAD request to detect redirects
    /// 2. Falls back to GET if HEAD is not supported
    /// 3. Extracts canonical URL from meta tags if available
    /// 4. Normalizes the final URL
    pub async fn resolve(&self, url: &Url) -> CoreResult<Url> {
        let mut current_url = url.clone();
        let mut seen_urls = std::collections::HashSet::new();
        seen_urls.insert(url.clone());

        for _ in 0..5 {
            let response = match self.client.head(current_url.as_str()).send().await {
                Ok(resp) => resp,
                Err(_) => self
                    .client
                    .get(current_url.as_str())
                    .header("Range", "bytes=0-10240")
                    .send()
                    .await
                    .map_err(|e| crate::CoreError::ContentScrape(e.to_string()))?,
            };

            let final_url = response.url().clone();

            if seen_urls.contains(&final_url) {
                break;
            }

            seen_urls.insert(final_url.clone());
            current_url = final_url;

            if response.status().is_redirection() {
                if let Some(location) = response.headers().get("location") {
                    let location_str = location.to_str().map_err(|_| {
                        crate::CoreError::InvalidUrl("Invalid redirect location".to_string())
                    })?;
                    if let Ok(redirect_url) = current_url.join(location_str) {
                        current_url = redirect_url;
                        continue;
                    }
                }
            }

            break;
        }

        let canonical = self.extract_canonical(&current_url).await?;
        Ok(canonical.unwrap_or(current_url))
    }

    /// Extract canonical URL from HTML meta tags.
    async fn extract_canonical(&self, url: &Url) -> CoreResult<Option<Url>> {
        let response = self
            .client
            .get(url.as_str())
            .header("Range", "bytes=0-16384")
            .send()
            .await
            .map_err(|e| crate::CoreError::ContentScrape(e.to_string()))?;

        let html = response
            .text()
            .await
            .map_err(|e| crate::CoreError::ContentScrape(e.to_string()))?;

        let document = scraper::Html::parse_document(&html);

        let selector = scraper::Selector::parse("link[rel='canonical']").unwrap();
        if let Some(element) = document.select(&selector).next() {
            if let Some(href) = element.value().attr("href") {
                if let Ok(canonical) = url.join(href) {
                    return Ok(Some(canonical));
                }
            }
        }

        let og_selector = scraper::Selector::parse("meta[property='og:url']").unwrap();
        if let Some(element) = document.select(&og_selector).next() {
            if let Some(content) = element.value().attr("content") {
                if let Ok(canonical) = url.join(content) {
                    return Ok(Some(canonical));
                }
            }
        }

        Ok(None)
    }

    /// Normalize a URL by removing tracking parameters and fragments.
    pub fn normalize(url: &Url) -> Url {
        let mut normalized = url.clone();
        normalized.set_fragment(None);

        let tracking_params = [
            "utm_source",
            "utm_medium",
            "utm_campaign",
            "utm_content",
            "utm_term",
            "fbclid",
            "gclid",
            "ref",
            "source",
            "_ga",
            "mc_cid",
            "mc_eid",
        ];

        let query_params: Vec<_> = normalized
            .query_pairs()
            .filter(|(key, _)| !tracking_params.contains(&key.as_ref()))
            .collect();

        if query_params.is_empty() {
            normalized.set_query(None);
        } else {
            let query_string: String = query_params
                .iter()
                .map(|(k, v)| format!("{}={}", k, v))
                .collect::<Vec<_>>()
                .join("&");
            normalized.set_query(Some(&query_string));
        }

        normalized
    }

    /// Check if URL is from a news aggregator and extract source URL if possible.
    pub fn extract_aggregator_source(url: &Url) -> Option<Url> {
        let host = url.host_str()?;
        let path = url.path();

        if host.contains("news.google.com") {
            if path.starts_with("/articles/") {
                return None;
            }
            if let Some(source) = url.query_pairs().find(|(k, _)| k == "url") {
                if let Ok(extracted) = Url::parse(&source.1) {
                    return Some(extracted);
                }
            }
            return None;
        }

        if host.contains("news.ycombinator.com") {
            if let Some(source) = url.query_pairs().find(|(k, _)| k == "url") {
                if let Ok(extracted) = Url::parse(&source.1) {
                    return Some(extracted);
                }
            }
            return None;
        }

        if host.contains("www.bing.com") && path.starts_with("/news") {
            if let Some(source) = url.query_pairs().find(|(k, _)| k == "url") {
                if let Ok(extracted) = Url::parse(&source.1) {
                    return Some(extracted);
                }
            }
            return None;
        }

        if host.contains("duckduckgo.com") {
            if let Some(source) = url.query_pairs().find(|(k, _)| k == "uddg") {
                if let Ok(extracted) = Url::parse(&source.1) {
                    return Some(extracted);
                }
            }
            return None;
        }

        if host.contains("r.jina.ai") {
            if path.starts_with("/http") {
                if let Ok(extracted) = Url::parse(&path[1..]) {
                    return Some(extracted);
                }
            }
            return None;
        }

        None
    }
}

impl Default for CanonicalUrl {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normalize_removes_utm() {
        let url =
            Url::parse("https://example.com/article?utm_source=google&fbclid=abc123").unwrap();
        let normalized = CanonicalUrl::normalize(&url);

        assert!(normalized.query().is_none() || !normalized.query().unwrap().contains("utm_"));
    }

    #[test]
    fn test_normalize_preserves_content() {
        let url = Url::parse("https://example.com/article?id=123&category=politics").unwrap();
        let normalized = CanonicalUrl::normalize(&url);

        assert!(normalized.query().unwrap().contains("id=123"));
    }

    #[test]
    fn test_aggregator_google_news() {
        let url = Url::parse("https://news.google.com/articles/abc123").unwrap();
        assert!(CanonicalUrl::extract_aggregator_source(&url).is_none());
    }

    #[test]
    fn test_aggregator_google_news_with_url_param() {
        let url =
            Url::parse("https://news.google.com/search?q=test&url=https://example.com/article")
                .unwrap();
        let extracted = CanonicalUrl::extract_aggregator_source(&url);
        assert!(extracted.is_some());
        assert_eq!(extracted.unwrap().host_str(), Some("example.com"));
    }

    #[test]
    fn test_aggregator_bing_news() {
        let url =
            Url::parse("https://www.bing.com/news/search?q=test&url=https://example.com/article")
                .unwrap();
        let extracted = CanonicalUrl::extract_aggregator_source(&url);
        assert!(extracted.is_some());
        assert_eq!(extracted.unwrap().host_str(), Some("example.com"));
    }

    #[test]
    fn test_aggregator_bing_news_with_path() {
        let url = Url::parse("https://www.bing.com/news/article-id").unwrap();
        let extracted = CanonicalUrl::extract_aggregator_source(&url);
        assert!(extracted.is_none());
    }

    #[test]
    fn test_aggregator_duckduckgo() {
        let url =
            Url::parse("https://duckduckgo.com/?uddg=https://example.com/article&q=test").unwrap();
        let extracted = CanonicalUrl::extract_aggregator_source(&url);
        assert!(extracted.is_some());
        assert_eq!(extracted.unwrap().host_str(), Some("example.com"));
    }

    #[test]
    fn test_aggregator_r_jina_ai() {
        let url = Url::parse("https://r.jina.ai/http://example.com/article").unwrap();
        let extracted = CanonicalUrl::extract_aggregator_source(&url);
        assert!(extracted.is_some());
        assert_eq!(extracted.unwrap().host_str(), Some("example.com"));
    }

    #[test]
    fn test_redirect_url_parsing_relative() {
        let base = Url::parse("https://example.com/initial").unwrap();
        let redirect = base.join("/final").unwrap();
        assert_eq!(redirect.as_str(), "https://example.com/final");
    }

    #[test]
    fn test_redirect_url_parsing_absolute() {
        let base = Url::parse("https://example.com/initial").unwrap();
        let redirect = base.join("https://other.com/page").unwrap();
        assert_eq!(redirect.as_str(), "https://other.com/page");
    }

    #[test]
    fn test_redirect_loop_detection() {
        let mut seen = std::collections::HashSet::new();
        let url1 = Url::parse("https://example.com/a").unwrap();
        let url2 = Url::parse("https://example.com/b").unwrap();

        assert!(!seen.contains(&url1));
        seen.insert(url1.clone());
        assert!(seen.contains(&url1));
        assert!(!seen.contains(&url2));
    }
}
