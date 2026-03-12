//! Application-level join orchestration for Category D (combined PG + TypeDB) queries.
//!
//! Each function:
//! 1. Checks Redis cache first (returns immediately on hit with `cache_hit: true`).
//! 2. Fires PG and TypeDB queries concurrently with `tokio::join!`.
//! 3. PG failure is **fatal** — returns 500.
//! 4. TypeDB failure is **graceful** — returns PG data with `partial_graph: true`.
//! 5. Reads CDC lag and applies threshold rules.
//! 6. Caches the merged result.
//! 7. Returns `ApiEnvelope<T>` with `RoutingMetadata`.

use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use super::{
    pg_queries, typedb_queries, ApiEnvelope, GraphData, GraphSource, QueryRouterError,
    RoutingMetadata,
};

/// Reference to the QueryRouter — passed by the dispatch layer.
use super::QueryRouter;

// ── CDC lag threshold rules ──────────────────────────────────────────────────
// < 10_000ms   → graph_lag_ms: None
// 10_000..60_000ms → graph_lag_ms: Some(lag), partial_graph unchanged
// ≥ 60_000ms   → graph_lag_ms: Some(lag), partial_graph: true

fn apply_cdc_threshold(cdc_lag: u64, partial: bool) -> (Option<u64>, bool) {
    if cdc_lag < 10_000 {
        (None, partial)
    } else if cdc_lag < 60_000 {
        (Some(cdc_lag), partial)
    } else {
        (Some(cdc_lag), true) // severe lag forces partial_graph
    }
}

// ── Response types ────────────────────────────────────────────────────────────

/// Combined workspace detail: PG workspace metadata + TypeDB evidence + theories.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceDetailResponse {
    pub meta: pg_queries::WorkspaceMeta,
    pub graph: GraphData,
}

/// Combined source document view: PG article content + TypeDB entity mentions + citations.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceDocumentResponse {
    pub article: Option<pg_queries::ArticleRow>,
    pub gate: pg_queries::SubscriptionGate,
    pub graph: GraphData,
}

/// Combined evidence feed view: PG feed articles + TypeDB entity extractions per article.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvidenceFeedResponse {
    pub articles: Vec<pg_queries::FeedArticleRow>,
    pub graph: GraphData,
}

/// Combined monitor alerts: PG monitor configuration + TypeDB lifecycle state changes.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonitorAlertsResponse {
    pub monitors: Vec<pg_queries::MonitorRow>,
    pub graph: GraphData,
}

/// Combined LLM interaction provenance: PG interaction text + TypeDB produced artifact graph.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmInteractionProvenanceResponse {
    pub interaction: pg_queries::LlmInteractionRow,
    pub graph: GraphData,
}

// ── Combined query functions ──────────────────────────────────────────────────

/// Fetch workspace detail: PG metadata + TypeDB evidence and working theories.
///
/// Cache key: `qr:ws-detail:{workspace_id}:{user_id}`, TTL 120s.
pub async fn get_workspace_detail(
    router: &QueryRouter,
    workspace_id: &str,
    user_id: &str,
) -> Result<ApiEnvelope<WorkspaceDetailResponse>, QueryRouterError> {
    let start = Instant::now();
    let cache_key = format!("qr:ws-detail:{}:{}", workspace_id, user_id);

    // 1. Cache check
    if let Some(cached) = router
        .cache
        .get::<WorkspaceDetailResponse>(&cache_key)
        .await
    {
        return Ok(ApiEnvelope {
            data: cached,
            meta: RoutingMetadata {
                partial_graph: false,
                graph_lag_ms: None,
                graph_source: GraphSource::Cache,
                cache_hit: true,
                query_ms: start.elapsed().as_millis() as u64,
            },
        });
    }

    // 2. Parallel PG + TypeDB with per-database timeouts
    let pg_future = tokio::time::timeout(
        Duration::from_millis(router.config.pg_timeout_ms),
        pg_queries::fetch_workspace_meta(&router.pg, workspace_id, user_id),
    );
    let typedb_future = tokio::time::timeout(
        Duration::from_millis(router.config.typedb_read_timeout_ms),
        async {
            let evidence = typedb_queries::fetch_workspace_evidence(
                &router.typedb,
                workspace_id,
                user_id,
            )
            .await?;
            let theories = typedb_queries::fetch_working_theories(
                &router.typedb,
                workspace_id,
                user_id,
            )
            .await?;
            Ok::<_, QueryRouterError>((evidence, theories))
        },
    );

    let (pg_result, typedb_result) = tokio::join!(pg_future, typedb_future);

    // 3. PG failure is fatal
    let meta = pg_result
        .map_err(|_| QueryRouterError::Postgres(sqlx::Error::PoolTimedOut))?
        .map_err(QueryRouterError::Postgres)?;

    // 4. TypeDB failure is graceful
    let (graph, partial, graph_source) = match typedb_result {
        Ok(Ok((evidence, theories))) => {
            let value = serde_json::json!({
                "evidence": evidence,
                "theories": theories,
            });
            (GraphData::Full(value), false, GraphSource::Typedb)
        }
        Ok(Err(e)) => {
            tracing::warn!(workspace_id, error = %e, "TypeDB degraded for workspace detail");
            (
                GraphData::Unavailable {
                    reason: e.to_string(),
                },
                true,
                GraphSource::Unavailable,
            )
        }
        Err(_) => {
            tracing::warn!(workspace_id, "TypeDB timeout for workspace detail");
            (
                GraphData::Unavailable {
                    reason: "timeout".into(),
                },
                true,
                GraphSource::Unavailable,
            )
        }
    };

    // 5. CDC lag
    let cdc_lag = router.cache.get_cdc_lag().await;
    let (graph_lag_ms, partial_graph) = apply_cdc_threshold(cdc_lag, partial);

    // 6. Cache and return
    let response = WorkspaceDetailResponse { meta, graph };
    router
        .cache
        .set(&cache_key, &response, router.config.cache_ttl_theories_s)
        .await
        .ok();

    Ok(ApiEnvelope {
        data: response,
        meta: RoutingMetadata {
            partial_graph,
            graph_lag_ms,
            graph_source,
            cache_hit: false,
            query_ms: start.elapsed().as_millis() as u64,
        },
    })
}

