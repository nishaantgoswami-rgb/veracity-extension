//! API route handlers.

use axum::{
    extract::{Path, Query, State},
    middleware,
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use veracity_core::community::{normalize_url, CommunityNote};

use crate::auth::{rate_limit_middleware, require_api_key};
use crate::error::{ApiError, ApiResult};
use crate::search::SearchResponse;
use crate::sync::SyncStats;
use crate::tiers::{Feature, FeatureAccessResult, SubscriptionTier, TierRateLimits, TierSummary};
use crate::AppState;

/// Build the API router.
pub fn router(state: AppState) -> Router<AppState> {
    // Public routes with rate limiting
    let public_routes = Router::new()
        .route("/v1/notes", get(find_notes))
        .route("/v1/search", get(search))
        .route("/v1/stats", get(stats))
        // Tier info routes (public, for frontend to know what's available)
        .route("/v1/tiers", get(list_tiers))
        .route("/v1/tiers/{tier}", get(get_tier_info))
        .route("/v1/features", get(list_features))
        .route("/v1/features/check", get(check_feature_access))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            rate_limit_middleware,
        ));

    // Admin routes requiring API key
    let admin_routes =
        Router::new()
            .route("/v1/sync", post(trigger_sync))
            .layer(middleware::from_fn_with_state(
                state.clone(),
                require_api_key,
            ));

    // Health check (no auth, no rate limit)
    Router::new()
        .route("/health", get(health))
        .merge(public_routes)
        .merge(admin_routes)
}

// ============================================================================
// Health Check
// ============================================================================

#[derive(Serialize)]
struct HealthResponse {
    status: String,
    version: String,
}

async fn health() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
    })
}

// ============================================================================
// Search
// ============================================================================

#[derive(Deserialize)]
struct SearchQuery {
    /// Search query string
    q: String,
    /// Maximum number of results (default: 10)
    #[serde(default = "default_limit")]
    limit: usize,
    /// Search category (general, news, etc.)
    #[serde(default)]
    category: Option<String>,
}

fn default_limit() -> usize {
    10
}

async fn search(
    State(state): State<AppState>,
    Query(query): Query<SearchQuery>,
) -> ApiResult<Json<SearchResponse>> {
    if query.q.is_empty() {
        return Err(ApiError::BadRequest("q parameter is required".to_string()));
    }

    if query.q.len() > 500 {
        return Err(ApiError::BadRequest(
            "Query too long (max 500 chars)".to_string(),
        ));
    }

    let limit = query.limit.min(50); // Cap at 50 results

    tracing::debug!(
        query = %query.q,
        limit = limit,
        category = ?query.category,
        "Processing search request"
    );

    let response = state
        .search
        .search(&query.q, limit, query.category.as_deref())
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;

    Ok(Json(response))
}

// ============================================================================
// Notes Lookup
// ============================================================================

#[derive(Deserialize)]
struct NotesQuery {
    url: String,
}

#[derive(Serialize)]
struct NotesResponse {
    /// Original URL that was queried
    original_url: String,
    /// Normalized URL used for lookup
    normalized_url: String,
    /// Whether any notes were found
    has_notes: bool,
    /// Number of notes found
    count: usize,
    /// The notes
    notes: Vec<NoteInfo>,
    /// The best note (highest helpful ratio)
    best_note: Option<NoteInfo>,
}

#[derive(Serialize, Clone)]
struct NoteInfo {
    note_id: String,
    note_text: String,
    status: String,
    is_shown: bool,
    helpful_count: u32,
    not_helpful_count: u32,
    helpful_percentage: u32,
    summary: String,
    helpfulness_display: String,
}

