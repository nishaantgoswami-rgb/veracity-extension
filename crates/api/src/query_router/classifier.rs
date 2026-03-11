//! Query Classifier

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
        | QueryRequest::CorroborationCount { .. } => RouteDecision::TypeDBOnly {
            use_inference: false,
        },

        // CitationGraph: depth <= 2 is simple, depth > 2 uses inference
        QueryRequest::CitationGraph { depth, .. } => RouteDecision::TypeDBOnly {
            use_inference: *depth > 2,
        },

        // Category C — TypeDB inference (expensive)
        QueryRequest::InferencePattern { .. }
        | QueryRequest::CascadingNegation { .. }
        | QueryRequest::TheoryCompletion { .. } => RouteDecision::TypeDBOnly {
            use_inference: true,
        },

        // Category D — Combined (PG + TypeDB)
        QueryRequest::WorkspaceDetail { .. }
        | QueryRequest::SourceDocumentView { .. }
        | QueryRequest::EvidenceFeedView { .. }
        | QueryRequest::MonitorAlerts { .. }
        | QueryRequest::LlmInteractionProvenance { .. }
        | QueryRequest::UserEntityGraph { .. } => RouteDecision::Combined { pg_first: false },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::query_router::InferencePattern;

    // Category A — PostgreSQL only
    #[test]
    fn test_user_profile_routes_to_postgres() {
        let req = QueryRequest::UserProfile {
            user_id: "user-123".to_string(),
        };
        assert!(matches!(classify(&req), RouteDecision::PostgresOnly));
    }

    #[test]
    fn test_article_content_routes_to_postgres() {
        let req = QueryRequest::ArticleContent {
            article_id: "article-123".to_string(),
            user_id: "user-123".to_string(),
        };
        assert!(matches!(classify(&req), RouteDecision::PostgresOnly));
    }

    #[test]
    fn test_feed_config_routes_to_postgres() {
        let req = QueryRequest::FeedConfig {
            user_id: "user-123".to_string(),
            workspace_id: "ws-123".to_string(),
        };
        assert!(matches!(classify(&req), RouteDecision::PostgresOnly));
    }

    #[test]
    fn test_subscription_routes_to_postgres() {
        let req = QueryRequest::Subscription {
            user_id: "user-123".to_string(),
        };
        assert!(matches!(classify(&req), RouteDecision::PostgresOnly));
    }

    // Category B — TypeDB only (no inference)
    #[test]
    fn test_entity_lookup_routes_to_typedb_no_inference() {
        let req = QueryRequest::EntityLookup {
            entity_id: "entity-123".to_string(),
            user_id: "user-123".to_string(),
        };
        assert!(matches!(
            classify(&req),
            RouteDecision::TypeDBOnly {
                use_inference: false
            }
        ));
    }

    #[test]
    fn test_direct_relationships_routes_to_typedb_no_inference() {
        let req = QueryRequest::DirectRelationships {
            entity_id: "entity-123".to_string(),
            user_id: "user-123".to_string(),
        };
        assert!(matches!(
            classify(&req),
            RouteDecision::TypeDBOnly {
                use_inference: false
            }
        ));
    }

    #[test]
    fn test_workspace_evidence_routes_to_typedb_no_inference() {
        let req = QueryRequest::WorkspaceEvidence {
            workspace_id: "ws-123".to_string(),
            user_id: "user-123".to_string(),
        };
        assert!(matches!(
            classify(&req),
            RouteDecision::TypeDBOnly {
                use_inference: false
            }
        ));
    }

    #[test]
    fn test_working_theories_routes_to_typedb_no_inference() {
        let req = QueryRequest::WorkingTheories {
            workspace_id: "ws-123".to_string(),
            user_id: "user-123".to_string(),
        };
        assert!(matches!(
            classify(&req),
            RouteDecision::TypeDBOnly {
                use_inference: false
            }
        ));
    }

    #[test]
    fn test_theory_evidence_links_routes_to_typedb_no_inference() {
        let req = QueryRequest::TheoryEvidenceLinks {
            theory_id: "theory-123".to_string(),
            user_id: "user-123".to_string(),
        };
        assert!(matches!(
            classify(&req),
            RouteDecision::TypeDBOnly {
                use_inference: false
            }
        ));
    }

    #[test]
    fn test_evidence_lifecycle_routes_to_typedb_no_inference() {
        let req = QueryRequest::EvidenceLifecycle {
            entity_id: "entity-123".to_string(),
            user_id: "user-123".to_string(),
        };
        assert!(matches!(
            classify(&req),
            RouteDecision::TypeDBOnly {
                use_inference: false
            }
        ));
    }

    #[test]
    fn test_theory_relationships_routes_to_typedb_no_inference() {
        let req = QueryRequest::TheoryRelationships {
            theory_id: "theory-123".to_string(),
            user_id: "user-123".to_string(),
        };
        assert!(matches!(
            classify(&req),
            RouteDecision::TypeDBOnly {
                use_inference: false
            }
        ));
    }

    #[test]
    fn test_corroboration_count_routes_to_typedb_no_inference() {
        let req = QueryRequest::CorroborationCount {
            link_id: "link-123".to_string(),
            user_id: "user-123".to_string(),
        };
        assert!(matches!(
            classify(&req),
            RouteDecision::TypeDBOnly {
                use_inference: false
            }
        ));
    }

    // CitationGraph depth tests
    #[test]
    fn test_citation_graph_depth_1_no_inference() {
        let req = QueryRequest::CitationGraph {
            document_id: "doc-123".to_string(),
            depth: 1,
            user_id: "user-123".to_string(),
        };
        assert!(matches!(
            classify(&req),
            RouteDecision::TypeDBOnly {
                use_inference: false
            }
        ));
    }

    #[test]
    fn test_citation_graph_depth_2_no_inference() {
        let req = QueryRequest::CitationGraph {
            document_id: "doc-123".to_string(),
            depth: 2,
            user_id: "user-123".to_string(),
        };
        assert!(matches!(
            classify(&req),
            RouteDecision::TypeDBOnly {
                use_inference: false
            }
        ));
    }

    #[test]
    fn test_citation_graph_depth_3_uses_inference() {
        let req = QueryRequest::CitationGraph {
            document_id: "doc-123".to_string(),
            depth: 3,
            user_id: "user-123".to_string(),
        };
        assert!(matches!(
            classify(&req),
            RouteDecision::TypeDBOnly {
                use_inference: true
            }
        ));
    }

    #[test]
    fn test_citation_graph_depth_10_uses_inference() {
        let req = QueryRequest::CitationGraph {
            document_id: "doc-123".to_string(),
            depth: 10,
            user_id: "user-123".to_string(),
        };
        assert!(matches!(
            classify(&req),
            RouteDecision::TypeDBOnly {
                use_inference: true
            }
        ));
    }

    // Category C — TypeDB inference (expensive)
    #[test]
    fn test_inference_pattern_routes_to_typedb_with_inference() {
        let req = QueryRequest::InferencePattern {
            pattern: InferencePattern::SinglePointOfOrigin,
            user_id: "user-123".to_string(),
            scope_hash: "hash123".to_string(),
        };
        assert!(matches!(
            classify(&req),
            RouteDecision::TypeDBOnly {
                use_inference: true
            }
        ));
    }

    #[test]
    fn test_cascading_negation_routes_to_typedb_with_inference() {
        let req = QueryRequest::CascadingNegation {
            negated_entity_id: "entity-123".to_string(),
            user_id: "user-123".to_string(),
        };
        assert!(matches!(
            classify(&req),
            RouteDecision::TypeDBOnly {
                use_inference: true
            }
        ));
    }

    #[test]
    fn test_theory_completion_routes_to_typedb_with_inference() {
        let req = QueryRequest::TheoryCompletion {
            theory_id: "theory-123".to_string(),
            user_id: "user-123".to_string(),
        };
        assert!(matches!(
            classify(&req),
            RouteDecision::TypeDBOnly {
                use_inference: true
            }
        ));
    }

    // Category D — Combined (PG + TypeDB)
    #[test]
    fn test_workspace_detail_routes_to_combined() {
        let req = QueryRequest::WorkspaceDetail {
            workspace_id: "ws-123".to_string(),
            user_id: "user-123".to_string(),
        };
        assert!(matches!(
            classify(&req),
            RouteDecision::Combined { pg_first: false }
        ));
    }

    #[test]
    fn test_source_document_view_routes_to_combined() {
        let req = QueryRequest::SourceDocumentView {
            document_id: "doc-123".to_string(),
            workspace_id: "ws-123".to_string(),
            user_id: "user-123".to_string(),
        };
        assert!(matches!(
            classify(&req),
            RouteDecision::Combined { pg_first: false }
        ));
    }

    #[test]
    fn test_evidence_feed_view_routes_to_combined() {
        let req = QueryRequest::EvidenceFeedView {
            workspace_id: "ws-123".to_string(),
            user_id: "user-123".to_string(),
            limit: 50,
            offset: 0,
        };
        assert!(matches!(
            classify(&req),
            RouteDecision::Combined { pg_first: false }
        ));
    }

    #[test]
    fn test_monitor_alerts_routes_to_combined() {
        let req = QueryRequest::MonitorAlerts {
            user_id: "user-123".to_string(),
        };
        assert!(matches!(
            classify(&req),
            RouteDecision::Combined { pg_first: false }
        ));
    }

    #[test]
    fn test_llm_interaction_provenance_routes_to_combined() {
        let req = QueryRequest::LlmInteractionProvenance {
            interaction_id: "interaction-123".to_string(),
            user_id: "user-123".to_string(),
        };
        assert!(matches!(
            classify(&req),
            RouteDecision::Combined { pg_first: false }
        ));
    }

    #[test]
    fn test_user_entity_graph_routes_to_combined() {
        let req = QueryRequest::UserEntityGraph {
            user_id: "user-123".to_string(),
        };
        assert!(matches!(
            classify(&req),
            RouteDecision::Combined { pg_first: false }
        ));
    }
}
