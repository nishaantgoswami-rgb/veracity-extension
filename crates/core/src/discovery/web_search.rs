//! Web search for discovering news sources
//!
//! Tries to find websites by constructing common URL patterns and validating them.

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
                .user_agent("Veracity/1.0 (News Discovery)")
                .timeout(std::time::Duration::from_secs(10))
                .redirect(reqwest::redirect::Policy::limited(5))
                .build()
                .expect("Failed to create HTTP client"),
        }
    }

    /// Search for a website by trying common URL patterns
    ///
    /// Instead of using a search engine (which may require CAPTCHA),
    /// we try to construct the URL directly and validate it.
    pub async fn search_source(&self, query: &str) -> Result<Vec<WebSearchResult>> {
        let query_clean = query.trim().to_lowercase();
        let query_slug = query_clean.replace(' ', "");

        // Try common URL patterns
        let candidates = vec![
            format!("https://{}.com", query_slug),
            format!("https://www.{}.com", query_slug),
            format!("https://{}.org", query_slug),
            format!("https://{}.net", query_slug),
            format!("https://{}.in", query_slug), // Indian sites
            format!("https://{}.co.uk", query_slug),
            format!("https://{}.io", query_slug),
        ];

        let mut results = Vec::new();

        for url in candidates {
            if let Ok(result) = self.check_website(&url).await {
                results.push(result);
                // Return on first successful match
                break;
            }
        }

        Ok(results)
    }

    /// Check if a website exists and extract its title
    async fn check_website(&self, url: &str) -> Result<WebSearchResult> {
        let response = self
            .client
            .get(url)
            .send()
            .await
            .context("Failed to fetch website")?;

        if !response.status().is_success() {
            anyhow::bail!("Website returned status {}", response.status());
        }

        let final_url = response.url().to_string();
        let html = response.text().await.context("Failed to read response")?;

        let document = Html::parse_document(&html);

        // Extract title
        let title_selector = Selector::parse("title").unwrap();
        let title = document
            .select(&title_selector)
            .next()
            .map(|el| el.text().collect::<String>().trim().to_string())
            .unwrap_or_else(|| url.to_string());

        // Extract description from meta tag
        let meta_selector = Selector::parse("meta[name='description']").unwrap();
        let description = document
            .select(&meta_selector)
            .next()
            .and_then(|el| el.value().attr("content"))
            .map(|s| s.to_string())
            .unwrap_or_default();

        Ok(WebSearchResult {
            title,
            url: final_url,
            description,
        })
    }

    /// Search using DuckDuckGo (fallback, may hit CAPTCHA)
    #[allow(dead_code)]
    pub async fn search_duckduckgo(&self, query: &str) -> Result<Vec<WebSearchResult>> {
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

        let result_selector = Selector::parse(".result").unwrap();
        let title_selector = Selector::parse(".result__a").unwrap();
        let snippet_selector = Selector::parse(".result__snippet").unwrap();
        let url_selector = Selector::parse(".result__url").unwrap();

        for result in document.select(&result_selector) {
            let title_elem = result.select(&title_selector).next();
            let snippet_elem = result.select(&snippet_selector).next();
            let url_elem = result.select(&url_selector).next();

            if let Some(title_el) = title_elem {
                let title = title_el.text().collect::<String>().trim().to_string();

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

        results.truncate(10);
        Ok(results)
    }

    fn extract_url_from_ddg_redirect(&self, redirect_url: &str) -> Option<String> {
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
    async fn test_search_bbc() {
        let search = WebSearch::new();
        let results = search.search_source("BBC News").await.unwrap();
        assert!(!results.is_empty());
        // Should find bbc in results
        assert!(results.iter().any(|r| r.url.contains("bbc")));
    }
}
