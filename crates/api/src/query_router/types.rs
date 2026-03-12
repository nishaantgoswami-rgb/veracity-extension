//! Query Router Types

use serde::{Deserialize, Serialize};

pub type QrResult<T> = Result<T, super::QueryRouterError>;

pub const DEFAULT_ENTITY_TTL_S: u64 = 300;
pub const DEFAULT_THEORY_TTL_S: u64 = 120;
pub const DEFAULT_INFERENCE_TTL_S: u64 = 60;
pub const INFERENCE_SWR_FRACTION: f64 = 0.8;
pub const GRAPH_EVENTS_CHANNEL: &str = "graph:events";
pub const CDC_LAG_KEY: &str = "cdc:health:lag_ms";
pub const CDC_PENDING_KEY: &str = "cdc:health:pending";

#[derive(Clone)]
pub struct QueryRouterConfig {
    pub typedb_read_timeout_ms: u64,
    pub typedb_write_timeout_ms: u64,
    pub pg_timeout_ms: u64,
    pub cache_ttl_evidence_s: u64,
    pub cache_ttl_theories_s: u64,
    pub cache_ttl_inference_s: u64,
    pub cache_ttl_ws_meta_s: u64,
    pub cache_ttl_article_s: u64,
    pub degraded_mode_pg_only: bool,
}

impl Default for QueryRouterConfig {
    fn default() -> Self {
        Self {
            typedb_read_timeout_ms: 15_000,
            typedb_write_timeout_ms: 5_000,
            pg_timeout_ms: 3_000,
            cache_ttl_evidence_s: DEFAULT_ENTITY_TTL_S,
            cache_ttl_theories_s: DEFAULT_THEORY_TTL_S,
            cache_ttl_inference_s: DEFAULT_INFERENCE_TTL_S,
            cache_ttl_ws_meta_s: 600,
            cache_ttl_article_s: 1_800,
            degraded_mode_pg_only: false,
        }
    }
}

/// Every HTTP handler translates its request into one of these variants
/// before calling the router.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum QueryRequest {
    // Category A — PostgreSQL only
    UserProfile {
        user_id: String,
    },
    ArticleContent {
        article_id: String,
        user_id: String,
    },
    FeedConfig {
        user_id: String,
        workspace_id: String,
    },
    Subscription {
        user_id: String,
    },

    // Category B — TypeDB only (simple, depth <= 2)
    EntityLookup {
        entity_id: String,
        user_id: String,
    },
    DirectRelationships {
        entity_id: String,
        user_id: String,
    },
    WorkspaceEvidence {
        workspace_id: String,
        user_id: String,
    },
    WorkingTheories {
        workspace_id: String,
        user_id: String,
    },
    TheoryEvidenceLinks {
        theory_id: String,
        user_id: String,
    },
    EvidenceLifecycle {
        entity_id: String,
        user_id: String,
    },
    CitationGraph {
        document_id: String,
        depth: u8,
        user_id: String,
    },
    TheoryRelationships {
        theory_id: String,
        user_id: String,
    },
    CorroborationCount {
        link_id: String,
        user_id: String,
    },

    // Category C — TypeDB inference (expensive, background jobs)
    InferencePattern {
        pattern: InferencePattern,
        user_id: String,
        scope_hash: String,
    },
    CascadingNegation {
        negated_entity_id: String,
        user_id: String,
    },
    TheoryCompletion {
        theory_id: String,
        user_id: String,
    },

    // Category D — Combined (PG + TypeDB join)
    WorkspaceDetail {
        workspace_id: String,
        user_id: String,
    },
    SourceDocumentView {
        document_id: String,
        workspace_id: String,
        user_id: String,
    },
    EvidenceFeedView {
        workspace_id: String,
        user_id: String,
        limit: i64,
        offset: i64,
    },
    MonitorAlerts {
        user_id: String,
    },
    LlmInteractionProvenance {
        interaction_id: String,
        user_id: String,
    },
    UserEntityGraph {
        user_id: String,
    },
}

/// Routing decision based on query classification
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "route", rename_all = "snake_case")]
pub enum RouteDecision {
    PostgresOnly,
    TypeDBOnly { use_inference: bool },
    Combined { pg_first: bool },
}

/// Inference patterns for TypeDB reasoning engine
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InferencePattern {
    SinglePointOfOrigin,
    CircularCitation,
    ConfirmationDrift,
    NetworkBottleneck,
    EntityConvergence,
    CoordinatedPublication,
}

/// Graph data from TypeDB, potentially partial due to CDC lag
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum GraphData {
    Full(serde_json::Value),
    Unavailable {
        reason: String,
    },
    Partial {
        data: serde_json::Value,
        missing_entities: Vec<String>,
    },
}

/// Metadata about the routing decision and execution
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoutingMetadata {
    pub partial_graph: bool,
    pub graph_lag_ms: Option<u64>,
    pub graph_source: GraphSource,
    pub cache_hit: bool,
    pub query_ms: u64,
}

/// Source of graph data in a response
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GraphSource {
    Typedb,
    Cache,
    Unavailable,
    Partial,
}

/// Standard API response envelope for all query router responses
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiEnvelope<T> {
    pub data: T,
    pub meta: RoutingMetadata,
}

/// Inference job for background processing
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InferenceJob {
    pub job_id: String,
    pub pattern: InferencePattern,
    pub user_id: String,
    pub scope_hash: String,
    pub status: JobStatus,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub completed_at: Option<chrono::DateTime<chrono::Utc>>,
    pub result: Option<serde_json::Value>,
    pub error: Option<String>,
}

/// Status of an inference job
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobStatus {
    Pending,
    Running,
    Completed,
    Failed,
}

/// Server-Sent Events parameters
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EventStreamParams {
    pub workspace_id: String,
}

/// Health status of the PostgreSQL or Redis connection.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DbHealth {
    pub healthy: bool,
    pub latency_ms: u64,
}

/// Health status of the TypeDB connection.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TypeDbHealthDetail {
    pub healthy: bool,
    pub latency_ms: u64,
}

/// CDC replication pipeline health metrics.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CdcHealth {
    pub lag_ms: u64,
    pub consumer_status: String,
    pub pending_events: u64,
}

/// Operation mode reported by the health endpoint.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OperationMode {
    /// All backends (PG + TypeDB + Redis) available.
    Full,
    /// TypeDB unreachable; serving PG-only degraded responses.
    TypedbDegraded,
    /// Killswitch active (`QUERY_ROUTER_PG_ONLY=true`); TypeDB routes disabled.
    PgOnly,
}

/// Structured health report returned by `GET /health/graph`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphHealthReport {
    pub pg: DbHealth,
    pub typedb: TypeDbHealthDetail,
    pub redis: DbHealth,
    pub cdc: CdcHealth,
    pub mode: OperationMode,
}
