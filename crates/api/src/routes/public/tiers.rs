//! Subscription tiers and features routes.

use axum::{
    extract::{Path, Query},
    routing::get,
    Json, Router,
};
use serde::{Deserialize, Serialize};

use crate::error::{ApiError, ApiResult};

pub fn router(state: AppState) -> Router<AppState> {
    Router::new()
        .route("/v1/tiers", get(list_tiers))
        .route("/v1/tiers/{tier}", get(get_tier_info))
        .route("/v1/features", get(list_features))
        .route("/v1/features/check", get(check_feature_access))
        .with_state(state)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SubscriptionTier {
    Anonymous,
    Free,
    Standard,
    Premium,
}

impl SubscriptionTier {
    pub fn parse(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "premium" => Self::Premium,
            "standard" => Self::Standard,
            "free" => Self::Free,
            _ => Self::Anonymous,
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            Self::Anonymous => "Anonymous",
            Self::Free => "Free",
            Self::Standard => "Standard",
            Self::Premium => "Premium",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Feature {
    ReadArticles,
    SearchSources,
    ViewCommunityNotes,
    ManageSubscriptions,
    FollowTopics,
    CloudSync,
    SubmitCommunityNotes,
    RateCommunityNotes,
    HigherRateLimits,
    PriorityProcessing,
    NarrativeClustering,
    CredibilityTracking,
    VideoForensics,
    VideoMetadataExtraction,
    ReverseVideoLookup,
    AdvancedLlmAnalysis,
    BulkProcessing,
    DataExport,
    ApiAccess,
}

impl Feature {
    pub fn minimum_tier(&self) -> SubscriptionTier {
        match self {
            Feature::ReadArticles | Feature::SearchSources | Feature::ViewCommunityNotes => {
                SubscriptionTier::Anonymous
            }
            Feature::ManageSubscriptions
            | Feature::FollowTopics
            | Feature::CloudSync
            | Feature::SubmitCommunityNotes
            | Feature::RateCommunityNotes => SubscriptionTier::Free,
            Feature::HigherRateLimits
            | Feature::PriorityProcessing
            | Feature::NarrativeClustering
            | Feature::CredibilityTracking => SubscriptionTier::Standard,
            Feature::VideoForensics
            | Feature::VideoMetadataExtraction
            | Feature::ReverseVideoLookup
            | Feature::AdvancedLlmAnalysis
            | Feature::BulkProcessing
            | Feature::DataExport
            | Feature::ApiAccess => SubscriptionTier::Premium,
        }
    }

    pub fn description(&self) -> &'static str {
        match self {
            Feature::ReadArticles => "Read articles and news from subscriptions",
            Feature::SearchSources => "Search for news sources and feeds",
            Feature::ViewCommunityNotes => "View community notes on articles",
            Feature::ManageSubscriptions => "Add and manage feed subscriptions",
            Feature::FollowTopics => "Follow topics for aggregated news",
            Feature::CloudSync => "Sync settings and subscriptions across devices",
            Feature::SubmitCommunityNotes => "Submit community notes on articles",
            Feature::RateCommunityNotes => "Rate community notes as helpful or not",
            Feature::HigherRateLimits => "Higher API rate limits (10,000/hour)",
            Feature::PriorityProcessing => "Priority queue for analysis requests",
            Feature::NarrativeClustering => "Group articles by narrative framing",
            Feature::CredibilityTracking => "Track source credibility over time",
            Feature::VideoForensics => "Detect timeline mismatches in embedded videos",
            Feature::VideoMetadataExtraction => "Extract metadata from video URLs",
            Feature::ReverseVideoLookup => "Find original source of video content",
            Feature::AdvancedLlmAnalysis => "Extended LLM analysis with higher token limits",
            Feature::BulkProcessing => "Process multiple articles in batch",
            Feature::DataExport => "Export data to CSV, JSON, or other formats",
            Feature::ApiAccess => "Programmatic API access for integrations",
        }
    }
}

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

fn tier_rate_limits(tier: SubscriptionTier) -> RateLimitsDisplay {
    match tier {
        SubscriptionTier::Anonymous => RateLimitsDisplay {
            requests_per_hour: 60,
            llm_tokens_per_day: "None".to_string(),
            max_concurrent: 2,
        },
        SubscriptionTier::Free => RateLimitsDisplay {
            requests_per_hour: 100,
            llm_tokens_per_day: "10K".to_string(),
            max_concurrent: 5,
        },
        SubscriptionTier::Standard => RateLimitsDisplay {
            requests_per_hour: 1_000,
            llm_tokens_per_day: "100K".to_string(),
            max_concurrent: 10,
        },
        SubscriptionTier::Premium => RateLimitsDisplay {
            requests_per_hour: 10_000,
            llm_tokens_per_day: "1M".to_string(),
            max_concurrent: 25,
        },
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

async fn list_tiers() -> Json<TiersListResponse> {
    let tiers = vec![
        SubscriptionTier::Anonymous,
        SubscriptionTier::Free,
        SubscriptionTier::Standard,
        SubscriptionTier::Premium,
    ];

    let tier_details: Vec<TierDetail> = tiers
        .into_iter()
        .map(|tier| TierDetail {
            id: format!("{:?}", tier).to_lowercase(),
            name: tier.display_name().to_string(),
            description: tier_description(tier).to_string(),
            rate_limits: tier_rate_limits(tier),
            feature_count: Feature::available_at_tier(tier).len(),
            is_paid: matches!(tier, SubscriptionTier::Standard | SubscriptionTier::Premium),
        })
        .collect();

    Json(TiersListResponse {
        tiers: tier_details,
    })
}

async fn get_tier_info(Path(tier_id): Path<String>) -> ApiResult<Json<TierInfoResponse>> {
    let tier = SubscriptionTier::parse(&tier_id);

    if !matches!(
        tier_id.to_lowercase().as_str(),
        "anonymous" | "free" | "standard" | "premium"
    ) {
        return Err(ApiError::BadRequest(format!(
            "Unknown tier '{}'. Valid tiers: anonymous, free, standard, premium",
            tier_id
        )));
    }

    Ok(Json(TierInfoResponse {
        tier: format!("{:?}", tier).to_lowercase(),
        name: tier.display_name().to_string(),
        description: tier_description(tier).to_string(),
        rate_limits: tier_rate_limits(tier),
        features: Feature::available_at_tier(tier)
            .into_iter()
            .map(|f| FeatureInfo {
                id: format!("{:?}", f).to_lowercase(),
                description: f.description().to_string(),
            })
            .collect(),
    }))
}

#[derive(Serialize)]
struct TierInfoResponse {
    tier: String,
    name: String,
    description: String,
    rate_limits: RateLimitsDisplay,
    features: Vec<FeatureInfo>,
}

#[derive(Serialize)]
struct FeatureInfo {
    id: String,
    description: String,
}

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
    feature: String,
    #[serde(default)]
    tier: Option<String>,
}

#[derive(Serialize)]
struct FeatureAccessResult {
    allowed: bool,
    current_tier: String,
    required_tier: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    upgrade_message: Option<String>,
}

async fn check_feature_access(
    Query(query): Query<FeatureCheckQuery>,
) -> ApiResult<Json<FeatureAccessResult>> {
    let feature = parse_feature(&query.feature).ok_or_else(|| {
        ApiError::BadRequest(format!(
            "Unknown feature '{}'. Use GET /v1/features to list all.",
            query.feature
        ))
    })?;

    let tier = query
        .tier
        .as_deref()
        .map(SubscriptionTier::parse)
        .unwrap_or(SubscriptionTier::Anonymous);

    let required_tier = feature.minimum_tier();
    let allowed = tier_to_u8(&tier) >= tier_to_u8(&required_tier);

    let upgrade_message = if !allowed {
        Some(format!(
            "Upgrade to {} to access {}",
            required_tier.display_name(),
            feature.description()
        ))
    } else {
        None
    };

    Ok(Json(FeatureAccessResult {
        allowed,
        current_tier: tier.display_name().to_string(),
        required_tier: required_tier.display_name().to_string(),
        upgrade_message,
    }))
}

fn tier_to_u8(tier: &SubscriptionTier) -> u8 {
    match tier {
        SubscriptionTier::Anonymous => 0,
        SubscriptionTier::Free => 1,
        SubscriptionTier::Standard => 2,
        SubscriptionTier::Premium => 3,
    }
}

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

impl Feature {
    fn available_at_tier(tier: SubscriptionTier) -> Vec<Feature> {
        ALL_FEATURES
            .iter()
            .filter(|f| tier_to_u8(&tier) >= tier_to_u8(&f.minimum_tier()))
            .copied()
            .collect()
    }
}

const ALL_FEATURES: &[Feature] = &[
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

use crate::AppState;