impl From<CommunityNote> for NoteInfo {
    fn from(note: CommunityNote) -> Self {
        Self {
            note_id: note.note_id.clone(),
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

async fn find_notes(
    State(state): State<AppState>,
    Query(query): Query<NotesQuery>,
) -> ApiResult<Json<NotesResponse>> {
    if query.url.is_empty() {
        return Err(ApiError::BadRequest(
            "url parameter is required".to_string(),
        ));
    }

    let normalized = normalize_url(&query.url);

    tracing::debug!(
        original = %query.url,
        normalized = %normalized,
        "Looking up community notes"
    );

    let notes = state.db.find_by_url(&normalized).await?;

    let note_infos: Vec<NoteInfo> = notes.into_iter().map(NoteInfo::from).collect();

    let best_note = note_infos
        .iter()
        .filter(|n| n.is_shown)
        .max_by_key(|n| n.helpful_percentage)
        .or_else(|| note_infos.first())
        .cloned();

    Ok(Json(NotesResponse {
        original_url: query.url,
        normalized_url: normalized,
        has_notes: !note_infos.is_empty(),
        count: note_infos.len(),
        notes: note_infos,
        best_note,
    }))
}

// ============================================================================
// Stats
// ============================================================================

#[derive(Serialize)]
struct StatsResponse {
    total_notes: i64,
    helpful_notes: i64,
    version: String,
}

async fn stats(State(state): State<AppState>) -> ApiResult<Json<StatsResponse>> {
    let total = state.db.count().await?;
    let helpful = state.db.count_helpful().await?;

    Ok(Json(StatsResponse {
        total_notes: total,
        helpful_notes: helpful,
        version: env!("CARGO_PKG_VERSION").to_string(),
    }))
}

// ============================================================================
// Sync
// ============================================================================

#[derive(Deserialize)]
struct SyncQuery {
    /// Optional date to sync (format: YYYY/MM/DD)
    date: Option<String>,
}

#[derive(Serialize)]
struct SyncResponse {
    success: bool,
    stats: Option<SyncStats>,
    error: Option<String>,
}

async fn trigger_sync(
    State(state): State<AppState>,
    Query(query): Query<SyncQuery>,
) -> ApiResult<Json<SyncResponse>> {
    tracing::info!(date = ?query.date, "Sync triggered via API");

    // Find latest date if not specified
    let date = match &query.date {
        Some(d) => d.clone(),
        None => match state.sync_worker.find_latest_date().await {
            Ok(d) => d,
            Err(e) => {
                return Ok(Json(SyncResponse {
                    success: false,
                    stats: None,
                    error: Some(format!("Failed to find latest data date: {}", e)),
                }));
            }
        },
    };

    match state.sync_worker.sync(Some(&date)).await {
        Ok(stats) => Ok(Json(SyncResponse {
            success: true,
            stats: Some(stats),
            error: None,
        })),
        Err(e) => Ok(Json(SyncResponse {
            success: false,
            stats: None,
            error: Some(e.to_string()),
        })),
    }
}

// ============================================================================
// Tier & Feature Endpoints
// ============================================================================

/// All available tiers with their features and rate limits.
#[derive(Serialize)]
struct TiersListResponse {
    tiers: Vec<TierDetail>,
}

#[derive(Serialize)]
struct TierDetail {
    id: String,
    name: String,
    description: String,
    rate_limits: RateLimitsDisplay,
    feature_count: usize,
    is_paid: bool,
}

#[derive(Serialize)]
struct RateLimitsDisplay {
    requests_per_hour: u32,
    llm_tokens_per_day: String,
    max_concurrent: u32,
}

impl From<TierRateLimits> for RateLimitsDisplay {
    fn from(limits: TierRateLimits) -> Self {
        Self {
            requests_per_hour: limits.requests_per_hour,
            llm_tokens_per_day: format_tokens(limits.llm_tokens_per_day),
            max_concurrent: limits.max_concurrent,
        }
    }
}

fn format_tokens(tokens: u64) -> String {
    if tokens == 0 {
        "None".to_string()
    } else if tokens >= 1_000_000 {
        format!("{}M", tokens / 1_000_000)
    } else if tokens >= 1_000 {
        format!("{}K", tokens / 1_000)
    } else {
        tokens.to_string()
    }
}

fn tier_description(tier: SubscriptionTier) -> &'static str {
    match tier {
        SubscriptionTier::Anonymous => "Read-only access without login",
        SubscriptionTier::Free => "Basic features with account login",
        SubscriptionTier::Standard => "Enhanced features with higher limits",
        SubscriptionTier::Premium => "Full access including video forensics",
    }
}

/// GET /v1/tiers - List all subscription tiers
async fn list_tiers() -> Json<TiersListResponse> {
    let tiers = vec![
        SubscriptionTier::Anonymous,
        SubscriptionTier::Free,
        SubscriptionTier::Standard,
        SubscriptionTier::Premium,
    ];

    let tier_details: Vec<TierDetail> = tiers
        .into_iter()
        .map(|tier| {
            let limits = TierRateLimits::for_tier(tier);
            let features = Feature::available_at_tier(tier);
            TierDetail {
                id: format!("{:?}", tier).to_lowercase(),
                name: tier.display_name().to_string(),
                description: tier_description(tier).to_string(),
                rate_limits: limits.into(),
                feature_count: features.len(),
                is_paid: matches!(tier, SubscriptionTier::Standard | SubscriptionTier::Premium),
            }
        })
        .collect();

    Json(TiersListResponse {
        tiers: tier_details,
    })
}

/// GET /v1/tiers/:tier - Get details for a specific tier
async fn get_tier_info(Path(tier_id): Path<String>) -> ApiResult<Json<TierSummary>> {
    let tier = SubscriptionTier::parse(&tier_id);

    // If they requested something specific but got Anonymous (default), it's invalid
    if !matches!(
        tier_id.to_lowercase().as_str(),
        "anonymous" | "free" | "standard" | "premium"
    ) {
        return Err(ApiError::BadRequest(format!(
            "Unknown tier '{}'. Valid tiers: anonymous, free, standard, premium",
            tier_id
        )));
    }

    Ok(Json(TierSummary::for_tier(tier)))
}

/// Feature list response.
#[derive(Serialize)]
struct FeaturesListResponse {
    features: Vec<FeatureDetail>,
}

#[derive(Serialize)]
struct FeatureDetail {
    id: String,
    description: String,
    minimum_tier: String,
    category: String,
}

fn feature_category(feature: Feature) -> &'static str {
    match feature {
        Feature::ReadArticles | Feature::SearchSources | Feature::ViewCommunityNotes => "read_only",
        Feature::ManageSubscriptions
        | Feature::FollowTopics
        | Feature::CloudSync
        | Feature::SubmitCommunityNotes
        | Feature::RateCommunityNotes => "basic",
        Feature::HigherRateLimits
        | Feature::PriorityProcessing
        | Feature::NarrativeClustering
        | Feature::CredibilityTracking => "analysis",
        Feature::VideoForensics
        | Feature::VideoMetadataExtraction
        | Feature::ReverseVideoLookup
        | Feature::AdvancedLlmAnalysis
        | Feature::BulkProcessing
        | Feature::DataExport
        | Feature::ApiAccess => "premium",
    }
}

/// GET /v1/features - List all available features
async fn list_features() -> Json<FeaturesListResponse> {
    let all_features = vec![
        Feature::ReadArticles,
        Feature::SearchSources,
        Feature::ViewCommunityNotes,
        Feature::ManageSubscriptions,
        Feature::FollowTopics,
        Feature::CloudSync,
        Feature::SubmitCommunityNotes,
        Feature::RateCommunityNotes,
        Feature::HigherRateLimits,
        Feature::PriorityProcessing,
        Feature::NarrativeClustering,
        Feature::CredibilityTracking,
        Feature::VideoForensics,
        Feature::VideoMetadataExtraction,
        Feature::ReverseVideoLookup,
        Feature::AdvancedLlmAnalysis,
        Feature::BulkProcessing,
        Feature::DataExport,
        Feature::ApiAccess,
    ];

    let features: Vec<FeatureDetail> = all_features
        .into_iter()
        .map(|f| FeatureDetail {
            id: format!("{:?}", f).to_lowercase(),
            description: f.description().to_string(),
            minimum_tier: f.minimum_tier().display_name().to_string(),
            category: feature_category(f).to_string(),
        })
        .collect();

    Json(FeaturesListResponse { features })
}

#[derive(Deserialize)]
struct FeatureCheckQuery {
    /// Feature to check (e.g., "video_forensics")
    feature: String,
    /// User's tier (if not provided, assumes anonymous)
    #[serde(default)]
    tier: Option<String>,
}

/// GET /v1/features/check?feature=video_forensics&tier=free
async fn check_feature_access(
    Query(query): Query<FeatureCheckQuery>,
) -> ApiResult<Json<FeatureAccessResult>> {
    // Parse the feature from string
    let feature = parse_feature(&query.feature).ok_or_else(|| {
        ApiError::BadRequest(format!(
            "Unknown feature '{}'. Use GET /v1/features to list all.",
            query.feature
        ))
    })?;

    // Parse tier (default to anonymous)
    let tier = query
        .tier
        .as_deref()
        .map(SubscriptionTier::parse)
        .unwrap_or(SubscriptionTier::Anonymous);

    Ok(Json(FeatureAccessResult::check(tier, feature)))
}

/// Parse feature from string identifier.
fn parse_feature(s: &str) -> Option<Feature> {
    match s.to_lowercase().replace('-', "_").as_str() {
        "read_articles" | "readarticles" => Some(Feature::ReadArticles),
        "search_sources" | "searchsources" => Some(Feature::SearchSources),
        "view_community_notes" | "viewcommunitynotes" => Some(Feature::ViewCommunityNotes),
        "manage_subscriptions" | "managesubscriptions" => Some(Feature::ManageSubscriptions),
        "follow_topics" | "followtopics" => Some(Feature::FollowTopics),
        "cloud_sync" | "cloudsync" => Some(Feature::CloudSync),
        "submit_community_notes" | "submitcommunitynotes" => Some(Feature::SubmitCommunityNotes),
        "rate_community_notes" | "ratecommunitynotes" => Some(Feature::RateCommunityNotes),
        "higher_rate_limits" | "higherratelimits" => Some(Feature::HigherRateLimits),
        "priority_processing" | "priorityprocessing" => Some(Feature::PriorityProcessing),
        "narrative_clustering" | "narrativeclustering" => Some(Feature::NarrativeClustering),
        "credibility_tracking" | "credibilitytracking" => Some(Feature::CredibilityTracking),
        "video_forensics" | "videoforensics" => Some(Feature::VideoForensics),
        "video_metadata_extraction" | "videometadataextraction" => {
            Some(Feature::VideoMetadataExtraction)
        }
        "reverse_video_lookup" | "reversevideolookup" => Some(Feature::ReverseVideoLookup),
        "advanced_llm_analysis" | "advancedllmanalysis" => Some(Feature::AdvancedLlmAnalysis),
        "bulk_processing" | "bulkprocessing" => Some(Feature::BulkProcessing),
        "data_export" | "dataexport" => Some(Feature::DataExport),
        "api_access" | "apiaccess" => Some(Feature::ApiAccess),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_note_info_from() {
        let note = CommunityNote::new("id1", "https://example.com", "Test note text");
        let info = NoteInfo::from(note);

        assert_eq!(info.note_id, "id1");
        assert_eq!(info.helpful_percentage, 0);
    }

    #[test]
    fn test_parse_feature() {
        assert_eq!(
            parse_feature("video_forensics"),
            Some(Feature::VideoForensics)
        );
        assert_eq!(
            parse_feature("VideoForensics"),
            Some(Feature::VideoForensics)
        );
        assert_eq!(
            parse_feature("video-forensics"),
            Some(Feature::VideoForensics)
        );
        assert_eq!(parse_feature("cloud_sync"), Some(Feature::CloudSync));
        assert_eq!(parse_feature("unknown"), None);
    }

    #[test]
    fn test_format_tokens() {
        assert_eq!(format_tokens(0), "None");
        assert_eq!(format_tokens(500), "500");
        assert_eq!(format_tokens(10_000), "10K");
        assert_eq!(format_tokens(1_000_000), "1M");
    }

    #[test]
    fn test_tier_description() {
        assert!(!tier_description(SubscriptionTier::Anonymous).is_empty());
        assert!(!tier_description(SubscriptionTier::Premium).is_empty());
    }
}
