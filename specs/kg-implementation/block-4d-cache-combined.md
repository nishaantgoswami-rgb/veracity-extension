# Block 4d: Redis Cache & Combined Query Orchestration

## Overview

Implement the Redis caching layer (`cache.rs`), the PostgreSQL query functions for combined queries (`pg_queries.rs`), and the application-level join orchestration (`combined.rs`). These three modules work together: `combined.rs` fires PG and TypeDB queries in parallel via `tokio::join!`, applies graceful degradation when TypeDB fails, and uses `cache.rs` for read-through caching.

## References

- Parent spec: `specs/kg-implementation/block-4-query-router.md` (Sections 5, 8, 9)
- Design doc: `docs/design/query-router.md` — Section 5 (PG SQL), Section 6 (cache invalidation), Section 7 (CDC lag thresholds)
- Block 4a output: `crates/api/src/query_router/types.rs`, `error.rs`
- Block 4b output: `crates/api/src/query_router/typedb_queries.rs`
- Existing AppState: `crates/api/src/main.rs` — see AppState integration below

## Files to Create

```
crates/api/src/query_router/
    cache.rs       — RedisCache struct, get/set/del/del_pattern, CDC lag, pub/sub, stale-while-revalidate
    pg_queries.rs  — 6 PostgreSQL query functions (sqlx)
    combined.rs    — 5 combined query functions with tokio::join! orchestration
```

## Files to Modify

```
crates/api/src/query_router/mod.rs  — add `pub mod cache; pub mod pg_queries; pub mod combined;`
                                      Fill in QueryRouter::new() and dispatch()
```

## Prerequisites

- Block 4a (types, classifier, error)
- Block 4b (typedb_queries — called by combined.rs)

---

## Implementation Details

### 1. `cache.rs` — RedisCache

```rust
pub struct RedisCache {
    pool: deadpool_redis::Pool,
    db_index: u8,  // default: 1 (reserve 0 for CDC stream)
}

impl RedisCache {
    pub fn new(pool: deadpool_redis::Pool, db_index: u8) -> Self;

    /// Read-through: return cached value or None on miss/error.
    /// Timeout: 200ms — skip cache on timeout (do NOT fail the request).
    pub async fn get<T: serde::de::DeserializeOwned>(&self, key: &str) -> Option<T>;

    /// Write to cache with TTL in seconds.
    /// Timeout: 500ms — fire-and-forget on error (log warning).
    pub async fn set<T: serde::Serialize>(
        &self, key: &str, value: &T, ttl_s: u64,
    ) -> Result<(), String>;

    /// Delete a single key.
    pub async fn del(&self, key: &str) -> Result<(), String>;

    /// Delete keys matching a glob pattern (SCAN + DEL — not atomic but acceptable).
    pub async fn del_pattern(&self, pattern: &str) -> Result<(), String>;

    /// Get current CDC lag from the metric key written by the CDC consumer.
    pub async fn get_cdc_lag(&self) -> u64;

    /// Publish a graph event to a Redis channel.
    pub async fn publish(&self, channel: &str, payload: &str) -> Result<(), String>;

    /// Subscribe to a Redis channel. Returns a message receiver handle.
    pub async fn subscribe(&self, channel: &str) -> RedisSubscription;

    /// Check if a cached entry is within the last `fraction` of its TTL.
    /// Used for stale-while-revalidate: call with fraction=0.8.
    pub async fn is_near_expiry(&self, key: &str, fraction: f64) -> bool;
}
```

**Redis timeout rules:**
- Read operations: 200ms timeout. On timeout, return `None` (cache miss). Do NOT propagate the error.
- Write operations: 500ms timeout. On timeout, log a warning and return `Ok(())`. Do NOT propagate the error.
- Use `tokio::time::timeout` around all Redis operations.

**Cache key patterns** (must be used consistently across all modules):

| Query | Key pattern | TTL |
|---|---|---|
| Entity lookup | `qr:entity:{user_id}:{entity_id}` | 300s |
| Working theories | `qr:theories:{workspace_id}:{user_id}` | 120s |
| Workspace evidence | `qr:ws-evidence:{workspace_id}:{user_id}` | 120s |
| Theory evidence links | `qr:tel:{theory_id}:{user_id}` | 120s |
| Inference results | `qr:inference:{pattern}:{user_id}:{scope_hash}` | 60s |
| Citation graph | `qr:citations:{document_id}:{depth}` | 300s |
| Workspace metadata (PG) | `qr:ws-meta:{workspace_id}:{user_id}` | 600s |
| Article content (PG) | `qr:article:{article_id}` | 1800s |
| Workspace detail (combined) | `qr:ws-detail:{workspace_id}:{user_id}` | 120s |

