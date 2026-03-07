//! Source classification based on domain and content analysis.
//!
//! Classifies news sources as primary, secondary, or tertiary based on:
//! - Domain reputation and type
//! - Content characteristics
//! - Attribution patterns
//!
//! **Primary sources** are original, unmediated evidence:
//! - Government domains (.gov, .mil)
//! - Academic institutions (.edu)
//! - Press release services (PRNewswire, Business Wire, etc.)
//!
//! **Secondary sources** report on or interpret primary sources:
//! - Mainstream news outlets (Reuters, NYT, BBC, CNN, etc.)
//! - News magazines and opinion outlets
//!
//! **Tertiary sources** aggregate or filter other sources:
//! - News aggregators (Google News, Reddit, etc.)

use url::Url;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SourceClassification {
    Primary,
    Secondary,
    Tertiary,
}

impl SourceClassification {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Primary => "primary",
            Self::Secondary => "secondary",
            Self::Tertiary => "tertiary",
        }
    }
}

pub struct SourceClassifier;

impl SourceClassifier {
    const PRIMARY_DOMAINS: &'static [&'static str] = &[
        ".gov",
        ".mil",
        ".edu",
        "prnewswire.com",
        "businesswire.com",
        "globenewswire.com",
        "newswire.com",
        "pressreleasepoint.com",
        "europa.eu",
    ];

    const SECONDARY_DOMAINS: &'static [&'static str] = &[
        "reuters.com",
        "apnews.com",
        "afp.com",
        "nytimes.com",
        "washingtonpost.com",
        "theguardian.com",
        "bbc.com",
        "bbc.co.uk",
        "cnn.com",
        "nbcnews.com",
        "abcnews.go.com",
        "cbsnews.com",
        "npr.org",
        "pbs.org",
        "aljazeera.com",
        "dw.com",
        "france24.com",
        "wsj.com",
        "foxnews.com",
        "huffpost.com",
        "dailykos.com",
        "breitbart.com",
        "thehill.com",
        "politico.com",
        "slate.com",
        "vice.com",
        "buzzfeed.com",
        "buzzfeednews.com",
        "nypost.com",
        "nydailynews.com",
        "latimes.com",
        "chicagotribune.com",
        "bostonglobe.com",
        "usatoday.com",
    ];

    const TERTIARY_DOMAINS: &'static [&'static str] = &[
        "news.google.com",
        "news.ycombinator.com",
        "reddit.com/r/news",
        "bing.com/news",
        "duckduckgo.com",
        "yahoo.com/news",
        "msn.com",
        "news.google",
        "newsbreak.com",
        "listverse.com",
        "upworthy.com",
        "vox.com",
        "salon.com",
        " Alternet",
        "infowars.com",
        "thegatewaypundit.com",
        "dailywire.com",
    ];

    fn matches_domain(host: &str, pattern: &str) -> bool {
        if pattern.starts_with('.') {
            host.ends_with(pattern)
        } else {
            host == pattern || host.ends_with(&format!(".{}", pattern))
        }
    }

    pub fn classify(url: &Url) -> SourceClassification {
        let host = url.host_str().unwrap_or("").to_lowercase();

        if Self::PRIMARY_DOMAINS
            .iter()
            .any(|d| Self::matches_domain(&host, d))
        {
            return SourceClassification::Primary;
        }

        if Self::SECONDARY_DOMAINS
            .iter()
            .any(|d| Self::matches_domain(&host, d))
        {
            return SourceClassification::Secondary;
        }

        if Self::TERTIARY_DOMAINS.iter().any(|d| host.contains(d)) {
            return SourceClassification::Tertiary;
        }

        if host.contains("blog") || host.contains("opinion") || host.contains("commentary") {
            return SourceClassification::Secondary;
        }

        SourceClassification::Secondary
    }

    pub fn is_aggregator(url: &Url) -> bool {
        let host = url.host_str().unwrap_or("").to_lowercase();
        host.contains("news.google")
            || host.contains("news.ycombinator")
            || host.contains("bing.com/news")
            || host.contains("duckduckgo")
            || host.contains("r.jina.ai")
    }

    pub fn classification_confidence(url: &Url, word_count: usize) -> f32 {
        let host = url.host_str().unwrap_or("").to_lowercase();

        let domain_confidence = if Self::PRIMARY_DOMAINS
            .iter()
            .any(|d| Self::matches_domain(&host, d))
        {
            0.9
        } else if Self::SECONDARY_DOMAINS
            .iter()
            .any(|d| Self::matches_domain(&host, d))
        {
            0.7
        } else if Self::TERTIARY_DOMAINS.iter().any(|d| host.contains(d)) {
            0.5
        } else {
            0.4
        };

        let content_confidence = if word_count > 1000 {
            1.0
        } else if word_count > 500 {
            0.9
        } else if word_count > 200 {
            0.7
        } else if word_count > 100 {
            0.5
        } else {
            0.3
        };

        (domain_confidence + content_confidence) / 2.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_primary_sources() {
        assert_eq!(
            SourceClassifier::classify(&Url::parse("https://www.whitehouse.gov/").unwrap()),
            SourceClassification::Primary
        );
        assert_eq!(
            SourceClassifier::classify(&Url::parse("https://www.congress.gov/").unwrap()),
            SourceClassification::Primary
        );
        assert_eq!(
            SourceClassifier::classify(&Url::parse("https://www.harvard.edu/").unwrap()),
            SourceClassification::Primary
        );
        assert_eq!(
            SourceClassifier::classify(&Url::parse("https://www.prnewswire.com/").unwrap()),
            SourceClassification::Primary
        );
        assert_eq!(
            SourceClassifier::classify(&Url::parse("https://www.businesswire.com/").unwrap()),
            SourceClassification::Primary
        );
    }

    #[test]
    fn test_mainstream_not_primary() {
        assert_eq!(
            SourceClassifier::classify(&Url::parse("https://www.reuters.com/world/us/").unwrap()),
            SourceClassification::Secondary
        );
        assert_eq!(
            SourceClassifier::classify(&Url::parse("https://apnews.com/article").unwrap()),
            SourceClassification::Secondary
        );
        assert_eq!(
            SourceClassifier::classify(&Url::parse("https://www.nytimes.com/2024/01/01/").unwrap()),
            SourceClassification::Secondary
        );
        assert_eq!(
            SourceClassifier::classify(&Url::parse("https://www.bbc.com/news").unwrap()),
            SourceClassification::Secondary
        );
        assert_eq!(
            SourceClassifier::classify(&Url::parse("https://www.cnn.com/2024/01/01/").unwrap()),
            SourceClassification::Secondary
        );
    }

    #[test]
    fn test_tertiary_sources() {
        assert_eq!(
            SourceClassifier::classify(
                &Url::parse("https://news.google.com/rss/articles/").unwrap()
            ),
            SourceClassification::Tertiary
        );
    }

    #[test]
    fn test_aggregator_detection() {
        assert!(SourceClassifier::is_aggregator(
            &Url::parse("https://news.google.com/articles/").unwrap()
        ));
        assert!(SourceClassifier::is_aggregator(
            &Url::parse("https://news.ycombinator.com/").unwrap()
        ));
        assert!(!SourceClassifier::is_aggregator(
            &Url::parse("https://reuters.com/").unwrap()
        ));
    }

    #[test]
    fn test_host_matching_exact() {
        assert_eq!(
            SourceClassifier::classify(&Url::parse("https://reuters.com/").unwrap()),
            SourceClassification::Secondary
        );
        assert_eq!(
            SourceClassifier::classify(&Url::parse("https://www.reuters.com/").unwrap()),
            SourceClassification::Secondary
        );
    }

    #[test]
    fn test_host_matching_subdomain() {
        assert_eq!(
            SourceClassifier::classify(&Url::parse("https://www.nytimes.com/").unwrap()),
            SourceClassification::Secondary
        );
        assert_eq!(
            SourceClassifier::classify(&Url::parse("https://news.ycombinator.com/").unwrap()),
            SourceClassification::Tertiary
        );
    }

    #[test]
    fn test_host_matching_false_positive_prevention() {
        assert_eq!(
            SourceClassifier::classify(&Url::parse("https://myreuters.com/").unwrap()),
            SourceClassification::Secondary
        );
        assert_eq!(
            SourceClassifier::classify(&Url::parse("https://fakereuters.news/").unwrap()),
            SourceClassification::Secondary
        );
        assert_eq!(
            SourceClassifier::classify(&Url::parse("https://notthebbc.com/").unwrap()),
            SourceClassification::Secondary
        );
    }

    #[test]
    fn test_government_domain_suffix_matching() {
        assert_eq!(
            SourceClassifier::classify(&Url::parse("https://state.gov/").unwrap()),
            SourceClassification::Primary
        );
        assert_eq!(
            SourceClassifier::classify(&Url::parse("https://www.nasa.gov/").unwrap()),
            SourceClassification::Primary
        );
        assert_eq!(
            SourceClassifier::classify(&Url::parse("https://army.mil/").unwrap()),
            SourceClassification::Primary
        );
    }

    #[test]
    fn test_press_release_domains() {
        assert_eq!(
            SourceClassifier::classify(&Url::parse("https://www.globenewswire.com/").unwrap()),
            SourceClassification::Primary
        );
        assert_eq!(
            SourceClassifier::classify(&Url::parse("https://www.newswire.com/").unwrap()),
            SourceClassification::Primary
        );
    }
}
