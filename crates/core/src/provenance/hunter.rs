//! Primary Source Hunter - Traces claims back to their origins.
//!
//! The hunter follows links recursively to find primary sources like:
//! - Government documents (.gov, .edu domains)
//! - Court filings
//! - Scientific papers
//! - Official transcripts
//! - Video/audio recordings

use std::collections::HashSet;
use std::time::Duration;

use async_trait::async_trait;
use reqwest::Client;
use tracing::{debug, instrument};
use url::Url;

use super::evidence_chain::{EvidenceChain, EvidenceNode};
use super::types::{ArtifactType, SourceClassification, SourceRank};
use crate::CoreResult;

/// Maximum depth to traverse when following links.
pub const DEFAULT_MAX_DEPTH: u8 = 3;

/// Maximum number of links to follow per page.
pub const DEFAULT_MAX_LINKS_PER_PAGE: usize = 10;

/// Default timeout for HTTP requests.
pub const DEFAULT_TIMEOUT_SECS: u64 = 10;

/// Configuration for the Primary Source Hunter.
#[derive(Debug, Clone)]
pub struct HunterConfig {
    /// Maximum depth to traverse (0 = just classify the root).
    pub max_depth: u8,
    /// Maximum links to follow per page.
    pub max_links_per_page: usize,
    /// HTTP request timeout.
    pub timeout: Duration,
    /// Whether to follow external links (different domains).
    pub follow_external: bool,
}

impl Default for HunterConfig {
    fn default() -> Self {
        Self {
            max_depth: DEFAULT_MAX_DEPTH,
            max_links_per_page: DEFAULT_MAX_LINKS_PER_PAGE,
            timeout: Duration::from_secs(DEFAULT_TIMEOUT_SECS),
            follow_external: true,
        }
    }
}

impl HunterConfig {
    /// Set maximum traversal depth.
    pub fn max_depth(mut self, depth: u8) -> Self {
        self.max_depth = depth;
        self
    }

    /// Set maximum links per page.
    pub fn max_links_per_page(mut self, count: usize) -> Self {
        self.max_links_per_page = count;
        self
    }
}

/// Trait for source classification.
#[async_trait]
pub trait SourceClassifier: Send + Sync {
    /// Classify a URL to determine its source rank and artifact type.
    async fn classify(&self, url: &Url) -> CoreResult<SourceClassification>;
}

/// Primary Source Hunter - follows links to find evidence chains.
pub struct PrimarySourceHunter {
    client: Client,
    config: HunterConfig,
    classifier: UrlClassifier,
}

impl PrimarySourceHunter {
    /// Create a new hunter with default configuration.
    pub fn new() -> Self {
        Self::with_config(HunterConfig::default())
    }

    /// Create a new hunter with custom configuration.
    pub fn with_config(config: HunterConfig) -> Self {
        let client = Client::builder()
            .timeout(config.timeout)
            .user_agent("Veracity/0.1 (https://veracity.app)")
            .build()
            .expect("Failed to create HTTP client");

        Self {
            client,
            config,
            classifier: UrlClassifier::new(),
        }
    }

    /// Build an evidence chain from a root URL and its extracted links.
    ///
    /// # Arguments
    /// * `root_url` - The original article URL
    /// * `root_title` - Title of the original article
    /// * `links` - Links extracted from the article content
    /// * `claim` - The claim this chain is supporting
    #[instrument(skip(self, links), fields(root = %root_url, link_count = links.len()))]
    pub async fn build_chain(
        &self,
        root_url: &Url,
        root_title: &str,
        links: &[Url],
        claim: &str,
    ) -> CoreResult<EvidenceChain> {
        let mut chain = EvidenceChain::new(claim);
        let mut visited: HashSet<String> = HashSet::new();

        // Classify and add the root node
        let root_classification = self.classifier.classify(root_url).await?;
        let root_node = EvidenceNode::new(
            root_url.clone(),
            root_title,
            root_classification.rank,
            root_classification.artifact_type,
            0,
        );
        chain.add_node(root_node);
        visited.insert(root_url.to_string());

        // Process links at depth 1
        let links_to_process: Vec<_> = links
            .iter()
            .filter(|url| !visited.contains(&url.to_string()))
            .filter(|url| self.should_follow(url))
            .take(self.config.max_links_per_page)
            .collect();

        debug!(
            count = links_to_process.len(),
            "Processing links at depth 1"
        );

        for link in links_to_process {
            if let Some(node) = self.process_link(link, 1, &mut visited).await {
                let is_primary = node.is_primary();
                chain.add_node(node);

                // If we found a primary source, we can follow its links too
                if is_primary && self.config.max_depth > 1 {
                    // We could recursively follow, but for performance we stop at primary
                    debug!(url = %link, "Found primary source, stopping traversal");
                }
            }
        }

        debug!(
            chain_id = %chain.id,
            nodes = chain.nodes.len(),
            has_primary = chain.has_primary_source,
            score = chain.credibility_score,
            "Evidence chain built"
        );

        Ok(chain)
    }

