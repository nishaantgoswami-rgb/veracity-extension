//! Shared DTOs for the service layer.
//!
//! These types are the interface between the service layer and any frontend
//! (desktop, web API, CLI). They use String-based fields for serialization
//! compatibility and provide From impls from core types.

use serde::{Deserialize, Serialize};
use veracity_core::{
    media::{MediaArtifact as CoreMediaArtifact, TimelineMismatch as CoreTimelineMismatch},
    provenance::{ChainSummary, EvidenceChain},
    storage::Article as CoreArticle,
    storage::Subscription as CoreSubscription,
    storage::SubscriptionType,
    storage::Topic as CoreTopic,
    CatalogEntry,
};

// ============================================================================
// Subscription DTO
// ============================================================================

/// Subscription entry for a feed source (frontend format).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Subscription {
    pub id: String,
    pub feed_url: String,
    pub name: String,
    pub subscription_type: String,
    pub source_type: String,
    pub journalist_name: Option<String>,
    pub tags: Vec<String>,
    pub is_active: bool,
    pub last_fetched: Option<String>,
    pub created_at: String,
}

impl From<CoreSubscription> for Subscription {
    fn from(sub: CoreSubscription) -> Self {
        let subscription_type = match sub.subscription_type {
            SubscriptionType::Rss => "rss".to_string(),
            SubscriptionType::WebScrape => "web_scrape".to_string(),
        };
        Self {
            id: sub.id.to_string(),
            feed_url: sub.feed_url.to_string(),
            name: sub.name,
            subscription_type,
            source_type: sub.source_type,
            journalist_name: sub.journalist_name,
            tags: sub.tags,
            is_active: sub.is_active,
            last_fetched: sub.last_fetched.map(|dt| dt.to_rfc3339()),
            created_at: sub.created_at.to_rfc3339(),
        }
    }
}

// ============================================================================
// Article DTO
// ============================================================================

/// Stored article entry (frontend format).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Article {
    pub id: String,
    pub url: String,
    pub title: String,
    pub text: String,
    pub raw_text: Option<String>,
    pub author: Option<String>,
    pub published_at: Option<String>,
    pub fetched_at: String,
    pub emotional_score: f32,
    pub provenance_score: u8,
    pub source_feed: Option<String>,
}

impl From<CoreArticle> for Article {
    fn from(article: CoreArticle) -> Self {
        Self {
            id: article.id.to_string(),
            url: article.url.to_string(),
            title: article.title,
            text: article.text,
            raw_text: article.raw_text,
            author: article.author,
            published_at: article.published_at.map(|dt| dt.to_rfc3339()),
            fetched_at: article.fetched_at.to_rfc3339(),
            emotional_score: article.emotional_score,
            provenance_score: article.provenance_score,
            source_feed: article.source_feed.map(|u| u.to_string()),
        }
    }
}

/// Input for saving an article.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveArticleInput {
    pub url: String,
    pub title: String,
    pub text: String,
    pub raw_text: Option<String>,
    pub author: Option<String>,
    pub published_at: Option<String>,
    pub emotional_score: f32,
    pub provenance_score: u8,
    pub source_feed: Option<String>,
}

// ============================================================================
// Topic DTO
// ============================================================================

/// Topic entry for a followed topic (frontend format).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Topic {
    pub id: String,
    pub name: String,
    pub query: String,
    pub description: Option<String>,
    pub icon: Option<String>,
    pub is_active: bool,
    pub last_refreshed: Option<String>,
    pub created_at: String,
}

impl From<CoreTopic> for Topic {
    fn from(topic: CoreTopic) -> Self {
        Self {
            id: topic.id.to_string(),
            name: topic.name,
            query: topic.query,
            description: topic.description,
            icon: topic.icon,
            is_active: topic.is_active,
            last_refreshed: topic.last_refreshed.map(|dt| dt.to_rfc3339()),
            created_at: topic.created_at.to_rfc3339(),
        }
    }
}

// ============================================================================
// Feed Discovery DTOs
// ============================================================================

/// Category info for the frontend.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategoryInfo {
    pub id: String,
    pub name: String,
}

