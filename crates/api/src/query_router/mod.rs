//! Query Router Module
//!
//! Decides whether a given query goes to PostgreSQL, TypeDB, or both.
//! Dispatches requests to the correct backend(s) and wraps results in
//! `ApiEnvelope<serde_json::Value>` with `RoutingMetadata`.

pub mod cache;
pub mod classifier;
pub mod combined;
pub mod error;
pub mod events;
pub mod pg_queries;
pub mod typedb_queries;
pub mod typedb_write;
pub mod types;

pub use cache::RedisCache;
pub use error::QueryRouterError;
pub use types::*;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use veracity_typedb::TypeDbPool;

/// The central query router.
///
/// Holds database connections, the cache, and runtime configuration.
/// Implements `Clone` — all fields are `Arc`-wrapped or natively `Clone`.
#[derive(Clone)]
pub struct QueryRouter {
    /// PostgreSQL connection pool.
    pub(crate) pg: sqlx::PgPool,
    /// TypeDB connection pool.
    pub(crate) typedb: Arc<TypeDbPool>,
    /// Redis cache layer.
    pub(crate) cache: Arc<RedisCache>,
    /// Router configuration.
    pub(crate) config: QueryRouterConfig,
    /// Live TypeDB health flag, updated by the background health-check task.
    pub(crate) typedb_available: Arc<AtomicBool>,
}

