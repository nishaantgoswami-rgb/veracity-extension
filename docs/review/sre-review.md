# SRE Production Readiness Review: Veracity

**Reviewer:** SRE (via automated review)
**Date:** 2026-03-11
**Scope:** ADR-0008, ADR-0009, ADR-0012, ADR-0013, CDC Pipeline Design, Extraction Pipeline Design, Query Router Design, docker-compose.yml
**Architecture snapshot:** Rust API (Axum), PostgreSQL 16, TypeDB, Redis Streams (CDC), GoTrue (auth), SearXNG, LLM providers (external). Docker Compose deployment.

---

## Executive Summary

The Veracity architecture is thoughtfully designed with several reliability patterns already in place: graceful TypeDB degradation in the query router, a dead letter queue for the CDC pipeline, idempotent TypeQL operations, a two-tier health API, and a Prometheus metrics endpoint. The team has clearly thought about failure modes at the component level.

However, there are **five critical gaps** that would cause significant pain at 3 AM: Redis is a single point of failure for both the CDC event pipeline and query caching with no persistence or HA configuration documented; TypeDB has no backup strategy and no tested recovery procedure; the deployment model (Docker Compose with no rolling update strategy) creates service gaps during deployments; secrets are in `.env` files with no rotation mechanism; and the consistency check mechanism between PostgreSQL and TypeDB is entirely absent — there is no way to detect or repair a silent divergence.

This review is structured by the ten concern areas requested.

---

## Findings

---

### 1. Failure Modes

---

**Finding 1.1**
- **Category:** Gap
- **Severity:** High
- **Finding:** TypeDB failure leaves inference queries with no fallback path and no cached results. The query router returns HTTP 503 for all Category C (inference) queries when TypeDB is unavailable, and the `AtomicBool` health flag is only reset by a background task polling every 30 seconds. During this window, any user mid-research sees hard errors on structural analysis, theory completeness, and cascading negation queries.
- **Impact:** Core product value — the inference patterns that differentiate Veracity from a chat interface — becomes completely unavailable for at minimum 30 seconds after any TypeDB blip, and for the full duration of any TypeDB outage. Users lose access to the feature they are paying for.
- **Recommendation:** Cache the last-known inference results with a longer TTL specifically for the degraded case (separate from the normal inference TTL). Return stale inference results with a `stale_inference: true` flag in the response envelope when TypeDB is unavailable. This requires changing the cache strategy so inference results survive beyond their normal 60-second TTL when TypeDB is down. Also reduce the background health-check interval from 30s to 5s — a 30-second detection lag on TypeDB recovery is too long.

---

**Finding 1.2**
- **Category:** Gap
- **Severity:** High
- **Finding:** The `waitForSync(batchId)` primitive defined in CDC Pipeline section 8 — the mechanism that allows Phase 4 to wait for TypeDB to catch up before running structural analysis — has no timeout defined in the design. The CDC pipeline design says Phase 3 "can call a `waitForSync(batchId)` endpoint that blocks until all events from that batch are acknowledged in TypeDB," but there is no maximum wait duration specified, no circuit breaker, and no behavior defined when the wait exceeds any threshold.
- **Impact:** If the CDC pipeline is backed up or TypeDB is slow, a Phase 4 call that waits for sync will hang indefinitely, holding a Tokio task and an HTTP connection open. Under load, this will exhaust the connection pool. An adversary who submits large extraction batches during a TypeDB slowdown could trigger this deliberately.
- **Recommendation:** Define a hard timeout on `waitForSync` (suggested: 30 seconds). On timeout, proceed with Phase 4 but annotate the structural analysis report with `graph_sync_incomplete: true` and the estimated lag. Do not block indefinitely. The batch-level timeout should be surfaced to the user as "structural analysis reflects evidence extracted as of [timestamp]."

---

**Finding 1.3**
- **Category:** Gap
- **Severity:** Medium
- **Finding:** LLM provider failure handling in ADR-0012 describes a horizontal fallback chain (same capability level, different provider), but the design does not specify what happens when all providers at a required capability level are exhausted. ADR-0012 states "the call fails with an explicit error" for high-capability tasks with no available model, but the research pipeline (ADR-0009) has no defined recovery path for a mid-pipeline LLM failure: Phase 5 (Theory Synthesis) failing after Phase 3 has written to TypeDB leaves the graph in a state where extracted entities exist but no theory has been synthesized. ADR-0009 acknowledges this risk but does not specify the mechanism.
- **Impact:** The user sees an error after waiting for a full research pipeline run. The extracted evidence is in TypeDB but the theory is not. The pipeline has no resume primitive — retrying the research query re-runs from Phase 1, wasting already-completed work and incurring cost.
- **Recommendation:** Implement checkpoint persistence for the research pipeline. Store the current phase, completed artifacts, and phase outputs in PostgreSQL as a `research_sessions` table. On failure, the pipeline can be resumed from the last completed phase rather than restarted. This is especially important for high-cost Phase 5 failures after successful Phase 3 extraction.

---