/// Discovered feed info.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveredFeedInfo {
    pub url: String,
    pub title: Option<String>,
    pub feed_type: String,
}

/// Web search result info.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebSearchResultInfo {
    pub title: String,
    pub url: String,
    pub description: String,
}

/// A discovered source from web search.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveredSourceInfo {
    pub title: String,
    pub url: String,
    pub description: String,
    pub category: String,
    pub feeds: Option<Vec<DiscoveredFeedInfo>>,
    #[serde(default = "default_true")]
    pub supports_web_scrape: bool,
}

fn default_true() -> bool {
    true
}

/// Categorized web search results.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CategorizedWebResults {
    pub official: Vec<DiscoveredSourceInfo>,
    pub news: Vec<DiscoveredSourceInfo>,
    pub blogs: Vec<DiscoveredSourceInfo>,
    pub community: Vec<DiscoveredSourceInfo>,
    pub other: Vec<DiscoveredSourceInfo>,
}

/// Combined source discovery result.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceDiscoveryResult {
    pub catalog_results: Vec<CatalogEntry>,
    pub web_results: CategorizedWebResults,
}

// ============================================================================
// Analysis DTOs
// ============================================================================

use veracity_core::analysis::DefluffedContent;
use veracity_core::content::ExtractedArticle;

/// Combined result of article extraction and LLM analysis.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArticleAnalysisResult {
    pub extracted: Option<ExtractedArticle>,
    pub llm_analysis: Option<DefluffedContent>,
    pub extraction_error: Option<String>,
    pub llm_available: bool,
}

// ============================================================================
// Provenance DTOs
// ============================================================================

/// Evidence chain info for frontend (serializable version).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvidenceChainInfo {
    pub id: String,
    pub claim: String,
    pub nodes: Vec<EvidenceNodeInfo>,
    pub credibility_score: u8,
    pub has_primary_source: bool,
    pub max_depth: u8,
    pub summary: ChainSummaryInfo,
}

impl From<EvidenceChain> for EvidenceChainInfo {
    fn from(chain: EvidenceChain) -> Self {
        let summary = chain.summary();
        Self {
            id: chain.id.to_string(),
            claim: chain.claim.clone(),
            nodes: chain
                .nodes
                .into_iter()
                .map(EvidenceNodeInfo::from)
                .collect(),
            credibility_score: chain.credibility_score,
            has_primary_source: chain.has_primary_source,
            max_depth: chain.max_depth,
            summary: ChainSummaryInfo::from(summary),
        }
    }
}

/// Evidence node info for frontend.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvidenceNodeInfo {
    pub id: String,
    pub url: String,
    pub title: String,
    pub rank: String,
    pub rank_score: u8,
    pub artifact_type: String,
    pub depth: u8,
}

impl From<veracity_core::provenance::EvidenceNode> for EvidenceNodeInfo {
    fn from(node: veracity_core::provenance::EvidenceNode) -> Self {
        Self {
            id: node.id.to_string(),
            url: node.url.to_string(),
            title: node.title,
            rank: format!("{:?}", node.rank),
            rank_score: node.rank.credibility_score(),
            artifact_type: format!("{:?}", node.artifact_type),
            depth: node.depth,
        }
    }
}

/// Chain summary info for frontend.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChainSummaryInfo {
    pub claim: String,
    pub total_sources: usize,
    pub primary_sources: usize,
    pub max_depth: u8,
    pub credibility_score: u8,
    pub is_verified: bool,
}

impl From<ChainSummary> for ChainSummaryInfo {
    fn from(summary: ChainSummary) -> Self {
        Self {
            claim: summary.claim,
            total_sources: summary.total_sources,
            primary_sources: summary.primary_sources,
            max_depth: summary.max_depth,
            credibility_score: summary.credibility_score,
            is_verified: summary.is_verified,
        }
    }
}

// ============================================================================
// Community Notes DTOs
// ============================================================================

