//! Repository traits (ports) for storage operations.
//!
//! These traits define the persistence interface. Implementations are provided
//! as adapters (e.g., SQLite, PostgreSQL, in-memory for testing).

use async_trait::async_trait;
use url::Url;
use uuid::Uuid;

use super::types::{
    Article, Claim, StoredEvidenceChain, Subscription, Topic, Workspace, WorkspaceNote,
    WorkspaceSource, WorkspaceUpdate,
};
use crate::media::{MediaArtifact, TimelineMismatch};
use crate::CoreResult;

/// Repository for article storage and retrieval.
#[async_trait]
pub trait ArticleRepository: Send + Sync {
    /// Save a new article.
    async fn save(&self, article: &Article) -> CoreResult<()>;

    /// Update an existing article.
    async fn update(&self, article: &Article) -> CoreResult<()>;

    /// Find an article by ID.
    async fn find_by_id(&self, id: Uuid) -> CoreResult<Option<Article>>;

    /// Find an article by URL.
    async fn find_by_url(&self, url: &Url) -> CoreResult<Option<Article>>;

    /// Get all articles, optionally filtered by source feed.
    async fn find_all(
        &self,
        source_feed: Option<&Url>,
        limit: usize,
        offset: usize,
    ) -> CoreResult<Vec<Article>>;

    /// Delete an article by ID.
    async fn delete(&self, id: Uuid) -> CoreResult<bool>;

    /// Search articles by text content.
    async fn search(&self, query: &str, limit: usize) -> CoreResult<Vec<Article>>;

    /// Count total articles.
    async fn count(&self) -> CoreResult<usize>;
}

/// Repository for claim storage and retrieval.
#[async_trait]
pub trait ClaimRepository: Send + Sync {
    /// Save a new claim.
    async fn save(&self, claim: &Claim) -> CoreResult<()>;

    /// Update an existing claim.
    async fn update(&self, claim: &Claim) -> CoreResult<()>;

    /// Find a claim by ID.
    async fn find_by_id(&self, id: Uuid) -> CoreResult<Option<Claim>>;

    /// Find all claims for an article.
    async fn find_by_article(&self, article_id: Uuid) -> CoreResult<Vec<Claim>>;

    /// Find claims by subject.
    async fn find_by_subject(&self, subject: &str, limit: usize) -> CoreResult<Vec<Claim>>;

    /// Find all hearsay claims.
    async fn find_hearsay(&self, limit: usize, offset: usize) -> CoreResult<Vec<Claim>>;

    /// Delete a claim by ID.
    async fn delete(&self, id: Uuid) -> CoreResult<bool>;

    /// Delete all claims for an article.
    async fn delete_by_article(&self, article_id: Uuid) -> CoreResult<usize>;

    /// Search claims by content.
    async fn search(&self, query: &str, limit: usize) -> CoreResult<Vec<Claim>>;
}

/// Repository for evidence chain storage.
#[async_trait]
pub trait EvidenceChainRepository: Send + Sync {
    /// Save a new evidence chain.
    async fn save(&self, chain: &StoredEvidenceChain) -> CoreResult<()>;

    /// Find an evidence chain by ID.
    async fn find_by_id(&self, id: Uuid) -> CoreResult<Option<StoredEvidenceChain>>;

    /// Find evidence chains for a claim.
    async fn find_by_claim(&self, claim_id: Uuid) -> CoreResult<Vec<StoredEvidenceChain>>;

    /// Find verified chains (with primary sources).
    async fn find_verified(
        &self,
        limit: usize,
        offset: usize,
    ) -> CoreResult<Vec<StoredEvidenceChain>>;

    /// Delete an evidence chain by ID.
    async fn delete(&self, id: Uuid) -> CoreResult<bool>;
}

/// Repository for feed subscription management.
#[async_trait]
pub trait SubscriptionRepository: Send + Sync {
    /// Save a new subscription.
    async fn save(&self, subscription: &Subscription) -> CoreResult<()>;

    /// Update an existing subscription.
    async fn update(&self, subscription: &Subscription) -> CoreResult<()>;

    /// Find a subscription by ID.
    async fn find_by_id(&self, id: Uuid) -> CoreResult<Option<Subscription>>;

    /// Find a subscription by feed URL.
    async fn find_by_url(&self, url: &Url) -> CoreResult<Option<Subscription>>;

    /// Get all active subscriptions.
    async fn find_active(&self) -> CoreResult<Vec<Subscription>>;

    /// Get all subscriptions by source type.
    async fn find_by_source_type(&self, source_type: &str) -> CoreResult<Vec<Subscription>>;

    /// Delete a subscription by ID.
    async fn delete(&self, id: Uuid) -> CoreResult<bool>;

    /// Update the last_fetched timestamp.
    async fn mark_fetched(&self, id: Uuid) -> CoreResult<()>;

    /// Toggle the is_active flag. Returns the new active state.
    async fn toggle_active(&self, id: Uuid, is_active: bool) -> CoreResult<bool>;
}

/// Repository for topic management.
#[async_trait]
pub trait TopicRepository: Send + Sync {
    /// Save a new topic.
    async fn save(&self, topic: &Topic) -> CoreResult<()>;

    /// Find a topic by ID.
    async fn find_by_id(&self, id: Uuid) -> CoreResult<Option<Topic>>;

    /// Find a topic by name (case-insensitive).
    async fn find_by_name(&self, name: &str) -> CoreResult<Option<Topic>>;

    /// Get all active topics.
    async fn find_active(&self) -> CoreResult<Vec<Topic>>;

