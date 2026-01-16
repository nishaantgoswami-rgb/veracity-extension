//! Subscription tier definitions and feature gating.
//!
//! Defines the three subscription tiers and what features each has access to:
//! - **Free**: Community Notes, cloud sync, basic rate limits (logged in only)
//! - **Standard**: Higher rate limits, priority processing
//! - **Premium**: Video forensics, advanced compute features
//!
//! Anonymous users (no login) have access to read-only features with strict rate limits.

use serde::{Deserialize, Serialize};

/// Subscription tier levels.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum SubscriptionTier {
    /// Not logged in - read-only access with strict rate limits
    #[default]
    Anonymous,
    /// Free tier - requires login, basic features
    Free,
    /// Standard tier - higher limits, priority processing
    Standard,
    /// Premium tier - all features including video forensics
    Premium,
}

impl SubscriptionTier {
    /// Parse tier from string (e.g., from JWT claim or database).
    pub fn parse(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "premium" => Self::Premium,
            "standard" => Self::Standard,
            "free" => Self::Free,
            _ => Self::Anonymous,
        }
    }

    /// Get the display name for this tier.
    pub fn display_name(&self) -> &'static str {
        match self {
            Self::Anonymous => "Anonymous",
            Self::Free => "Free",
            Self::Standard => "Standard",
            Self::Premium => "Premium",
        }
    }

    /// Check if this tier is logged in (not anonymous).
    pub fn is_logged_in(&self) -> bool {
        !matches!(self, Self::Anonymous)
    }

    /// Check if this tier can access a specific feature.
    pub fn can_access(&self, feature: Feature) -> bool {
        feature.minimum_tier() <= *self
    }
}

/// Features that can be gated by subscription tier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Feature {
    // ============================================================================
    // Read-only features (Anonymous+)
    // ============================================================================
    /// Read articles and news
    ReadArticles,
    /// Search for news sources
    SearchSources,
    /// View public community notes
    ViewCommunityNotes,

    // ============================================================================
    // Free tier features (requires login)
    // ============================================================================
    /// Add and manage subscriptions
    ManageSubscriptions,
    /// Follow topics
    FollowTopics,
    /// Cloud sync of settings/subscriptions
    CloudSync,
    /// Submit community notes
    SubmitCommunityNotes,
    /// Rate/vote on community notes
    RateCommunityNotes,

    // ============================================================================
    // Standard tier features
    // ============================================================================
    /// Higher API rate limits
    HigherRateLimits,
    /// Priority processing queue
    PriorityProcessing,
    /// Advanced narrative clustering
    NarrativeClustering,
    /// Source credibility tracking
    CredibilityTracking,

    // ============================================================================
    // Premium tier features
    // ============================================================================
    /// Video forensics - timeline mismatch detection
    VideoForensics,
    /// Video metadata extraction (requires yt-dlp)
    VideoMetadataExtraction,
    /// Reverse video lookup
    ReverseVideoLookup,
    /// Advanced LLM analysis (higher token limits)
    AdvancedLlmAnalysis,
    /// Bulk article processing
    BulkProcessing,
    /// Export data to various formats
    DataExport,
    /// API access for integrations
    ApiAccess,
}

impl Feature {
    /// Get the minimum tier required to access this feature.
    pub fn minimum_tier(&self) -> SubscriptionTier {
        match self {
            // Anonymous (read-only)
            Feature::ReadArticles => SubscriptionTier::Anonymous,
            Feature::SearchSources => SubscriptionTier::Anonymous,
            Feature::ViewCommunityNotes => SubscriptionTier::Anonymous,

            // Free (requires login)
            Feature::ManageSubscriptions => SubscriptionTier::Free,
            Feature::FollowTopics => SubscriptionTier::Free,
            Feature::CloudSync => SubscriptionTier::Free,
            Feature::SubmitCommunityNotes => SubscriptionTier::Free,
            Feature::RateCommunityNotes => SubscriptionTier::Free,

            // Standard
            Feature::HigherRateLimits => SubscriptionTier::Standard,
            Feature::PriorityProcessing => SubscriptionTier::Standard,
            Feature::NarrativeClustering => SubscriptionTier::Standard,
            Feature::CredibilityTracking => SubscriptionTier::Standard,

            // Premium
            Feature::VideoForensics => SubscriptionTier::Premium,
            Feature::VideoMetadataExtraction => SubscriptionTier::Premium,
            Feature::ReverseVideoLookup => SubscriptionTier::Premium,
            Feature::AdvancedLlmAnalysis => SubscriptionTier::Premium,
            Feature::BulkProcessing => SubscriptionTier::Premium,
            Feature::DataExport => SubscriptionTier::Premium,
            Feature::ApiAccess => SubscriptionTier::Premium,
        }
    }

