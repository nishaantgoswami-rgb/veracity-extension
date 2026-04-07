//! Data types for storage entities.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use url::Url;
use uuid::Uuid;

use crate::analysis::FactConfidence;

/// A stored article with analysis results.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Article {
    /// Unique identifier
    pub id: Uuid,
    /// Owner user ID (None for single-user desktop, Some for multi-tenant web)
    pub user_id: Option<Uuid>,
    /// Original URL
    pub url: Url,
    /// Article title
    pub title: String,
    /// Cleaned article text (after de-fluffing)
    pub text: String,
    /// Original raw text
    pub raw_text: Option<String>,
    /// Author/byline
    pub author: Option<String>,
    /// Publication date
    pub published_at: Option<DateTime<Utc>>,
    /// When this article was fetched
    pub fetched_at: DateTime<Utc>,
    /// Emotional score from de-fluffing (0.0 to 1.0)
    pub emotional_score: f32,
    /// Overall provenance score (0-100)
    pub provenance_score: u8,
    /// Source feed URL (if from RSS)
    pub source_feed: Option<Url>,
    /// When this article was created in the database
    pub created_at: DateTime<Utc>,
}

impl Article {
    /// Create a new article with required fields.
    pub fn new(url: Url, title: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4(),
            user_id: None,
            url,
            title: title.into(),
            text: text.into(),
            raw_text: None,
            author: None,
            published_at: None,
            fetched_at: Utc::now(),
            emotional_score: 0.0,
            provenance_score: 0,
            source_feed: None,
            created_at: Utc::now(),
        }
    }
}

/// A stored claim extracted from an article.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claim {
    /// Unique identifier
    pub id: Uuid,
    /// Subject of the claim (e.g., "Senator Smith")
    pub subject: String,
    /// Predicate/action (e.g., "introduced")
    pub predicate: String,
    /// Object of the claim (e.g., "Bill 2024-456")
    pub object: String,
    /// Date the claim refers to (if applicable)
    pub claim_date: Option<DateTime<Utc>>,
    /// URL to primary source (if found)
    pub primary_source_url: Option<Url>,
    /// Whether this is hearsay
    pub is_hearsay: bool,
    /// Confidence score
    pub confidence: FactConfidence,
    /// Associated article ID
    pub article_id: Uuid,
    /// Associated Community Note ID (if any)
    pub community_note_id: Option<String>,
    /// When this claim was extracted
    pub created_at: DateTime<Utc>,
}

impl Claim {
    /// Create a new claim.
    pub fn new(
        subject: impl Into<String>,
        predicate: impl Into<String>,
        object: impl Into<String>,
        article_id: Uuid,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            subject: subject.into(),
            predicate: predicate.into(),
            object: object.into(),
            claim_date: None,
            primary_source_url: None,
            is_hearsay: false,
            confidence: FactConfidence::Medium,
            article_id,
            community_note_id: None,
            created_at: Utc::now(),
        }
    }

    /// Format as a simple statement.
    pub fn as_statement(&self) -> String {
        format!("{} {} {}", self.subject, self.predicate, self.object)
    }
}

/// A stored evidence chain.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredEvidenceChain {
    /// Unique identifier
    pub id: Uuid,
    /// The claim this chain supports
    pub claim_id: Uuid,
    /// JSON-serialized chain data
    pub chain_data: String,
    /// Overall credibility score
    pub credibility_score: u8,
    /// Whether a primary source was found
    pub has_primary_source: bool,
    /// Maximum depth of the chain
    pub max_depth: u8,
    /// When this chain was created
    pub created_at: DateTime<Utc>,
}

/// How we fetch content from a subscription
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum SubscriptionType {
    /// RSS/Atom feed
    #[default]
    Rss,
    /// Web scraping (for sites without RSS)
    WebScrape,
}

/// A feed subscription.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Subscription {
    /// Unique identifier
    pub id: Uuid,
    /// Owner user ID (None for single-user desktop, Some for multi-tenant web)
    pub user_id: Option<Uuid>,
    /// Feed URL (for RSS) or website URL (for web scraping)
    pub feed_url: Url,
    /// Display name
    pub name: String,
    /// How we fetch content (RSS or web scraping)
    #[serde(default)]
    pub subscription_type: SubscriptionType,
    /// Source type (e.g., "independent", "msm", "substack")
    pub source_type: String,
    /// Associated journalist name (if applicable)
    pub journalist_name: Option<String>,
    /// Topic tags
    pub tags: Vec<String>,
    /// Whether this subscription is active
    pub is_active: bool,
    /// Last successful fetch time
    pub last_fetched: Option<DateTime<Utc>>,
    /// When this subscription was created
    pub created_at: DateTime<Utc>,
}

/// A followed topic for aggregated news.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Topic {
    /// Unique identifier
    pub id: Uuid,
    /// Owner user ID (None for single-user desktop, Some for multi-tenant web)
    pub user_id: Option<Uuid>,
    /// Display name (e.g., "India AI")
    pub name: String,
    /// Search query used to find articles
    pub query: String,
    /// Optional description
    pub description: Option<String>,
    /// Optional icon/emoji
    pub icon: Option<String>,
    /// Whether this topic is active
    pub is_active: bool,
    /// Last time this topic was refreshed
    pub last_refreshed: Option<DateTime<Utc>>,
    /// When this topic was created
    pub created_at: DateTime<Utc>,
}

