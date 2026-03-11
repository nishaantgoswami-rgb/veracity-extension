# Query Router Design

**Status:** Draft
**Date:** 2026-03-11
**Author:** Core team
**Relates to:** ADR-0008 (Knowledge Graph Architecture with TypeDB)

---

## Overview

The Query Router is the layer in the Veracity API that decides whether a given query goes to PostgreSQL, TypeDB, or both. It sits between the HTTP handler layer and the database adapters, making routing decisions at request time and handling the result-merge logic for combined queries.

This design document covers classification rules, combined-query join strategy, API surface, TypeQL query templates, PostgreSQL query templates, caching, consistency model, performance, Research Graph write path, real-time graph update notifications, and error handling.

---

## 1. Query Classification

### The Fundamental Split (from ADR-0008)

| Database   | Owns                                                                                      |
|------------|-------------------------------------------------------------------------------------------|
| PostgreSQL | Users, auth, subscriptions, payments, rate limits, feed configurations, app settings, raw article content, extraction pipeline results |
| TypeDB     | Entities, relationships, evidence lifecycle, working theories, reasoning chains, LLM interaction provenance, inference rules |

### Classification Decision Tree

```
Incoming request
│
├── Touches only user/auth/subscription data?
│   └── POSTGRES_ONLY
│
├── Touches only knowledge graph data?
│   ├── No inference, shallow traversal (depth ≤ 2)?
│   │   └── TYPEDB_ONLY (simple fetch)
│   └── Inference rules, deep traversal, theory reasoning?
│       └── TYPEDB_ONLY (inference mode — TypeDB reasoning engine)
│
└── Needs to join operational + knowledge data?
    └── COMBINED (application-level join — see section 3)
```

### Query Categories

#### Category A: Pure PostgreSQL

These queries never touch TypeDB. They are CRUD and operational.

- User profile read/write
- Authentication token validation
- Subscription and payment state
- Feed configuration
- App and workspace settings (metadata only — workspace anchor lives in TypeDB)
- Article raw content storage and retrieval
- LLM interaction full text (prompts, responses)
- Read state tracking
- Monitor configuration

#### Category B: Pure TypeDB — Simple

These queries read from TypeDB but do not invoke the reasoning engine. Traversal depth ≤ 2.

- Get entity by ID (`entity-id`)
- Get direct relationships for an entity (one hop)
- Get all evidence referenced in a workspace
- Get working theories for a workspace
- Get reasoning steps for a theory
- Get lifecycle history for a specific piece of evidence
- Get citations for a source document

#### Category C: Pure TypeDB — Inference

These queries activate TypeDB's native reasoning engine. They are the most expensive and the most valuable.

- Single-point-of-origin detection (citation graph)
- Citation cascade timing (temporal pattern)
- Circular citation detection
- Cascading negation blast radius
- Shared/exclusive evidence between competing theories
- Entity convergence across workspaces
- Network bottleneck (bridge node) detection
- Confirmation drift detection
- Theory completeness scoring
- Contradictory claims for an entity
- Coordinated publication detection

#### Category D: Combined (PostgreSQL + TypeDB)

These queries need data from both databases and require an application-level join.

- **Evidence feed view**: Article metadata (PG) + entity/claim extraction results (TypeDB)
- **Workspace detail**: Workspace settings/metadata (PG) + knowledge graph anchor + referenced evidence + working theories (TypeDB)
- **Source document view**: Raw content + publication metadata (PG) + entity mentions, claims, citations (TypeDB)
- **Monitor alerts**: Monitored entity config (PG) + lifecycle state change events (TypeDB)
- **LLM interaction provenance**: Full prompt/response text (PG) + produced artifacts in research graph (TypeDB)
- **User entity graph**: User account data (PG) + all entities owned by that user (TypeDB, scoped by user-id)

---

## 2. Combined Queries — Join Strategy

### Approach: Application-Level Join

Veracity uses an **application-level join** for all combined queries. There are no database-level joins, no materialized views that span both databases, and no shared foreign key constraints between PG and TypeDB.

**Rationale:**

1. TypeDB has no native JOIN semantics with external databases.
2. The data ownership split is clean enough that spans of both databases are narrow, well-defined, and always user-scoped.
3. Materialized views across two fundamentally different consistency models (PG MVCC vs. TypeDB snapshot) would create more problems than they solve.
4. Application-level joins keep each database's schema independent and allow CDC lag to be surfaced explicitly rather than hidden.

### Join Anatomy

Every combined query follows this pattern:

```
Step 1: Resolve anchor key
        The request carries a primary key (workspace_id, article_id, user_id, etc.)
        This key is the bridge between PG and TypeDB — the same UUID is stored
        as the @key attribute in TypeDB entities.

Step 2: Parallel fetch
        Fire PG query and TypeDB query concurrently (tokio::join! / tokio::try_join!).
        Each has its own timeout budget (see section 8).

Step 3: Merge
        Merge results in application code.
        If TypeDB is degraded, return PG data with a partial_graph: true flag.
        If PG is degraded, this is always fatal (PG is the write path).

Step 4: Annotate with lag
        Attach a graph_lag_ms field if the TypeDB data is known to be behind
        (see section 7).
```

### ID Bridge

The shared key is a UUID generated in PostgreSQL at write time and stored verbatim as:
- `workspace-id` attribute on `workspace` entities in TypeDB
- `document-id` attribute on `source-document` entities in TypeDB
- `user-id` attribute on all TypeDB entities (for multi-tenancy)
- `entity-id`, `claim-id`, `link-id` for knowledge graph objects

The API layer is responsible for knowing which UUID to pass to each database. No UUID translation or lookup table is needed.

### Example: Workspace Detail

