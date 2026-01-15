//! Curated catalog of news sources with their RSS feeds

use serde::{Deserialize, Serialize};

/// Category of news source
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    /// Major news wire services (AP, Reuters, AFP)
    WireService,
    /// Mainstream media outlets
    Mainstream,
    /// Independent/investigative journalism
    Independent,
    /// Technology news
    Technology,
    /// Business/finance news
    Business,
    /// Science news
    Science,
    /// Politics/policy focused
    Politics,
    /// International/world news
    World,
    /// Substacks and individual journalists
    Newsletter,
    /// Government sources (official releases)
    Government,
    /// Fact-checking organizations
    FactCheck,
}

impl Category {
    pub fn display_name(&self) -> &'static str {
        match self {
            Category::WireService => "Wire Services",
            Category::Mainstream => "Mainstream Media",
            Category::Independent => "Independent",
            Category::Technology => "Technology",
            Category::Business => "Business",
            Category::Science => "Science",
            Category::Politics => "Politics",
            Category::World => "World News",
            Category::Newsletter => "Newsletters",
            Category::Government => "Government",
            Category::FactCheck => "Fact Checkers",
        }
    }

    pub fn all() -> &'static [Category] {
        &[
            Category::WireService,
            Category::Mainstream,
            Category::Independent,
            Category::Technology,
            Category::Business,
            Category::Science,
            Category::Politics,
            Category::World,
            Category::Newsletter,
            Category::Government,
            Category::FactCheck,
        ]
    }
}

/// A single entry in the feed catalog
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogEntry {
    /// Unique identifier
    pub id: String,
    /// Display name of the source
    pub name: String,
    /// RSS/Atom feed URL
    pub feed_url: String,
    /// Website URL
    pub website_url: String,
    /// Short description
    pub description: String,
    /// Primary category
    pub category: Category,
    /// Additional categories/tags
    pub tags: Vec<String>,
    /// Country/region of origin
    pub region: Option<String>,
    /// Language code (e.g., "en", "es")
    pub language: String,
    /// URL to logo/icon
    pub icon_url: Option<String>,
    /// Is this a popular/featured source?
    pub featured: bool,
}

/// Curated catalog of news sources
pub struct FeedCatalog {
    entries: Vec<CatalogEntry>,
}

impl FeedCatalog {
    /// Create catalog with built-in sources
    pub fn new() -> Self {
        Self {
            entries: Self::builtin_sources(),
        }
    }

    /// Search sources by name (case-insensitive)
    pub fn search(&self, query: &str) -> Vec<&CatalogEntry> {
        let query_lower = query.to_lowercase();
        self.entries
            .iter()
            .filter(|e| {
                e.name.to_lowercase().contains(&query_lower)
                    || e.description.to_lowercase().contains(&query_lower)
                    || e.tags
                        .iter()
                        .any(|t| t.to_lowercase().contains(&query_lower))
            })
            .collect()
    }

    /// Get all sources in a category
    pub fn by_category(&self, category: Category) -> Vec<&CatalogEntry> {
        self.entries
            .iter()
            .filter(|e| e.category == category)
            .collect()
    }

    /// Get featured/popular sources
    pub fn featured(&self) -> Vec<&CatalogEntry> {
        self.entries.iter().filter(|e| e.featured).collect()
    }

    /// Get all entries
    pub fn all(&self) -> &[CatalogEntry] {
        &self.entries
    }