    /// Process a single link and return an EvidenceNode if valid.
    async fn process_link(
        &self,
        url: &Url,
        depth: u8,
        visited: &mut HashSet<String>,
    ) -> Option<EvidenceNode> {
        let url_str = url.to_string();
        if visited.contains(&url_str) {
            return None;
        }
        visited.insert(url_str);

        // Classify the URL
        let classification = match self.classifier.classify(url).await {
            Ok(c) => c,
            Err(e) => {
                debug!(url = %url, error = %e, "Failed to classify URL");
                return None;
            }
        };

        // Get title by making a HEAD request or quick fetch
        let title = self.get_page_title(url).await.unwrap_or_else(|| {
            url.host_str()
                .map(|h| h.to_string())
                .unwrap_or_else(|| "Unknown".to_string())
        });

        Some(EvidenceNode::new(
            url.clone(),
            title,
            classification.rank,
            classification.artifact_type,
            depth,
        ))
    }

    /// Check if a URL should be followed.
    fn should_follow(&self, url: &Url) -> bool {
        // Must be HTTP(S)
        if !matches!(url.scheme(), "http" | "https") {
            return false;
        }

        // Skip social media, ads, trackers
        let host = url.host_str().unwrap_or("");
        let blocked_patterns = [
            "facebook.com",
            "twitter.com",
            "x.com",
            "instagram.com",
            "tiktok.com",
            "youtube.com", // We might want to handle YouTube separately
            "doubleclick",
            "googlesyndication",
            "analytics",
            "tracking",
            "pixel",
            "ad.",
            "ads.",
        ];

        !blocked_patterns.iter().any(|p| host.contains(p))
    }

    /// Try to get the page title with a quick fetch.
    async fn get_page_title(&self, url: &Url) -> Option<String> {
        // For PDFs and other documents, use the filename
        if let Some(mut path) = url.path_segments() {
            let last = path.next_back()?;
            if last.ends_with(".pdf") || last.ends_with(".doc") || last.ends_with(".docx") {
                return Some(last.to_string());
            }
        }

        // Try a quick HEAD request to check content type
        let response = self.client.get(url.as_str()).send().await.ok()?;

        // For HTML, we'd need to parse the title - for now just use domain
        if response.status().is_success() {
            url.host_str().map(|h| h.to_string())
        } else {
            None
        }
    }
}

impl Default for PrimarySourceHunter {
    fn default() -> Self {
        Self::new()
    }
}

/// URL-based source classifier.
///
/// Classifies sources based on domain patterns and URL structure.
pub struct UrlClassifier {
    /// Primary source domain patterns
    primary_patterns: Vec<DomainPattern>,
    /// Secondary source domain patterns
    secondary_patterns: Vec<DomainPattern>,
}