```rust
async fn get_workspace_detail_combined(
    pg: &PgPool,
    typedb: &TypeDBClient,
    workspace_id: &str,
    user_id: &str,
) -> Result<WorkspaceDetail, QueryRouterError> {
    // Step 1: Parallel fetch
    let (pg_result, typedb_result) = tokio::join!(
        pg_fetch_workspace_meta(pg, workspace_id, user_id),
        typedb_fetch_workspace_graph(typedb, workspace_id, user_id),
    );

    // Step 2: PG failure is always fatal
    let meta = pg_result?;

    // Step 3: TypeDB failure is graceful
    let graph = match typedb_result {
        Ok(g) => GraphData::Full(g),
        Err(e) => {
            tracing::warn!(workspace_id, error = %e, "TypeDB degraded for workspace fetch");
            GraphData::Unavailable { reason: e.to_string() }
        }
    };

    Ok(WorkspaceDetail { meta, graph })
}
```

### Cache-Assisted Joins

For hot paths (workspace detail, entity feed view), the router checks Redis before firing both database queries. See section 6 for the caching strategy.

---

## 3. API Design

### Placement: Service Layer, Not HTTP Middleware

The Query Router is **not** an HTTP middleware layer. It is a **service within the Rust API crate** that the route handlers call directly.

**Why not middleware:** HTTP middleware sits on the request path and cannot inspect typed domain objects. The router needs semantic information (what entity IDs are involved, what inference function to call) that only exists after request deserialization.

**Why not query-specific handlers directly calling databases:** Handlers should not know which database backs a query. The router provides that isolation, enabling database changes without handler rewrites.

### Module Structure

```
crates/api/src/
    query_router/
        mod.rs                — QueryRouter struct, initialization, health check
        classifier.rs         — classify() function: request → RouteDecision
        pg_queries.rs         — PostgreSQL query functions (sqlx)
        typedb_queries.rs     — TypeDB read query functions (TypeQL templates)
        typedb_write.rs       — TypeDB write functions (Research Graph + shared write pool)
        combined.rs           — Application-level join orchestration
        cache.rs              — Redis cache layer
        error.rs              — QueryRouterError, degradation handling
        types.rs              — RouteDecision, GraphData, RoutingMetadata
        events.rs             — SSE handler, Redis pub/sub bridge, event types
```

### QueryRouter Struct

```rust
pub struct QueryRouter {
    pg: PgPool,
    typedb: Arc<TypeDBConnectionPools>,  // separate read + write pools (O-03)
    cache: Arc<RedisCache>,
    config: QueryRouterConfig,
    typedb_available: Arc<AtomicBool>,   // live health flag
}

pub struct TypeDBConnectionPools {
    pub read_pool: Arc<TypeDBSessionPool>,   // inference + simple fetches
    pub write_pool: Arc<TypeDBSessionPool>,  // CDC consumer + Research Graph writes
}

pub struct QueryRouterConfig {
    pub typedb_read_timeout_ms: u64,     // default: 15_000 (inference can be slow)
    pub typedb_write_timeout_ms: u64,    // default: 5_000
    pub pg_timeout_ms: u64,             // default: 3_000
    pub cache_ttl_evidence_s: u64,      // default: 300
    pub cache_ttl_inference_s: u64,     // default: 60
    pub degraded_mode_pg_only: bool,    // operator killswitch
}
```

### RouteDecision Enum

```rust
pub enum RouteDecision {
    PostgresOnly,
    TypeDBOnly { use_inference: bool },
    Combined { pg_first: bool },  // pg_first: start PG fetch before TypeDB
}
```

### classify() Function

```rust
pub fn classify(req: &QueryRequest) -> RouteDecision {
    match req {
        QueryRequest::UserProfile { .. }
        | QueryRequest::ArticleContent { .. }
        | QueryRequest::FeedConfig { .. }
        | QueryRequest::Subscription { .. } => RouteDecision::PostgresOnly,

        QueryRequest::EntityLookup { .. }
        | QueryRequest::EvidenceLifecycle { .. }
        | QueryRequest::WorkingTheories { .. }
        | QueryRequest::CitationGraph { depth, .. } if *depth <= 2 => {
            RouteDecision::TypeDBOnly { use_inference: false }
        }

        QueryRequest::InferencePattern { .. }
        | QueryRequest::CitationGraph { depth, .. } if *depth > 2
        | QueryRequest::CascadingNegation { .. }
        | QueryRequest::TheoryCompletion { .. } => {
            RouteDecision::TypeDBOnly { use_inference: true }
        }

        QueryRequest::WorkspaceDetail { .. }
        | QueryRequest::SourceDocumentView { .. }
        | QueryRequest::EvidenceFeedView { .. }
        | QueryRequest::MonitorAlerts { .. }
        | QueryRequest::LlmInteractionProvenance { .. } => {
            RouteDecision::Combined { pg_first: false }
        }
    }
}
```

### AppState Integration

The `QueryRouter` is added to `AppState` alongside the existing `ServiceState`:

```rust
pub struct AppState {
    // existing fields ...
    pub service: Arc<ServiceState>,
    pub query_router: Arc<QueryRouter>,  // new
}
```

Route handlers that need knowledge graph data call `state.query_router.*` instead of `state.service.*`. Existing operational handlers are unchanged.

---

## 4. TypeDB Query Patterns

All TypeQL queries are parameterized templates. String interpolation for user-supplied values is strictly forbidden — use TypeDB's native variable binding.

### 4.1 Entity Lookup by ID

```typeql
match
  $e isa evidence-entity,
    has entity-id $eid,
    has user-id $uid,
    has lifecycle-state $state,
    has name $name;
  $eid = "<entity_id>";
  $uid = "<user_id>";
fetch
  $e: entity-id, name, lifecycle-state, description, alias;
```

### 4.2 Direct Relationships for an Entity (Depth 1)

```typeql
match
  $link isa entity-link,
    has link-id $lid,
    has link-type $ltype,
    has lifecycle-state $state,
    has user-id $uid;
  $uid = "<user_id>";
  { $link (subject: $e) or $link (object: $e); };
  $e has entity-id "<entity_id>";
  $other isa evidence-entity,
    has entity-id $other_id,
    has name $other_name;
  { $link (subject: $e, object: $other) or $link (object: $e, subject: $other); };
fetch
  $link: link-id, link-type, lifecycle-state;
  $other: entity-id, name;
```

### 4.3 Evidence Referenced in a Workspace