**Finding 1.4**
- **Category:** Gap
- **Severity:** Medium
- **Finding:** Redis failure is not addressed as a named failure mode in any of the reviewed documents. Redis serves three critical functions: CDC event stream (the bridge between PostgreSQL and TypeDB), query result cache (for the query router), and the `veracity:cdc:last_sync_ts` key (used to measure sync lag across consumer restarts). The Docker Compose file defines no Redis service at all — it is implicitly assumed to exist but not declared. There is no healthcheck, no persistence configuration, and no restart policy for Redis in the current deployment definition.
- **Impact:** Redis process crash causes: (a) all CDC events since the last persist to be lost (data loss), (b) all cached query results to be lost (cache stampede on recovery), (c) `last_sync_ts` to be reset, making sync lag measurement incorrect. The CDC consumer would restart and begin from `XAUTOCLAIM` on the pending entries list — but events that were in-flight at crash time and had not yet been written to the stream would be lost entirely.
- **Recommendation:** Add Redis to docker-compose.yml with `restart: unless-stopped`, `--save 60 1000 --appendonly yes` (AOF persistence), and a healthcheck. Document the Redis failure mode in the CDC runbook. Consider Redis Sentinel for HA in managed cloud deployments. The CDC pipeline design should explicitly address the Redis crash scenario and confirm that NOTIFY events that have been received but not yet written to the stream are recoverable.

---

**Finding 1.5**
- **Category:** Design Flaw
- **Severity:** Medium
- **Finding:** The LISTEN/NOTIFY trigger mechanism has a known gap: if the CDC service is not connected when a NOTIFY fires (service restart, network blip, deployment), the notification is silently dropped. PostgreSQL LISTEN/NOTIFY is fire-and-forget — there is no queuing, no replay, and no acknowledgment. The CDC pipeline design acknowledges a "polling-based backfill scanner" for disaster recovery, but it is explicitly marked as Phase E in the implementation plan — the last phase. Until Phase E is implemented, any CDC service restart window creates a silent gap in the sync.
- **Impact:** During any CDC service restart (routine deployment, crash recovery), extraction events fired during the downtime are permanently lost. TypeDB will be missing entities and claims that were extracted while the CDC listener was offline. This gap is invisible — no alert fires, no error appears, and the graph silently diverges from PostgreSQL.
- **Recommendation:** This risk must be mitigated before any production deployment, not deferred to Phase E. The simplest mitigation: on CDC consumer startup, always run a bounded backfill of the last N minutes (configurable, default 10 minutes) using the cursor-based scanner, even if no events were missed. This eliminates the silent gap without requiring a full backfill. Alternatively, implement the backfill scanner in Phase A, not Phase E.

---

### 2. Data Durability

---

**Finding 2.1**
- **Category:** Risk
- **Severity:** Critical
- **Finding:** The CDC pipeline provides at-least-once delivery via Redis Streams consumer groups and `XAUTOCLAIM`, but the delivery guarantee depends entirely on Redis durability. The design relies on `veracity:cdc:last_sync_ts` stored in Redis for lag measurement, and on Redis Streams persistent storage for event replay. However, Redis defaults to no persistence (`save ""` in Redis 7+). A Redis process that exits without AOF or RDB configured loses all stream data. The Docker Compose file does not configure Redis at all, meaning the default ephemeral Redis is used in both dev and (likely) early production deployments.
- **Impact:** Redis crash without persistence = all CDC events in the stream are lost. Events that were published to the stream but not yet processed (pending entries list) are gone. TypeDB diverges from PostgreSQL with no recovery path other than a full backfill. For a system that is specifically designed to preserve evidence history, losing unprocessed sync events is a data integrity failure.
- **Recommendation:** Redis MUST be configured with AOF persistence (`appendonly yes`, `appendfsync everysec`) before any production use. Document this as a hard requirement in the deployment guide. Add a startup check in the CDC service that verifies Redis AOF is enabled; refuse to start if it is not. Consider using the DLQ entry in PostgreSQL (not just Redis) for events that have been fetched but not yet ACKed — a PostgreSQL-backed DLQ survives Redis loss.

---

**Finding 2.2**
- **Category:** Gap
- **Severity:** High
- **Finding:** The stream retention policy (`MAXLEN ~ 1000000` with oldest-event eviction) creates a scenario where slow consumers can lose data silently. The CDC pipeline design section 6 acknowledges this: "If the stream depth hits the maximum before consumers catch up, the oldest events are evicted. This is a data loss scenario." The alert thresholds (stream depth > 500k = critical) provide warning, but the alerting design relies on a webhook to Slack/PagerDuty that "must wake an operator." There is no automated response — operator action is required to add consumers before eviction occurs.
- **Impact:** If an operator is unavailable during a backpressure spike (weekend, vacation, time zone), events can be silently evicted before action is taken. The data loss scenario is acknowledged but has no automated mitigation.
- **Recommendation:** Implement an automatic circuit breaker: when stream depth exceeds 750k events, the CDC health monitor should call the operator-defined pause mechanism to throttle new extraction work (slow down Phase 3 writes) automatically, not just alert. Additionally, consider increasing the stream retention window by using time-based trimming (`MINID`) rather than count-based (`MAXLEN`) so that events are retained for at least 48 hours regardless of count — ensuring that even a slow consumer that is down for a day can recover without data loss.

---

**Finding 2.3**
- **Category:** Gap
- **Severity:** High
- **Finding:** The DLQ (dead letter queue) is stored in Redis (`veracity:cdc:dead-letter`), which shares the same durability risks as the CDC stream. DLQ entries have a 7-day retention, but if Redis loses data, DLQ entries are also lost. The design presents the DLQ as "not a discard bin — it is an inbox for investigation," yet it stores failed events in a system with potentially no persistence.
- **Impact:** A Redis restart in the middle of active DLQ triage loses the events under investigation. If DLQ entries are the only record of a failed sync (e.g., the original PostgreSQL row was subsequently updated), the failure evidence is gone, making root cause analysis impossible.
- **Recommendation:** Write DLQ entries to PostgreSQL (a `cdc_dead_letter` table) as the primary store, using Redis as a secondary index for fast querying. PostgreSQL guarantees durability. The admin endpoint (`GET /internal/cdc/dead-letter`) can read from PostgreSQL. This also enables SQL-based analysis of DLQ patterns over time.

