# Block 4a: Types & Route Classifier

## Overview

Create the foundational types and route classification logic for the query router. This sub-task produces `types.rs`, `classifier.rs`, `error.rs`, and the module root `mod.rs` (struct shell only — no DB connections). No TypeDB or Redis interaction; pure Rust types and a deterministic classification function.

## References

- Parent spec: `specs/kg-implementation/block-4-query-router.md` (Sections 1–4)
- Design doc: `docs/design/query-router.md` — Section 1 (routing decision tree), Section 3 (classifier code)

## Files to Create

```
crates/api/src/query_router/
    mod.rs          — module declarations, QueryRouter struct (fields only), QueryRouterConfig, re-exports
    types.rs        — QueryRequest, RouteDecision, GraphData, RoutingMetadata, ApiEnvelope,
                      InferenceJob, JobStatus, InferencePattern, EventStreamParams, GraphSource
    classifier.rs   — classify() pure function
    error.rs        — QueryRouterError, http_status(), IntoResponse impl
```

## Files to Modify

None. This sub-task creates the module skeleton only. Wiring into `main.rs` and `routes/` happens in block-4e.

---

## Implementation Details

### 1. `error.rs`

```rust
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};

#[derive(Debug, thiserror::Error)]
pub enum QueryRouterError {
    #[error("PostgreSQL query failed: {0}")]
    Postgres(#[from] sqlx::Error),

    #[error("TypeDB query failed: {0}")]
    TypeDB(String),

    #[error("TypeDB unavailable — knowledge graph is offline")]
    TypeDBUnavailable,

    #[error("TypeDB inference timeout after {timeout_ms}ms")]
    InferenceTimeout { timeout_ms: u64 },

    #[error("Cache error: {0}")]
    Cache(String),

    #[error("Query classification failed: {0}")]
    Classification(String),

    #[error("Combined query: PostgreSQL succeeded but TypeDB failed: {typedb_error}")]
    PartialResult { typedb_error: String },
}

impl QueryRouterError {
    pub fn http_status(&self) -> StatusCode {
        match self {
            Self::Postgres(_) => StatusCode::INTERNAL_SERVER_ERROR,      // 500
            Self::TypeDB(_) => StatusCode::BAD_GATEWAY,                  // 502
            Self::TypeDBUnavailable => StatusCode::SERVICE_UNAVAILABLE,  // 503
            Self::InferenceTimeout { .. } => StatusCode::SERVICE_UNAVAILABLE, // 503
            Self::Cache(_) => StatusCode::INTERNAL_SERVER_ERROR,         // 500
            Self::Classification(_) => StatusCode::BAD_REQUEST,          // 400
            Self::PartialResult { .. } => StatusCode::OK,                // 200
        }
    }
}

impl IntoResponse for QueryRouterError {
    fn into_response(self) -> Response {
        let status = self.http_status();
        let body = serde_json::json!({ "error": self.to_string() });
        (status, axum::Json(body)).into_response()
    }
}
```

### 2. `types.rs`

Define all types exactly as specified. Key enums:

```rust
/// Every HTTP handler translates its request into one of these variants
/// before calling the router.
pub enum QueryRequest {
    // Category A — PostgreSQL only
    UserProfile       { user_id: String },
    ArticleContent    { article_id: String, user_id: String },
    FeedConfig        { user_id: String, workspace_id: String },
    Subscription      { user_id: String },

    // Category B — TypeDB only (simple, depth <= 2)
    EntityLookup      { entity_id: String, user_id: String },
    DirectRelationships { entity_id: String, user_id: String },
    WorkspaceEvidence { workspace_id: String, user_id: String },
    WorkingTheories   { workspace_id: String, user_id: String },
    TheoryEvidenceLinks { theory_id: String, user_id: String },
    EvidenceLifecycle { entity_id: String, user_id: String },
    CitationGraph     { document_id: String, depth: u8, user_id: String },
    TheoryRelationships { theory_id: String, user_id: String },
    CorroborationCount  { link_id: String, user_id: String },

    // Category C — TypeDB inference (expensive, background jobs)
    InferencePattern  { pattern: InferencePattern, user_id: String, scope_hash: String },
    CascadingNegation { negated_entity_id: String, user_id: String },
    TheoryCompletion  { theory_id: String, user_id: String },

    // Category D — Combined (PG + TypeDB join)
    WorkspaceDetail   { workspace_id: String, user_id: String },
    SourceDocumentView { document_id: String, workspace_id: String, user_id: String },
    EvidenceFeedView  { workspace_id: String, user_id: String, limit: i64, offset: i64 },
    MonitorAlerts     { user_id: String },
    LlmInteractionProvenance { interaction_id: String, user_id: String },
    UserEntityGraph   { user_id: String },
}

pub enum RouteDecision {
    PostgresOnly,
    TypeDBOnly { use_inference: bool },
    Combined   { pg_first: bool },
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub enum InferencePattern {
    SinglePointOfOrigin,
    CircularCitation,
    ConfirmationDrift,
    NetworkBottleneck,
    EntityConvergence,
    CoordinatedPublication,
}
```