/// Community note info for frontend.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommunityNoteInfo {
    pub note_id: String,
    pub target_url: String,
    pub note_text: String,
    pub status: String,
    pub is_shown: bool,
    pub helpful_count: u32,
    pub not_helpful_count: u32,
    pub helpful_percentage: u32,
    pub summary: String,
    pub helpfulness_display: String,
}

impl From<veracity_core::CommunityNote> for CommunityNoteInfo {
    fn from(note: veracity_core::CommunityNote) -> Self {
        Self {
            note_id: note.note_id.clone(),
            target_url: note.target_url.clone(),
            note_text: note.note_text.clone(),
            status: note.status.display_label().to_string(),
            is_shown: note.is_shown(),
            helpful_count: note.helpful_count,
            not_helpful_count: note.not_helpful_count,
            helpful_percentage: (note.helpful_ratio * 100.0) as u32,
            summary: note.display_summary().to_string(),
            helpfulness_display: note.helpfulness_display(),
        }
    }
}

/// Match result info for frontend.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommunityNoteMatchInfo {
    pub original_url: String,
    pub normalized_url: String,
    pub has_notes: bool,
    pub exact_match: bool,
    pub note_count: usize,
    pub notes: Vec<CommunityNoteInfo>,
    pub best_note: Option<CommunityNoteInfo>,
}

impl From<veracity_core::MatchResult> for CommunityNoteMatchInfo {
    fn from(result: veracity_core::MatchResult) -> Self {
        let best_note = result
            .best_note()
            .map(|n| CommunityNoteInfo::from(n.clone()));
        let has_notes = result.has_notes();
        let note_count = result.notes.len();
        Self {
            original_url: result.original_url,
            normalized_url: result.normalized_url,
            has_notes,
            exact_match: result.exact_match,
            note_count,
            notes: result
                .notes
                .into_iter()
                .map(CommunityNoteInfo::from)
                .collect(),
            best_note,
        }
    }
}

// ============================================================================
// Media DTOs
// ============================================================================

/// Media artifact info for frontend.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaArtifactInfo {
    pub id: String,
    pub url: String,
    pub platform: String,
    pub media_type: String,
    pub upload_date: Option<String>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub duration_secs: Option<f64>,
    pub uploader: Option<String>,
    pub view_count: Option<u64>,
    pub thumbnail_url: Option<String>,
    pub article_id: Option<String>,
    pub detected_at: String,
}

impl From<CoreMediaArtifact> for MediaArtifactInfo {
    fn from(artifact: CoreMediaArtifact) -> Self {
        Self {
            id: artifact.id.to_string(),
            url: artifact.url.to_string(),
            platform: format!("{}", artifact.platform),
            media_type: format!("{:?}", artifact.media_type).to_lowercase(),
            upload_date: artifact.upload_date.map(|dt| dt.to_rfc3339()),
            title: artifact.metadata.title,
            description: artifact.metadata.description,
            duration_secs: artifact.metadata.duration_secs,
            uploader: artifact.metadata.uploader,
            view_count: artifact.metadata.view_count,
            thumbnail_url: artifact.metadata.thumbnail_url,
            article_id: artifact.article_id.map(|id| id.to_string()),
            detected_at: artifact.detected_at.to_rfc3339(),
        }
    }
}

/// Timeline mismatch info for frontend.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimelineMismatchInfo {
    pub media_id: String,
    pub article_id: String,
    pub media_upload_date: String,
    pub article_publish_date: String,
    pub age_difference_days: i64,
    pub severity: String,
    pub explanation: String,
}

impl From<CoreTimelineMismatch> for TimelineMismatchInfo {
    fn from(m: CoreTimelineMismatch) -> Self {
        Self {
            media_id: m.media_id.to_string(),
            article_id: m.article_id.to_string(),
            media_upload_date: m.media_upload_date.to_rfc3339(),
            article_publish_date: m.article_publish_date.to_rfc3339(),
            age_difference_days: m.age_difference_days,
            severity: format!("{:?}", m.severity).to_lowercase(),
            explanation: m.explanation,
        }
    }
}

// ============================================================================
// Settings DTOs
// ============================================================================

/// LLM settings for frontend.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmSettings {
    pub provider: String,
    pub endpoint: String,
    pub has_api_key: bool,
    pub api_key: Option<String>,
    pub model: String,
}