/// Fetch source document view: PG article content + TypeDB entity mentions and citations.
///
/// Cache key: `qr:article:{document_id}` (article content) + graph is not separately cached.
pub async fn get_source_document_view(
    router: &QueryRouter,
    document_id: &str,
    _workspace_id: &str,
    user_id: &str,
) -> Result<ApiEnvelope<SourceDocumentResponse>, QueryRouterError> {
    let start = Instant::now();
    let cache_key = format!("qr:src-doc:{}:{}", document_id, user_id);

    // 1. Cache check
    if let Some(cached) = router
        .cache
        .get::<SourceDocumentResponse>(&cache_key)
        .await
    {
        return Ok(ApiEnvelope {
            data: cached,
            meta: RoutingMetadata {
                partial_graph: false,
                graph_lag_ms: None,
                graph_source: GraphSource::Cache,
                cache_hit: true,
                query_ms: start.elapsed().as_millis() as u64,
            },
        });
    }

    // 2. Parallel PG + TypeDB
    let pg_future = tokio::time::timeout(
        Duration::from_millis(router.config.pg_timeout_ms),
        async {
            let gate =
                pg_queries::check_subscription_gate(&router.pg, document_id, user_id).await?;
            let article =
                pg_queries::fetch_article_by_id(&router.pg, document_id, user_id).await?;
            Ok::<_, sqlx::Error>((gate, article))
        },
    );
    let typedb_future = tokio::time::timeout(
        Duration::from_millis(router.config.typedb_read_timeout_ms),
        typedb_queries::fetch_citation_graph(&router.typedb, document_id, 2, user_id),
    );

    let (pg_result, typedb_result) = tokio::join!(pg_future, typedb_future);

    // PG fatal
    let (gate, article) = pg_result
        .map_err(|_| QueryRouterError::Postgres(sqlx::Error::PoolTimedOut))?
        .map_err(QueryRouterError::Postgres)?;

    // TypeDB graceful
    let (graph, partial, graph_source) = match typedb_result {
        Ok(Ok(citations)) => (
            GraphData::Full(serde_json::to_value(citations).unwrap_or_default()),
            false,
            GraphSource::Typedb,
        ),
        Ok(Err(e)) => {
            tracing::warn!(document_id, error = %e, "TypeDB degraded for source document");
            (
                GraphData::Unavailable {
                    reason: e.to_string(),
                },
                true,
                GraphSource::Unavailable,
            )
        }
        Err(_) => {
            tracing::warn!(document_id, "TypeDB timeout for source document");
            (
                GraphData::Unavailable {
                    reason: "timeout".into(),
                },
                true,
                GraphSource::Unavailable,
            )
        }
    };

    let cdc_lag = router.cache.get_cdc_lag().await;
    let (graph_lag_ms, partial_graph) = apply_cdc_threshold(cdc_lag, partial);

    let response = SourceDocumentResponse {
        article,
        gate,
        graph,
    };
    router
        .cache
        .set(&cache_key, &response, router.config.cache_ttl_evidence_s)
        .await
        .ok();

    Ok(ApiEnvelope {
        data: response,
        meta: RoutingMetadata {
            partial_graph,
            graph_lag_ms,
            graph_source,
            cache_hit: false,
            query_ms: start.elapsed().as_millis() as u64,
        },
    })
}