    /// Get a human-readable description of this feature.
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

    /// Get all features available at a specific tier.
    pub fn available_at_tier(tier: SubscriptionTier) -> Vec<Feature> {
        ALL_FEATURES
            .iter()
            .filter(|f| tier.can_access(**f))
            .copied()
            .collect()
    }
}

/// All available features.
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

/// Rate limit configuration per tier.
#[derive(Debug, Clone)]
pub struct TierRateLimits {
    /// Requests per hour
    pub requests_per_hour: u32,
    /// Burst limit (max requests in short window)
    pub burst_limit: u32,
    /// LLM tokens per day
    pub llm_tokens_per_day: u64,
    /// Max concurrent requests
    pub max_concurrent: u32,
}

impl TierRateLimits {
    /// Get rate limits for a subscription tier.
    pub fn for_tier(tier: SubscriptionTier) -> Self {
        match tier {
            SubscriptionTier::Anonymous => Self {
                requests_per_hour: 60,
                burst_limit: 10,
                llm_tokens_per_day: 0, // No LLM access
                max_concurrent: 2,
            },
            SubscriptionTier::Free => Self {
                requests_per_hour: 100,
                burst_limit: 20,
                llm_tokens_per_day: 10_000,
                max_concurrent: 5,
            },
            SubscriptionTier::Standard => Self {
                requests_per_hour: 1_000,
                burst_limit: 50,
                llm_tokens_per_day: 100_000,
                max_concurrent: 10,
            },
            SubscriptionTier::Premium => Self {
                requests_per_hour: 10_000,
                burst_limit: 100,
                llm_tokens_per_day: 1_000_000,
                max_concurrent: 25,
            },
        }
    }
}

/// Feature access result.
#[derive(Debug, Clone, Serialize)]
pub struct FeatureAccessResult {
    /// Whether access is granted
    pub allowed: bool,
    /// Current user tier
    pub current_tier: SubscriptionTier,
    /// Minimum tier required
    pub required_tier: SubscriptionTier,
    /// Upgrade message if denied
    #[serde(skip_serializing_if = "Option::is_none")]
    pub upgrade_message: Option<String>,
}

impl FeatureAccessResult {
    /// Check if a user can access a feature.
    pub fn check(tier: SubscriptionTier, feature: Feature) -> Self {
        let required_tier = feature.minimum_tier();
        let allowed = tier.can_access(feature);

        let upgrade_message = if !allowed {
            Some(format!(
                "Upgrade to {} to access {}",
                required_tier.display_name(),
                feature.description()
            ))
        } else {
            None
        };

        Self {
            allowed,
            current_tier: tier,
            required_tier,
            upgrade_message,
        }
    }
}

/// Summary of features available to a user.
#[derive(Debug, Clone, Serialize)]
pub struct TierSummary {
    /// Current tier
    pub tier: SubscriptionTier,
    /// Tier display name
    pub tier_name: String,
    /// Rate limits for this tier
    pub rate_limits: TierRateLimitsInfo,
    /// Features available at this tier
    pub features: Vec<FeatureInfo>,
    /// Features that require upgrade
    pub locked_features: Vec<FeatureInfo>,
}

/// Rate limits info for serialization.
#[derive(Debug, Clone, Serialize)]
pub struct TierRateLimitsInfo {
    pub requests_per_hour: u32,
    pub burst_limit: u32,
    pub llm_tokens_per_day: u64,
    pub max_concurrent: u32,
}

impl From<TierRateLimits> for TierRateLimitsInfo {
    fn from(limits: TierRateLimits) -> Self {
        Self {
            requests_per_hour: limits.requests_per_hour,
            burst_limit: limits.burst_limit,
            llm_tokens_per_day: limits.llm_tokens_per_day,
            max_concurrent: limits.max_concurrent,
        }
    }
}