/// LLM connection test result.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmConnectionStatus {
    pub available: bool,
    pub models: Vec<String>,
    pub message: String,
}

/// LLM/Ollama status information.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OllamaStatus {
    pub available: bool,
    pub models: Vec<String>,
    pub default_model: String,
    pub has_default_model: bool,
}

/// SearXNG status information.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearxngStatus {
    pub available: bool,
    pub url: String,
    pub message: String,
}

/// yt-dlp status information.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct YtdlpStatus {
    pub available: bool,
    pub message: String,
}

// ============================================================================
// Research DTOs
// ============================================================================

/// Research mode types.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ResearchMode {
    Research,
    Deep,
    Defluff,
    Primary,
    Compare,
    Corpus,
}

/// A source citation in research output.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResearchSource {
    pub url: String,
    pub title: String,
    pub relevance_score: u8,
    pub provenance_score: u8,
    pub source_type: String,
    pub is_primary: bool,
    pub provenance_label: String,
    #[serde(default)]
    pub is_corpus: bool,
    #[serde(default)]
    pub corpus_type: Option<String>,
}

/// Research result containing answer and sources.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResearchResult {
    pub answer: String,
    pub sources: Vec<ResearchSource>,
    pub mode: String,
    pub processing_time_ms: u64,
    #[serde(default)]
    pub corpus_sources: Vec<CorpusSource>,
    #[serde(default)]
    pub gap_analysis: Option<GapAnalysis>,
}

/// A source from the user's personal corpus.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CorpusSource {
    pub url: String,
    pub title: String,
    pub source_type: String,
    pub relevance_score: u8,
    pub provenance_score: u8,
    pub corpus_type: String,
    pub summary: Option<String>,
    pub fetched_at: Option<String>,
}

/// Analysis of gaps between local corpus and web results.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GapAnalysis {
    pub has_corpus_coverage: bool,
    pub web_only_topics: Vec<String>,
    pub corpus_only_topics: Vec<String>,
    pub recommendation: String,
}

/// Input for a research query.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResearchQueryInput {
    pub query: String,
    pub mode: String,
}

// ============================================================================
// Workspace DTO
// ============================================================================

/// Investigation engine status per ADR-0019 and investigation-engine-integration-contract.
/// This type surfaces investigation-only fields so workspace detail projection can use them directly.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InvestigationEngineStatus {
    /// Engine is running and actively processing
    Active,
    /// Engine is paused (can be resumed)
    Paused,
    /// Engine is starting up
    Starting,
    /// Engine is not running (stopped or never started)
    Stopped,
    /// Engine failed to start (recoverable, workspace still exists)
    StartFailed,
    /// Engine is not available (e.g., Python engine offline)
    Unavailable,
}

impl InvestigationEngineStatus {
    /// Parse from string representation stored in workspace.engine_status
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "active" => Some(Self::Active),
            "paused" => Some(Self::Paused),
            "starting" => Some(Self::Starting),
            "stopped" => Some(Self::Stopped),
            "start_failed" => Some(Self::StartFailed),
            "unavailable" => Some(Self::Unavailable),
            _ => None,
        }
    }

    /// Convert to string for storage in workspace.engine_status
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Paused => "paused",
            Self::Starting => "starting",
            Self::Stopped => "stopped",
            Self::StartFailed => "start_failed",
            Self::Unavailable => "unavailable",
        }
    }
}

impl Default for InvestigationEngineStatus {
    fn default() -> Self {
        Self::Stopped
    }
}

/// Engine status details for investigation workspaces.
/// This struct provides richer status information than the simple engine_status string.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InvestigationEngineStatusDetail {
    /// Current engine status
    pub status: InvestigationEngineStatus,
    /// Number of investigation cycles completed
    pub cycle_count: Option<u32>,
    /// Knowledge graph statistics
    pub knowledge_graph: Option<KnowledgeGraphStats>,
    /// Working model summary
    pub working_model: Option<serde_json::Value>,
    /// Last activity timestamp
    pub last_activity: Option<String>,
}