---

### 3. Cascading Failures

---

**Finding 3.1**
- **Category:** Risk
- **Severity:** High
- **Finding:** A slow TypeDB inference query can starve the CDC consumer. The TypeDB connection pool is configured at `max_sessions = 10`. The CDC consumer uses TypeDB write sessions for batch sync. The query router uses TypeDB read sessions for inference queries (15-second timeout). Under load, a mix of 10 concurrent inference queries (each holding a session for up to 15 seconds) and CDC write batches (each needing a session) will queue behind each other on the same 10-session pool. There is no documented separation between read sessions (query router) and write sessions (CDC consumer) in the TypeDB connection pool.
- **Impact:** A burst of inference queries from active users can exhaust the TypeDB session pool, causing CDC batches to queue. CDC lag grows. Inference TTL in the cache is 60 seconds. Users request inference results, fill the pool with 15-second sessions, and block the CDC consumer. This is a feedback loop: as CDC falls behind, cached inference results go stale, users request fresh inference results, which requires TypeDB sessions, which further delays CDC writes.
- **Recommendation:** Separate the TypeDB connection pool into two pools: one for read queries (query router), one for write operations (CDC consumer). Reserve at minimum 2 sessions exclusively for the CDC consumer, preventing write starvation under read load. Configure pool exhaustion behavior as "fail fast" for inference queries (return 503 immediately rather than queueing) and "wait with timeout" for CDC writes.

---

**Finding 3.2**
- **Category:** Risk
- **Severity:** Medium
- **Finding:** The cache invalidation strategy for inference results uses a broad per-user sweep (`qr:inference:*:{user_id}:*`) on every CDC entity change event. For an active user with many inference results cached, every CDC sync event triggers a Redis `SCAN` + `DEL` operation. Under high extraction throughput (many articles processed in parallel), this generates sustained Redis write pressure from cache invalidation concurrent with CDC stream reads and writes.
- **Impact:** Redis becomes a throughput bottleneck under load, with CDC stream operations competing with cache invalidation scans on the same Redis instance. Redis is single-threaded for command execution; a large `SCAN` operation for cache invalidation can block CDC `XADD` and `XREADGROUP` calls.
- **Recommendation:** Use Redis keyspace notifications to decouple cache invalidation from CDC processing, or use a separate Redis logical database for the cache (as the query router design already suggests with `SELECT 1` vs `SELECT 0`). More importantly: rather than a broad user-scoped sweep, use targeted invalidation keys. Tag inference results with the specific entity IDs they depend on, and invalidate only those specific keys when those entities change. This reduces invalidation scope from "all of user's inference cache" to "inference results that reference this entity."

---

**Finding 3.3**
- **Category:** Risk
- **Severity:** Medium
- **Finding:** The research pipeline's Phase 2 (Search and Gather) queries the existing Evidence Graph in TypeDB for prior research artifacts. Under the multi-tenancy model, all users' evidence entities share the same TypeDB database (scoped by `user-id` attribute). A user with a very large evidence graph (thousands of entities) whose Phase 2 query does a broad entity lookup will perform a full-graph scan filtered by `user-id`. There is no index strategy documented for TypeDB attribute-based filtering by `user-id`.
- **Impact:** Phase 2 queries for large-graph users will be slow, holding TypeDB read sessions for extended periods and degrading performance for all users sharing the same TypeDB instance. TypeDB's performance at scale with many users is explicitly flagged as unproven in ADR-0008 ("TypeDB performance at scale (millions of entities across many users) is less proven than Neo4j or PostgreSQL").
- **Recommendation:** Define TypeDB indexing strategy in the schema for high-cardinality filter attributes, specifically `user-id`. TypeDB supports `@index` annotations on attributes. Ensure `user-id` is indexed. Document query complexity limits (maximum traversal depth, maximum result set) for Phase 2 lookups and enforce them in the query router. Consider partitioning TypeDB databases per tenant for large deployments rather than shared multi-tenant scoping.

---

### 4. Recovery Procedures

---

**Finding 4.1**
- **Category:** Gap
- **Severity:** Critical
- **Finding:** There is no documented TypeDB recovery procedure. ADR-0008 acknowledges "TypeDB adds operational complexity (another service to deploy, monitor, back up)" but the recovery path after TypeDB data loss is not specified in any reviewed document. The CDC pipeline design mentions "a polling-based backfill scanner" for "new TypeDB deployment, schema migration, disaster recovery" as a fallback, but this is deferred to Phase E (last implementation phase), meaning the recovery mechanism will not exist at initial deployment.
- **Impact:** If TypeDB data is lost (disk failure, accidental deletion, corrupted state), there is currently no tested procedure to rebuild the graph from PostgreSQL. PostgreSQL holds all the raw source material (articles, extracted entities, claims, entity links), but the backfill tool does not yet exist. Recovery requires writing the backfill scanner from scratch under incident conditions — the worst possible time to write new code.
- **Recommendation:** The backfill scanner must be implemented before production deployment, not after. It is not a nice-to-have — it is the recovery mechanism. Define a specific RTO (Recovery Time Objective) for TypeDB loss scenarios: how long does a full backfill take for 1M entities? 10M? This drives decisions about backup frequency and the required backfill throughput. Run a recovery drill before launch: delete TypeDB data in a staging environment and measure actual recovery time.