```typeql
match
  $w isa workspace, has workspace-id "<workspace_id>";
  $ref isa workspace-evidence-ref (workspace: $w, referenced-evidence: $ev);
  $ev isa $ev-type;
  $ref has referenced-at $rat;
fetch
  $ev: entity-id, name, lifecycle-state, created-at;
  $ref: referenced-at;
```

### 4.4 Working Theories for a Workspace

```typeql
match
  $t isa working-theory,
    has workspace-id "<workspace_id>",
    has user-id "<user_id>",
    has theory-id $tid,
    has theory-text $text,
    has theory-status $status,
    has created-at $cat;
fetch
  $t: theory-id, theory-text, theory-status, created-at;
```

### 4.5 Theory Evidence Links (with qualification)

```typeql
match
  $t isa working-theory, has theory-id "<theory_id>";
  $link isa theory-evidence-link (theory: $t, evidence: $ev);
  $link has qualification $qual;
  $ev isa $ev-type;
fetch
  $ev: entity-id, name, lifecycle-state;
  $link: qualification;
```

### 4.6 Evidence Lifecycle History

```typeql
match
  $e isa evidence-entity, has entity-id "<entity_id>";
  { $tr isa supersession (superseded-evidence: $e); }
  or { $tr isa negation (negated-evidence: $e); }
  or { $tr isa retraction (retracted-evidence: $e); }
  or { $tr isa fabrication-marker (fabricated-evidence: $e); }
  or { $tr isa recontextualization (recontextualized-evidence: $e); };
  $tr has transitioned-at $tat, has transition-reason $reason;
fetch
  $tr: transitioned-at, transition-reason;
```

### 4.7 Citation Graph (depth 2)

```typeql
match
  $doc isa source-document, has document-id "<document_id>";
  $cite1 isa citation (citing-document: $doc, cited-document: $cited1);
  $cited1 isa source-document, has document-id $cited1_id;
  optional {
    $cite2 isa citation (citing-document: $cited1, cited-document: $cited2);
    $cited2 isa source-document, has document-id $cited2_id;
  };
fetch
  $cited1: document-id, title, published-at;
  $cited2: document-id, title, published-at;
```

### 4.8 Inference: Single-Point-of-Origin (Function Invocation)

TypeDB inference rules are defined in the schema as `fun` functions. The router invokes them:

```typeql
match
  $cluster isa! entity-link, has user-id "<user_id>";
  ?origin = single_point_of_origin($cluster);
fetch
  $cluster: link-id;
  ?origin;
```

The `single_point_of_origin` function is defined in the schema as a TypeDB inference rule that traces citation chains back to their originating document. The router passes the user_id scope and receives back link-ids flagged as single-origin patterns.

### 4.9 Inference: Cascading Negation Blast Radius

```typeql
match
  $negated isa evidence-entity, has entity-id "<negated_entity_id>";
  ?blast = cascading_negation_blast($negated, "<user_id>");
fetch
  ?blast;
```

### 4.10 Theory Relationships

```typeql
match
  $t1 isa working-theory, has theory-id "<theory_id>";
  $rel isa theory-relationship (primary-theory: $t1, secondary-theory: $t2);
  $rel has relationship-type $rtype;
  $t2 has theory-id $t2_id, has theory-text $t2_text;
fetch
  $t2: theory-id, theory-text, theory-status;
  $rel: relationship-type;
```

### 4.11 Corroboration Independence Count

```typeql
match
  $link isa entity-link, has link-id "<link_id>";
  $prov isa provenance (evidenced-claim: $link, source: $src);
  $src isa source-document, has publisher $pub;
fetch
  $src: document-id, publisher;
  count: count($src);
```

---

## 5. PostgreSQL Query Patterns

These queries use sqlx with the existing `PgPool`. They support the knowledge graph views by providing operational metadata that TypeDB does not store.

### 5.1 Workspace Metadata

```sql
SELECT
    id,
    user_id,
    name,
    description,
    created_at,
    updated_at,
    settings
FROM workspaces
WHERE id = $1 AND user_id = $2;
```

### 5.2 Article Raw Content for Source Document View

```sql
SELECT
    a.id,
    a.url,
    a.title,
    a.content,
    a.author,
    a.published_at,
    a.ingested_at,
    a.word_count,
    a.subscription_required
FROM articles a
JOIN workspace_sources ws ON ws.article_id = a.id
WHERE ws.workspace_id = $1
  AND a.user_id = $2
ORDER BY a.published_at DESC
LIMIT $3 OFFSET $4;
```

### 5.3 Subscription Gate Check

```sql
SELECT
    a.subscription_required,
    s.tier AS user_tier,
    s.status AS subscription_status
FROM articles a
CROSS JOIN LATERAL (
    SELECT tier, status
    FROM subscriptions
    WHERE user_id = $2
      AND status = 'active'
    LIMIT 1
) s
WHERE a.id = $1;
```

### 5.4 Monitor Configuration

```sql
SELECT
    m.id,
    m.user_id,
    m.entity_id,       -- TypeDB entity-id (UUID bridge)
    m.entity_name,
    m.notify_email,
    m.notify_in_app,
    m.frequency,
    m.last_checked_at
FROM monitors m
WHERE m.user_id = $1 AND m.active = true
ORDER BY m.created_at DESC;
```

### 5.5 LLM Interaction Full Text

```sql
SELECT
    i.id,             -- matches TypeDB interaction-id
    i.workspace_id,
    i.interaction_type,
    i.model_used,
    i.prompt,
    i.response,
    i.token_count,
    i.created_at
FROM llm_interactions i
WHERE i.id = $1 AND i.user_id = $2;
```

### 5.6 Feed Articles for Evidence Feed View

```sql
SELECT
    a.id,
    a.url,
    a.title,
    a.summary,
    a.published_at,
    a.source_name,
    a.subscription_required,
    f.name AS feed_name
FROM articles a
JOIN feed_items fi ON fi.article_id = a.id
JOIN feeds f ON f.id = fi.feed_id
WHERE f.user_id = $1
  AND fi.workspace_id = $2
ORDER BY a.published_at DESC
LIMIT $3 OFFSET $4;
```

---

## 6. Caching Strategy

### Cache Store

