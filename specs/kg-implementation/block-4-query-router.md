# Block 4: Query Router (PG vs TypeDB)

## Overview

Add a `query_router` module to `crates/api/src/` that sits between the HTTP handler layer and the two database back-ends (PostgreSQL and TypeDB). The router classifies every incoming knowledge-graph request into one of three routing decisions — `PostgresOnly`, `TypeDBOnly`, or `Combined` — executes the appropriate queries, merges results with an explicit degradation model, and layers a Redis read-through cache on top. It also exposes a Server-Sent Events endpoint for real-time graph update notifications and a polling fallback. This block does **not** create a new crate; all code lives in `crates/api`.

## References

- Design doc: `docs/design/query-router.md` — primary reference; read it completely before implementing
- Schema: `schemas/typedb/veracity-schema.tql` — entity types and attributes used in TypeQL templates
- Block 1 spec: `specs/kg-implementation/block-1-typedb-client.md` — `veracity-typedb` API (`QueryBuilder`, `TypeDbPool`, `ScopedQuery`, `TypeDbTransaction`)
- Existing AppState: `crates/api/src/main.rs`
- Existing config pattern: `crates/api/src/config.rs`
- Existing route patterns: `crates/api/src/routes/api/workspaces.rs`, `research.rs`
- Existing API mod: `crates/api/src/routes/api/mod.rs` (`RouteError`, `RouteResult`)
- Health routes: `crates/api/src/routes/health.rs`

## Files to Create

```
crates/api/src/query_router/
    mod.rs          — QueryRouter struct, init, health check, degradation AtomicBool
    classifier.rs   — classify() function: QueryRequest → RouteDecision
    types.rs        — QueryRequest enum, RouteDecision enum, GraphData, RoutingMetadata,
                      response envelope types, InferenceJob, EventStreamParams
    pg_queries.rs   — PostgreSQL query functions (sqlx) for combined-query PG halves
    typedb_queries.rs — TypeDB read query functions (TypeQL templates, Sections 4.1–4.11)
    typedb_write.rs — TypeDB write functions for Research Graph (TypeQL insert/update/delete,
                      Section 9)
    combined.rs     — Application-level join orchestration (tokio::join!, merge, degradation)
    cache.rs        — RedisCache struct, read-through, invalidation, stale-while-revalidate
    error.rs        — QueryRouterError enum, IntoResponse impl
    events.rs       — SSE handler, Redis pub/sub bridge, GraphEvent types, polling fallback
```

Additionally, two new route handler files:

```
crates/api/src/routes/api/graph.rs      — HTTP handlers for /api/graph/* routes
crates/api/src/routes/api/rg_write.rs  — HTTP handlers for /api/research/{workspace_id}/*
                                          write endpoints (questions, theories, evidence links,
                                          theory relationships, reasoning steps, annotations,
                                          LLM interaction provenance)
```

## Files to Modify

- `crates/api/Cargo.toml` — Add `veracity-typedb`, `redis`, `deadpool-redis`, `tokio-stream` (already present), `async-stream` (already present)
- `crates/api/src/main.rs` — Add `mod query_router;`; extend `AppState` with `query_router: Option<Arc<QueryRouter>>` and `redis_pool: Arc<deadpool_redis::Pool>`; initialize both in `main()` after config load; add TypeDB config fields read
- `crates/api/src/config.rs` — Add `QueryRouterConfig` fields: TypeDB URL, Redis URL, timeout values, `degraded_mode_pg_only` flag
- `crates/api/src/routes/api/mod.rs` — `mod graph; mod rg_write;`; add `.merge(graph::router())` and `.merge(rg_write::router())` in `router()`
- `crates/api/src/routes/health.rs` — Add `GET /health/graph` endpoint that calls `state.query_router.health_check()` and returns structured JSON

## Implementation Details

### 1. `error.rs`

Define `QueryRouterError` exactly as in the design doc Section 11. Implement `IntoResponse` for `axum` by delegating to `self.http_status()` and a JSON body `{"error": "<message>"}`. The `PartialResult` variant maps to HTTP 200 — the response body carries `meta.partial_graph: true` to signal the partial state to callers.

```rust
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
```

`http_status()` method: `Postgres` → 500, `TypeDB` → 502, `TypeDBUnavailable` → 503, `InferenceTimeout` → 503, `Cache` → 500, `Classification` → 400, `PartialResult` → 200.

Also implement `From<QueryRouterError> for RouteError` in `routes/api/mod.rs` (or inline in handlers) using the `http_status()` method.

### 2. `types.rs`

#### QueryRequest Enum

Every HTTP handler translates its deserialized request body and path parameters into one of these variants before calling the router. This is the typed domain object the classifier operates on.

```rust
pub enum QueryRequest {
    // Category A — PostgreSQL only
    UserProfile       { user_id: String },
    ArticleContent    { article_id: String, user_id: String },
    FeedConfig        { user_id: String, workspace_id: String },
    Subscription      { user_id: String },

    // Category B — TypeDB only (simple, depth ≤ 2)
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

#### RouteDecision Enum

```rust
pub enum RouteDecision {
    PostgresOnly,
    TypeDBOnly { use_inference: bool },
    Combined   { pg_first: bool },
}
```

#### GraphData and RoutingMetadata

```rust
pub enum GraphData {
    Full(serde_json::Value),
    Unavailable { reason: String },
}