    /// Delete a topic (soft delete).
    async fn delete(&self, id: Uuid) -> CoreResult<bool>;

    /// Update the last_refreshed timestamp.
    async fn mark_refreshed(&self, id: Uuid) -> CoreResult<()>;

    /// Count active topics.
    async fn count(&self) -> CoreResult<usize>;
}

/// Repository for media artifact storage.
#[async_trait]
pub trait MediaRepository: Send + Sync {
    /// Save a media artifact.
    async fn save(&self, artifact: &MediaArtifact) -> CoreResult<()>;

    /// Find a media artifact by ID.
    async fn find_by_id(&self, id: Uuid) -> CoreResult<Option<MediaArtifact>>;

    /// Find a media artifact by URL.
    async fn find_by_url(&self, url: &str) -> CoreResult<Option<MediaArtifact>>;

    /// Find all media artifacts for an article.
    async fn find_by_article(&self, article_id: Uuid) -> CoreResult<Vec<MediaArtifact>>;

    /// Save a timeline mismatch.
    async fn save_mismatch(&self, mismatch: &TimelineMismatch) -> CoreResult<()>;

    /// Find timeline mismatches for an article.
    async fn find_mismatches_by_article(
        &self,
        article_id: Uuid,
    ) -> CoreResult<Vec<TimelineMismatch>>;
}

/// Repository for workspace management.
#[async_trait]
pub trait WorkspaceRepository: Send + Sync {
    /// Save a new workspace.
    async fn save(&self, workspace: &Workspace) -> CoreResult<()>;

    /// Update an existing workspace.
    async fn update(&self, workspace: &Workspace) -> CoreResult<()>;

    /// Find a workspace by ID.
    async fn find_by_id(&self, id: Uuid) -> CoreResult<Option<Workspace>>;

    /// Get all workspaces for a user (or all for single-user desktop).
    async fn find_all(&self, user_id: Option<Uuid>) -> CoreResult<Vec<Workspace>>;

    /// Delete a workspace by ID.
    async fn delete(&self, id: Uuid) -> CoreResult<bool>;

    /// Get a workspace by its string ID.
    async fn get_by_id(&self, id: &str) -> CoreResult<Option<Workspace>>;

    /// Add a source to a workspace.
    async fn add_source(
        &self,
        workspace_id: &str,
        url: &str,
        title: Option<&str>,
        source_type: Option<&str>,
    ) -> CoreResult<WorkspaceSource>;

    /// Get all sources for a workspace.
    async fn get_sources(&self, workspace_id: &str) -> CoreResult<Vec<WorkspaceSource>>;

    /// Add a note to a workspace.
    async fn add_note(
        &self,
        workspace_id: &str,
        content: &str,
        note_type: Option<&str>,
    ) -> CoreResult<WorkspaceNote>;

    /// Get all notes for a workspace.
    async fn get_notes(&self, workspace_id: &str) -> CoreResult<Vec<WorkspaceNote>>;
}

/// Repository for tracking read/unread article state.
#[async_trait]
pub trait ReadStateRepository: Send + Sync {
    /// Mark an article as read. Returns true if newly marked (false if already read).
    async fn mark_read(&self, article_id: Uuid, user_id: Option<Uuid>) -> CoreResult<bool>;

    /// Mark an article as unread. Returns true if it was previously marked read.
    async fn mark_unread(&self, article_id: Uuid, user_id: Option<Uuid>) -> CoreResult<bool>;

    /// Get recently-read article IDs, newest first.
    async fn get_read_ids(&self, user_id: Option<Uuid>, limit: usize) -> CoreResult<Vec<Uuid>>;

    /// Clear all read history for a user.
    async fn clear_history(&self, user_id: Option<Uuid>) -> CoreResult<usize>;
}

/// Repository for workspace monitoring updates.
#[async_trait]
pub trait MonitorRepository: Send + Sync {
    /// Save a new workspace update.
    async fn save_update(&self, update: &WorkspaceUpdate) -> CoreResult<()>;

    /// Get unacknowledged updates for a workspace.
    async fn get_updates(
        &self,
        workspace_id: Uuid,
        include_acknowledged: bool,
    ) -> CoreResult<Vec<WorkspaceUpdate>>;

    /// Count unacknowledged updates across all workspaces.
    async fn count_unacknowledged(&self) -> CoreResult<usize>;

    /// Acknowledge a single update.
    async fn acknowledge(&self, id: Uuid) -> CoreResult<bool>;

    /// Acknowledge all updates for a workspace.
    async fn acknowledge_all(&self, workspace_id: Uuid) -> CoreResult<usize>;

    /// Get workspaces that have monitoring enabled.
    async fn get_monitored_workspace_ids(&self) -> CoreResult<Vec<Uuid>>;

    /// Toggle monitoring for a workspace.
    async fn toggle_monitoring(&self, workspace_id: Uuid, enabled: bool) -> CoreResult<()>;
}

#[cfg(test)]
mod tests {
    use super::*;

    // Verify traits are object-safe
    fn _assert_object_safe(
        _article: &dyn ArticleRepository,
        _claim: &dyn ClaimRepository,
        _chain: &dyn EvidenceChainRepository,
        _sub: &dyn SubscriptionRepository,
        _topic: &dyn TopicRepository,
        _media: &dyn MediaRepository,
        _workspace: &dyn WorkspaceRepository,
        _read_state: &dyn ReadStateRepository,
        _monitor: &dyn MonitorRepository,
    ) {
    }
}