Redis (or Valkey — same protocol) is the cache. The same instance used for the CDC event stream (if deployed) is used for query caching. A separate logical database index (`SELECT 1` vs stream default `SELECT 0`) avoids key collisions.

### What Gets Cached

| Query type                        | TTL     | Cache key pattern                                      | Invalidation trigger                       |
|-----------------------------------|---------|--------------------------------------------------------|--------------------------------------------|
| Entity lookup (by entity-id)      | 5 min   | `qr:entity:{user_id}:{entity_id}`                     | CDC event: entity UPDATE/DELETE            |
| Working theories for workspace    | 2 min   | `qr:theories:{workspace_id}:{user_id}`                | API write: theory create/update/delete     |
| Evidence list for workspace       | 2 min   | `qr:ws-evidence:{workspace_id}:{user_id}`             | CDC event: workspace-evidence-ref          |
| Inference results (patterns)      | 1 min   | `qr:inference:{pattern}:{user_id}:{scope_hash}`       | CDC event: any evidence change for user    |
| Citation graph (depth ≤ 2)        | 5 min   | `qr:citations:{document_id}:{depth}`                  | CDC event: citation INSERT for document    |
| Workspace metadata (PG)           | 10 min  | `qr:ws-meta:{workspace_id}:{user_id}`                 | API write: workspace update                |
| Article content (PG)              | 30 min  | `qr:article:{article_id}`                             | Never (articles are immutable after ingest)|
| Theory evidence links             | 2 min   | `qr:tel:{theory_id}:{user_id}`                        | API write: link create/delete              |

### What Is Never Cached

- User auth tokens and session state (handled by GoTrue)
- Payment and subscription state (must always be fresh)
- Rate limiter counters (always live)
- Health check responses

### Cache Invalidation

**Write-through invalidation** for API-originated mutations: when a route handler writes data (create theory, add workspace source), it calls `cache.invalidate(key)` immediately after the write commits.

**CDC-driven invalidation** for TypeDB sync events: the CDC consumer (a background Tokio task) receives change events for TypeDB entities and invalidates affected cache keys. This covers the case where evidence state changes via the extraction pipeline rather than a user action.

```rust
// CDC event handler snippet
async fn on_cdc_event(event: CdcEvent, cache: Arc<RedisCache>) {
    match event.table.as_str() {
        "entity" => {
            let key = format!("qr:entity:{}:{}", event.user_id, event.record_id);
            cache.del(&key).await.ok();
            // Also invalidate inference results for this user (broad sweep)
            let pattern = format!("qr:inference:*:{}:*", event.user_id);
            cache.del_pattern(&pattern).await.ok();
        }
        "source-document" => {
            let key = format!("qr:article:{}", event.record_id);
            cache.del(&key).await.ok();
            let cite_key = format!("qr:citations:{}:*", event.record_id);
            cache.del_pattern(&cite_key).await.ok();
        }
        _ => {}
    }
}
```

### Cache Read Strategy

The router uses **read-through** caching: check cache first, on miss execute the database query, store the result before returning.

For combined queries, the cache stores the merged result (not the individual PG and TypeDB results). This means cache invalidation for a combined query fires on any mutation to either component.

---

## 7. Consistency Model

### The Lag Window

PostgreSQL is the write path for article ingestion and extraction results. TypeDB receives updates via the CDC pipeline (Postgres WAL → outbox → consumer → TypeDB write). Under normal conditions, CDC lag is measured in seconds. Under load or during recovery, it can reach minutes.

Veracity's consistency model is **eventual consistency** between PG and TypeDB, with explicit lag surfacing.

### What This Means for Queries

| Scenario                                              | Behavior                                                                                         |
|-------------------------------------------------------|--------------------------------------------------------------------------------------------------|
| Article just ingested (<30s ago)                      | PG has full article; TypeDB may not yet have extracted entities. Combined query returns partial_graph: true. |
| Entity extraction complete, CDC lag <5s              | TypeDB has entity; cache may still serve stale data. Cache TTL bounds worst-case staleness.       |
| TypeDB temporarily unavailable (see section 9)        | All TypeDB and combined queries return PG data + degraded_mode: true. Inference queries return 503. |
| CDC consumer backlog (event queue >1000 events)      | Graph lag escalates. Router reads `cdc_lag_ms` from health metric and annotates responses.        |

### Response Envelope for Combined Queries

All combined query responses include a metadata envelope:

```json
{
  "data": { ... },
  "meta": {
    "partial_graph": false,
    "graph_lag_ms": 120,
    "graph_source": "typedb",
    "cache_hit": true,
    "query_ms": 45
  }
}
```

`partial_graph: true` means TypeDB returned no data (lag, degradation, or genuine absence — the client cannot distinguish until the graph catches up). The client displays a banner: "Knowledge graph is syncing — entity relationships may not be complete."

### Stale-While-Revalidate for Inference

Inference results are expensive to compute and tolerate more staleness. When a cached inference result is near expiry (last 20% of TTL), the router serves the stale result immediately and fires a background refresh. This prevents thundering herds on inference endpoints.

```rust
async fn get_inference_cached(
    router: &QueryRouter,
    pattern: InferencePattern,
    user_id: &str,
) -> InferenceResult {
    let key = inference_cache_key(&pattern, user_id);
    if let Some(entry) = router.cache.get::<InferenceResult>(&key).await {
        if entry.is_near_expiry(0.8) {
            let r = router.clone();
            let k = key.clone();
            tokio::spawn(async move { r.refresh_inference_cache(&k).await });
        }
        return entry.value;
    }
    let result = router.typedb.run_inference(pattern, user_id).await?;
    router.cache.set(&key, &result, INFERENCE_TTL).await.ok();
    result
}
```

---

## 8. Performance

### Connection Pooling

**PostgreSQL:** `sqlx::PgPool` with the following configuration:

```toml
[database]
max_connections = 20
min_connections = 2
acquire_timeout_ms = 3_000
idle_timeout_s = 600
max_lifetime_s = 1_800
```

**TypeDB — Separate Read and Write Pools (addresses O-03):**