impl UrlClassifier {
    /// Create a new classifier with default patterns.
    pub fn new() -> Self {
        Self {
            primary_patterns: vec![
                // Government
                DomainPattern::suffix(".gov", ArtifactType::GovernmentStatement),
                DomainPattern::suffix(".gov.uk", ArtifactType::GovernmentStatement),
                DomainPattern::suffix(".gov.au", ArtifactType::GovernmentStatement),
                // Education
                DomainPattern::suffix(".edu", ArtifactType::ScientificPaper),
                DomainPattern::suffix(".ac.uk", ArtifactType::ScientificPaper),
                // Scientific
                DomainPattern::contains("arxiv.org", ArtifactType::ScientificPaper),
                DomainPattern::contains("pubmed", ArtifactType::ScientificPaper),
                DomainPattern::contains("nature.com", ArtifactType::ScientificPaper),
                DomainPattern::contains("science.org", ArtifactType::ScientificPaper),
                DomainPattern::contains("doi.org", ArtifactType::ScientificPaper),
                // Court/Legal
                DomainPattern::contains("pacer.gov", ArtifactType::CourtFiling),
                DomainPattern::contains("uscourts.gov", ArtifactType::CourtFiling),
                DomainPattern::contains("supremecourt.gov", ArtifactType::CourtFiling),
                DomainPattern::contains("courtlistener.com", ArtifactType::CourtFiling),
                // Congress
                DomainPattern::contains("congress.gov", ArtifactType::GovernmentStatement),
                DomainPattern::contains("senate.gov", ArtifactType::GovernmentStatement),
                DomainPattern::contains("house.gov", ArtifactType::GovernmentStatement),
                // International orgs
                DomainPattern::contains("un.org", ArtifactType::GovernmentStatement),
                DomainPattern::contains("who.int", ArtifactType::GovernmentStatement),
                DomainPattern::contains("europa.eu", ArtifactType::GovernmentStatement),
            ],
            secondary_patterns: vec![
                // Major wire services
                DomainPattern::contains("reuters.com", ArtifactType::NewsArticle),
                DomainPattern::contains("apnews.com", ArtifactType::NewsArticle),
                DomainPattern::contains("afp.com", ArtifactType::NewsArticle),
                // Major newspapers
                DomainPattern::contains("nytimes.com", ArtifactType::NewsArticle),
                DomainPattern::contains("washingtonpost.com", ArtifactType::NewsArticle),
                DomainPattern::contains("wsj.com", ArtifactType::NewsArticle),
                DomainPattern::contains("bbc.com", ArtifactType::NewsArticle),
                DomainPattern::contains("bbc.co.uk", ArtifactType::NewsArticle),
                DomainPattern::contains("theguardian.com", ArtifactType::NewsArticle),
            ],
        }
    }

    /// Classify a URL based on patterns.
    fn classify_by_patterns(&self, url: &Url) -> Option<SourceClassification> {
        let host = url.host_str()?;
        let host_lower = host.to_lowercase();

        // Check primary patterns first
        for pattern in &self.primary_patterns {
            if pattern.matches(&host_lower) {
                return Some(SourceClassification::new(
                    SourceRank::Primary,
                    pattern.artifact_type,
                    0.9,
                    format!("Matched primary pattern: {}", pattern.pattern),
                ));
            }
        }

        // Check secondary patterns
        for pattern in &self.secondary_patterns {
            if pattern.matches(&host_lower) {
                return Some(SourceClassification::new(
                    SourceRank::Secondary,
                    pattern.artifact_type,
                    0.8,
                    format!("Matched secondary pattern: {}", pattern.pattern),
                ));
            }
        }

        None
    }

    /// Classify by file extension.
    fn classify_by_extension(&self, url: &Url) -> Option<SourceClassification> {
        let path = url.path().to_lowercase();

        if path.ends_with(".pdf") {
            return Some(SourceClassification::new(
                SourceRank::Primary,
                ArtifactType::Document,
                0.7,
                "PDF document",
            ));
        }

        if path.ends_with(".mp4") || path.ends_with(".webm") || path.ends_with(".mov") {
            return Some(SourceClassification::new(
                SourceRank::Primary,
                ArtifactType::Video,
                0.7,
                "Video file",
            ));
        }

        if path.ends_with(".mp3") || path.ends_with(".wav") || path.ends_with(".m4a") {
            return Some(SourceClassification::new(
                SourceRank::Primary,
                ArtifactType::Audio,
                0.7,
                "Audio file",
            ));
        }

        None
    }
}

impl Default for UrlClassifier {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl SourceClassifier for UrlClassifier {
    async fn classify(&self, url: &Url) -> CoreResult<SourceClassification> {
        // Try pattern-based classification first
        if let Some(classification) = self.classify_by_patterns(url) {
            return Ok(classification);
        }

        // Try extension-based classification
        if let Some(classification) = self.classify_by_extension(url) {
            return Ok(classification);
        }

        // Default to tertiary/unknown
        Ok(SourceClassification::new(
            SourceRank::Tertiary,
            ArtifactType::Unknown,
            0.3,
            "No specific pattern matched",
        ))
    }
}

/// Pattern for matching domains.
#[derive(Debug, Clone)]
struct DomainPattern {
    pattern: String,
    match_type: MatchType,
    artifact_type: ArtifactType,
}

#[derive(Debug, Clone, Copy)]
enum MatchType {
    Suffix,
    Contains,
}

impl DomainPattern {
    fn suffix(pattern: &str, artifact_type: ArtifactType) -> Self {
        Self {
            pattern: pattern.to_lowercase(),
            match_type: MatchType::Suffix,
            artifact_type,
        }
    }

