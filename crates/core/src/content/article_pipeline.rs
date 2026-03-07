//! Main article extraction pipeline.
//!
//! Orchestrates deterministic extraction of article content:
//! - URL canonicalization and redirect resolution
//! - Content scraping with readability
//! - Source classification
//! - Weak signal detection

use chrono::{DateTime, Utc};
use scraper::Html;
use url::Url;

use crate::ingestion::{ContentScraper, WebContentScraper};
use crate::CoreResult;

use super::canonical_url::CanonicalUrl;
use super::source_classifier::{SourceClassification, SourceClassifier};
use super::weak_signals::{WeakSignal, WeakSignalDetector};

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ExtractedArticle {
    pub canonical_url: String,
    pub original_url: String,
    pub title: String,
    pub byline: Option<String>,
    pub publish_date: Option<DateTime<Utc>>,
    pub cleaned_text: String,
    pub source_classification: SourceClassification,
    pub source_confidence: f32,
    pub weak_signals: Vec<WeakSignal>,
    pub weak_signals_score: f32,
    pub html: Option<String>,
    pub links: Vec<String>,
    pub word_count: usize,
    pub is_substantive: bool,
    pub is_aggregator: bool,
}

pub struct ArticlePipeline {
    scraper: WebContentScraper,
    url_resolver: CanonicalUrl,
}

impl ArticlePipeline {
    pub fn new() -> Self {
        Self {
            scraper: WebContentScraper::new(),
            url_resolver: CanonicalUrl::new(),
        }
    }

    pub async fn extract(&self, url: &Url) -> CoreResult<ExtractedArticle> {
        let original_url = url.clone();
        let mut current_url = url.clone();

        for _ in 0..3 {
            let resolved_url = match self.url_resolver.resolve(&current_url).await {
                Ok(resolved) => resolved,
                Err(_) => current_url.clone(),
            };

            let canonical_url = CanonicalUrl::normalize(&resolved_url);

            if let Some(source_url) = CanonicalUrl::extract_aggregator_source(&canonical_url) {
                current_url = source_url;
                continue;
            }

            let scraped = self.scraper.scrape(&resolved_url).await?;

            let source_classification = SourceClassifier::classify(&resolved_url);
            let source_confidence =
                SourceClassifier::classification_confidence(&resolved_url, scraped.word_count);

            let is_aggregator = SourceClassifier::is_aggregator(&resolved_url);

            let weak_signals = WeakSignalDetector::detect(&scraped.text);
            let weak_signals_score = WeakSignalDetector::overall_weakness_score(&weak_signals);

            let links: Vec<String> = scraped.links.iter().map(|u| u.to_string()).collect();

            let is_substantive = scraped.is_substantive();

            return Ok(ExtractedArticle {
                canonical_url: canonical_url.to_string(),
                original_url: original_url.to_string(),
                title: scraped.title,
                byline: scraped.byline,
                publish_date: scraped.published,
                cleaned_text: scraped.text,
                source_classification,
                source_confidence,
                weak_signals,
                weak_signals_score,
                html: scraped.html,
                links,
                word_count: scraped.word_count,
                is_substantive,
                is_aggregator,
            });
        }

        Err(crate::CoreError::ContentScrape(
            "Failed to extract article after redirects".to_string(),
        ))
    }

    pub fn extract_from_text(&self, text: &str, url: Option<&Url>) -> ExtractedArticle {
        let url = url
            .cloned()
            .unwrap_or_else(|| Url::parse("https://unknown.com").unwrap());

        let source_classification = SourceClassifier::classify(&url);
        let source_confidence =
            SourceClassifier::classification_confidence(&url, text.split_whitespace().count());

        let is_aggregator = SourceClassifier::is_aggregator(&url);

        let weak_signals = WeakSignalDetector::detect(text);
        let weak_signals_score = WeakSignalDetector::overall_weakness_score(&weak_signals);

        let links = Self::extract_links_from_text(text, &url);

        let word_count = text.split_whitespace().count();

        ExtractedArticle {
            canonical_url: url.to_string(),
            original_url: url.to_string(),
            title: String::new(),
            byline: None,
            publish_date: None,
            cleaned_text: text.to_string(),
            source_classification,
            source_confidence,
            weak_signals,
            weak_signals_score,
            html: None,
            links,
            word_count,
            is_substantive: word_count >= 100,
            is_aggregator,
        }
    }

    fn extract_links_from_text(text: &str, base_url: &Url) -> Vec<String> {
        let document = Html::parse_document(text);
        let selector = scraper::Selector::parse("a[href]").unwrap();

        document
            .select(&selector)
            .filter_map(|element| {
                let href = element.value().attr("href")?;
                base_url.join(href).ok().map(|u| u.to_string())
            })
            .filter(|url| url.starts_with("http"))
            .collect()
    }
}

impl Default for ArticlePipeline {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_from_text() {
        let pipeline = ArticlePipeline::new();
        let url = Url::parse("https://reuters.com/article").unwrap();

        let text = "According to anonymous sources, some say the economy is improving.";
        let result = pipeline.extract_from_text(text, Some(&url));

        assert_eq!(
            result.source_classification,
            SourceClassification::Secondary
        );
        assert!(!result.weak_signals.is_empty());
        assert!(result.weak_signals_score > 0.0);
    }

    #[test]
    fn test_weak_signals_detection() {
        use crate::content::weak_signals::WeakSignalType;
        let text = "Sources say reportedly some say anonymous sources.";
        let signals = WeakSignalDetector::detect(text);

        assert!(signals
            .iter()
            .any(|s| s.signal_type == WeakSignalType::AnonymousSource));
    }
}