TypeDB sessions are separated into a read pool and a write pool to prevent long-running inference queries from starving CDC writes and Research Graph writes.

```toml
[typedb.read_pool]
max_sessions = 12          # larger — inference queries are slow and concurrent
session_type = "data"
transaction_type = "read"
transaction_timeout_ms = 15_000   # inference can take up to 15s

[typedb.write_pool]
max_sessions = 4           # smaller — writes are fast, high-priority
session_type = "data"
transaction_type = "write"
transaction_timeout_ms = 5_000
```

The read pool serves all read queries from the query router (Category B simple fetches and Category C inference). The write pool is shared by two callers: the CDC consumer writing extracted evidence entities, and the Research Graph write API writing user-generated research data. Both write callers share the write pool because their write patterns are complementary — CDC writes are batch-ordered by topological dependency, while Research Graph writes are user-triggered point-in-time operations.

**Why pool separation matters:** Without it, a single slow inference query (up to 15s for cascading negation blast radius) holds a TypeDB session for the full duration. If all sessions are occupied by inference queries, CDC writes queue behind them. This causes the graph to fall behind PG during heavy analysis sessions, which is exactly the wrong time to have lag — the user is actively investigating and the graph needs to reflect current evidence.

```rust
pub struct TypeDBConnectionPools {
    pub read_pool: Arc<TypeDBSessionPool>,   // inference + simple fetches
    pub write_pool: Arc<TypeDBSessionPool>,  // CDC consumer + Research Graph writes
}
```

The `QueryRouter` holds a reference to `TypeDBConnectionPools`. Write operations (Research Graph API, CDC consumer) acquire sessions from `write_pool`. All read operations acquire from `read_pool`.

**Pool sizing guidance:**

| Workload | Recommended read pool | Recommended write pool |
|---|---|---|
| Development / single user | 4 read / 2 write | adequate |
| Small deployment (< 50 users) | 8 read / 3 write | adequate |
| Production (> 50 users) | 12–20 read / 4–6 write | scale with CDC throughput |

**Redis:** Single `redis::Client` with connection pool via `deadpool-redis`. Max pool size: 10.

### Timeout Policy

All database calls have hard timeouts enforced by `tokio::time::timeout`. Timeouts are per-database, not shared.

| Database   | Operation type      | Pool  | Timeout | Action on expiry                            |
|------------|---------------------|-------|---------|---------------------------------------------|
| PostgreSQL | Any query           | —     | 3s      | Return 500 — PG timeout is fatal            |
| TypeDB     | Simple fetch        | Read  | 5s      | Return degraded_mode, serve PG-only partial |
| TypeDB     | Inference query     | Read  | 15s     | Return 503 with retry-after header          |
| TypeDB     | CDC write           | Write | 5s      | Retry with backoff, DLQ after 3 failures    |
| TypeDB     | Research Graph write| Write | 5s      | Return 503 — no fallback for research data  |
| Redis      | Cache read          | —     | 200ms   | Skip cache, go to database                  |
| Redis      | Cache write         | —     | 500ms   | Fire-and-forget, log warning                |

The inference timeout (15s) is intentionally long because pattern detection over large graphs is expensive. API clients must handle this via SSE or polling rather than a single synchronous HTTP response for inference endpoints.

### Inference as Background Job

Heavy inference queries (cascading negation blast radius, theory completeness, confirmation drift) should be dispatched as background jobs rather than blocking the HTTP request. The pattern:

1. Client POSTs to `/api/graph/inference/request` — returns a `job_id` immediately (HTTP 202).
2. A Tokio task runs the TypeDB inference query.
3. Client polls `/api/graph/inference/{job_id}` or subscribes via SSE.
4. Result is cached under the job ID for the inference TTL.

This prevents the HTTP handler from holding a thread across a 15s TypeDB query.

### Read Replicas

When a TypeDB read replica is available (TypeDB Cloud or operator-deployed replica), direct all router read queries to the replica. Writes from the CDC consumer always go to the primary. Toggle via `TYPEDB_READ_REPLICA_URL` env var in config.

For PostgreSQL, `sqlx::PgPool` can be configured with a read replica URL. Route all SELECT queries from the query router through the read pool.

---

## 9. Research Graph Write API (D-03)

### Fundamental Distinction: CDC vs. Direct Write

The CDC pipeline handles evidence that is **extracted from documents** — entities, claims, citations, and relationships that the extraction pipeline infers from ingested source material. This data originates in PostgreSQL (as raw article content) and is replicated to TypeDB asynchronously.

The Research Graph is entirely different. Theories, research questions, reasoning steps, and annotations are **user-generated**. They are never extracted from documents, never pass through PostgreSQL, and have no CDC path. They write **directly to TypeDB via the API layer**.

This is the correct design because:

1. Research Graph data has no PostgreSQL representation — there is no `working_theories` table to CDC from.
2. The user expects immediate consistency for their own research work. A theory they just created must appear instantly, not after a CDC lag window.
3. CDC lag is an artifact of the document ingestion pipeline. It has no role in user-initiated research operations.

**Consequence — TypeDB as source of truth for research data:** Research Graph data exists **only** in TypeDB. There is no PostgreSQL fallback. If TypeDB is unavailable, research write operations fail with HTTP 503. This is an intentional trade-off: the Research Graph is inseparable from the knowledge graph engine. A backup strategy for TypeDB is therefore mandatory (see D-04 in CONSOLIDATED-FINDINGS.md).

### Write Path Architecture

```
User action (frontend)
        │
        ▼
API HTTP handler
        │
        ▼
QueryRouter::research_graph_write()
        │  (acquires session from write_pool)
        ▼
TypeDB write transaction
        │  (on commit: invalidate affected cache keys)
        ▼
Cache invalidation (Redis)
        │  (on commit: publish completion event)
        ▼
Redis pub/sub (notifies connected SSE clients)
```

The write pool (see section 8) is shared with CDC writes. Research Graph writes have a 5s timeout. There is no retry — if the write fails, the error is returned to the user immediately.

### Operations and TypeQL Insert Patterns

#### 9.1 Create Research Question

```
POST /api/research/{workspace_id}/questions
Body: { "question_text": "...", "parent_question_id": "..." | null }
```