    fn contains(pattern: &str, artifact_type: ArtifactType) -> Self {
        Self {
            pattern: pattern.to_lowercase(),
            match_type: MatchType::Contains,
            artifact_type,
        }
    }

    fn matches(&self, host: &str) -> bool {
        match self.match_type {
            MatchType::Suffix => host.ends_with(&self.pattern),
            MatchType::Contains => host.contains(&self.pattern),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_classifier_gov_domains() {
        let classifier = UrlClassifier::new();

        let url = Url::parse("https://www.whitehouse.gov/press-release").unwrap();
        let rt = tokio::runtime::Runtime::new().unwrap();
        let result = rt.block_on(classifier.classify(&url)).unwrap();

        assert_eq!(result.rank, SourceRank::Primary);
        assert_eq!(result.artifact_type, ArtifactType::GovernmentStatement);
    }

    #[test]
    fn test_classifier_edu_domains() {
        let classifier = UrlClassifier::new();

        let url = Url::parse("https://www.stanford.edu/research/paper").unwrap();
        let rt = tokio::runtime::Runtime::new().unwrap();
        let result = rt.block_on(classifier.classify(&url)).unwrap();

        assert_eq!(result.rank, SourceRank::Primary);
        assert_eq!(result.artifact_type, ArtifactType::ScientificPaper);
    }

    #[test]
    fn test_classifier_news_domains() {
        let classifier = UrlClassifier::new();

        let url = Url::parse("https://www.reuters.com/article/xyz").unwrap();
        let rt = tokio::runtime::Runtime::new().unwrap();
        let result = rt.block_on(classifier.classify(&url)).unwrap();

        assert_eq!(result.rank, SourceRank::Secondary);
        assert_eq!(result.artifact_type, ArtifactType::NewsArticle);
    }

    #[test]
    fn test_classifier_pdf_extension() {
        let classifier = UrlClassifier::new();

        let url = Url::parse("https://example.com/document.pdf").unwrap();
        let rt = tokio::runtime::Runtime::new().unwrap();
        let result = rt.block_on(classifier.classify(&url)).unwrap();

        assert_eq!(result.rank, SourceRank::Primary);
        assert_eq!(result.artifact_type, ArtifactType::Document);
    }

    #[test]
    fn test_classifier_unknown() {
        let classifier = UrlClassifier::new();

        let url = Url::parse("https://random-blog.com/post").unwrap();
        let rt = tokio::runtime::Runtime::new().unwrap();
        let result = rt.block_on(classifier.classify(&url)).unwrap();

        assert_eq!(result.rank, SourceRank::Tertiary);
    }

    #[test]
    fn test_hunter_should_follow() {
        let hunter = PrimarySourceHunter::new();

        // Should follow
        assert!(hunter.should_follow(&Url::parse("https://congress.gov/bill").unwrap()));
        assert!(hunter.should_follow(&Url::parse("https://nytimes.com/article").unwrap()));

        // Should not follow (social media)
        assert!(!hunter.should_follow(&Url::parse("https://twitter.com/status").unwrap()));
        assert!(!hunter.should_follow(&Url::parse("https://facebook.com/post").unwrap()));

        // Should not follow (non-HTTP)
        assert!(!hunter.should_follow(&Url::parse("mailto:test@example.com").unwrap()));
    }

    #[tokio::test]
    async fn test_build_chain_empty_links() {
        let hunter = PrimarySourceHunter::new();
        let root_url = Url::parse("https://example.com/article").unwrap();

        let chain = hunter
            .build_chain(&root_url, "Test Article", &[], "Test claim")
            .await
            .unwrap();

        assert_eq!(chain.nodes.len(), 1);
        assert_eq!(chain.max_depth, 0);
    }
}