    /// Built-in curated sources
    fn builtin_sources() -> Vec<CatalogEntry> {
        vec![
            // === Wire Services ===
            // Note: Major wire services (Reuters, AP, AFP) have discontinued public RSS feeds.
            // Using Google News RSS as a workaround to aggregate their content.
            CatalogEntry {
                id: "reuters".into(),
                name: "Reuters".into(),
                feed_url: "https://news.google.com/rss/search?q=site:reuters.com&hl=en-US&gl=US&ceid=US:en".into(),
                website_url: "https://www.reuters.com".into(),
                description: "International news wire service (via Google News)".into(),
                category: Category::WireService,
                tags: vec!["breaking".into(), "international".into()],
                region: Some("Global".into()),
                language: "en".into(),
                icon_url: None,
                featured: true,
            },
            CatalogEntry {
                id: "ap-news".into(),
                name: "Associated Press".into(),
                feed_url: "https://news.google.com/rss/search?q=site:apnews.com&hl=en-US&gl=US&ceid=US:en".into(),
                website_url: "https://apnews.com".into(),
                description: "American news wire service (via Google News)".into(),
                category: Category::WireService,
                tags: vec!["breaking".into(), "us".into()],
                region: Some("US".into()),
                language: "en".into(),
                icon_url: None,
                featured: true,
            },
            CatalogEntry {
                id: "afp".into(),
                name: "AFP (Agence France-Presse)".into(),
                feed_url: "https://news.google.com/rss/search?q=site:afp.com&hl=en-US&gl=US&ceid=US:en".into(),
                website_url: "https://www.afp.com".into(),
                description: "French international news agency (via Google News)".into(),
                category: Category::WireService,
                tags: vec!["international".into(), "europe".into()],
                region: Some("Global".into()),
                language: "en".into(),
                icon_url: None,
                featured: true,
            },
            // === Independent / Investigative ===
            CatalogEntry {
                id: "propublica".into(),
                name: "ProPublica".into(),
                feed_url: "https://www.propublica.org/feeds/propublica/main".into(),
                website_url: "https://www.propublica.org".into(),
                description: "Nonprofit investigative journalism".into(),
                category: Category::Independent,
                tags: vec!["investigative".into(), "nonprofit".into()],
                region: Some("US".into()),
                language: "en".into(),
                icon_url: None,
                featured: true,
            },
            CatalogEntry {
                id: "the-intercept".into(),
                name: "The Intercept".into(),
                feed_url: "https://theintercept.com/feed/?rss".into(),
                website_url: "https://theintercept.com".into(),
                description: "Adversarial journalism".into(),
                category: Category::Independent,
                tags: vec!["investigative".into(), "national-security".into()],
                region: Some("US".into()),
                language: "en".into(),
                icon_url: None,
                featured: true,
            },
            CatalogEntry {
                id: "bellingcat".into(),
                name: "Bellingcat".into(),
                feed_url: "https://www.bellingcat.com/feed/".into(),
                website_url: "https://www.bellingcat.com".into(),
                description: "Open source intelligence and investigations".into(),
                category: Category::Independent,
                tags: vec!["osint".into(), "investigations".into()],
                region: Some("Global".into()),
                language: "en".into(),
                icon_url: None,
                featured: true,
            },
            // === Mainstream ===
            CatalogEntry {
                id: "nyt".into(),
                name: "The New York Times".into(),
                feed_url: "https://rss.nytimes.com/services/xml/rss/nyt/HomePage.xml".into(),
                website_url: "https://www.nytimes.com".into(),
                description: "American newspaper of record".into(),
                category: Category::Mainstream,
                tags: vec!["us".into(), "newspaper".into()],
                region: Some("US".into()),
                language: "en".into(),
                icon_url: None,
                featured: true,
            },
            CatalogEntry {
                id: "guardian".into(),
                name: "The Guardian".into(),
                feed_url: "https://www.theguardian.com/world/rss".into(),
                website_url: "https://www.theguardian.com".into(),
                description: "British daily newspaper".into(),
                category: Category::Mainstream,
                tags: vec!["uk".into(), "newspaper".into()],
                region: Some("UK".into()),
                language: "en".into(),
                icon_url: None,
                featured: true,
            },
            CatalogEntry {
                id: "bbc".into(),
                name: "BBC News".into(),
                feed_url: "https://feeds.bbci.co.uk/news/rss.xml".into(),
                website_url: "https://www.bbc.com/news".into(),
                description: "British public broadcaster".into(),
                category: Category::Mainstream,
                tags: vec!["uk".into(), "broadcast".into()],
                region: Some("UK".into()),
                language: "en".into(),
                icon_url: None,
                featured: true,
            },
            CatalogEntry {
                id: "npr".into(),
                name: "NPR News".into(),
                feed_url: "https://feeds.npr.org/1001/rss.xml".into(),
                website_url: "https://www.npr.org".into(),
                description: "American public radio".into(),
                category: Category::Mainstream,
                tags: vec!["us".into(), "radio".into()],
                region: Some("US".into()),
                language: "en".into(),
                icon_url: None,
                featured: true,
            },
            // === Technology ===
            CatalogEntry {
                id: "ars-technica".into(),
                name: "Ars Technica".into(),
                feed_url: "https://feeds.arstechnica.com/arstechnica/index".into(),
                website_url: "https://arstechnica.com".into(),
                description: "Technology news and analysis".into(),
                category: Category::Technology,
                tags: vec!["tech".into(), "science".into()],
                region: Some("US".into()),
                language: "en".into(),
                icon_url: None,
                featured: true,
            },
            CatalogEntry {
                id: "wired".into(),
                name: "Wired".into(),
                feed_url: "https://www.wired.com/feed/rss".into(),
                website_url: "https://www.wired.com".into(),
                description: "Technology and culture".into(),
                category: Category::Technology,
                tags: vec!["tech".into(), "culture".into()],
                region: Some("US".into()),
                language: "en".into(),
                icon_url: None,
                featured: false,
            },
            CatalogEntry {
                id: "the-verge".into(),
                name: "The Verge".into(),
                feed_url: "https://www.theverge.com/rss/index.xml".into(),
                website_url: "https://www.theverge.com".into(),
                description: "Technology news and media".into(),
                category: Category::Technology,
                tags: vec!["tech".into(), "gadgets".into()],
                region: Some("US".into()),
                language: "en".into(),
                icon_url: None,
                featured: false,
            },
            CatalogEntry {
                id: "hacker-news".into(),
                name: "Hacker News".into(),
                feed_url: "https://hnrss.org/frontpage".into(),
                website_url: "https://news.ycombinator.com".into(),
                description: "Tech community news aggregator".into(),
                category: Category::Technology,
                tags: vec!["tech".into(), "startups".into()],
                region: Some("US".into()),
                language: "en".into(),
                icon_url: None,
                featured: true,
            },
            // === Fact Checking ===
            CatalogEntry {
                id: "snopes".into(),
                name: "Snopes".into(),
                feed_url: "https://www.snopes.com/feed/".into(),
                website_url: "https://www.snopes.com".into(),
                description: "Fact-checking and debunking".into(),
                category: Category::FactCheck,
                tags: vec!["fact-check".into(), "debunking".into()],
                region: Some("US".into()),
                language: "en".into(),
                icon_url: None,
                featured: true,
            },
            CatalogEntry {
                id: "politifact".into(),
                name: "PolitiFact".into(),
                feed_url: "https://www.politifact.com/rss/all/".into(),
                website_url: "https://www.politifact.com".into(),
                description: "Political fact-checking".into(),
                category: Category::FactCheck,
                tags: vec!["fact-check".into(), "politics".into()],
                region: Some("US".into()),
                language: "en".into(),
                icon_url: None,
                featured: true,
            },
            // === Business ===
            CatalogEntry {
                id: "bloomberg".into(),
                name: "Bloomberg".into(),
                feed_url: "https://feeds.bloomberg.com/markets/news.rss".into(),
                website_url: "https://www.bloomberg.com".into(),
                description: "Business and markets news".into(),
                category: Category::Business,
                tags: vec!["finance".into(), "markets".into()],
                region: Some("US".into()),
                language: "en".into(),
                icon_url: None,
                featured: true,
            },
            CatalogEntry {
                id: "ft".into(),
                name: "Financial Times".into(),
                feed_url: "https://www.ft.com/rss/home/international".into(),
                website_url: "https://www.ft.com".into(),
                description: "Business and financial news".into(),
                category: Category::Business,
                tags: vec!["finance".into(), "uk".into()],
                region: Some("UK".into()),
                language: "en".into(),
                icon_url: None,
                featured: false,
            },
            // === Science ===
            CatalogEntry {
                id: "nature".into(),
                name: "Nature News".into(),
                feed_url: "https://www.nature.com/nature.rss".into(),
                website_url: "https://www.nature.com".into(),
                description: "Scientific journal news".into(),
                category: Category::Science,
                tags: vec!["science".into(), "research".into()],
                region: Some("Global".into()),
                language: "en".into(),
                icon_url: None,
                featured: true,
            },
            CatalogEntry {
                id: "science-mag".into(),
                name: "Science Magazine".into(),
                feed_url: "https://www.science.org/rss/news_current.xml".into(),
                website_url: "https://www.science.org".into(),
                description: "AAAS science news".into(),
                category: Category::Science,
                tags: vec!["science".into(), "research".into()],
                region: Some("US".into()),
                language: "en".into(),
                icon_url: None,
                featured: true,
            },
            // === World / International ===
            CatalogEntry {
                id: "al-jazeera".into(),
                name: "Al Jazeera English".into(),
                feed_url: "https://www.aljazeera.com/xml/rss/all.xml".into(),
                website_url: "https://www.aljazeera.com".into(),
                description: "Qatar-based news network".into(),
                category: Category::World,
                tags: vec!["international".into(), "middle-east".into()],
                region: Some("Qatar".into()),
                language: "en".into(),
                icon_url: None,
                featured: true,
            },
            CatalogEntry {
                id: "dw".into(),
                name: "Deutsche Welle".into(),
                feed_url: "https://rss.dw.com/rdf/rss-en-all".into(),
                website_url: "https://www.dw.com".into(),
                description: "German international broadcaster".into(),
                category: Category::World,
                tags: vec!["international".into(), "europe".into()],
                region: Some("Germany".into()),
                language: "en".into(),
                icon_url: None,
                featured: false,
            },
        ]
    }
}

impl Default for FeedCatalog {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_search_by_name() {
        let catalog = FeedCatalog::new();
        let results = catalog.search("reuters");
        assert!(!results.is_empty());
        assert!(results.iter().any(|e| e.id == "reuters"));
    }

    #[test]
    fn test_search_by_tag() {
        let catalog = FeedCatalog::new();
        let results = catalog.search("investigative");
        assert!(results.iter().any(|e| e.id == "propublica"));
    }

    #[test]
    fn test_by_category() {
        let catalog = FeedCatalog::new();
        let wire_services = catalog.by_category(Category::WireService);
        assert!(wire_services.len() >= 2);
        assert!(wire_services
            .iter()
            .all(|e| e.category == Category::WireService));
    }

    #[test]
    fn test_featured() {
        let catalog = FeedCatalog::new();
        let featured = catalog.featured();
        assert!(!featured.is_empty());
        assert!(featured.iter().all(|e| e.featured));
    }
}