```typeql
insert
  $q isa research-question,
    has question-id "<new_uuid>",
    has workspace-id "<workspace_id>",
    has user-id "<user_id>",
    has question-text "<question_text>",
    has question-status "open",
    has created-at <now>;
```

For sub-question decomposition (when `parent_question_id` is provided), insert the parent relation in the same transaction:

```typeql
match
  $parent isa research-question, has question-id "<parent_question_id>";
  $child  isa research-question, has question-id "<new_uuid>";
insert
  $decomp isa question-decomposition (parent-question: $parent, sub-question: $child);
```

#### 9.2 Create / Update Working Theory

```
POST /api/research/{workspace_id}/theories
Body: { "theory_text": "...", "status": "active" | "abandoned" | "confirmed" }

PATCH /api/research/{workspace_id}/theories/{theory_id}
Body: { "theory_text": "...", "status": "..." }
```

Create:

```typeql
insert
  $t isa working-theory,
    has theory-id "<new_uuid>",
    has workspace-id "<workspace_id>",
    has user-id "<user_id>",
    has theory-text "<theory_text>",
    has theory-status "active",
    has created-at <now>;
```

Update (TypeDB 3.x `update` statement):

```typeql
match
  $t isa working-theory,
    has theory-id "<theory_id>",
    has user-id "<user_id>",
    has theory-text $old_text,
    has theory-status $old_status;
update
  $t has theory-text "<new_theory_text>",
     has theory-status "<new_status>";
```

#### 9.3 Link Theory to Evidence

```
POST /api/research/{workspace_id}/theories/{theory_id}/evidence
Body: { "evidence_id": "...", "qualification": "supports" | "weakens" | "inconclusive" }
```

```typeql
match
  $t isa working-theory,
    has theory-id "<theory_id>",
    has user-id "<user_id>";
  $ev isa evidence-entity,
    has entity-id "<evidence_id>",
    has user-id "<user_id>";
insert
  $link isa theory-evidence-link (theory: $t, evidence: $ev),
    has qualification "<qualification>",
    has linked-at <now>;
```

#### 9.4 Link Theory to Research Question

This relation (`theory-addresses-question`) was added in the S-01 schema fix.

```
POST /api/research/{workspace_id}/theories/{theory_id}/questions/{question_id}
```

```typeql
match
  $t isa working-theory,
    has theory-id "<theory_id>",
    has user-id "<user_id>";
  $q isa research-question,
    has question-id "<question_id>",
    has user-id "<user_id>";
insert
  $rel isa theory-addresses-question (theory: $t, question: $q),
    has linked-at <now>;
```

#### 9.5 Create Theory Relationship

```
POST /api/research/{workspace_id}/theories/{theory_id}/relationships
Body: { "related_theory_id": "...", "relationship_type": "mutually_exclusive" | "overlaps" | "subsumes" }
```

```typeql
match
  $t1 isa working-theory,
    has theory-id "<theory_id>",
    has user-id "<user_id>";
  $t2 isa working-theory,
    has theory-id "<related_theory_id>",
    has user-id "<user_id>";
insert
  $rel isa theory-relationship (primary-theory: $t1, secondary-theory: $t2),
    has relationship-type "<relationship_type>",
    has created-at <now>;
```

#### 9.6 Add Reasoning Step

```
POST /api/research/{workspace_id}/theories/{theory_id}/reasoning
Body: { "step_text": "...", "chain_position": 3 }
```

```typeql
match
  $t isa working-theory,
    has theory-id "<theory_id>",
    has user-id "<user_id>";
insert
  $step isa reasoning-step,
    has step-id "<new_uuid>",
    has user-id "<user_id>",
    has step-text "<step_text>",
    has chain-position <chain_position>,
    has created-at <now>;
  $chain isa reasoning-chain (theory: $t, step: $step);
```

#### 9.7 Create Annotation

Annotations can target any TypeDB entity — evidence entities, theories, documents, claims, or links.

```
POST /api/research/{workspace_id}/annotations
Body: { "target_id": "...", "target_type": "evidence-entity" | "working-theory" | ..., "annotation_text": "..." }
```

```typeql
match
  $target isa <target_type>, has entity-id "<target_id>", has user-id "<user_id>";
insert
  $ann isa annotation,
    has annotation-id "<new_uuid>",
    has user-id "<user_id>",
    has workspace-id "<workspace_id>",
    has annotation-text "<annotation_text>",
    has created-at <now>;
  $ref isa annotation-target (annotation: $ann, target: $target);
```

#### 9.8 Record LLM Interaction and Link to Produced Artifacts

The full text of LLM prompts and responses is stored in PostgreSQL (`llm_interactions` table). The TypeDB record captures what the interaction *produced* in the research graph.

```
POST /api/research/{workspace_id}/llm-interactions
Body: { "interaction_id": "...", "produced_theory_ids": [...], "produced_question_ids": [...] }
```

The `interaction_id` is the PostgreSQL UUID (ID bridge pattern from section 2). The TypeDB write records provenance:

```typeql
match
  $t isa working-theory, has theory-id "<produced_theory_id>", has user-id "<user_id>";
insert
  $interaction isa llm-interaction,
    has interaction-id "<interaction_id>",
    has user-id "<user_id>",
    has workspace-id "<workspace_id>",
    has interacted-at <now>;
  $produced isa llm-produced-artifact (interaction: $interaction, artifact: $t);
```

One TypeDB write transaction covers all produced artifacts for a single LLM interaction.

### Delete Operations

Delete operations follow the same direct-write pattern. TypeDB 3.x supports `delete` statements:

```typeql
match
  $t isa working-theory,
    has theory-id "<theory_id>",
    has user-id "<user_id>";
  $links isa theory-evidence-link (theory: $t);
  $questions isa theory-addresses-question (theory: $t);
delete
  $links isa theory-evidence-link;
  $questions isa theory-addresses-question;
  $t isa working-theory;
```

Cascade is handled explicitly in the transaction — TypeDB does not cascade deletes automatically.

### Cache Invalidation on Research Graph Writes

