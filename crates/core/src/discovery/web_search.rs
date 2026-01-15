//! Web search for discovering news sources
//!
//! Uses DuckDuckGo HTML search (no API key required) to find websites.

use anyhow::{Context, Result};
use reqwest::Client;
use scraper::{Html, Selector};
use serde::{Deserialize, Serialize};

/// A web search result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebSearchResult {
    /// Website title
    pub title: String,
    /// Website URL
    pub url: String,
    /// Description snippet
    pub description: String,
}

/// Web search engine for finding news sources
pub struct WebSearch {
    client: Client,
}

impl WebSearch {
    pub fn new() -> Self {
        Self {
            client: Client::builder()
                .user_agent("Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36")
                .timeout(std::time::Duration::from_secs(15))
                .build()
                .expect("Failed to create HTTP client"),
        }
    }

    /// Search for news sources using DuckDuckGo
    pub async fn search(&self, query: &str) -> Result<Vec<WebSearchResult>> {
        // Use DuckDuckGo HTML search
        let search_url = format!(
            "https://html.duckduckgo.com/html/?q={}+news+site",
            urlencoding::encode(query)
        );

        let response = self
            .client
            .get(&search_url)
            .send()
            .await
            .context("Failed to fetch search results")?;

        let html = response
            .text()
            .await
            .context("Failed to read search response")?;

        self.parse_duckduckgo_results(&html)
    }

    /// Search for a specific website/source
    pub async fn search_source(&self, query: &str) -> Result<Vec<WebSearchResult>> {
        // Search without "news site" suffix for more direct matches
        let search_url = format!(
            "https://html.duckduckgo.com/html/?q={}",
            urlencoding::encode(query)
        );

        let response = self
            .client
            .get(&search_url)
            .send()
            .await
            .context("Failed to fetch search results")?;

        let html = response
            .text()
            .await
            .context("Failed to read search response")?;

        self.parse_duckduckgo_results(&html)
    }

    fn parse_duckduckgo_results(&self, html: &str) -> Result<Vec<WebSearchResult>> {
        let document = Html::parse_document(html);
        let mut results = Vec::new();

        // DuckDuckGo HTML results are in divs with class "result"
        let result_selector = Selector::parse(".result").unwrap();
        let title_selector = Selector::parse(".result__a").unwrap();
        let snippet_selector = Selector::parse(".result__snippet").unwrap();
        let url_selector = Selector::parse(".result__url").unwrap();

        for result in document.select(&result_selector) {
            // Extract title and URL from the link
            let title_elem = result.select(&title_selector).next();
            let snippet_elem = result.select(&snippet_selector).next();
            let url_elem = result.select(&url_selector).next();

            if let Some(title_el) = title_elem {
                let title = title_el.text().collect::<String>().trim().to_string();

                // Get URL - DuckDuckGo uses redirect URLs, extract actual URL
                let url = if let Some(href) = title_el.value().attr("href") {
                    self.extract_url_from_ddg_redirect(href)
                        .unwrap_or_else(|| href.to_string())
                } else if let Some(url_el) = url_elem {
                    let url_text = url_el.text().collect::<String>().trim().to_string();
                    if !url_text.starts_with("http") {
                        format!("https://{}", url_text)
                    } else {
                        url_text
                    }
                } else {
                    continue;
                };

                let description = snippet_elem
                    .map(|el| el.text().collect::<String>().trim().to_string())
                    .unwrap_or_default();

                // Skip DuckDuckGo internal links and ads
                if url.contains("duckduckgo.com") || title.is_empty() {
                    continue;
                }

                results.push(WebSearchResult {
                    title,
                    url,
                    description,
                });
            }
        }

        // Limit to top 10 results
        results.truncate(10);
        Ok(results)
    }

    /// Extract actual URL from DuckDuckGo redirect URL
    fn extract_url_from_ddg_redirect(&self, redirect_url: &str) -> Option<String> {
        // DDG uses URLs like //duckduckgo.com/l/?uddg=https%3A%2F%2Fexample.com&...
        if redirect_url.contains("uddg=") {
            let parts: Vec<&str> = redirect_url.split("uddg=").collect();
            if parts.len() > 1 {
                let encoded = parts[1].split('&').next()?;
                return urlencoding::decode(encoded).ok().map(|s| s.into_owned());
            }
        }
        None
    }
}

impl Default for WebSearch {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    #[ignore = "Requires network access"]
    async fn test_search_opindia() {
        let search = WebSearch::new();
        let results = search.search_source("Opindia").await.unwrap();
        assert!(!results.is_empty());
        // Should find opindia.com in results
        assert!(results.iter().any(|r| r.url.contains("opindia")));
    }

    #[tokio::test]
    #[ignore = "Requires network access"]
    async fn test_search_news_source() {
        let search = WebSearch::new();
        let results = search.search("tech news").await.unwrap();
        assert!(!results.is_empty());
    }
}
