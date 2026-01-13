//! Web content scraper implementation using `reqwest` + `readability`.

use async_trait::async_trait;
use reqwest::Client;
use scraper::{Html, Selector};
use url::Url;

use super::traits::ContentScraper;
use super::types::ScrapedContent;
use crate::{CoreError, CoreResult};

/// Default content scraper using `readability` for extraction.
pub struct WebContentScraper {
    client: Client,
}

impl WebContentScraper {
    /// Create a new content scraper with default settings.
    pub fn new() -> Self {
        let client = Client::builder()
            .user_agent("Mozilla/5.0 (X11; Linux x86_64; rv:128.0) Gecko/20100101 Firefox/128.0")
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .expect("Failed to create HTTP client");

        Self { client }
    }

    /// Create a content scraper with a custom HTTP client.
    pub fn with_client(client: Client) -> Self {
        Self { client }
    }

    /// Extract all links from HTML content.
    fn extract_links(html: &str, base_url: &Url) -> Vec<Url> {
        let document = Html::parse_document(html);
        let selector = Selector::parse("a[href]").unwrap();

        document
            .select(&selector)
            .filter_map(|element| {
                let href = element.value().attr("href")?;
                // Resolve relative URLs against base
                base_url.join(href).ok()
            })
            .filter(|url| matches!(url.scheme(), "http" | "https"))
            .collect()
    }
}

impl Default for WebContentScraper {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl ContentScraper for WebContentScraper {
    async fn scrape(&self, url: &Url) -> CoreResult<ScrapedContent> {
        // Fetch the page
        let response = self
            .client
            .get(url.as_str())
            .send()
            .await
            .map_err(|e| CoreError::ContentScrape(e.to_string()))?;

        let html = response
            .text()
            .await
            .map_err(|e| CoreError::ContentScrape(e.to_string()))?;

        // Extract links before readability processing
        let links = Self::extract_links(&html, url);

        // Use readability to extract main content
        let readable = readability::extractor::extract(&mut html.as_bytes(), url)
            .map_err(|e| CoreError::ReadabilityExtraction(e.to_string()))?;

        let mut content = ScrapedContent::new(url.clone(), readable.title, readable.text);
        content.links = links;

        // Preserve HTML if available
        if !readable.content.is_empty() {
            content.html = Some(readable.content);
        }

        Ok(content)
    }

    async fn scrape_many(&self, urls: &[Url]) -> Vec<CoreResult<ScrapedContent>> {
        // Scrape all URLs concurrently
        let futures: Vec<_> = urls.iter().map(|url| self.scrape(url)).collect();

        futures::future::join_all(futures).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_scraper_creation() {
        let scraper = WebContentScraper::new();
        drop(scraper);
    }

    #[test]
    fn test_extract_links() {
        let html = r#"
            <html>
                <body>
                    <a href="https://example.com/page1">Link 1</a>
                    <a href="/relative/path">Link 2</a>
                    <a href="mailto:test@example.com">Email</a>
                    <a>No href</a>
                </body>
            </html>
        "#;

        let base_url = Url::parse("https://example.com").unwrap();
        let links = WebContentScraper::extract_links(html, &base_url);

        assert_eq!(links.len(), 2);
        assert!(links
            .iter()
            .any(|u| u.as_str() == "https://example.com/page1"));
        assert!(links
            .iter()
            .any(|u| u.as_str() == "https://example.com/relative/path"));
    }

    #[test]
    fn test_is_scrapeable() {
        let scraper = WebContentScraper::new();

        assert!(scraper.is_scrapeable(&Url::parse("https://example.com").unwrap()));
        assert!(scraper.is_scrapeable(&Url::parse("http://example.com").unwrap()));
        assert!(!scraper.is_scrapeable(&Url::parse("ftp://example.com").unwrap()));
        assert!(!scraper.is_scrapeable(&Url::parse("file:///etc/passwd").unwrap()));
    }
}