Every successful Research Graph write triggers synchronous cache invalidation before the HTTP response is sent:

| Write operation              | Keys invalidated                                              |
|------------------------------|---------------------------------------------------------------|
| Create / update theory       | `qr:theories:{workspace_id}:{user_id}`                       |
| Link theory to evidence      | `qr:tel:{theory_id}:{user_id}`, `qr:theories:...`            |
| Link theory to question      | `qr:theories:{workspace_id}:{user_id}`                       |
| Create theory relationship   | `qr:theories:{workspace_id}:{user_id}`                       |
| Add reasoning step           | `qr:theories:{workspace_id}:{user_id}`                       |
| Create annotation            | `qr:entity:{user_id}:{target_id}` (if entity target)         |
| Delete theory                | All `qr:theories:...`, all `qr:tel:{theory_id}:...`          |

---

## 10. Real-time Graph Update Notifications (O-05)

### Problem

When a user adds evidence to a workspace or the CDC pipeline processes a new article, the frontend has no way to know the graph changed. Without notification, users must manually refresh or rely on polling with full page re-fetches. Additionally, long-running inference jobs (dispatched as background jobs, see section 8) need a completion signal.

### SSE Endpoint

The API exposes a Server-Sent Events endpoint scoped by user and workspace:

```
GET /api/graph/events?workspace_id={workspace_id}
Authorization: Bearer <token>
Accept: text/event-stream
```

The connection is user-authenticated. The `workspace_id` query parameter scopes the event stream. A single SSE connection can carry events for one workspace at a time. Clients that need multi-workspace monitoring open multiple SSE connections (one per workspace).

### Event Types

```
event: evidence-added
data: {"workspace_id":"...","entity_id":"...","entity_type":"evidence-entity","at":"..."}

event: evidence-state-changed
data: {"workspace_id":"...","entity_id":"...","from":"active","to":"negated","at":"..."}

event: theory-updated
data: {"workspace_id":"...","theory_id":"...","change":"created"|"updated"|"deleted","at":"..."}

event: inference-complete
data: {"job_id":"...","pattern":"cascading_negation","status":"success"|"error","at":"..."}

event: graph-sync
data: {"workspace_id":"...","lag_ms":320,"pending_events":4}
```

The `graph-sync` event is emitted periodically (every 10s) to communicate CDC lag state to the frontend. The frontend uses this to decide whether to show the "Knowledge graph is syncing" banner.

### Architecture: Redis Pub/Sub Bridge

```
CDC consumer (completes a TypeDB write)
        │
        ▼
Redis PUBLISH  →  channel: "graph:events:{user_id}:{workspace_id}"
        │
        ▼
API SSE handler (SUBSCRIBE to channel for user's workspace)
        │
        ▼
SSE stream → frontend browser
```

Research Graph writes (section 9) also publish to the same Redis channel immediately after their TypeDB write and cache invalidation complete. This means the user sees their own research updates reflected in real time across browser tabs or connected clients.

```rust
// After a successful Research Graph write
let channel = format!("graph:events:{}:{}", user_id, workspace_id);
let event = GraphEvent::TheoryUpdated {
    workspace_id: workspace_id.to_string(),
    theory_id: theory_id.to_string(),
    change: "created".to_string(),
    at: Utc::now(),
};
redis.publish(&channel, &serde_json::to_string(&event)?).await?;
```

The CDC consumer publishes after each successful TypeDB write batch, including the entity IDs affected:

```rust
// CDC consumer, after TypeDB write commit
for entity_id in &written_entity_ids {
    let channel = format!("graph:events:{}:{}", user_id, workspace_id);
    redis.publish(&channel, &serde_json::to_string(&GraphEvent::EvidenceAdded {
        workspace_id,
        entity_id,
        entity_type,
        at: Utc::now(),
    })?).await?;
}
```

### SSE Handler Implementation

```rust
async fn graph_events_sse(
    State(state): State<Arc<AppState>>,
    Query(params): Query<EventStreamParams>,
    auth: AuthUser,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let channel = format!(
        "graph:events:{}:{}",
        auth.user_id, params.workspace_id
    );
    let mut pubsub = state.redis.subscribe(&channel).await;

    let stream = async_stream::stream! {
        loop {
            match pubsub.next_message().await {
                Ok(msg) => {
                    let event_type = msg.event_type.as_str();
                    yield Ok(Event::default()
                        .event(event_type)
                        .data(msg.payload));
                }
                Err(_) => break,
            }
        }
    };

    Sse::new(stream).keep_alive(
        axum::response::sse::KeepAlive::new()
            .interval(Duration::from_secs(30))
            .text("ping"),
    )
}
```

### Fallback: Polling with ETag

For clients that cannot maintain long-lived SSE connections (certain proxies, restricted corporate networks, or older clients), a polling alternative is provided:

```
GET /api/graph/snapshot/{workspace_id}
If-None-Match: "etag-value-from-previous-response"

Response:
  200 OK
  ETag: "new-etag-value"
  Body: { "theories": [...], "evidence_count": N, "last_updated_at": "..." }

or:

  304 Not Modified
  ETag: "same-etag-value"
```

The ETag is computed as a hash of `(workspace_id, last_write_timestamp, theory_count, evidence_count)`. If no change has occurred since the client's last poll, the server returns 304 with no body. Clients poll at configurable intervals (default: 10s).

### Security Scoping

The SSE endpoint enforces that a user can only subscribe to events for workspaces they own. The auth middleware validates the JWT, and the handler validates that `workspace_id` belongs to `auth.user_id` before opening the Redis subscription.

Users never receive events for other users' workspaces, regardless of the channel name supplied in the request.

---

## 11. Error Handling and Graceful Degradation

### TypeDB Degradation Model

TypeDB is a secondary store from the availability perspective. PostgreSQL is the primary. If TypeDB is unavailable:

1. The query router sets `typedb_available = false` on the shared `AtomicBool`.
2. A background health-check task (30s interval) pings TypeDB and sets the flag back to `true` when it recovers.
3. While `typedb_available = false`:
   - Pure TypeDB queries (Category B) return cached results if available; else return a `GraphUnavailable` error (HTTP 503 with `Retry-After: 30`).
   - Inference queries (Category C) always return HTTP 503 — no fallback.
   - Combined queries (Category D) return the PG component with `partial_graph: true`.