impl Default for InvestigationEngineStatusDetail {
    fn default() -> Self {
        Self {
            status: InvestigationEngineStatus::Stopped,
            cycle_count: None,
            knowledge_graph: None,
            working_model: None,
            last_activity: None,
        }
    }
}

/// Statistics about the investigation knowledge graph.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KnowledgeGraphStats {
    /// Number of claims extracted
    pub claims: usize,
    /// Number of evidence units
    pub evidence: usize,
    /// Number of sources processed
    pub sources: usize,
    /// Number of connections/relationships
    pub connections: usize,
}

/// Research workspace.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Workspace {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub topics: Vec<String>,
    pub session_count: i32,
    pub template: Option<String>,
    pub workspace_type: String,
    pub status: String,
    pub monitoring_enabled: bool,
    /// Engine status per ADR-0020 and investigation-engine-integration-contract.
    /// For investigation workspaces: "active", "paused", "starting", "stopped", "start_failed", or "unavailable"
    /// For research workspaces: None (engine not applicable)
    pub engine_status: Option<String>,
    pub last_reviewed_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

/// Origin of a workspace promotion (tracks source for re-entry and auditability).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PromotionOrigin {
    pub kind: String,
    pub session_id: Option<String>,
    pub inquiry_id: Option<String>,
    pub source: String,
}

/// Seeded artifact payload for workspace promotion.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeededArtifact {
    pub artifact_type: String,
    pub label: String,
    pub payload: serde_json::Value,
}

/// Seed data for workspace promotion.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PromotionSeed {
    pub query: Option<String>,
    pub summary_seed: Option<String>,
    pub notes: Vec<SeededNote>,
    pub sources: Vec<SeededSource>,
    pub artifacts: Vec<SeededArtifact>,
}

/// A seeded note during workspace promotion.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeededNote {
    pub content: String,
}

/// A seeded source during workspace promotion.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeededSource {
    pub url: String,
    pub title: Option<String>,
}

/// Engine configuration for workspace promotion.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineConfig {
    pub auto_start: bool,
    pub initial_kg: Option<serde_json::Value>,
    pub initial_model: Option<String>,
}

/// Monitoring configuration for workspace promotion.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonitoringConfig {
    pub enabled: bool,
}

/// Request payload for workspace promotion.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PromoteWorkspaceRequest {
    pub workspace_type: String,
    pub template: Option<String>,
    pub title: String,
    pub description: Option<String>,
    pub origin: PromotionOrigin,
    pub seed: Option<PromotionSeed>,
    pub monitoring: MonitoringConfig,
    pub engine: EngineConfig,
}

/// Result of workspace promotion (counts of seeded content and engine state).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PromotionResult {
    pub seeded_sources: usize,
    pub seeded_artifacts: usize,
    pub seeded_notes: usize,
    pub engine_started: bool,
}

/// Summary section for workspace promotion detail.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PromotionDetailSummary {
    pub overview: Option<String>,
    pub focus_areas: Vec<String>,
}

/// Analysis section for workspace promotion detail.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PromotionDetailAnalysis {
    pub primary_claim: Option<String>,
    pub key_findings: Vec<String>,
    pub confidence_level: Option<String>,
}

/// Detail section for workspace promotion response (per contract).
/// Uses empty/omitted defaults rather than fabricating placeholder data.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PromoteWorkspaceDetail {
    pub summary: Option<PromotionDetailSummary>,
    pub analysis: Option<PromotionDetailAnalysis>,
    pub sources: Vec<WorkspaceSourceInfo>,
    pub evidence: Vec<serde_json::Value>,
}

/// Response for workspace promotion endpoint.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PromoteWorkspaceResponse {
    pub workspace: Workspace,
    pub detail: PromoteWorkspaceDetail,
    pub promotion_result: PromotionResult,
}

// ============================================================================
// Workspace Detail DTOs (Canonical Block 2 Shape)
// ============================================================================