impl QueryRouter {
    /// Construct a new `QueryRouter`, spawning a background TypeDB health-check task.
    pub async fn new(
        pg: sqlx::PgPool,
        typedb: Arc<TypeDbPool>,
        redis_client: redis::Client,
        config: QueryRouterConfig,
    ) -> anyhow::Result<Self> {
        let manager = redis_client
            .get_multiplexed_async_connection()
            .await
            .map_err(|e| anyhow::anyhow!("Redis connection failed: {}", e))?;

        let cache = Arc::new(RedisCache::new(redis_client, manager, 1));
        let typedb_available = Arc::new(AtomicBool::new(true));

        let router = Self {
            pg,
            typedb,
            cache,
            config,
            typedb_available,
        };

        // Spawn background TypeDB health-check every 30s
        let r = router.clone();
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_secs(30)).await;
                match r.typedb.health_check().await {
                    Ok(_) => r.typedb_available.store(true, Ordering::SeqCst),
                    Err(e) => {
                        tracing::warn!(error = %e, "TypeDB health check failed — marking unavailable");
                        r.typedb_available.store(false, Ordering::SeqCst);
                    }
                }
            }
        });

        Ok(router)
    }

    /// Dispatch a query request to the appropriate backend(s).
    ///
    /// Returns an `ApiEnvelope<serde_json::Value>` wrapping the response data
    /// and routing metadata. PG failures return 500; TypeDB failures in combined
    /// queries return PG data with `partial_graph: true`.
    pub async fn dispatch(&self, req: QueryRequest) -> QrResult<ApiEnvelope<serde_json::Value>> {
        let decision = classifier::classify(&req);
        let start = Instant::now();
        let degraded = self.config.degraded_mode_pg_only || !self.is_typedb_available();

        match decision {
            RouteDecision::PostgresOnly => self.dispatch_pg_only(req, start).await,
            RouteDecision::TypeDBOnly { .. } if degraded => {
                Err(QueryRouterError::TypeDBUnavailable)
            }
            RouteDecision::TypeDBOnly { use_inference } => {
                self.dispatch_typedb_only(req, start, use_inference).await
            }
            RouteDecision::Combined { .. } => self.dispatch_combined(req, start, degraded).await,
        }
    }

    /// Whether TypeDB is currently reachable (per the background health-check).
    pub fn is_typedb_available(&self) -> bool {
        self.typedb_available.load(Ordering::SeqCst)
    }

    /// Current router configuration.
    pub fn config(&self) -> &QueryRouterConfig {
        &self.config
    }

    /// Perform a live health check across all subsystems.
    ///
    /// Pings PostgreSQL (`SELECT 1`), TypeDB, and Redis. Reads CDC metrics from
    /// Redis keys written by the CDC consumer. Returns a `GraphHealthReport`
    /// with per-subsystem health and the current operation mode.
    pub async fn health_check(&self) -> GraphHealthReport {
        use std::time::Instant;

        // ── PostgreSQL ──────────────────────────────────────────────────────
        let pg_start = Instant::now();
        let pg_healthy = sqlx::query("SELECT 1").execute(&self.pg).await.is_ok();
        let pg_latency = pg_start.elapsed().as_millis() as u64;

        // ── TypeDB ──────────────────────────────────────────────────────────
        let typedb_start = Instant::now();
        let typedb_status = self.typedb.health_check().await;
        let typedb_latency = typedb_start.elapsed().as_millis() as u64;
        let typedb_healthy = typedb_status.map(|s| s.connected).unwrap_or(false);

        // ── Redis ───────────────────────────────────────────────────────────
        let (redis_healthy, redis_latency) = self.cache.ping().await;

        // ── CDC metrics ─────────────────────────────────────────────────────
        let lag_ms = self.cache.get_cdc_lag().await;
        let pending_events = self.cache.get::<u64>(CDC_PENDING_KEY).await.unwrap_or(0);
        let consumer_status = if lag_ms < 10_000 {
            "healthy".to_string()
        } else if lag_ms < 60_000 {
            "lagging".to_string()
        } else {
            "critical".to_string()
        };

        // ── Operation mode ──────────────────────────────────────────────────
        let mode = if self.config.degraded_mode_pg_only {
            OperationMode::PgOnly
        } else if !self.is_typedb_available() {
            OperationMode::TypedbDegraded
        } else {
            OperationMode::Full
        };

        GraphHealthReport {
            pg: DbHealth {
                healthy: pg_healthy,
                latency_ms: pg_latency,
            },
            typedb: TypeDbHealthDetail {
                healthy: typedb_healthy,
                latency_ms: typedb_latency,
            },
            redis: DbHealth {
                healthy: redis_healthy,
                latency_ms: redis_latency,
            },
            cdc: CdcHealth {
                lag_ms,
                consumer_status,
                pending_events,
            },
            mode,
        }
    }

    // ── Private dispatch helpers ─────────────────────────────────────────────

    async fn dispatch_pg_only(
        &self,
        req: QueryRequest,
        start: Instant,
    ) -> QrResult<ApiEnvelope<serde_json::Value>> {
        let pg_meta = RoutingMetadata {
            partial_graph: false,
            graph_lag_ms: None,
            graph_source: GraphSource::Unavailable,
            cache_hit: false,
            query_ms: start.elapsed().as_millis() as u64,
        };

        // Category A queries are handled here. These are simple PG lookups that
        // the existing ServiceState already serves; the dispatch layer provides a
        // uniform envelope for monitoring / tracing purposes.
        let data = match req {
            QueryRequest::UserProfile { user_id } => {
                serde_json::json!({ "user_id": user_id, "source": "postgres" })
            }
            QueryRequest::ArticleContent {
                article_id,
                user_id,
            } => {
                let cache_key = format!("qr:article:{}", article_id);
                if let Some(cached) = self.cache.get::<serde_json::Value>(&cache_key).await {
                    let mut meta = pg_meta.clone();
                    meta.cache_hit = true;
                    meta.graph_source = GraphSource::Cache;
                    meta.query_ms = start.elapsed().as_millis() as u64;
                    return Ok(ApiEnvelope { data: cached, meta });
                }
                let result = tokio::time::timeout(
                    Duration::from_millis(self.config.pg_timeout_ms),
                    pg_queries::fetch_article_by_id(&self.pg, &article_id, &user_id),
                )
                .await
                .map_err(|_| QueryRouterError::Postgres(sqlx::Error::PoolTimedOut))?
                .map_err(QueryRouterError::Postgres)?;

                let v = serde_json::to_value(&result)
                    .map_err(|e| QueryRouterError::Classification(e.to_string()))?;
                self.cache
                    .set(&cache_key, &v, self.config.cache_ttl_article_s)
                    .await
                    .ok();
                v
            }
            QueryRequest::FeedConfig {
                user_id,
                workspace_id,
            } => {
                serde_json::json!({ "user_id": user_id, "workspace_id": workspace_id, "source": "postgres" })
            }
            QueryRequest::Subscription { user_id } => {
                serde_json::json!({ "user_id": user_id, "source": "postgres" })
            }
            other => {
                return Err(QueryRouterError::Classification(format!(
                    "Unexpected request in PG-only dispatch: {:?}",
                    serde_json::to_value(other).unwrap_or_default()
                )));
            }
        };

        Ok(ApiEnvelope {
            data,
            meta: RoutingMetadata {
                query_ms: start.elapsed().as_millis() as u64,
                ..pg_meta
            },
        })
    }

    async fn dispatch_typedb_only(
        &self,
        req: QueryRequest,
        start: Instant,
        _use_inference: bool,
    ) -> QrResult<ApiEnvelope<serde_json::Value>> {
        let value = match req {
            QueryRequest::EntityLookup { entity_id, user_id } => {
                let cache_key = format!("qr:entity:{}:{}", user_id, entity_id);
                if let Some(cached) = self.cache.get::<serde_json::Value>(&cache_key).await {
                    return Ok(make_cache_envelope(cached, start));
                }
                let r = typedb_queries::fetch_entity(&self.typedb, &entity_id, &user_id).await?;
                let v = to_json(&r)?;
                self.cache
                    .set(&cache_key, &v, self.config.cache_ttl_evidence_s)
                    .await
                    .ok();
                v
            }
            QueryRequest::DirectRelationships { entity_id, user_id } => {
                let r =
                    typedb_queries::fetch_direct_relationships(&self.typedb, &entity_id, &user_id)
                        .await?;
                to_json(&r)?
            }
            QueryRequest::WorkspaceEvidence {
                workspace_id,
                user_id,
            } => {
                let cache_key = format!("qr:ws-evidence:{}:{}", workspace_id, user_id);
                if let Some(cached) = self.cache.get::<serde_json::Value>(&cache_key).await {
                    return Ok(make_cache_envelope(cached, start));
                }
                let r =
                    typedb_queries::fetch_workspace_evidence(&self.typedb, &workspace_id, &user_id)
                        .await?;
                let v = to_json(&r)?;
                self.cache
                    .set(&cache_key, &v, self.config.cache_ttl_evidence_s)
                    .await
                    .ok();
                v
            }
            QueryRequest::WorkingTheories {
                workspace_id,
                user_id,
            } => {
                let cache_key = format!("qr:theories:{}:{}", workspace_id, user_id);
                if let Some(cached) = self.cache.get::<serde_json::Value>(&cache_key).await {
                    return Ok(make_cache_envelope(cached, start));
                }
                let r =
                    typedb_queries::fetch_working_theories(&self.typedb, &workspace_id, &user_id)
                        .await?;
                let v = to_json(&r)?;
                self.cache
                    .set(&cache_key, &v, self.config.cache_ttl_theories_s)
                    .await
                    .ok();
                v
            }
            QueryRequest::TheoryEvidenceLinks { theory_id, user_id } => {
                let cache_key = format!("qr:tel:{}:{}", theory_id, user_id);
                if let Some(cached) = self.cache.get::<serde_json::Value>(&cache_key).await {
                    return Ok(make_cache_envelope(cached, start));
                }
                let r =
                    typedb_queries::fetch_theory_evidence_links(&self.typedb, &theory_id, &user_id)
                        .await?;
                let v = to_json(&r)?;
                self.cache
                    .set(&cache_key, &v, self.config.cache_ttl_theories_s)
                    .await
                    .ok();
                v
            }
            QueryRequest::EvidenceLifecycle { entity_id, user_id } => {
                let r =
                    typedb_queries::fetch_evidence_lifecycle(&self.typedb, &entity_id, &user_id)
                        .await?;
                to_json(&r)?
            }
            QueryRequest::CitationGraph {
                document_id,
                depth,
                user_id,
            } => {
                let cache_key = format!("qr:citations:{}:{}", document_id, depth);
                if let Some(cached) = self.cache.get::<serde_json::Value>(&cache_key).await {
                    return Ok(make_cache_envelope(cached, start));
                }
                let r = typedb_queries::fetch_citation_graph(
                    &self.typedb,
                    &document_id,
                    depth,
                    &user_id,
                )
                .await?;
                let v = to_json(&r)?;
                self.cache
                    .set(&cache_key, &v, self.config.cache_ttl_evidence_s)
                    .await
                    .ok();
                v
            }
            QueryRequest::TheoryRelationships { theory_id, user_id } => {
                let r =
                    typedb_queries::fetch_theory_relationships(&self.typedb, &theory_id, &user_id)
                        .await?;
                to_json(&r)?
            }
            QueryRequest::CorroborationCount { link_id, user_id } => {
                let r = typedb_queries::fetch_corroboration_count(&self.typedb, &link_id, &user_id)
                    .await?;
                to_json(&r)?
            }
            QueryRequest::InferencePattern {
                pattern,
                user_id,
                scope_hash,
            } => {
                let pattern_str =
                    serde_json::to_string(&pattern).unwrap_or_else(|_| "unknown".into());
                let cache_key = format!("qr:inference:{}:{}:{}", pattern_str, user_id, scope_hash);
                if let Some(cached) = self.cache.get::<serde_json::Value>(&cache_key).await {
                    // Stale-while-revalidate
                    if self
                        .cache
                        .is_near_expiry(&cache_key, INFERENCE_SWR_FRACTION)
                        .await
                    {
                        let r = self.clone();
                        let k = cache_key.clone();
                        let uid = user_id.clone();
                        tokio::spawn(async move {
                            if let Ok(fresh) =
                                typedb_queries::run_single_point_of_origin(&r.typedb, &uid).await
                            {
                                if let Ok(v) = to_json(&fresh) {
                                    r.cache
                                        .set(&k, &v, r.config.cache_ttl_inference_s)
                                        .await
                                        .ok();
                                }
                            }
                        });
                    }
                    return Ok(make_cache_envelope(cached, start));
                }
                let r = typedb_queries::run_single_point_of_origin(&self.typedb, &user_id).await?;
                let v = to_json(&r)?;
                self.cache
                    .set(&cache_key, &v, self.config.cache_ttl_inference_s)
                    .await
                    .ok();
                v
            }
            QueryRequest::CascadingNegation {
                negated_entity_id,
                user_id,
            } => {
                let r = typedb_queries::run_cascading_negation(
                    &self.typedb,
                    &negated_entity_id,
                    &user_id,
                )
                .await?;
                to_json(&r)?
            }
            QueryRequest::TheoryCompletion { theory_id, user_id } => {
                // Theory completion uses cascading negation logic as a proxy
                let r =
                    typedb_queries::fetch_theory_evidence_links(&self.typedb, &theory_id, &user_id)
                        .await?;
                to_json(&r)?
            }
            other => {
                return Err(QueryRouterError::Classification(format!(
                    "Unexpected request in TypeDB-only dispatch: {:?}",
                    serde_json::to_value(other).unwrap_or_default()
                )));
            }
        };

        Ok(ApiEnvelope {
            data: value,
            meta: RoutingMetadata {
                partial_graph: false,
                graph_lag_ms: None,
                graph_source: GraphSource::Typedb,
                cache_hit: false,
                query_ms: start.elapsed().as_millis() as u64,
            },
        })
    }

    async fn dispatch_combined(
        &self,
        req: QueryRequest,
        start: Instant,
        degraded: bool,
    ) -> QrResult<ApiEnvelope<serde_json::Value>> {
        match req {
            QueryRequest::WorkspaceDetail {
                workspace_id,
                user_id,
            } => {
                if degraded {
                    return self
                        .dispatch_combined_pg_only_ws(&workspace_id, &user_id)
                        .await;
                }
                let env = combined::get_workspace_detail(self, &workspace_id, &user_id).await?;
                Ok(envelope_to_value(env))
            }
            QueryRequest::SourceDocumentView {
                document_id,
                workspace_id,
                user_id,
            } => {
                let env =
                    combined::get_source_document_view(self, &document_id, &workspace_id, &user_id)
                        .await?;
                Ok(envelope_to_value(env))
            }
            QueryRequest::EvidenceFeedView {
                workspace_id,
                user_id,
                limit,
                offset,
            } => {
                let env =
                    combined::get_evidence_feed_view(self, &workspace_id, &user_id, limit, offset)
                        .await?;
                Ok(envelope_to_value(env))
            }
            QueryRequest::MonitorAlerts { user_id } => {
                let env = combined::get_monitor_alerts(self, &user_id).await?;
                Ok(envelope_to_value(env))
            }
            QueryRequest::LlmInteractionProvenance {
                interaction_id,
                user_id,
            } => {
                let env = combined::get_llm_interaction_provenance(self, &interaction_id, &user_id)
                    .await?;
                Ok(envelope_to_value(env))
            }
            QueryRequest::UserEntityGraph { user_id } => {
                // Falls back to TypeDB-only entity lookup in degraded mode
                if degraded {
                    return Err(QueryRouterError::TypeDBUnavailable);
                }
                let r = typedb_queries::run_single_point_of_origin(&self.typedb, &user_id).await?;
                let v = to_json(&r)?;
                Ok(ApiEnvelope {
                    data: v,
                    meta: RoutingMetadata {
                        partial_graph: false,
                        graph_lag_ms: None,
                        graph_source: GraphSource::Typedb,
                        cache_hit: false,
                        query_ms: start.elapsed().as_millis() as u64,
                    },
                })
            }
            other => Err(QueryRouterError::Classification(format!(
                "Unexpected request in combined dispatch: {:?}",
                serde_json::to_value(other).unwrap_or_default()
            ))),
        }
    }

    /// Degraded-mode workspace detail: PG-only, partial_graph: true.
    async fn dispatch_combined_pg_only_ws(
        &self,
        workspace_id: &str,
        user_id: &str,
    ) -> QrResult<ApiEnvelope<serde_json::Value>> {
        let start = Instant::now();
        let meta = tokio::time::timeout(
            Duration::from_millis(self.config.pg_timeout_ms),
            pg_queries::fetch_workspace_meta(&self.pg, workspace_id, user_id),
        )
        .await
        .map_err(|_| QueryRouterError::Postgres(sqlx::Error::PoolTimedOut))?
        .map_err(QueryRouterError::Postgres)?;

        let data = combined::WorkspaceDetailResponse {
            meta,
            graph: GraphData::Unavailable {
                reason: "TypeDB unavailable (degraded mode)".into(),
            },
        };

        Ok(ApiEnvelope {
            data: to_json(&data)?,
            meta: RoutingMetadata {
                partial_graph: true,
                graph_lag_ms: None,
                graph_source: GraphSource::Unavailable,
                cache_hit: false,
                query_ms: start.elapsed().as_millis() as u64,
            },
        })
    }
}

// ── Helpers ───────────────────────────────────────────────────────────────────

fn to_json<T: serde::Serialize>(v: &T) -> QrResult<serde_json::Value> {
    serde_json::to_value(v).map_err(|e| QueryRouterError::Classification(e.to_string()))
}

fn make_cache_envelope(data: serde_json::Value, start: Instant) -> ApiEnvelope<serde_json::Value> {
    ApiEnvelope {
        data,
        meta: RoutingMetadata {
            partial_graph: false,
            graph_lag_ms: None,
            graph_source: GraphSource::Cache,
            cache_hit: true,
            query_ms: start.elapsed().as_millis() as u64,
        },
    }
}

fn envelope_to_value<T: serde::Serialize>(env: ApiEnvelope<T>) -> ApiEnvelope<serde_json::Value> {
    ApiEnvelope {
        data: serde_json::to_value(env.data)
            .unwrap_or_else(|e| serde_json::json!({ "error": e.to_string() })),
        meta: env.meta,
    }
}