**CDC lag keys** (read-only — written by CDC consumer from Block 3):
- `cdc:health:lag_ms` — current CDC replication lag in milliseconds
- `cdc:health:pending` — number of pending CDC events

**Stale-while-revalidate for inference:** When `is_near_expiry(key, 0.8)` returns `true`, serve the cached value immediately and spawn a background task to refresh. See parent spec Section 9 for the full code pattern.

### 2. `pg_queries.rs` — PostgreSQL Query Functions

Six functions using `sqlx::query_as!` or `sqlx::query!`. All take `&sqlx::PgPool` and user-scoping parameters. Do NOT apply timeouts inside these functions — timeouts are applied in `combined.rs`.

| Function | Returns |
|---|---|
| `fetch_workspace_meta(pg, workspace_id, user_id)` | `WorkspaceMeta` |
| `fetch_article_sources(pg, workspace_id, user_id, limit, offset)` | `Vec<ArticleRow>` |
| `check_subscription_gate(pg, article_id, user_id)` | `SubscriptionGate` |
| `fetch_monitor_config(pg, user_id)` | `Vec<MonitorRow>` |
| `fetch_llm_interaction(pg, interaction_id, user_id)` | `LlmInteractionRow` |
| `fetch_feed_articles(pg, user_id, workspace_id, limit, offset)` | `Vec<FeedArticleRow>` |

Define plain `struct` types for each return value. Derive `serde::Serialize` on all of them. SQL queries come from design doc Section 5.

### 3. `combined.rs` — Join Orchestration

Implements application-level joins for Category D queries. Pattern for every function:

1. Check Redis cache first (return immediately on hit with `cache_hit: true`)
2. Fire PG and TypeDB queries concurrently with `tokio::join!`
3. Apply timeouts: `config.pg_timeout_ms` for PG, `config.typedb_read_timeout_ms` for TypeDB
4. PG failure is **fatal** — return error
5. TypeDB failure is **graceful** — return PG data with `partial_graph: true`
6. Read CDC lag from Redis and apply threshold rules
7. Cache the merged result
8. Return `ApiEnvelope<T>` with `RoutingMetadata`

**CDC lag threshold rules:**
- `< 10_000ms`: `graph_lag_ms: None`
- `10_000..60_000ms`: `graph_lag_ms: Some(lag)`, `partial_graph: false`
- `>= 60_000ms`: `graph_lag_ms: Some(lag)`, `partial_graph: true`

**Five combined functions:**

| Function | PG half | TypeDB half |
|---|---|---|
| `get_workspace_detail` | `fetch_workspace_meta` | `fetch_workspace_evidence` + `fetch_working_theories` |
| `get_source_document_view` | `check_subscription_gate` + article content | Entity mentions, citations |
| `get_evidence_feed_view` | `fetch_feed_articles` | Entity extractions per article |
| `get_monitor_alerts` | `fetch_monitor_config` | Lifecycle state changes for monitored entities |
| `get_llm_interaction_provenance` | `fetch_llm_interaction` | Produced artifact graph |

Each function returns `Result<ApiEnvelope<T>, QueryRouterError>` where `T` is a response struct that combines PG and TypeDB data.

**Example pattern** (from parent spec):