---

**Finding 4.2**
- **Category:** Gap
- **Severity:** High
- **Finding:** TypeDB schema migration during deployment is flagged as a risk in ADR-0008 ("TypeDB schema changes require careful migration planning") but no migration procedure is defined. Unlike PostgreSQL where `sqlx` migrations run automatically at startup, the design documents do not specify how TypeDB schema changes are applied, validated, or rolled back. The health check in ADR-0013 detects schema loading via a type count threshold, but this does not detect schema version mismatches or partial migrations.
- **Impact:** A TypeDB schema change deployed without a migration procedure can leave TypeDB in an inconsistent state: the API expects types that don't exist, or existing data was written under a different schema version. Schema rollback in a graph database with existing data is significantly harder than in a relational database.
- **Recommendation:** Define a TypeDB schema migration strategy before any schema changes are required: (1) schema versioning (embed schema version in a TypeDB attribute or a PostgreSQL `cdc_schema_version` table), (2) a migration runner that applies incremental schema changes, (3) a compatibility check at startup (API refuses to start if schema version does not match expected version), (4) a documented rollback procedure for each migration type (additive-only changes vs. destructive changes). Additive-only schema changes should be the default.

---

**Finding 4.3**
- **Category:** Gap
- **Severity:** High
- **Finding:** The CDC consumer tracks its backfill cursor in a Redis key (`veracity:cdc:last_sync_ts`) and the `cdc_sync_cursors` PostgreSQL table is mentioned in the implementation plan but listed as "to be created." If a partial recovery is needed (TypeDB partially lost but PostgreSQL intact), there is no documented procedure for determining which entities are missing from TypeDB and which are present. A full re-sync would duplicate already-present entities (protected by idempotency guards), but the backfill duration is unknown, and the impact on TypeDB write throughput during backfill is not analyzed.
- **Impact:** An operator doing partial recovery has no tooling to identify the gap, estimate the backfill scope, or monitor backfill progress. Without `cdc_sync_cursors` implemented, there is no persistent cursor to resume from after a Redis loss — the backfill must start from the beginning of all tables.
- **Recommendation:** Implement `cdc_sync_cursors` as the first PostgreSQL schema addition (before Phase A in the implementation plan). This table is the foundation for all recovery scenarios. It should record per-table last-synced row IDs and timestamps, enabling targeted re-sync of specific time windows rather than full table scans.

---

### 5. Monitoring and Alerting

---

**Finding 5.1**
- **Category:** Gap
- **Severity:** High
- **Finding:** ADR-0013's Prometheus metrics are "computed lazily — subsystem health gauges are updated on each diagnostics run, not on every scrape." The diagnostics endpoint is manually triggered in the UI (no auto-refresh) and is rate-limited by the user interaction model. This means Prometheus may scrape stale `subsystem_health` gauge values if no user has manually triggered diagnostics recently. In a production system with automated alerting, a Prometheus alert on `subsystem_health{subsystem="cdc"} == 0` may not fire promptly because the gauge was never updated after the CDC consumer stopped.
- **Impact:** Alerting on `subsystem_health` gauges is unreliable. A CDC consumer that stops at 2 AM while no user is accessing the UI will not update the `subsystem_health` gauge. The Prometheus alert will not fire. Operators will not be paged. The alert system is broken by design for off-hours failures.
- **Recommendation:** Separate the subsystem health computation from the user-triggered diagnostics endpoint. Run subsystem health checks on a background schedule (every 60 seconds, configurable) and update the Prometheus gauges from that scheduled run. The user-triggered diagnostics endpoint can trigger an immediate check. The Prometheus scrape must always reflect recent health state, not state from the last time a user opened the Settings panel.

---

**Finding 5.2**
- **Category:** Recommendation
- **Severity:** Medium
- **Finding:** No SLI/SLO definitions exist in any reviewed document. The system has good Prometheus metrics coverage (CDC lag, LLM latency, request duration, queue depth) but no specified targets. Without SLOs, alert thresholds are arbitrary, on-call rotations have no defined response criteria, and capacity planning has no basis.
- **Impact:** Without SLOs, "is this system healthy?" has no objective answer. Post-incident reviews cannot determine whether the SLO was breached. The team cannot make data-driven decisions about whether to invest in reliability vs. features.
- **Recommendation:** Define minimum SLIs and SLOs before production launch:

  | SLI | SLO | Measurement window |
  |---|---|---|
  | API availability (non-5xx rate) | 99.5% | 30-day rolling |
  | Research pipeline end-to-end latency (p95) | < 60 seconds | 7-day rolling |
  | CDC sync lag | < 30 seconds at p99 | 1-day rolling |
  | TypeDB inference query latency (p95) | < 10 seconds | 7-day rolling |
  | LLM fallback rate (% of calls hitting secondary provider) | < 5% | 1-day rolling |
  | DLQ depth | 0 events at end of each 24h window | Daily |

---