/// Feature info for serialization.
#[derive(Debug, Clone, Serialize)]
pub struct FeatureInfo {
    /// Feature identifier
    pub id: String,
    /// Human-readable description
    pub description: String,
    /// Minimum tier required
    pub minimum_tier: String,
}

impl From<Feature> for FeatureInfo {
    fn from(feature: Feature) -> Self {
        Self {
            id: format!("{:?}", feature).to_lowercase(),
            description: feature.description().to_string(),
            minimum_tier: feature.minimum_tier().display_name().to_string(),
        }
    }
}

impl TierSummary {
    /// Generate a summary for a user's tier.
    pub fn for_tier(tier: SubscriptionTier) -> Self {
        let available: Vec<FeatureInfo> = ALL_FEATURES
            .iter()
            .filter(|f| tier.can_access(**f))
            .map(|f| FeatureInfo::from(*f))
            .collect();

        let locked: Vec<FeatureInfo> = ALL_FEATURES
            .iter()
            .filter(|f| !tier.can_access(**f))
            .map(|f| FeatureInfo::from(*f))
            .collect();

        Self {
            tier,
            tier_name: tier.display_name().to_string(),
            rate_limits: TierRateLimits::for_tier(tier).into(),
            features: available,
            locked_features: locked,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tier_ordering() {
        assert!(SubscriptionTier::Anonymous < SubscriptionTier::Free);
        assert!(SubscriptionTier::Free < SubscriptionTier::Standard);
        assert!(SubscriptionTier::Standard < SubscriptionTier::Premium);
    }

    #[test]
    fn test_tier_parse() {
        assert_eq!(
            SubscriptionTier::parse("premium"),
            SubscriptionTier::Premium
        );
        assert_eq!(
            SubscriptionTier::parse("STANDARD"),
            SubscriptionTier::Standard
        );
        assert_eq!(SubscriptionTier::parse("free"), SubscriptionTier::Free);
        assert_eq!(
            SubscriptionTier::parse("unknown"),
            SubscriptionTier::Anonymous
        );
    }

    #[test]
    fn test_anonymous_features() {
        let tier = SubscriptionTier::Anonymous;
        assert!(tier.can_access(Feature::ReadArticles));
        assert!(tier.can_access(Feature::ViewCommunityNotes));
        assert!(!tier.can_access(Feature::ManageSubscriptions));
        assert!(!tier.can_access(Feature::VideoForensics));
    }

    #[test]
    fn test_free_features() {
        let tier = SubscriptionTier::Free;
        assert!(tier.can_access(Feature::ReadArticles));
        assert!(tier.can_access(Feature::ManageSubscriptions));
        assert!(tier.can_access(Feature::CloudSync));
        assert!(!tier.can_access(Feature::HigherRateLimits));
        assert!(!tier.can_access(Feature::VideoForensics));
    }

    #[test]
    fn test_standard_features() {
        let tier = SubscriptionTier::Standard;
        assert!(tier.can_access(Feature::HigherRateLimits));
        assert!(tier.can_access(Feature::NarrativeClustering));
        assert!(!tier.can_access(Feature::VideoForensics));
    }

    #[test]
    fn test_premium_features() {
        let tier = SubscriptionTier::Premium;
        assert!(tier.can_access(Feature::VideoForensics));
        assert!(tier.can_access(Feature::ApiAccess));
        assert!(tier.can_access(Feature::ReadArticles)); // All lower tier features too
    }

    #[test]
    fn test_feature_access_result() {
        let result = FeatureAccessResult::check(SubscriptionTier::Free, Feature::VideoForensics);
        assert!(!result.allowed);
        assert_eq!(result.required_tier, SubscriptionTier::Premium);
        assert!(result.upgrade_message.is_some());
    }

    #[test]
    fn test_tier_summary() {
        let summary = TierSummary::for_tier(SubscriptionTier::Free);
        assert_eq!(summary.tier, SubscriptionTier::Free);
        assert!(!summary.features.is_empty());
        assert!(!summary.locked_features.is_empty());
    }

    #[test]
    fn test_rate_limits() {
        let anon = TierRateLimits::for_tier(SubscriptionTier::Anonymous);
        let premium = TierRateLimits::for_tier(SubscriptionTier::Premium);

        assert!(anon.requests_per_hour < premium.requests_per_hour);
        assert_eq!(anon.llm_tokens_per_day, 0);
        assert!(premium.llm_tokens_per_day > 0);
    }
}