impl Topic {
    /// Create a new topic.
    pub fn new(name: impl Into<String>, query: impl Into<String>) -> Self {
        let name = name.into();
        let query = query.into();
        Self {
            id: Uuid::new_v4(),
            user_id: None,
            name,
            query,
            description: None,
            icon: None,
            is_active: true,
            last_refreshed: None,
            created_at: Utc::now(),
        }
    }

    /// Create a topic with a description.
    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }
}

impl Subscription {
    /// Create a new RSS subscription.
    pub fn new(feed_url: Url, name: impl Into<String>, source_type: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4(),
            user_id: None,
            feed_url,
            name: name.into(),
            subscription_type: SubscriptionType::Rss,
            source_type: source_type.into(),
            journalist_name: None,
            tags: Vec::new(),
            is_active: true,
            last_fetched: None,
            created_at: Utc::now(),
        }
    }

    /// Create a new web scraping subscription (for sites without RSS).
    pub fn new_web_scrape(
        website_url: Url,
        name: impl Into<String>,
        source_type: impl Into<String>,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            user_id: None,
            feed_url: website_url,
            name: name.into(),
            subscription_type: SubscriptionType::WebScrape,
            source_type: source_type.into(),
            journalist_name: None,
            tags: Vec::new(),
            is_active: true,
            last_fetched: None,
            created_at: Utc::now(),
        }
    }
}

/// A research workspace (durable investigation container).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Workspace {
    /// Unique identifier
    pub id: Uuid,
    /// Owner user ID (None for single-user desktop, Some for multi-tenant web)
    pub user_id: Option<Uuid>,
    /// Display name
    pub name: String,
    /// Optional description
    pub description: Option<String>,
    /// Topic tags associated with this workspace
    pub topics: Vec<String>,
    /// Number of research sessions in this workspace
    pub session_count: i32,
    /// Workspace template type (e.g., "investigation", "monitoring")
    pub template: Option<String>,
    /// Workspace type (e.g., "research") - canonical Block 2 field per ADR-0019
    pub workspace_type: String,
    /// Status of the workspace ("active", "archived", etc.)
    pub status: String,
    /// Whether monitoring is active for this workspace
    pub monitoring_enabled: bool,
    /// Engine status (per ADR-0020)
    pub engine_status: Option<String>,
    /// When this workspace was last reviewed (per ADR-0020)
    pub last_reviewed_at: Option<DateTime<Utc>>,
    /// When this workspace was created
    pub created_at: DateTime<Utc>,
    /// When this workspace was last updated
    pub updated_at: DateTime<Utc>,
}

impl Workspace {
    /// Create a new workspace.
    pub fn new(name: impl Into<String>, description: Option<String>) -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::new_v4(),
            user_id: None,
            name: name.into(),
            description,
            topics: Vec::new(),
            session_count: 0,
            template: None,
            workspace_type: "research".to_string(),
            status: "active".to_string(),
            monitoring_enabled: false,
            engine_status: None,
            last_reviewed_at: None,
            created_at: now,
            updated_at: now,
        }
    }
}

/// Source attached to a workspace.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceSource {
    pub id: String,
    pub workspace_id: String,
    pub url: String,
    pub title: Option<String>,
    pub source_type: Option<String>,
    pub added_at: String,
}

/// An update detected for a monitored workspace source.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceUpdate {
    pub id: Uuid,
    pub workspace_id: Uuid,
    pub source_url: String,
    pub title: Option<String>,
    pub summary: Option<String>,
    pub detected_at: DateTime<Utc>,
    pub acknowledged: bool,
}

/// Note/annotation on a workspace.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceNote {
    pub id: String,
    pub workspace_id: String,
    pub content: String,
    pub note_type: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

/// A read-state record tracking which articles a user has read.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReadState {
    /// Article ID that was read
    pub article_id: Uuid,
    /// Owner user ID (None for single-user desktop)
    pub user_id: Option<Uuid>,
    /// When the article was marked read
    pub read_at: DateTime<Utc>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_article_creation() {
        let url = Url::parse("https://example.com/article").unwrap();
        let article = Article::new(url.clone(), "Test Title", "Article content");

        assert_eq!(article.url, url);
        assert_eq!(article.title, "Test Title");
        assert_eq!(article.emotional_score, 0.0);
    }

    #[test]
    fn test_claim_as_statement() {
        let claim = Claim::new("John", "said", "hello", Uuid::new_v4());
        assert_eq!(claim.as_statement(), "John said hello");
    }

    #[test]
    fn test_subscription_creation() {
        let url = Url::parse("https://example.substack.com/feed").unwrap();
        let sub = Subscription::new(url, "Example Blog", "substack");

        assert!(sub.is_active);
        assert!(sub.tags.is_empty());
    }
}