**Finding 5.3**
- **Category:** Gap
- **Severity:** Medium
- **Finding:** The CDC pipeline monitoring covers infrastructure metrics well (lag, queue depth, error rate) but has no semantic correctness monitoring. There is no check that verifies the count of entities in TypeDB matches the count of processed extraction records in PostgreSQL. The gap between "CDC ran without errors" and "TypeDB has the correct data" is not monitored.
- **Impact:** Silent data divergence — where CDC processes events successfully (no errors, acceptable lag) but TypeDB contains incorrect or missing data due to a bug in the transformer — would not be detected by any current monitoring. Users would see incorrect graph structures, missing entities, or wrong relationships with no error signal.
- **Recommendation:** Implement a periodic consistency check job (hourly in production) that samples random batches from PostgreSQL and verifies their presence and correctness in TypeDB. Log discrepancies as a `cdc_consistency_drift` metric. Set an alert if drift exceeds a threshold (e.g., more than 0.1% of sampled entities missing or incorrect).

---

**Finding 5.4**
- **Category:** Gap
- **Severity:** Medium
- **Finding:** The LLM provider health check in ADR-0013 makes a "minimal, low-cost API call — e.g., list models or a single-token completion" to verify API key validity. The health check design does not distinguish between: (a) key invalid, (b) key valid but rate-limited, (c) key valid and healthy. A key that is rate-limited returns an HTTP 429, which could be reported as "unhealthy" when the correct status is "degraded" (key is valid but at quota). This distinction matters for the LLM router's fallback logic.
- **Impact:** Rate-limited providers may be reported as unhealthy and removed from the routing pool, even though they will recover when the rate limit resets. This reduces available provider capacity unnecessarily.
- **Recommendation:** In the LLM health check, distinguish HTTP 429 (rate limited = degraded, will recover) from HTTP 401/403 (key invalid = unhealthy, requires intervention) from HTTP 5xx (provider error = degraded). Map these to the three-tier status model explicitly. The LLM router should treat `degraded` providers as available with lower priority, not removed from pool.

---

### 6. Capacity Planning

---

**Finding 6.1**
- **Category:** Gap
- **Severity:** High
- **Finding:** There is no documented capacity model for TypeDB memory requirements. ADR-0008 explicitly flags "TypeDB performance at scale (millions of entities across many users) is less proven than Neo4j or PostgreSQL. Requires load testing." However, no load testing plan, no memory profiling guidance, and no TypeDB sizing recommendations are provided. The Docker Compose file has no resource limits on any service.
- **Impact:** TypeDB running without memory limits in Docker Compose will consume available system memory under load and potentially cause OOM kills of other services (PostgreSQL, the API server). TypeDB's JVM-based architecture (it runs on the JVM internally) requires heap sizing configuration that is not mentioned anywhere in the reviewed documents.
- **Recommendation:** Define a capacity model with specific numbers: estimated TypeDB memory per 100k entities, per 1M entities, per 10M entities. Run this measurement in a staging environment before production. Set Docker resource limits (`mem_limit`) on all services to prevent memory contention. For TypeDB specifically, configure JVM heap limits via `TYPEDB_JAVA_OPTS` or equivalent. Document the minimum host memory requirements for small (< 100k entities), medium (< 1M entities), and large (> 1M entities) deployments in the operational guide.

---

**Finding 6.2**
- **Category:** Gap
- **Severity:** Medium
- **Finding:** The PostgreSQL connection pool is configured at `max_connections = 20` in the query router, but GoTrue also connects to PostgreSQL (using the same database, `search_path=auth`), and the CDC listener uses `tokio-postgres` LISTEN/NOTIFY which requires its own persistent connection. The total PostgreSQL connection count from all services is not documented, and PostgreSQL's `max_connections` default (100) may be exceeded under load when GoTrue sessions, API pool connections, CDC listener connections, and health check probes all compete.
- **Impact:** PostgreSQL connection exhaustion causes new connection attempts to fail with "too many connections." This affects all services simultaneously (API, GoTrue, CDC). The failure mode is a total service outage, not a graceful degradation.
- **Recommendation:** Audit all PostgreSQL connection sources (API pool, GoTrue, CDC listener, health check probes, admin tooling) and set PostgreSQL `max_connections` explicitly to a value that accommodates peak load with headroom. Set per-role connection limits. Consider deploying PgBouncer as a connection pooler in front of PostgreSQL for the managed cloud deployment, where connection count from multiple API replicas would otherwise be unbounded.

---

**Finding 6.3**
- **Category:** Gap
- **Severity:** Low
- **Finding:** Redis is used for three distinct workloads that have different performance characteristics and TTL requirements: CDC event streams (throughput-sensitive, must not evict), query cache (latency-sensitive, eviction acceptable), and rate limiting (counter operations, high frequency). Running all three on a single Redis instance with a shared `maxmemory` and eviction policy creates conflicts: if `maxmemory-policy` is set to `allkeys-lru` (common for cache use cases), Redis can evict CDC stream data to make room for cache entries.
- **Impact:** Redis evicting CDC stream data due to memory pressure is a data loss scenario. The CDC stream MAXLEN trim is already set to 1M events; Redis evicting keys under memory pressure is an additional uncontrolled eviction path.
- **Recommendation:** Use separate Redis logical databases for CDC streams (`SELECT 0`) and query cache (`SELECT 1`), as the query router design already suggests. However, logical databases share the same `maxmemory` pool and eviction policy — they do not provide isolation. For production, deploy two Redis instances: one configured with no eviction policy (`maxmemory-policy noeviction`) for CDC streams, and one configured for cache use. Alternatively, use Redis keyspace prefixes with explicit `PERSIST` on CDC stream keys to protect them from eviction.

---

### 7. Deployment

---