#[derive(serde::Serialize)]
pub struct RoutingMetadata {
    pub partial_graph: bool,
    pub graph_lag_ms: Option<u64>,
    pub graph_source: GraphSource,
    pub cache_hit: bool,
    pub query_ms: u64,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GraphSource {
    TypeDB,
    Cache,
    Unavailable,
    PgOnly,
}

/// The envelope that wraps all combined-query responses.
#[derive(serde::Serialize)]
pub struct ApiEnvelope<T: serde::Serialize> {
    pub data: T,
    pub meta: RoutingMetadata,
}
```

#### InferenceJob

```rust
#[derive(serde::Serialize, serde::Deserialize)]
pub struct InferenceJob {
    pub job_id: String,          // UUID
    pub pattern: InferencePattern,
    pub user_id: String,
    pub status: JobStatus,
    pub result: Option<serde_json::Value>,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub completed_at: Option<chrono::DateTime<chrono::Utc>>,
}

#[derive(serde::Serialize, serde::Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum JobStatus { Pending, Running, Success, Error }
```

#### EventStreamParams

```rust
#[derive(serde::Deserialize)]
pub struct EventStreamParams {
    pub workspace_id: String,
}
```

### 3. `classifier.rs`

Implement `pub fn classify(req: &QueryRequest) -> RouteDecision`. Follow the decision tree exactly as specified in Section 1 and the code sample in Section 3 of the design doc.

Key rules:
- `CitationGraph { depth, .. }` with `depth <= 2` → `TypeDBOnly { use_inference: false }`
- `CitationGraph { depth, .. }` with `depth > 2` → `TypeDBOnly { use_inference: true }`
- All `InferencePattern`, `CascadingNegation`, `TheoryCompletion` → `TypeDBOnly { use_inference: true }`
- All `Category D` variants → `Combined { pg_first: false }`
- `pg_first: true` is reserved for queries where PG metadata is needed to construct the TypeDB query (currently none — leave the field available for future use)

If `QueryRouterConfig::degraded_mode_pg_only` is true: reclassify all `TypeDBOnly` to return an error immediately (handled in `mod.rs` dispatch, not in classifier), and reclassify `Combined` to `PostgresOnly`.

### 4. `mod.rs` — QueryRouter Struct

```rust
pub struct QueryRouter {
    pub pg: sqlx::PgPool,
    pub typedb: Arc<veracity_typedb::TypeDbPool>,
    pub cache: Arc<cache::RedisCache>,
    pub config: QueryRouterConfig,
    pub typedb_available: Arc<std::sync::atomic::AtomicBool>,
}

pub struct QueryRouterConfig {
    pub typedb_read_timeout_ms: u64,    // default: 15_000
    pub typedb_write_timeout_ms: u64,   // default: 5_000
    pub pg_timeout_ms: u64,            // default: 3_000
    pub cache_ttl_evidence_s: u64,     // default: 300
    pub cache_ttl_theories_s: u64,     // default: 120
    pub cache_ttl_inference_s: u64,    // default: 60
    pub cache_ttl_ws_meta_s: u64,      // default: 600
    pub cache_ttl_article_s: u64,      // default: 1_800
    pub degraded_mode_pg_only: bool,   // env: QUERY_ROUTER_PG_ONLY
}
```

Load `QueryRouterConfig` from env vars: `TYPEDB_READ_TIMEOUT_MS`, `TYPEDB_WRITE_TIMEOUT_MS`, `PG_TIMEOUT_MS`, `QUERY_ROUTER_PG_ONLY`.

`QueryRouter` must implement `Clone` (all fields are `Arc`-wrapped or `Clone`-able).

#### Initialization

```rust
impl QueryRouter {
    pub async fn new(
        pg: sqlx::PgPool,
        typedb: Arc<veracity_typedb::TypeDbPool>,
        redis_pool: Arc<deadpool_redis::Pool>,
        config: QueryRouterConfig,
    ) -> anyhow::Result<Self>;
}
```

Called from `main()` after `build_postgres_service()`. The `typedb_available` flag starts as `true`. A background `tokio::spawn` task pings TypeDB every 30 seconds (`typedb.health_check().await`) and sets the flag accordingly.

#### dispatch() — Top-Level Entry Point

```rust
pub async fn dispatch(
    &self,
    req: QueryRequest,
) -> Result<serde_json::Value, QueryRouterError>;
```

This is what handlers call. It:
1. Records start time for `query_ms`.
2. Calls `classify(&req)`.
3. If `degraded_mode_pg_only` and decision is `TypeDBOnly`: return `Err(QueryRouterError::TypeDBUnavailable)`.
4. If `degraded_mode_pg_only` and decision is `Combined`: downgrade to PG-only path with `partial_graph: true`.
5. Dispatches to `pg_queries`, `typedb_queries`, or `combined` based on `RouteDecision`.
6. Wraps the result in `ApiEnvelope` with `RoutingMetadata`.

#### health_check()

```rust
pub async fn health_check(&self) -> GraphHealthReport;

#[derive(serde::Serialize)]
pub struct GraphHealthReport {
    pub postgres:  DbHealth,
    pub typedb:    TypeDbHealthDetail,
    pub redis:     DbHealth,
    pub cdc:       CdcHealth,
    pub mode:      OperationMode,
}

#[derive(serde::Serialize)]
pub struct DbHealth { pub healthy: bool, pub latency_ms: u64 }

#[derive(serde::Serialize)]
pub struct TypeDbHealthDetail {
    pub healthy: bool,
    pub latency_ms: u64,
    pub read_pool: PoolStats,
    pub write_pool: PoolStats,
}

#[derive(serde::Serialize)]
pub struct PoolStats { pub active_sessions: u32, pub max_sessions: u32 }

#[derive(serde::Serialize)]
pub struct CdcHealth {
    pub lag_ms: u64,
    pub consumer_status: String,
    pub pending_events: u64,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OperationMode { Full, TypedbDegraded, PgOnly }
```

Perform live pings to PG (`SELECT 1`), TypeDB (`health_check()`), and Redis (`PING`). Read `cdc_lag_ms` and `cdc_pending_events` from Redis keys (written by CDC consumer — see Block 3). The `mode` field is derived: `PgOnly` if killswitch active, `TypedbDegraded` if `typedb_available = false`, else `Full`.

### 5. `pg_queries.rs`

These functions implement the PostgreSQL halves of combined queries. Use `sqlx::query_as!` or `sqlx::query!`. All take `&sqlx::PgPool` and user-scoping parameters. Apply `tokio::time::timeout` with `config.pg_timeout_ms` at the call site in `combined.rs`, not inside these functions (keeps functions testable).

Implement the following (SQL from design doc Section 5):

| Function | Query | Returns |
|---|---|---|
| `fetch_workspace_meta(pg, workspace_id, user_id)` | Section 5.1 | `WorkspaceMeta` |
| `fetch_article_sources(pg, workspace_id, user_id, limit, offset)` | Section 5.2 | `Vec<ArticleRow>` |
| `check_subscription_gate(pg, article_id, user_id)` | Section 5.3 | `SubscriptionGate` |
| `fetch_monitor_config(pg, user_id)` | Section 5.4 | `Vec<MonitorRow>` |
| `fetch_llm_interaction(pg, interaction_id, user_id)` | Section 5.5 | `LlmInteractionRow` |
| `fetch_feed_articles(pg, user_id, workspace_id, limit, offset)` | Section 5.6 | `Vec<FeedArticleRow>` |

Define plain `struct` types for each return value (e.g., `WorkspaceMeta`, `ArticleRow`). Derive `serde::Serialize` on all of them.

### 6. `typedb_queries.rs`

These functions implement the TypeDB read-query halves. Each function:
1. Acquires a read transaction from `typedb.read_transaction()`.
2. Uses `veracity_typedb::QueryBuilder::for_user(user_id)` to construct a `ScopedQuery`.
3. Executes via `tx.execute(&query)` or `tx.execute_one(&query)`.
4. Deserializes TypeDB row results into typed structs using `QueryRow` accessor methods from Block 1.
5. Returns the typed result — **never** raw `serde_json::Value` from this layer; serialization happens at the envelope level.

> **CRITICAL: User-ID Scoping — Security Requirement**
>
> Every query function receives `user_id: &str` and MUST constrain ALL matched entities/relations to that user. Omitting `has user-id $uid` from any entity match creates a **cross-user data leak**.
>
> **Mandatory pattern for all query functions:**
>
> 1. Call `QueryBuilder::for_user(user_id)` — this injects `$uid == "<user_id>";`
> 2. In the match pattern, add `has user-id $uid` on **every** main entity and user-owned relation
>
> ```rust
> // WRONG — cross-user data leak
> let query = QueryBuilder::for_user(user_id).fetch_query(
>     &format!("$e isa evidence-entity, has entity-id \"{}\";", eid),
>     "$e: entity-id, name;",
> );
>
> // CORRECT — user-scoped
> let query = QueryBuilder::for_user(user_id).fetch_query(
>     &format!("$e isa evidence-entity, has entity-id \"{}\", has user-id $uid;", eid),
>     "$e: entity-id, name;",
> );
> ```

Implement one function per TypeQL template from design doc Section 4:

| Function | Section | User-ID scoping pattern |
|---|---|---|
| `fetch_entity(typedb, entity_id, user_id)` | 4.1 | `$e ... has user-id $uid;` |
| `fetch_direct_relationships(typedb, entity_id, user_id)` | 4.2 | `$e ... has user-id $uid; $link ... has user-id $uid;` |
| `fetch_workspace_evidence(typedb, workspace_id, user_id)` | 4.3 | `$w ... has user-id $uid; $ref ... has user-id $uid;` |
| `fetch_working_theories(typedb, workspace_id, user_id)` | 4.4 | `$t ... has user-id $uid;` |
| `fetch_theory_evidence_links(typedb, theory_id, user_id)` | 4.5 | `$t ... has user-id $uid; $link ... has user-id $uid;` |
| `fetch_evidence_lifecycle(typedb, entity_id, user_id)` | 4.6 | `$e ... has user-id $uid;` |
| `fetch_citation_graph(typedb, document_id, depth, user_id)` | 4.7 | `$doc ... has user-id $uid; $cited ... has user-id $uid;` |
| `run_single_point_of_origin(typedb, user_id)` | 4.8 | Function call — user_id passed as argument |
| `run_cascading_negation(typedb, negated_entity_id, user_id)` | 4.9 | Function call — user_id passed as argument |
| `fetch_theory_relationships(typedb, theory_id, user_id)` | 4.10 | `$t1 ... has user-id $uid; $rel ... has user-id $uid;` |
| `fetch_corroboration_count(typedb, link_id, user_id)` | 4.11 | `$link ... has user-id $uid;` |

**Important**: The TypeQL templates in the design doc use string placeholders like `"<entity_id>"`. In the actual implementation, these values are injected via `QueryBuilder`, not via `format!()` string interpolation. Study how `ScopedQuery::new()` and `QueryBuilder::match_query()` work in Block 1 before implementing these functions.

**TypeQL exact templates**: Copy verbatim from design doc Sections 4.1–4.11 as the basis for each function's query string. Do not modify attribute names — they must match the schema in `schemas/typedb/veracity-schema.tql`.

> **Supported QueryBuilder Methods**
>
> Use only these methods from `QueryBuilder::for_user(user_id)`:
>
> | Method | TypeQL Kind | Use Case |
> |---|---|---|
> | `match_query(pattern)` | MATCH | Read-only queries |
> | `fetch_query(match_pattern, fetch_clause)` | MATCH + FETCH | Attribute extraction |
> | `insert_query(pattern)` | MATCH + INSERT | Create entities and relations |
> | `delete_query(match_pattern, delete_pattern)` | MATCH + DELETE | Delete entities and relations |
> | `function_call(name, args)` | Function invocation | Inference functions |
>
> **There is NO `update_query()` method.** To update attributes, use a MATCH + DELETE + INSERT sequence in separate queries within one write transaction:
> ```rust
> // Delete old attribute
> let del = QueryBuilder::for_user(user_id).delete_query(
>     &format!("$t isa working-theory, has theory-id \"{}\", has user-id $uid, has theory-text $old;", id),
>     "$t has $old;",
> );
> tx.execute(&del).await?;
> // Insert new attribute
> let ins = QueryBuilder::for_user(user_id).insert_query(
>     &format!("$t isa working-theory, has theory-id \"{}\", has user-id $uid; insert $t has theory-text \"{}\";", id, escaped_text),
> );
> tx.execute(&ins).await?;
> ```

Define typed result structs for each (e.g., `EntityResult`, `RelationshipResult`, `EvidenceItem`, `TheoryItem`, `CitationNode`). Derive `serde::Serialize`.

### 7. `typedb_write.rs`

Implements all Research Graph write operations. Each function:
1. Acquires a **write** transaction from `typedb.write_transaction()`.
2. Constructs the TypeQL insert/update/delete via `QueryBuilder::for_user(user_id)`.
3. Commits on success or rolls back on error.
4. Does **not** touch the cache — cache invalidation is called by `combined.rs` or the handler after a successful write.

Implement these write functions (TypeQL from design doc Section 9):

| Function | HTTP verb + path | Section |
|---|---|---|
| `create_research_question(typedb, workspace_id, user_id, question_text, parent_question_id)` | POST /api/research/{workspace_id}/questions | 9.1 |
| `create_working_theory(typedb, workspace_id, user_id, theory_text)` | POST /api/research/{workspace_id}/theories | 9.2 |
| `update_working_theory(typedb, theory_id, user_id, theory_text, status)` | PATCH /api/research/{workspace_id}/theories/{theory_id} | 9.2 |
| `link_theory_to_evidence(typedb, theory_id, evidence_id, user_id, qualification)` | POST /api/research/{workspace_id}/theories/{theory_id}/evidence | 9.3 |
| `link_theory_to_question(typedb, theory_id, question_id, user_id)` | POST /api/research/{workspace_id}/theories/{theory_id}/questions/{question_id} | 9.4 |
| `create_theory_relationship(typedb, theory_id, related_theory_id, user_id, relationship_type)` | POST /api/research/{workspace_id}/theories/{theory_id}/relationships | 9.5 |
| `add_reasoning_step(typedb, theory_id, user_id, step_text, chain_position)` | POST /api/research/{workspace_id}/theories/{theory_id}/reasoning | 9.6 |
| `create_annotation(typedb, workspace_id, user_id, target_id, target_type, annotation_text)` | POST /api/research/{workspace_id}/annotations | 9.7 |
| `record_llm_interaction(typedb, interaction_id, workspace_id, user_id, produced_theory_ids, produced_question_ids)` | POST /api/research/{workspace_id}/llm-interactions | 9.8 |
| `delete_working_theory(typedb, theory_id, user_id)` | DELETE /api/research/{workspace_id}/theories/{theory_id} | 9 (delete) |

All functions return `Result<(), QueryRouterError>`. On TypeDB failure, map to `QueryRouterError::TypeDB(e.to_string())`. On timeout, map to `QueryRouterError::InferenceTimeout { timeout_ms: config.typedb_write_timeout_ms }`.

`record_llm_interaction` must insert all produced artifacts in a single write transaction (see Section 9.8 design note).

The `delete_working_theory` function must explicitly delete `theory-evidence-link` and `theory-addresses-question` relations before deleting the theory entity, within the same transaction (TypeDB does not cascade deletes automatically).

> **CRITICAL: Delete Operations with Optional Relations**
>
> TypeQL `match ... delete;` silently succeeds with zero matches (it's a no-op, not an error). If you match a theory AND its relations in a single query, and the theory has no relations, the entire delete silently does nothing — the theory remains.
>
> **Use separate queries in sequence within one transaction:**
> ```rust
> // Step 1: Delete evidence links (no-op if none exist)
> let q1 = QueryBuilder::for_user(user_id).delete_query(
>     &format!("$t isa working-theory, has theory-id \"{}\", has user-id $uid;
> $link isa theory-evidence-link (theory: $t);", theory_id),
>     "$link;",
> );
> tx.execute(&q1).await?;
>
> // Step 2: Delete question links (no-op if none exist)
> let q2 = QueryBuilder::for_user(user_id).delete_query(
>     &format!("$t isa working-theory, has theory-id \"{}\", has user-id $uid;
> $q isa theory-addresses-question (addressing-theory: $t);", theory_id),
>     "$q;",
> );
> tx.execute(&q2).await?;
>
> // Step 3: Delete the theory itself (guaranteed to match if it exists)
> let q3 = QueryBuilder::for_user(user_id).delete_query(
>     &format!("$t isa working-theory, has theory-id \"{}\", has user-id $uid;", theory_id),
>     "$t;",
> );
> tx.execute(&q3).await?;
> tx.commit().await?;
> ```

### 8. `combined.rs`

Implements application-level joins for Category D queries. Each function fires PG and TypeDB queries concurrently with `tokio::join!`.

Pattern for all combined functions:

```rust
pub async fn get_workspace_detail(
    router: &QueryRouter,
    workspace_id: &str,
    user_id: &str,
) -> Result<ApiEnvelope<WorkspaceDetailResponse>, QueryRouterError> {
    let start = std::time::Instant::now();

    // Check Redis cache first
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

    // Parallel fetch
    let pg_future = tokio::time::timeout(
        Duration::from_millis(router.config.pg_timeout_ms),
        pg_queries::fetch_workspace_meta(&router.pg, workspace_id, user_id),
    );
    let typedb_future = tokio::time::timeout(
        Duration::from_millis(router.config.typedb_read_timeout_ms),
        typedb_queries::fetch_workspace_evidence(&router.typedb, workspace_id, user_id),
    );

    let (pg_result, typedb_result) = tokio::join!(pg_future, typedb_future);

    // PG failure is fatal
    let meta = pg_result
        .map_err(|_| QueryRouterError::Postgres(sqlx::Error::PoolTimedOut))?
        .map_err(QueryRouterError::Postgres)?;

    // TypeDB failure is graceful
    let (graph, partial, graph_source) = match typedb_result {
        Ok(Ok(g)) => (GraphData::Full(serde_json::to_value(g).unwrap()), false, GraphSource::TypeDB),
        Ok(Err(e)) => {
            tracing::warn!(workspace_id, error = %e, "TypeDB degraded for workspace fetch");
            (GraphData::Unavailable { reason: e.to_string() }, true, GraphSource::Unavailable)
        }
        Err(_) => {
            tracing::warn!(workspace_id, "TypeDB timeout for workspace fetch");
            (GraphData::Unavailable { reason: "timeout".to_string() }, true, GraphSource::Unavailable)
        }
    };

    let cdc_lag = router.cache.get_cdc_lag().await;

    let response = WorkspaceDetailResponse { meta, graph };
    let envelope = ApiEnvelope {
        data: response.clone(),
        meta: RoutingMetadata {
            partial_graph: partial,
            graph_lag_ms: if cdc_lag > 0 { Some(cdc_lag) } else { None },
            graph_source,
            cache_hit: false,
            query_ms: start.elapsed().as_millis() as u64,
        },
    };

    // Store merged result in cache
    router.cache.set(
        &cache_key,
        &envelope.data,
        router.config.cache_ttl_ws_meta_s,
    ).await.ok();

    Ok(envelope)
}
```

Implement combined functions for each Category D variant:
- `get_workspace_detail` — PG: workspace meta; TypeDB: workspace evidence + working theories
- `get_source_document_view` — PG: article content; TypeDB: entity mentions, citations
- `get_evidence_feed_view` — PG: feed articles; TypeDB: entity extractions per article
- `get_monitor_alerts` — PG: monitor config; TypeDB: lifecycle state changes for monitored entities
- `get_llm_interaction_provenance` — PG: full prompt/response text; TypeDB: produced artifact graph

Read the CDC lag from Redis (`cdc_lag_ms` key) and apply the threshold rules from Section 7:
- `< 10_000`: `graph_lag_ms: None`
- `10_000..60_000`: `graph_lag_ms: Some(lag)`, `partial_graph: false`
- `>= 60_000`: `graph_lag_ms: Some(lag)`, `partial_graph: true`

### 9. `cache.rs`

```rust
pub struct RedisCache {
    pool: deadpool_redis::Pool,
    db_index: u8,  // default: 1 (reserve 0 for CDC stream)
}

impl RedisCache {
    pub fn new(pool: deadpool_redis::Pool, db_index: u8) -> Self;

    /// Read-through: return cached value or None on miss/error.
    pub async fn get<T: serde::de::DeserializeOwned>(&self, key: &str) -> Option<T>;

    /// Write to cache. TTL in seconds. Fire-and-forget on error (log warning).
    pub async fn set<T: serde::Serialize>(&self, key: &str, value: &T, ttl_s: u64) -> Result<(), String>;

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

Cache key patterns — these must be used consistently across all modules that invalidate or write cache entries:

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

Redis timeout: 200ms for reads (skip cache on timeout), 500ms for writes (fire-and-forget, log warning). Use `tokio::time::timeout` around all Redis operations.

#### Stale-While-Revalidate for Inference

When dispatching an inference query, check `is_near_expiry(key, 0.8)`. If the key exists and is in the revalidation window, serve the cached value immediately and spawn a background task to refresh:

```rust
async fn get_inference_cached(
    router: &QueryRouter,
    pattern: InferencePattern,
    user_id: &str,
    scope_hash: &str,
) -> Result<serde_json::Value, QueryRouterError> {
    let key = format!("qr:inference:{}:{}:{}", pattern_name(&pattern), user_id, scope_hash);

    if let Some(cached) = router.cache.get::<serde_json::Value>(&key).await {
        if router.cache.is_near_expiry(&key, 0.8).await {
            let r = router.clone();
            let k = key.clone();
            let p = pattern.clone();
            let u = user_id.to_string();
            tokio::spawn(async move {
                if let Ok(fresh) = run_inference(&r, &p, &u).await {
                    r.cache.set(&k, &fresh, r.config.cache_ttl_inference_s).await.ok();
                }
            });
        }
        return Ok(cached);
    }

    let result = run_inference(router, &pattern, user_id).await?;
    router.cache.set(&key, &result, router.config.cache_ttl_inference_s).await.ok();
    Ok(result)
}
```

#### CDC-Driven Cache Invalidation

The CDC consumer (Block 3) publishes invalidation signals to Redis key `cdc:invalidate:{table}:{record_id}:{user_id}`. The `RedisCache` does not subscribe to these internally — the CDC consumer calls `cache.del()` and `cache.del_pattern()` directly after each TypeDB write commit (see design doc Section 6 code snippet). The cache module just needs to expose `del` and `del_pattern` with the correct key patterns documented above.

#### Write-through Invalidation on Research Graph Writes

After every successful `typedb_write::*` call in the route handlers, invalidate the affected keys. Table from design doc Section 9:

| Write | Keys to invalidate |
|---|---|
| Create/update theory | `qr:theories:{workspace_id}:{user_id}` |
| Link theory to evidence | `qr:tel:{theory_id}:{user_id}`, `qr:theories:{workspace_id}:{user_id}` |
| Link theory to question | `qr:theories:{workspace_id}:{user_id}` |
| Create theory relationship | `qr:theories:{workspace_id}:{user_id}` |
| Add reasoning step | `qr:theories:{workspace_id}:{user_id}` |
| Create annotation (entity target) | `qr:entity:{user_id}:{target_id}` |
| Delete theory | `qr:theories:{workspace_id}:{user_id}`, `qr:tel:{theory_id}:{user_id}` |

Invalidation is synchronous (before the HTTP response is sent).

### 10. `events.rs`

#### GraphEvent Types

```rust
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum GraphEvent {
    EvidenceAdded {
        workspace_id: String,
        entity_id: String,
        entity_type: String,
        at: chrono::DateTime<chrono::Utc>,
    },
    EvidenceStateChanged {
        workspace_id: String,
        entity_id: String,
        from: String,
        to: String,
        at: chrono::DateTime<chrono::Utc>,
    },
    TheoryUpdated {
        workspace_id: String,
        theory_id: String,
        change: String,  // "created" | "updated" | "deleted"
        at: chrono::DateTime<chrono::Utc>,
    },
    InferenceComplete {
        job_id: String,
        pattern: String,
        status: String,  // "success" | "error"
        at: chrono::DateTime<chrono::Utc>,
    },
    GraphSync {
        workspace_id: String,
        lag_ms: u64,
        pending_events: u64,
    },
}
```

Redis channel pattern: `graph:events:{user_id}:{workspace_id}`

#### SSE Handler

```rust
pub async fn graph_events_sse(
    State(state): State<AppState>,
    Query(params): Query<EventStreamParams>,
    // auth extractor — use the existing JWT extractor pattern from crates/api/src/auth.rs
    auth: AuthUser,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>>;
```

Before opening the Redis subscription, validate that `params.workspace_id` belongs to `auth.user_id` by querying PG (`SELECT id FROM workspaces WHERE id = $1 AND user_id = $2`). If not found, return HTTP 403 (before entering the SSE stream). Use `async_stream::stream!` for the body (already in `Cargo.toml`).

Emit a `graph-sync` event immediately on connection (current lag state). Then forward all Redis pub/sub messages to the SSE stream. Use `axum::response::sse::KeepAlive` with 30s interval and `"ping"` text.

#### Polling Fallback

```rust
pub async fn graph_snapshot(
    State(state): State<AppState>,
    Path(workspace_id): Path<String>,
    headers: axum::http::HeaderMap,
    auth: AuthUser,
) -> impl IntoResponse;
```

Validate workspace ownership. Compute ETag as `sha256(workspace_id + last_write_timestamp + theory_count.to_string() + evidence_count.to_string())` (hex-encode). Compare against `If-None-Match` header. Return 304 on match, 200 with body on mismatch.

#### Post-Write Event Publishing

After every successful Research Graph write in `typedb_write.rs`, publish the appropriate `GraphEvent` to Redis. This is called by the route handlers after the TypeDB write and cache invalidation complete:

```rust
pub async fn publish_graph_event(
    cache: &RedisCache,
    user_id: &str,
    workspace_id: &str,
    event: &GraphEvent,
) -> Result<(), String> {
    let channel = format!("graph:events:{}:{}", user_id, workspace_id);
    let payload = serde_json::to_string(event).map_err(|e| e.to_string())?;
    cache.publish(&channel, &payload).await
}
```

### 11. Route Handlers (`routes/api/graph.rs` and `routes/api/rg_write.rs`)

#### `graph.rs` — Read and SSE Routes

```rust
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/graph/entities/{entity_id}", get(get_entity))
        .route("/graph/entities/{entity_id}/relationships", get(get_entity_relationships))
        .route("/graph/workspaces/{workspace_id}/evidence", get(get_workspace_evidence))
        .route("/graph/workspaces/{workspace_id}/theories", get(get_workspace_theories))
        .route("/graph/workspaces/{workspace_id}", get(get_workspace_detail))
        .route("/graph/theories/{theory_id}/evidence", get(get_theory_evidence_links))
        .route("/graph/entities/{entity_id}/lifecycle", get(get_evidence_lifecycle))
        .route("/graph/documents/{document_id}/citations", get(get_citation_graph))
        .route("/graph/theories/{theory_id}/relationships", get(get_theory_relationships))
        .route("/graph/inference/request", post(request_inference_job))
        .route("/graph/inference/{job_id}", get(get_inference_job))
        .route("/graph/events", get(events::graph_events_sse))
        .route("/graph/snapshot/{workspace_id}", get(events::graph_snapshot))
}
```

Each handler translates path/query params into a `QueryRequest` variant, calls `state.query_router.dispatch(req).await`, maps `QueryRouterError` to `RouteError`, and returns `Json(result)`.

For inference jobs (`request_inference_job`): generate a `job_id` (UUID), store the `InferenceJob` in Redis under `inference:job:{job_id}`, spawn a `tokio::task` that runs the TypeDB inference query and updates the job in Redis on completion (including publishing an `InferenceComplete` event), return `StatusCode::ACCEPTED` (202) with `{ "job_id": "..." }`.

#### `rg_write.rs` — Research Graph Write Routes

```rust
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/research/{workspace_id}/questions", post(create_question))
        .route("/research/{workspace_id}/theories", post(create_theory))
        .route("/research/{workspace_id}/theories/{theory_id}", patch(update_theory).delete(delete_theory))
        .route("/research/{workspace_id}/theories/{theory_id}/evidence", post(link_theory_evidence))
        .route("/research/{workspace_id}/theories/{theory_id}/questions/{question_id}", post(link_theory_question))
        .route("/research/{workspace_id}/theories/{theory_id}/relationships", post(create_theory_relationship))
        .route("/research/{workspace_id}/theories/{theory_id}/reasoning", post(add_reasoning_step))
        .route("/research/{workspace_id}/annotations", post(create_annotation))
        .route("/research/{workspace_id}/llm-interactions", post(record_llm_interaction))
}
```

Each handler:
1. Extracts `auth: AuthUser` and validates `workspace_id` belongs to `auth.user_id`.
2. Calls the appropriate `typedb_write::*` function with a `tokio::time::timeout` of `config.typedb_write_timeout_ms`.
3. On TypeDB unavailable: return 503 (no fallback — research writes have no PG fallback).
4. On success: invalidate affected cache keys (see Section 9 table above).
5. On success: publish the appropriate `GraphEvent` via `events::publish_graph_event`.
6. Return 201 Created with the created entity's ID, or 200 for updates.

### 12. `main.rs` Changes

Add the following after `build_service_state()` and before constructing `AppState`:

```rust
// Initialize Redis pool for query router cache
let redis_url = std::env::var("REDIS_URL").unwrap_or_else(|_| "redis://localhost:6379".to_string());
let redis_cfg = deadpool_redis::Config::from_url(&redis_url);
let redis_pool = Arc::new(
    redis_cfg.create_pool(Some(deadpool_redis::Runtime::Tokio1))
        .context("Failed to create Redis pool")?
);

// Initialize TypeDB pool (uses TYPEDB_HOST, TYPEDB_PORT, TYPEDB_DATABASE env vars)
let typedb_config = veracity_typedb::TypeDbConfig::from_env()?;
let typedb_pool = Arc::new(veracity_typedb::TypeDbPool::connect(&typedb_config).await
    .map_err(|e| anyhow::anyhow!("Failed to connect to TypeDB: {}", e))?);
tracing::info!("TypeDB pool initialized");

// Initialize Query Router
let qr_config = query_router::QueryRouterConfig {
    typedb_read_timeout_ms: std::env::var("TYPEDB_READ_TIMEOUT_MS")
        .ok().and_then(|s| s.parse().ok()).unwrap_or(15_000),
    typedb_write_timeout_ms: std::env::var("TYPEDB_WRITE_TIMEOUT_MS")
        .ok().and_then(|s| s.parse().ok()).unwrap_or(5_000),
    pg_timeout_ms: std::env::var("PG_TIMEOUT_MS")
        .ok().and_then(|s| s.parse().ok()).unwrap_or(3_000),
    cache_ttl_evidence_s: 300,
    cache_ttl_theories_s: 120,
    cache_ttl_inference_s: 60,
    cache_ttl_ws_meta_s: 600,
    cache_ttl_article_s: 1_800,
    degraded_mode_pg_only: std::env::var("QUERY_ROUTER_PG_ONLY")
        .map(|v| v == "true" || v == "1")
        .unwrap_or(false),
};

let query_router = Arc::new(
    query_router::QueryRouter::new(
        // Extract PgPool from service — see note below
        pg_pool.clone(),
        typedb_pool,
        redis_pool.clone(),
        qr_config,
    ).await?
);
```

The `PgPool` needed by `QueryRouter` is the same pool used by `ServiceState`. Extract it before building `ServiceState` or expose it from `ServiceState`. The simplest approach: create the `PgPool` first, pass it to both `build_postgres_service()` and `QueryRouter::new()`.

Add `query_router: Arc<QueryRouter>` to `AppState`. The existing `service: Arc<ServiceState>` field is unchanged.

Add `mod query_router;` to the module declarations in `main.rs`.

Also add `validate_dependencies` check for TypeDB (advisory, same pattern as GoTrue check):
```rust
let typedb_url = format!("{}:{}", config.typedb_host, config.typedb_port);
// advisory ping only — server starts regardless
```

### 13. AppState Extension

```rust
pub struct AppState {
    // ... all existing fields unchanged ...
    pub service: Arc<ServiceState>,
    // New:
    pub query_router: Option<Arc<query_router::QueryRouter>>,
    pub redis_pool: Arc<deadpool_redis::Pool>,
}
```

> **CRITICAL: AppState Integration Pattern**
>
> `query_router` is `Option<Arc<QueryRouter>>` for graceful degradation when TypeDB is unavailable at startup:
> - Initialize to `Some(Arc::new(QueryRouter::new(...)))` on success
> - Initialize to `None` if TypeDB is unreachable (log error, continue serving PG-only routes)
>
> **Every handler that uses query_router must extract it with:**
> ```rust
> let qr = state.query_router.as_ref()
>     .ok_or_else(|| RouteError::service_unavailable("Query router unavailable — TypeDB not connected"))?;
> ```

> **CRITICAL: Router State Type**
>
> The router is built as `Router::<AppState>::new()`. All handler signatures MUST use `State<AppState>`, NOT `State<Arc<AppState>>`:
> ```rust
> // CORRECT
> async fn handler(State(state): State<AppState>, ...) { ... }
>
> // WRONG — Axum cannot extract Arc<AppState> from Router<AppState>
> async fn handler(State(state): State<Arc<AppState>>, ...) { ... }
> ```

Existing handlers that use `state.service.*` are not touched.

### 14. Health Route Extension (`routes/health.rs`)

Add `GET /health/graph` route that calls `state.query_router.health_check().await` and returns `Json(report)`. The existing `GET /health` is unchanged.

## Type Definitions

```rust
// Convenience aliases used across the module
pub type QrResult<T> = Result<T, QueryRouterError>;

// Cache TTL constants (use config values at runtime; these are compile-time defaults for tests)
pub const DEFAULT_ENTITY_TTL_S: u64 = 300;
pub const DEFAULT_THEORY_TTL_S: u64 = 120;
pub const DEFAULT_INFERENCE_TTL_S: u64 = 60;
pub const INFERENCE_SWR_FRACTION: f64 = 0.8;

// Redis channel pattern
pub const GRAPH_EVENTS_CHANNEL: &str = "graph:events";    // + :{user_id}:{workspace_id}
pub const CDC_LAG_KEY: &str = "cdc:health:lag_ms";        // written by CDC consumer
pub const CDC_PENDING_KEY: &str = "cdc:health:pending";   // written by CDC consumer
```

## Example Usage

Handler calling the router for a TypeDB-only entity lookup:

```rust
async fn get_entity(
    State(state): State<AppState>,
    Path(entity_id): Path<String>,
    auth: AuthUser,
) -> Result<Json<serde_json::Value>, RouteError> {
    let req = QueryRequest::EntityLookup {
        entity_id,
        user_id: auth.user_id.clone(),
    };
    state.query_router
        .dispatch(req)
        .await
        .map(Json)
        .map_err(|e| RouteError(e.http_status(), e.to_string()))
}
```

Handler calling combined workspace detail:

```rust
async fn get_workspace_detail(
    State(state): State<AppState>,
    Path(workspace_id): Path<String>,
    auth: AuthUser,
) -> Result<Json<serde_json::Value>, RouteError> {
    let req = QueryRequest::WorkspaceDetail {
        workspace_id,
        user_id: auth.user_id.clone(),
    };
    state.query_router
        .dispatch(req)
        .await
        .map(Json)
        .map_err(|e| RouteError(e.http_status(), e.to_string()))
}
// Response body includes meta.partial_graph, meta.graph_lag_ms, meta.cache_hit
```

Research Graph write handler pattern:

```rust
async fn create_theory(
    State(state): State<AppState>,
    Path(workspace_id): Path<String>,
    auth: AuthUser,
    Json(body): Json<CreateTheoryBody>,
) -> Result<impl IntoResponse, RouteError> {
    // Validate workspace ownership
    // ...

    // Write to TypeDB
    let theory_id = uuid::Uuid::new_v4().to_string();
    typedb_write::create_working_theory(
        &state.query_router.typedb,
        &workspace_id,
        &auth.user_id,
        &body.theory_text,
    ).await.map_err(|e| RouteError(e.http_status(), e.to_string()))?;

    // Invalidate cache
    state.query_router.cache
        .del(&format!("qr:theories:{}:{}", workspace_id, auth.user_id))
        .await.ok();

    // Publish SSE event
    events::publish_graph_event(
        &state.query_router.cache,
        &auth.user_id,
        &workspace_id,
        &GraphEvent::TheoryUpdated {
            workspace_id: workspace_id.clone(),
            theory_id: theory_id.clone(),
            change: "created".to_string(),
            at: chrono::Utc::now(),
        },
    ).await.ok();

    Ok((StatusCode::CREATED, Json(serde_json::json!({ "theory_id": theory_id }))))
}
```

## Acceptance Criteria

- [ ] `cargo check -p veracity-api` passes with all new modules included
- [ ] `cargo check` (workspace) passes
- [ ] `classify()` correctly routes all `QueryRequest` variants to `RouteDecision` (verified by unit tests)
- [ ] All TypeQL templates match the attribute names in `schemas/typedb/veracity-schema.tql`
- [ ] `QueryBuilder::for_user()` from Block 1 is used for every TypeDB query — no raw string interpolation of user-supplied IDs
- [ ] Combined queries use `tokio::join!` for parallel fetch
- [ ] TypeDB failure in a combined query returns PG data with `meta.partial_graph: true` (not a 500)
- [ ] PG failure in a combined query returns 500
- [ ] `GET /api/graph/events` requires valid JWT and validates workspace ownership before opening subscription
- [ ] `POST /api/graph/inference/request` returns HTTP 202 with `job_id`; inference runs in background
- [ ] All Research Graph write endpoints return HTTP 503 when TypeDB is unavailable
- [ ] `GET /health/graph` returns structured JSON with pg/typedb/redis/cdc/mode fields
- [ ] `QUERY_ROUTER_PG_ONLY=true` env var causes all TypeDB-touching routes to return 503
- [ ] Redis cache timeouts (200ms read, 500ms write) do not cause request failures — cache is skipped on timeout
- [ ] Cache invalidation fires synchronously before HTTP response for all Research Graph write operations
- [ ] `GraphEvent` is published to Redis after every Research Graph write
- [ ] Unit tests cover: `classify()` for all variants, `QueryRouterConfig` defaults, cache key patterns, `QueryRouterError::http_status()` for all variants
- [ ] No `unwrap()` or `expect()` in production paths (only in tests or with explicit comment)
- [ ] Doc comments on all public types, functions, and modules

## Dependencies

- **Blocks this depends on**: Block 1 (`veracity-typedb` — `QueryBuilder`, `TypeDbPool`, `ScopedQuery`)
- **New crates to add to `crates/api/Cargo.toml`**:
  ```toml
  veracity-typedb = { path = "../typedb" }
  redis = "0.27"
  deadpool-redis = "0.15"
  ```
- **Already in `crates/api/Cargo.toml`** (no changes needed):
  - `async-stream = "0.3"`
  - `tokio-stream = "0.1"`
  - `futures = "0.3"`
  - `axum` (with SSE support via `axum::response::sse`)
  - `sqlx`
  - `serde`, `serde_json`
  - `thiserror`
  - `tracing`
  - `uuid`
  - `chrono`
- **Environment variables added** (document in `.env.example`):
  - `REDIS_URL` — Redis connection URL (default: `redis://localhost:6379`)
  - `TYPEDB_READ_TIMEOUT_MS` — default 15000
  - `TYPEDB_WRITE_TIMEOUT_MS` — default 5000
  - `PG_TIMEOUT_MS` — default 3000
  - `QUERY_ROUTER_PG_ONLY` — `true` / `1` to enable killswitch