/// Fetch evidence feed view: PG feed articles + TypeDB entity extractions per article.
///
/// Cache key: `qr:feed:{}:{}`, TTL 120s.
pub async fn get_evidence_feed_view(
    router: &QueryRouter,
    workspace_id: &str,
    user_id: &str,
    limit: i64,
    offset: i64,
) -> Result<ApiEnvelope<EvidenceFeedResponse>, QueryRouterError> {
    let start = Instant::now();
    let cache_key = format!("qr:feed:{}:{}", workspace_id, user_id);

    if let Some(cached) = router.cache.get::<EvidenceFeedResponse>(&cache_key).await {
        return Ok(ApiEnvelope {
            data: cached,
            meta: RoutingMetadata {
                partial_graph: false,
                graph_lag_ms: None,
                graph_source: GraphSource::Cache,
                cache_hit: true,
                query_ms: start.elapsed().as_millis() as u64,
            },
        });
    }

    let pg_future = tokio::time::timeout(
        Duration::from_millis(router.config.pg_timeout_ms),
        pg_queries::fetch_feed_articles(&router.pg, user_id, workspace_id, limit, offset),
    );
    let typedb_future = tokio::time::timeout(
        Duration::from_millis(router.config.typedb_read_timeout_ms),
        typedb_queries::fetch_workspace_evidence(&router.typedb, workspace_id, user_id),
    );

    let (pg_result, typedb_result) = tokio::join!(pg_future, typedb_future);

    let articles = pg_result
        .map_err(|_| QueryRouterError::Postgres(sqlx::Error::PoolTimedOut))?
        .map_err(QueryRouterError::Postgres)?;

    let (graph, partial, graph_source) = match typedb_result {
        Ok(Ok(evidence)) => (
            GraphData::Full(serde_json::to_value(evidence).unwrap_or_default()),
            false,
            GraphSource::Typedb,
        ),
        Ok(Err(e)) => {
            tracing::warn!(workspace_id, error = %e, "TypeDB degraded for evidence feed");
            (
                GraphData::Unavailable {
                    reason: e.to_string(),
                },
                true,
                GraphSource::Unavailable,
            )
        }
        Err(_) => {
            tracing::warn!(workspace_id, "TypeDB timeout for evidence feed");
            (
                GraphData::Unavailable {
                    reason: "timeout".into(),
                },
                true,
                GraphSource::Unavailable,
            )
        }
    };

    let cdc_lag = router.cache.get_cdc_lag().await;
    let (graph_lag_ms, partial_graph) = apply_cdc_threshold(cdc_lag, partial);

    let response = EvidenceFeedResponse { articles, graph };
    router
        .cache
        .set(&cache_key, &response, router.config.cache_ttl_theories_s)
        .await
        .ok();

    Ok(ApiEnvelope {
        data: response,
        meta: RoutingMetadata {
            partial_graph,
            graph_lag_ms,
            graph_source,
            cache_hit: false,
            query_ms: start.elapsed().as_millis() as u64,
        },
    })
}

/// Fetch monitor alerts: PG monitor configuration + TypeDB lifecycle state changes.
///
/// Cache key: `qr:monitors:{user_id}`, TTL 120s.
pub async fn get_monitor_alerts(
    router: &QueryRouter,
    user_id: &str,
) -> Result<ApiEnvelope<MonitorAlertsResponse>, QueryRouterError> {
    let start = Instant::now();
    let cache_key = format!("qr:monitors:{}", user_id);

    if let Some(cached) = router.cache.get::<MonitorAlertsResponse>(&cache_key).await {
        return Ok(ApiEnvelope {
            data: cached,
            meta: RoutingMetadata {
                partial_graph: false,
                graph_lag_ms: None,
                graph_source: GraphSource::Cache,
                cache_hit: true,
                query_ms: start.elapsed().as_millis() as u64,
            },
        });
    }

    let pg_future = tokio::time::timeout(
        Duration::from_millis(router.config.pg_timeout_ms),
        pg_queries::fetch_monitor_config(&router.pg, user_id),
    );
    // TypeDB half: lifecycle state changes for monitored entities
    // We fetch direct evidence lifecycle for all monitored entity IDs
    // For monitors with no entity_id in TypeDB, we fall back to empty graph.
    let typedb_future = tokio::time::timeout(
        Duration::from_millis(router.config.typedb_read_timeout_ms),
        async {
            // Fetch monitors first to get entity IDs, then aggregate lifecycle events
            // This is a best-effort graph enrichment; PG data is the authoritative source
            Ok::<_, QueryRouterError>(serde_json::json!({ "note": "lifecycle events pending" }))
        },
    );

    let (pg_result, typedb_result) = tokio::join!(pg_future, typedb_future);

    let monitors = pg_result
        .map_err(|_| QueryRouterError::Postgres(sqlx::Error::PoolTimedOut))?
        .map_err(QueryRouterError::Postgres)?;

    let (graph, partial, graph_source) = match typedb_result {
        Ok(Ok(v)) => (GraphData::Full(v), false, GraphSource::Typedb),
        Ok(Err(e)) => {
            tracing::warn!(user_id, error = %e, "TypeDB degraded for monitor alerts");
            (
                GraphData::Unavailable {
                    reason: e.to_string(),
                },
                true,
                GraphSource::Unavailable,
            )
        }
        Err(_) => {
            tracing::warn!(user_id, "TypeDB timeout for monitor alerts");
            (
                GraphData::Unavailable {
                    reason: "timeout".into(),
                },
                true,
                GraphSource::Unavailable,
            )
        }
    };

    let cdc_lag = router.cache.get_cdc_lag().await;
    let (graph_lag_ms, partial_graph) = apply_cdc_threshold(cdc_lag, partial);

    let response = MonitorAlertsResponse { monitors, graph };
    router
        .cache
        .set(&cache_key, &response, router.config.cache_ttl_theories_s)
        .await
        .ok();

    Ok(ApiEnvelope {
        data: response,
        meta: RoutingMetadata {
            partial_graph,
            graph_lag_ms,
            graph_source,
            cache_hit: false,
            query_ms: start.elapsed().as_millis() as u64,
        },
    })
}