/// Summary section for workspace detail response.
/// Provides overview, focus areas, and tags for the workspace.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceDetailSummary {
    /// Optional overview text summarizing the workspace purpose
    pub overview: Option<String>,
    /// Key focus areas/topics for this investigation
    pub focus_areas: Vec<String>,
    /// Tags associated with the workspace
    #[serde(default)]
    pub tags: Vec<String>,
}

impl Default for WorkspaceDetailSummary {
    fn default() -> Self {
        Self {
            overview: None,
            focus_areas: Vec::new(),
            tags: Vec::new(),
        }
    }
}

/// Analysis section for workspace detail response.
/// Contains primary claim, key findings, and confidence assessment.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceDetailAnalysis {
    /// Primary claim or thesis being investigated
    pub primary_claim: Option<String>,
    /// Key findings extracted from sources
    #[serde(default)]
    pub key_findings: Vec<String>,
    /// Confidence level assessment: "low", "medium", or "high"
    pub confidence_level: Option<String>,
}

impl Default for WorkspaceDetailAnalysis {
    fn default() -> Self {
        Self {
            primary_claim: None,
            key_findings: Vec::new(),
            confidence_level: None,
        }
    }
}

/// Evidence item in workspace detail response.
/// Represents a claim or evidence chain associated with the workspace.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceDetailEvidence {
    /// Unique identifier for this evidence
    pub id: String,
    /// The claim text if available
    pub claim: Option<String>,
    /// Credibility score (0-100) if assessed
    pub credibility_score: Option<u8>,
    /// Whether this evidence has a primary source
    #[serde(default)]
    pub has_primary_source: bool,
}

/// Canonical workspace detail response (Block 2 shape).
/// This replaces the count-only detail with explicit sections for summary,
/// analysis, sources, and evidence as required by the new specs.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceDetail {
    /// The workspace metadata (preserved via flatten)
    #[serde(flatten)]
    pub workspace: Workspace,
    /// Summary section with overview and focus areas
    pub summary: WorkspaceDetailSummary,
    /// Analysis section with primary claim and findings
    pub analysis: WorkspaceDetailAnalysis,
    /// Sources attached to this workspace
    #[serde(default)]
    pub sources: Vec<WorkspaceSourceInfo>,
    /// Evidence/claims associated with this workspace
    #[serde(default)]
    pub evidence: Vec<WorkspaceDetailEvidence>,
    /// Count of articles associated with this workspace
    #[serde(default)]
    pub article_count: usize,
}

/// Source attached to a workspace (frontend DTO).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceSourceInfo {
    pub id: String,
    pub workspace_id: String,
    pub url: String,
    pub title: Option<String>,
    pub source_type: Option<String>,
    pub added_at: String,
}

/// Note/annotation on a workspace (frontend DTO).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceNoteInfo {
    pub id: String,
    pub workspace_id: String,
    pub content: String,
    pub note_type: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

// ============================================================================
// Narrative DTOs
// ============================================================================

/// Narrative cluster info for frontend.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NarrativeClusterInfo {
    pub id: usize,
    pub label: String,
    pub description: Option<String>,
    pub article_count: usize,
    pub article_ids: Vec<String>,
    pub representative_titles: Vec<String>,
    pub percentage: f32,
}

impl From<veracity_core::NarrativeCluster> for NarrativeClusterInfo {
    fn from(cluster: veracity_core::NarrativeCluster) -> Self {
        Self {
            id: cluster.id,
            label: cluster.label,
            description: cluster.description,
            article_count: cluster.article_ids.len(),
            article_ids: cluster.article_ids,
            representative_titles: cluster.representative_titles,
            percentage: cluster.percentage,
        }
    }
}

/// Cluster result for frontend.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClusterResultInfo {
    pub clusters: Vec<NarrativeClusterInfo>,
    pub total_articles: usize,
    pub num_clusters: usize,
}

impl From<veracity_core::ClusterResult> for ClusterResultInfo {
    fn from(result: veracity_core::ClusterResult) -> Self {
        Self {
            clusters: result
                .clusters
                .into_iter()
                .map(NarrativeClusterInfo::from)
                .collect(),
            total_articles: result.total_articles,
            num_clusters: result.num_clusters,
        }
    }
}