Also define: `GraphData`, `RoutingMetadata`, `GraphSource`, `ApiEnvelope<T>`, `InferenceJob`, `JobStatus`, `EventStreamParams`. See parent spec Section 2 for exact field definitions.

Define convenience aliases and constants:

```rust
pub type QrResult<T> = Result<T, QueryRouterError>;

pub const DEFAULT_ENTITY_TTL_S: u64 = 300;
pub const DEFAULT_THEORY_TTL_S: u64 = 120;
pub const DEFAULT_INFERENCE_TTL_S: u64 = 60;
pub const INFERENCE_SWR_FRACTION: f64 = 0.8;
pub const GRAPH_EVENTS_CHANNEL: &str = "graph:events";
pub const CDC_LAG_KEY: &str = "cdc:health:lag_ms";
pub const CDC_PENDING_KEY: &str = "cdc:health:pending";
```

### 3. `classifier.rs`

Pure function with no side effects:

```rust
use super::types::{QueryRequest, RouteDecision};

/// Classify a query request into a routing decision.
///
/// This is a pure function — it does not check runtime state like degraded_mode.
/// The degraded_mode override happens in QueryRouter::dispatch() after classification.
pub fn classify(req: &QueryRequest) -> RouteDecision {
    match req {
        // Category A — PostgreSQL only
        QueryRequest::UserProfile { .. }
        | QueryRequest::ArticleContent { .. }
        | QueryRequest::FeedConfig { .. }
        | QueryRequest::Subscription { .. } => RouteDecision::PostgresOnly,

        // Category B — TypeDB only (no inference)
        QueryRequest::EntityLookup { .. }
        | QueryRequest::DirectRelationships { .. }
        | QueryRequest::WorkspaceEvidence { .. }
        | QueryRequest::WorkingTheories { .. }
        | QueryRequest::TheoryEvidenceLinks { .. }
        | QueryRequest::EvidenceLifecycle { .. }
        | QueryRequest::TheoryRelationships { .. }
        | QueryRequest::CorroborationCount { .. } => {
            RouteDecision::TypeDBOnly { use_inference: false }
        }

        // CitationGraph: depth <= 2 is simple, depth > 2 uses inference
        QueryRequest::CitationGraph { depth, .. } => RouteDecision::TypeDBOnly {
            use_inference: *depth > 2,
        },

        // Category C — TypeDB inference (expensive)
        QueryRequest::InferencePattern { .. }
        | QueryRequest::CascadingNegation { .. }
        | QueryRequest::TheoryCompletion { .. } => {
            RouteDecision::TypeDBOnly { use_inference: true }
        }

        // Category D — Combined (PG + TypeDB)
        QueryRequest::WorkspaceDetail { .. }
        | QueryRequest::SourceDocumentView { .. }
        | QueryRequest::EvidenceFeedView { .. }
        | QueryRequest::MonitorAlerts { .. }
        | QueryRequest::LlmInteractionProvenance { .. }
        | QueryRequest::UserEntityGraph { .. } => {
            RouteDecision::Combined { pg_first: false }
        }
    }
}
```

### 4. `mod.rs` — Module Root (Struct Shell)

Declare submodules and the `QueryRouter` struct. The `new()` constructor and `dispatch()` method are stubbed with `todo!()` — they will be filled in by blocks 4b/4c/4d.

```rust
pub mod classifier;
pub mod error;
pub mod types;
// These modules will be added by later sub-tasks:
// pub mod cache;
// pub mod combined;
// pub mod typedb_queries;
// pub mod typedb_write;
// pub mod pg_queries;
// pub mod events;

pub use error::QueryRouterError;
pub use types::*;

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
```

`QueryRouter` struct fields are declared but `new()` returns `todo!()`. This lets block-4b/4c/4d compile against the types without circular dependencies.

---

## Unit Tests Required

In `classifier.rs`:

- Test every `QueryRequest` variant maps to the expected `RouteDecision`
- Test `CitationGraph` with depth=1, depth=2 (both `use_inference: false`) and depth=3, depth=10 (`use_inference: true`)
- Test all Category C variants produce `TypeDBOnly { use_inference: true }`
- Test all Category D variants produce `Combined { pg_first: false }`

In `error.rs`:

- Test `http_status()` returns the correct `StatusCode` for every `QueryRouterError` variant
- Test `PartialResult` maps to 200, not 5xx

---

## Acceptance Criteria

- [ ] `cargo check -p veracity-api` passes with the new `query_router` module (even though `new()`/`dispatch()` are `todo!()`)
- [ ] `classify()` correctly routes all `QueryRequest` variants (verified by unit tests)
- [ ] `QueryRouterError::http_status()` returns correct codes for all variants (verified by unit tests)
- [ ] All public types, functions, and modules have doc comments
- [ ] No `unwrap()` or `expect()` in production paths
- [ ] `PartialResult` maps to HTTP 200 (not 500)