**Finding 7.1**
- **Category:** Risk
- **Severity:** Critical
- **Finding:** The deployment model is Docker Compose with no orchestration, no rolling update strategy, and no zero-downtime deployment procedure. The CDC consumer runs as part of the API server (or as a sidecar — the architecture is not fully clear, but the module structure suggests it's within `crates/core`). Deploying a new API version requires stopping and restarting the container, which creates a gap in CDC processing. During this gap, PostgreSQL NOTIFY events are silently dropped (see Finding 1.5). There is no documented procedure for safe deployment of the API server while the CDC pipeline is running.
- **Impact:** Every deployment creates a potential CDC gap. In production with active users, deployments cannot be safely performed without risking data divergence between PostgreSQL and TypeDB. A team that deploys frequently (multiple times per week) will accumulate CDC gaps with each deployment.
- **Recommendation:** Define a deployment procedure that explicitly handles CDC safety: (1) before deployment, flush any in-flight CDC batches and confirm stream depth is zero, (2) pause new article ingestion (or queue it at the API level), (3) deploy, (4) on startup, run the bounded backfill for the deployment gap window, (5) confirm CDC consumer is healthy before resuming ingestion. This procedure must be scripted, not manual. Consider extracting the CDC consumer into a separate long-lived process/container that can be kept running during API server deployments.

---

**Finding 7.2**
- **Category:** Gap
- **Severity:** High
- **Finding:** The Docker Compose file has no TypeDB service definition. TypeDB is referenced extensively in all architecture documents as a core component, but it is completely absent from the current `docker-compose.yml`. There is also no volume defined for TypeDB data persistence. The current deployment definition cannot actually run the Veracity architecture as designed — any attempt to use TypeDB features would fail because there is no TypeDB service.
- **Impact:** The gap between documented architecture and deployed infrastructure means that TypeDB integration has not been validated in the actual deployment environment. Developers working from the Docker Compose file would have no TypeDB to test against, leading to untested TypeDB paths reaching production.
- **Recommendation:** Add TypeDB to `docker-compose.yml` immediately, with: a pinned image version (`typedb/typedb:x.y.z` — never `latest`), a named volume for data persistence (`typedb_data`), resource limits, a healthcheck (TCP or HTTP to TypeDB's REST port), `restart: unless-stopped`, and appropriate `depends_on` declarations for services that require TypeDB.

---

**Finding 7.3**
- **Category:** Gap
- **Severity:** High
- **Finding:** The Docker Compose file uses `image: searxng/searxng:latest` for SearXNG. Using `latest` tags in production is an operational anti-pattern: a SearXNG image update can break the search functionality silently (the container image is pulled at `docker compose pull` time, not at compose startup), and there is no way to audit which version was running when an issue occurred.
- **Impact:** Unexpected SearXNG behavior from an unintended image upgrade. The research pipeline depends on SearXNG for Phase 2 (Search and Gather) — a broken SearXNG version silently fails the search phase of every research query.
- **Recommendation:** Pin all image versions to specific digests or semver tags. Replace `searxng/searxng:latest` with a specific version (`searxng/searxng:2024.x.x`). Document the upgrade procedure for each pinned service. This applies to all services using unversioned images.

---

### 8. Incident Response

---

**Finding 8.1**
- **Category:** Critical Gap
- **Severity:** Critical
- **Finding:** There is no PostgreSQL ↔ TypeDB consistency check mechanism. The CDC pipeline design discusses idempotency, retry, and the DLQ, but does not define any procedure to detect or measure the actual divergence between what PostgreSQL contains and what TypeDB contains. The only signal of divergence is indirect: CDC error metrics, DLQ depth, and sync lag. A bug in the transformer that silently inserts wrong data (vs. failing and going to DLQ) would be undetectable.
- **Impact:** Silent data corruption in TypeDB — wrong entity attributes, missing relations, incorrect lifecycle states — would affect user research results without any error signal. Users would see structurally incorrect inference results. This is the worst failure mode for a system that positions itself as a reliable evidence platform.
- **Recommendation:** Implement a consistency reconciliation tool as a named operational artifact (not a one-off script). The tool should: (1) accept a time range parameter, (2) query PostgreSQL for all extraction records in that range, (3) query TypeDB for the corresponding entities by ID, (4) compare attributes and report discrepancies, (5) output a reconciliation report and optionally re-queue missing/wrong entities to the CDC stream. This tool must be runnable by an operator on demand and as a scheduled weekly job. Document it in the runbook.

---

**Finding 8.2**
- **Category:** Gap
- **Severity:** High
- **Finding:** The CDC dead letter queue reprocess endpoint (`POST /internal/cdc/dead-letter/:id/reprocess`) is defined but there is no documented procedure for when to use it, what investigation steps precede reprocessing, or how to verify success after reprocessing. DLQ entries for schema violations require a schema fix before reprocessing; reprocessing without fixing the schema just sends the event back to the DLQ.
- **Impact:** Without a runbook, an operator under pressure at 3 AM will either: (a) ignore DLQ entries (data loss), (b) blindly reprocess without fixing the root cause (DLQ cycles), or (c) spend excessive time figuring out the right procedure.
- **Recommendation:** Write a CDC incident runbook with specific sections for each DLQ error class: transient failures (safe to reprocess immediately), transformation errors (requires extraction pipeline fix), schema violations (requires schema migration), dependency timeouts (requires checking prerequisite entities). The runbook should be stored in `docs/operations/cdc-runbook.md` and linked from the DLQ admin endpoint's response.

---

**Finding 8.3**
- **Category:** Gap
- **Severity:** Medium
- **Finding:** The `typedb_available` `AtomicBool` in the query router is set to `false` on TypeDB failure and reset to `true` by a background task on recovery. However, the mechanism for declaring TypeDB "failed" is a single timeout on a query, not a circuit breaker with a defined failure threshold. A single slow TypeDB query (e.g., a complex inference query that takes 16 seconds) will set `typedb_available = false` and block all TypeDB traffic — including simple entity lookups that would have succeeded — for up to 30 seconds until the background health check recovers the flag.
- **Impact:** A single slow inference query triggers false-positive TypeDB unavailability, degrading all TypeDB functionality system-wide. Users performing simple entity lookups during a neighbor's slow inference query will see TypeDB unavailable errors.
- **Recommendation:** Implement a proper circuit breaker with a configurable failure threshold (e.g., 5 failures in 10 seconds) rather than a single-failure flag. Use a library like `circuit-breaker` or implement a token bucket. Separate the inference query timeout from the TypeDB availability signal — an inference timeout should degrade that specific query type, not declare TypeDB globally unavailable.

---

### 9. Secrets Management

---

**Finding 9.1**
- **Category:** Risk
- **Severity:** High
- **Finding:** All secrets (PostgreSQL password, JWT secret, SMTP credentials, OAuth client secrets, API keys, VCN API key) are passed as environment variables from a `.env` file as shown in `docker-compose.yml`. There is no secrets rotation mechanism, no documented key rotation procedure, and no indication that the `.env` file is protected from accidental commit (beyond presumably being in `.gitignore`). LLM provider API keys (`API_KEYS` env var) are passed as a flat string. The JWT secret and PostgreSQL password are used across multiple services (GoTrue and API server share `JWT_SECRET`, `POSTGRES_PASSWORD`), meaning a secret leak affects the entire system.
- **Impact:** A leaked `.env` file exposes all secrets simultaneously. No rotation is possible without downtime (changing JWT_SECRET invalidates all active user sessions; changing POSTGRES_PASSWORD requires coordinated restart of all services that use it). For a self-hosted product, customers' secrets have no protection beyond filesystem permissions on the `.env` file.
- **Recommendation:** For the managed cloud deployment, integrate a secrets manager (HashiCorp Vault, AWS Secrets Manager, or equivalent) before launch. For self-hosted deployments, document a key rotation procedure with zero-downtime steps. Separate the JWT signing key from the PostgreSQL password — different secrets should have different rotation cadences. Add a check at startup that warns if secrets appear to be default/test values (e.g., `JWT_SECRET` that matches `${JWT_SECRET:-default}` or is shorter than 32 characters).

---

**Finding 9.2**
- **Category:** Risk
- **Severity:** Medium
- **Finding:** The API keys for LLM providers are stored as a single `API_KEYS` environment variable in the API server. The format of this variable is not specified in the docker-compose.yml. LLM provider API keys (OpenAI, Anthropic, etc.) typically have different formats, rate limits, and scopes. Storing them in a single environment variable suggests they are parsed at startup, but there is no documentation of the format, which keys are required vs. optional, or how the system behaves when a key is malformed or missing for a configured provider.
- **Impact:** A malformed `API_KEYS` format (e.g., extra whitespace, missing delimiter, wrong order) could silently disable LLM providers at startup without error. The health check (ADR-0013) would detect this on first use, but not at startup. A research pipeline that fails on the first LLM call due to a misconfigured key is a poor operator experience.
- **Recommendation:** Define and document the `API_KEYS` format explicitly. Validate all configured LLM provider keys at startup and emit a structured warning for any that are malformed or missing. Consider using per-provider environment variables (`OPENAI_API_KEY`, `ANTHROPIC_API_KEY`) rather than a multiplexed string — this is the standard convention and reduces parsing ambiguity.

---

### 10. Backup Strategy

---

**Finding 10.1**
- **Category:** Critical Gap
- **Severity:** Critical
- **Finding:** There is no backup strategy defined for any component (PostgreSQL, TypeDB, Redis). The Docker Compose file defines named volumes (`postgres_data`, `api_data`, `searxng_data`, `caddy_data`, `caddy_config`) but no backup jobs, no backup retention policy, and no backup verification procedure. For a self-hosted deployment, operators have no guidance on what to back up, how often, or how to restore.
- **Impact:** A disk failure or accidental `docker volume rm` destroys all data permanently. PostgreSQL holds all raw content, user accounts, subscriptions, and extraction results. TypeDB holds the entire knowledge graph. Neither has any backup. For a product that explicitly promises evidence preservation and research history, total data loss is an existential failure.
- **Recommendation:** Define and implement a backup strategy before any production deployment:

  **PostgreSQL:** `pg_dump` to S3/equivalent on a daily schedule (or continuous WAL archiving for point-in-time recovery). Verify backups weekly with a restore test to a secondary instance.

  **TypeDB:** TypeDB's export mechanism (if available in the version used) or a filesystem-level snapshot of the `typedb_data` volume. Coordinate TypeDB backups with PostgreSQL backups — they must be consistent to the same point in time to enable coherent recovery.

  **Redis:** RDB snapshot (`BGSAVE`) coordinated with PostgreSQL backup to ensure the CDC stream state and the PostgreSQL state are consistent. If using AOF (which should be mandatory per Finding 2.1), AOF files must be included in backup.

  **Coordination:** Define a backup window where CDC processing is briefly paused to ensure a consistent snapshot across all three stores. Document RTO and RPO targets. For self-hosted deployments, provide a `backup.sh` script in the repository.

---

**Finding 10.2**
- **Category:** Gap
- **Severity:** High
- **Finding:** There is no point-in-time recovery (PITR) capability defined. The evidence lifecycle model in ADR-0008 emphasizes historical preservation — "prior states are never deleted," "the graph remembers what was believed and when" — but this is a data model guarantee, not a backup guarantee. If TypeDB data is corrupted, the only recovery path is restore from backup plus CDC replay from the backup timestamp to the present. Without WAL-based PITR for PostgreSQL, the recovery granularity is coarse (last daily backup), and there is no equivalent PITR mechanism defined for TypeDB.
- **Impact:** A corruption event at 11:59 PM causes up to 24 hours of data loss (all work since the last daily backup). For an investigative research platform where users may have spent hours building a research graph, losing a day's work is a severe user experience failure.
- **Recommendation:** Implement PostgreSQL WAL archiving for PITR (e.g., via `wal-g` or `pgbackrest`). For TypeDB, implement incremental backups if the TypeDB version supports them, or fall back to hourly filesystem snapshots of the TypeDB data directory. Document the PITR procedure explicitly: "to recover to time T, restore PostgreSQL to T, then replay CDC events from T to present using the backfill scanner." This procedure must be tested, not just documented.

---

## Summary Table

| # | Category | Severity | Area | One-Line Summary |
|---|---|---|---|---|
| 1.1 | Gap | High | Failure Modes | Inference queries have no fallback when TypeDB is down |
| 1.2 | Gap | High | Failure Modes | `waitForSync` primitive has no timeout — can hang indefinitely |
| 1.3 | Gap | Medium | Failure Modes | Research pipeline has no checkpoint/resume after mid-pipeline LLM failure |
| 1.4 | Gap | Medium | Failure Modes | Redis failure mode not addressed; Redis absent from docker-compose.yml |
| 1.5 | Design Flaw | Medium | Failure Modes | LISTEN/NOTIFY gap on CDC restart is unmitigated until Phase E |
| 2.1 | Risk | Critical | Data Durability | Redis has no persistence config — CDC stream loss on crash |
| 2.2 | Risk | High | Data Durability | Stream MAXLEN eviction is a silent data loss path with manual-only mitigation |
| 2.3 | Gap | High | Data Durability | DLQ stored in Redis — same durability risk as the stream |
| 3.1 | Risk | High | Cascading Failures | Shared TypeDB session pool: inference queries can starve CDC writes |
| 3.2 | Risk | Medium | Cascading Failures | Broad cache invalidation sweeps create Redis contention under load |
| 3.3 | Risk | Medium | Cascading Failures | No TypeDB indexing strategy for user-id; large-graph users degrade all users |
| 4.1 | Gap | Critical | Recovery | No TypeDB recovery procedure exists; backfill scanner deferred to Phase E |
| 4.2 | Gap | High | Recovery | TypeDB schema migration procedure undefined |
| 4.3 | Gap | High | Recovery | `cdc_sync_cursors` table not implemented; no persistent cursor for recovery |
| 5.1 | Gap | High | Monitoring | Prometheus health gauges are stale unless user manually triggers diagnostics |
| 5.2 | Recommendation | Medium | Monitoring | No SLI/SLO definitions |
| 5.3 | Gap | Medium | Monitoring | No semantic consistency monitoring between PG and TypeDB |
| 5.4 | Gap | Medium | Monitoring | LLM health check cannot distinguish rate-limited from key-invalid |
| 6.1 | Gap | High | Capacity | No TypeDB memory sizing guidance; no Docker resource limits |
| 6.2 | Gap | Medium | Capacity | PostgreSQL connection budget unaudited across all services |
| 6.3 | Gap | Low | Capacity | Shared Redis instance: CDC stream and cache share eviction policy |
| 7.1 | Risk | Critical | Deployment | No zero-downtime deployment procedure; every deploy risks CDC gap |
| 7.2 | Gap | High | Deployment | TypeDB missing from docker-compose.yml entirely |
| 7.3 | Gap | High | Deployment | `searxng:latest` image tag; all services should use pinned versions |
| 8.1 | Critical Gap | Critical | Incident Response | No PostgreSQL ↔ TypeDB consistency check mechanism exists |
| 8.2 | Gap | High | Incident Response | No CDC incident runbook for DLQ triage |
| 8.3 | Gap | Medium | Incident Response | Single-failure TypeDB circuit breaker causes false-positive global unavailability |
| 9.1 | Risk | High | Secrets | All secrets in `.env`; no rotation mechanism; no startup validation |
| 9.2 | Risk | Medium | Secrets | `API_KEYS` format undocumented; no startup validation of LLM keys |
| 10.1 | Critical Gap | Critical | Backup | No backup strategy defined for any component |
| 10.2 | Gap | High | Backup | No PITR capability; recovery granularity is at best daily |

---

## Critical Path to Production

The following findings represent blockers that must be resolved before any production traffic is served. They are not quality improvements — they are conditions where the system will lose data or fail completely without warning.

1. **Finding 2.1** — Configure Redis persistence (AOF) before any CDC traffic runs.
2. **Finding 4.1** — Implement the backfill scanner before production deployment. This is the TypeDB recovery mechanism.
3. **Finding 7.2** — Add TypeDB to docker-compose.yml. The architecture does not exist without it.
4. **Finding 8.1** — Implement the consistency reconciliation tool before production.
5. **Finding 10.1** — Implement and test the backup strategy for all three stores before production.
6. **Finding 7.1** — Define and script the zero-downtime deployment procedure before the first production deployment.

Everything else in this review is important but addressable in the first production sprint. The six items above are pre-launch blockers.