4. Route handlers surface degradation to the UI via the response envelope's `meta.graph_source = "cache"` or `meta.graph_source = "unavailable"`.

### PostgreSQL Degradation

PostgreSQL failure is treated as a total service failure for most operations. The API returns HTTP 503. The only exception is inference-only endpoints (Category C) which don't need PG — these continue to serve if TypeDB is healthy.

### CDC Consumer Failure

If the CDC consumer falls behind (detected via health metrics), TypeDB data becomes increasingly stale but remains correct for the point-in-time when the consumer last ran. The router reads a `cdc_lag_ms` metric from Redis (updated by the CDC health monitor) and:

- If `cdc_lag_ms < 10_000`: normal operation.
- If `10_000 ≤ cdc_lag_ms < 60_000`: annotate responses with `graph_lag_ms`.
- If `cdc_lag_ms ≥ 60_000`: set `partial_graph: true` on all combined queries. Log a warning. Do not degrade pure TypeDB queries — the graph is stale but queryable.

### QueryRouterError Type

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

impl QueryRouterError {
    pub fn http_status(&self) -> StatusCode {
        match self {
            Self::Postgres(_) => StatusCode::INTERNAL_SERVER_ERROR,
            Self::TypeDB(_) => StatusCode::BAD_GATEWAY,
            Self::TypeDBUnavailable => StatusCode::SERVICE_UNAVAILABLE,
            Self::InferenceTimeout { .. } => StatusCode::SERVICE_UNAVAILABLE,
            Self::Cache(_) => StatusCode::INTERNAL_SERVER_ERROR,
            Self::Classification(_) => StatusCode::BAD_REQUEST,
            Self::PartialResult { .. } => StatusCode::OK, // 200 with partial data
        }
    }
}
```

### Operator Killswitch

`QueryRouterConfig::degraded_mode_pg_only` can be set at startup (via env var `QUERY_ROUTER_PG_ONLY=true`) to force all queries to PostgreSQL only. This is the emergency operator escape hatch when TypeDB requires maintenance. In this mode:
- Pure TypeDB queries return HTTP 503.
- Inference queries return HTTP 503.
- Combined queries return PG-only data with `partial_graph: true`.

---

## 12. Health Check Endpoint

The router exposes its health state via the existing `/health` route:

```json
GET /health/graph

{
  "postgres": {
    "healthy": true,
    "latency_ms": 2
  },
  "typedb": {
    "healthy": true,
    "latency_ms": 18,
    "read_pool": {
      "active_sessions": 3,
      "max_sessions": 12
    },
    "write_pool": {
      "active_sessions": 1,
      "max_sessions": 4
    }
  },
  "redis": {
    "healthy": true,
    "latency_ms": 1
  },
  "cdc": {
    "lag_ms": 320,
    "consumer_status": "active",
    "pending_events": 4
  },
  "mode": "full"
}
```

`mode` is one of: `full` | `typedb_degraded` | `pg_only` (killswitch).

---

## 13. Implementation Phases

### Phase 1: Scaffolding (prerequisite for TypeDB integration)

- Add `query_router/` module to `crates/api/src/`
- Implement `classify()` with all query categories defined
- Implement `QueryRouterError` and response envelope types
- Add `QueryRouter` to `AppState`
- Wire existing workspace/workspaces routes through the router's PG path (no behavior change)
- Add `/health/graph` endpoint (PG-only health for now)

### Phase 2: TypeDB Adapter

- Integrate TypeDB Rust driver
- Implement `typedb_queries.rs` with all templates from section 4
- Implement entity lookup, relationship fetch, workspace graph fetch
- Add TypeDB health check to the health endpoint
- Add `typedb_available` AtomicBool with background health polling

### Phase 3: Combined Queries

- Implement application-level joins in `combined.rs`
- Wire workspace detail endpoint through combined path
- Wire evidence feed view through combined path
- Implement response envelope with `partial_graph` and `graph_lag_ms`

### Phase 4: Caching

- Integrate Redis/Valkey cache layer
- Implement read-through caching for entity lookups and inference results
- Implement CDC-driven cache invalidation
- Implement stale-while-revalidate for inference

### Phase 5: Inference and Background Jobs

- Implement inference endpoint with job dispatch pattern
- Implement all TypeQL inference templates from section 4.8–4.9
- Wire SSE polling for inference job results

### Phase 6: Research Graph Write API

- Implement `research_graph_write()` in `QueryRouter` using `write_pool`
- Implement all TypeQL insert/update/delete patterns from section 9
- Wire HTTP handlers for questions, theories, evidence links, theory-question links, theory relationships, reasoning steps, annotations, and LLM interaction provenance
- Implement post-write cache invalidation from the table in section 9
- Implement Redis pub/sub publish after each write

### Phase 7: Real-time Notifications

- Implement SSE endpoint (`GET /api/graph/events`)
- Implement Redis pub/sub subscribe handler in the SSE handler
- Wire CDC consumer to publish completion events to Redis after TypeDB writes
- Implement ETag polling fallback (`GET /api/graph/snapshot/{workspace_id}`)
- Add workspace-ownership validation to SSE subscription

---

## 14. References

- ADR-0008: Knowledge Graph Architecture with TypeDB — `/docs/0008-knowledge-graph-typedb.md`
- TypeDB schema — `/schemas/typedb/veracity-schema.tql`
- Yantra query router (SurrealDB + TypeDB, production) — `Yantra/src/storage/graph/query-router.ts`
- Yantra CDC sync service (pattern for CDC event handling) — `Yantra/src/storage/sync/cdc-sync-service.ts`
- Yantra CDC health monitor (lag monitoring pattern) — `Yantra/src/storage/sync/cdc-health-monitor.ts`
- Yantra CDC runbook (operational patterns) — `Yantra/docs/operations/cdc-sync-issues.md`
- Veracity API AppState — `crates/api/src/main.rs`
- Veracity API routes — `crates/api/src/routes/`