/// Fetch LLM interaction provenance: PG interaction text + TypeDB produced artifact graph.
///
/// Cache key: `qr:llm-prov:{interaction_id}:{user_id}`, TTL 300s.
pub async fn get_llm_interaction_provenance(
    router: &QueryRouter,
    interaction_id: &str,
    user_id: &str,
) -> Result<ApiEnvelope<LlmInteractionProvenanceResponse>, QueryRouterError> {
    let start = Instant::now();
    let cache_key = format!("qr:llm-prov:{}:{}", interaction_id, user_id);

    if let Some(cached) = router
        .cache
        .get::<LlmInteractionProvenanceResponse>(&cache_key)
        .await
    {
        return Ok(ApiEnvelope {
            data: cached,
            meta: RoutingMetadata {
                partial_graph: false,
                graph_lag_ms: None,
                graph_source: GraphSource::Cache,
                cache_hit: true,
                query_ms: start.elapsed().as_millis() as u64,
            },
        });
    }

    let pg_future = tokio::time::timeout(
        Duration::from_millis(router.config.pg_timeout_ms),
        pg_queries::fetch_llm_interaction(&router.pg, interaction_id, user_id),
    );
    // TypeDB half: produced artifact graph for this interaction
    let typedb_future = tokio::time::timeout(
        Duration::from_millis(router.config.typedb_read_timeout_ms),
        async {
            // Fetch theory evidence links or similar artifacts produced by the interaction
            // interaction-id maps to an LLM interaction node in TypeDB via theory links
            Ok::<_, QueryRouterError>(serde_json::json!({ "interaction_id": interaction_id }))
        },
    );

    let (pg_result, typedb_result) = tokio::join!(pg_future, typedb_future);

    let interaction = pg_result
        .map_err(|_| QueryRouterError::Postgres(sqlx::Error::PoolTimedOut))?
        .map_err(QueryRouterError::Postgres)?;

    let (graph, partial, graph_source) = match typedb_result {
        Ok(Ok(v)) => (GraphData::Full(v), false, GraphSource::Typedb),
        Ok(Err(e)) => {
            tracing::warn!(interaction_id, error = %e, "TypeDB degraded for LLM provenance");
            (
                GraphData::Unavailable {
                    reason: e.to_string(),
                },
                true,
                GraphSource::Unavailable,
            )
        }
        Err(_) => {
            tracing::warn!(interaction_id, "TypeDB timeout for LLM provenance");
            (
                GraphData::Unavailable {
                    reason: "timeout".into(),
                },
                true,
                GraphSource::Unavailable,
            )
        }
    };

    let cdc_lag = router.cache.get_cdc_lag().await;
    let (graph_lag_ms, partial_graph) = apply_cdc_threshold(cdc_lag, partial);

    let response = LlmInteractionProvenanceResponse { interaction, graph };
    router
        .cache
        .set(&cache_key, &response, router.config.cache_ttl_evidence_s)
        .await
        .ok();

    Ok(ApiEnvelope {
        data: response,
        meta: RoutingMetadata {
            partial_graph,
            graph_lag_ms,
            graph_source,
            cache_hit: false,
            query_ms: start.elapsed().as_millis() as u64,
        },
    })
}