```rust
pub async fn get_workspace_detail(
    router: &QueryRouter,
    workspace_id: &str,
    user_id: &str,
) -> Result<ApiEnvelope<WorkspaceDetailResponse>, QueryRouterError> {
    let start = std::time::Instant::now();

    // 1. Check cache
    let cache_key = format!("qr:ws-detail:{}:{}", workspace_id, user_id);
    if let Some(cached) = router.cache.get::<WorkspaceDetailResponse>(&cache_key).await {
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

    // 2. Parallel fetch with timeouts
    let pg_future = tokio::time::timeout(
        Duration::from_millis(router.config.pg_timeout_ms),
        pg_queries::fetch_workspace_meta(&router.pg, workspace_id, user_id),
    );
    let typedb_future = tokio::time::timeout(
        Duration::from_millis(router.config.typedb_read_timeout_ms),
        typedb_queries::fetch_workspace_evidence(&router.typedb, workspace_id, user_id),
    );
    let (pg_result, typedb_result) = tokio::join!(pg_future, typedb_future);

    // 3. PG failure is fatal
    let meta = pg_result
        .map_err(|_| QueryRouterError::Postgres(sqlx::Error::PoolTimedOut))?
        .map_err(QueryRouterError::Postgres)?;

    // 4. TypeDB failure is graceful
    let (graph, partial, graph_source) = match typedb_result {
        Ok(Ok(g)) => (
            GraphData::Full(serde_json::to_value(g).unwrap()),
            false,
            GraphSource::TypeDB,
        ),
        Ok(Err(e)) => {
            tracing::warn!(workspace_id, error = %e, "TypeDB degraded");
            (GraphData::Unavailable { reason: e.to_string() }, true, GraphSource::Unavailable)
        }
        Err(_) => {
            tracing::warn!(workspace_id, "TypeDB timeout");
            (GraphData::Unavailable { reason: "timeout".into() }, true, GraphSource::Unavailable)
        }
    };

    // 5. CDC lag
    let cdc_lag = router.cache.get_cdc_lag().await;

    // 6. Build response + cache
    let response = WorkspaceDetailResponse { meta, graph };
    router.cache.set(&cache_key, &response, router.config.cache_ttl_ws_meta_s).await.ok();

    Ok(ApiEnvelope {
        data: response,
        meta: RoutingMetadata {
            partial_graph: partial,
            graph_lag_ms: if cdc_lag > 0 { Some(cdc_lag) } else { None },
            graph_source,
            cache_hit: false,
            query_ms: start.elapsed().as_millis() as u64,
        },
    })
}
```

### 4. `mod.rs` — Fill in QueryRouter

With cache, pg_queries, and combined modules available, implement `QueryRouter::new()` and `dispatch()`:

```rust
impl QueryRouter {
    pub async fn new(
        pg: sqlx::PgPool,
        typedb: Arc<veracity_typedb::TypeDbPool>,
        redis_pool: Arc<deadpool_redis::Pool>,
        config: QueryRouterConfig,
    ) -> anyhow::Result<Self> {
        let cache = Arc::new(RedisCache::new((*redis_pool).clone(), 1));
        let typedb_available = Arc::new(std::sync::atomic::AtomicBool::new(true));

        let router = Self { pg, typedb, cache, config, typedb_available };

        // Spawn background health check (ping TypeDB every 30s)
        let r = router.clone();
        tokio::spawn(async move { /* health check loop */ });

        Ok(router)
    }

    pub async fn dispatch(
        &self,
        req: QueryRequest,
    ) -> Result<serde_json::Value, QueryRouterError> {
        let decision = classifier::classify(&req);
        // Apply degraded_mode_pg_only override
        // Dispatch to pg_queries, typedb_queries, or combined
        // Wrap in ApiEnvelope with RoutingMetadata
        todo!()
    }
}
```

`QueryRouter` must implement `Clone` (all fields are `Arc`-wrapped or `Clone`-able).

### Write-through Cache Invalidation Table

After every successful write (called by handlers, not by this module), invalidate:

| Write | Keys to invalidate |
|---|---|
| Create/update theory | `qr:theories:{workspace_id}:{user_id}` |
| Link theory to evidence | `qr:tel:{theory_id}:{user_id}`, `qr:theories:{workspace_id}:{user_id}` |
| Link theory to question | `qr:theories:{workspace_id}:{user_id}` |
| Create theory relationship | `qr:theories:{workspace_id}:{user_id}` |
| Add reasoning step | `qr:theories:{workspace_id}:{user_id}` |
| Create annotation (entity) | `qr:entity:{user_id}:{target_id}` |
| Delete theory | `qr:theories:{workspace_id}:{user_id}`, `qr:tel:{theory_id}:{user_id}` |

---

## Acceptance Criteria

- [ ] `RedisCache` methods use `tokio::time::timeout` (200ms read, 500ms write)
- [ ] Cache timeout does NOT cause request failure — cache is skipped on timeout
- [ ] Combined queries use `tokio::join!` for parallel PG + TypeDB fetch
- [ ] PG failure in a combined query returns 500
- [ ] TypeDB failure in a combined query returns PG data with `meta.partial_graph: true` (NOT a 500)
- [ ] CDC lag threshold rules are applied correctly
- [ ] Cache key patterns match the documented table
- [ ] `QueryRouter::new()` spawns a background TypeDB health check task
- [ ] All PG query functions use `sqlx::query_as!` or `sqlx::query!`
- [ ] No `unwrap()` or `expect()` in production paths
- [ ] Doc comments on all public types and functions
- [ ] `cargo check -p veracity-api` passes
