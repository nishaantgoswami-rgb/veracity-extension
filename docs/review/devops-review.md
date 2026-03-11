# DevOps / Infrastructure Review: Veracity

**Reviewer:** Senior DevOps / Infrastructure Engineer (AI reviewer)
**Date:** 2026-03-11
**Scope:** Deployment readiness, CI/CD pipeline, infrastructure configuration, operational maturity
**Sources reviewed:** ADR-0008 (TypeDB architecture), ADR-0013 (health/observability), CDC pipeline design, extraction pipeline design, query router design, `docker-compose.yml`, `Dockerfile.api`, `Dockerfile.frontend`, `deploy/`, `.env.example`, `.github/workflows/ci.yml`

---

## Executive Summary

The Veracity codebase has solid architectural design documents and a well-reasoned polyglot persistence strategy. The current Docker Compose infrastructure, however, only reflects the state of the system _before_ the ADR-0008 decision was accepted. TypeDB, Redis, and the CDC worker — all required by the accepted architecture — are entirely absent from the compose file, the Dockerfiles, the CI pipeline, and the deployment scripts. The gap between what the architecture requires and what is actually deployable is the dominant finding of this review.

Secondary concerns include: a legacy deployment model (bare-metal systemd scripts for a service that no longer exists), hardcoded production values in shell scripts, no secrets management strategy, and a CI pipeline that cannot validate the full architecture end-to-end.

The system is not production-ready for the architecture described in ADR-0008. It is production-deployable for the pre-ADR-0008 state (Rust API + PostgreSQL + GoTrue + SearXNG). The findings below are structured to show the gap clearly and provide a path to close it.

---

## Finding 1: TypeDB Is Absent from the Entire Infrastructure Stack

- **Category:** Gap
- **Severity:** Critical

**Finding:** TypeDB is the centerpiece of ADR-0008 — the knowledge graph engine, reasoning layer, and evidence store. It does not appear anywhere in the operational stack: not in `docker-compose.yml`, not in either Dockerfile, not in the CI workflow, not in `.env.example`, and not in any deploy script. The schema files (`schemas/typedb/veracity-schema.tql`, `schemas/typedb/veracity-functions.tql`) exist, but there is no mechanism to load them into a running TypeDB instance.

**Impact:** The entire knowledge graph capability — entity extraction, inference rules, working theories, cascading negation, citation pattern detection — cannot function. The CDC pipeline design document (which is thorough and production-quality) has nothing to sync _into_. Every design document that builds on ADR-0008 is blocked.

**Recommendation:**

1. Add TypeDB as a service in `docker-compose.yml`. TypeDB 3.x ships a Docker image (`typedb/typedb:latest` or a pinned version tag). Example service block:

```yaml
typedb:
  image: typedb/typedb:3.8.0
  restart: unless-stopped
  volumes:
    - typedb_data:/opt/typedb-all/server/data
  ports:
    - "1729:1729"   # expose internally; not externally in prod
  healthcheck:
    test: ["CMD", "typedb", "server", "status"]
    interval: 15s
    timeout: 10s
    retries: 5
    start_period: 30s
```

2. Add a schema initialization step. TypeDB schemas are not applied automatically. On first run (or after a schema migration), the schema must be applied via the TypeDB CLI or Rust driver. Options: (a) a one-shot init container that applies the schema and exits, (b) schema application logic in the API server startup path (applied idempotently using `define` which is additive in TypeDB 3.x), or (c) a dedicated migration script invoked in CI/CD.

3. Add `TYPEDB_URL` to `.env.example` (e.g., `TYPEDB_URL=typedb://typedb:1729`).

4. Add `typedb_data` to the `volumes:` block in `docker-compose.yml`.

---

## Finding 2: Redis Is Absent from the Infrastructure Stack

- **Category:** Gap
- **Severity:** Critical

**Finding:** The CDC pipeline design document specifies Redis Streams as the event bus between PostgreSQL LISTEN/NOTIFY and the TypeDB sync consumer. The query router design specifies Redis as the caching layer (with separate logical databases for CDC events and query cache). Redis appears nowhere in `docker-compose.yml`, `.env.example`, or any deployment script.

**Impact:** The CDC pipeline cannot function without Redis Streams. The query router cannot cache results. The `waitForSync` primitive (used to coordinate Phase 3→4 handoff in the extraction pipeline) cannot function. The dead letter queue, the backfill cursor, and the `last_sync_ts` key all depend on Redis persistence.

**Recommendation:**

1. Add Redis (or Valkey) to `docker-compose.yml`:

```yaml
redis:
  image: valkey/valkey:8-alpine
  restart: unless-stopped
  command: ["valkey-server", "--save", "60", "1", "--appendonly", "yes"]
  volumes:
    - redis_data:/data
  healthcheck:
    test: ["CMD", "valkey-cli", "ping"]
    interval: 10s
    timeout: 5s
    retries: 5
```

2. Add `REDIS_URL=redis://redis:6379` to `.env.example` and to the `api` service environment block in `docker-compose.yml`.

3. Add `redis_data` to the `volumes:` block. Without persistence (`appendonly yes`), a Redis restart during active CDC sync will lose the `last_sync_ts` key and the pending entries list, forcing a full backfill on restart.

4. Update the `api` service `depends_on` to include `redis: condition: service_healthy`.

---

## Finding 3: The CDC Worker Has No Deployment Artifact

- **Category:** Gap
- **Severity:** Critical

**Finding:** The CDC pipeline design specifies a dedicated worker process (`crates/core/src/sync/` or `crates/sync/`) that listens on PostgreSQL channels and consumes Redis Streams. This worker is not defined as a Docker service, not built in the Dockerfile, and not referenced in any deployment script. The CDC pipeline design describes it as "the mechanism that makes the knowledge graph live" — if it is not deployed, the TypeDB graph never populates.

**Impact:** Even after adding TypeDB and Redis, the knowledge graph remains empty. No entity extraction results, no inference, no structural analysis. The entire product value proposition (beyond the raw article feed) is inoperative.

**Recommendation:**

1. Decide on the CDC worker's binary model: (a) it runs as a separate binary (`veracity-cdc`) built from a new crate, or (b) it runs as a Tokio background task spawned by the API server at startup. Option (b) is simpler to deploy but couples the CDC worker's lifecycle to the API server's. Option (a) allows independent scaling but requires a separate Docker image and service entry.

2. Whichever is chosen, add it to `docker-compose.yml` explicitly. If it is a background task in the API server, document that `--sync` or similar flag enables it. If it is a separate binary, add a `cdc_worker` service definition.

3. The CDC worker must declare `depends_on` for PostgreSQL, Redis, and TypeDB — all three. This is the only service that requires all three to be healthy before it starts.

---

## Finding 4: The API Server Dockerfile Has a Stale Data Directory Comment

- **Category:** Design Flaw
- **Severity:** Medium

**Finding:** `Dockerfile.api` line 54 creates `/app/data` with the comment "Create data directory for SQLite". ADR-0008 explicitly supersedes ADR-0003 (local-first SQLite). The API server is now server-side PostgreSQL + TypeDB only. SQLite is no longer the primary data store.

**Impact:** The comment is misleading and will confuse future contributors or operators who read the Dockerfile. If any code path still writes SQLite to `/app/data`, it is a latent architecture violation that needs to be surfaced. The `api_data` volume in `docker-compose.yml` maps to `/app/data`, which may be entirely unnecessary if SQLite is gone.

**Recommendation:** If SQLite has been fully removed, delete the `mkdir /app/data` line and remove the `api_data` volume from both the service definition and the `volumes:` block. If SQLite is still used for client-side caching on the server (unlikely given ADR-0008), update the comment to accurately describe the purpose.

---

## Finding 5: The Deployment Scripts Reference a Service That No Longer Exists

- **Category:** Design Flaw
- **Severity:** High

**Finding:** `deploy/server/README.md`, `deploy/server/deploy.sh`, `deploy/server/quick-deploy.sh`, and `deploy/server/veracity-api.service` are deployment artifacts for the old "Community Notes" (`veracity-server` / VCN) service, which was removed in commit `7203c82` ("Remove crates/server"). The scripts reference `vcn.mahakalp.dev`, `veracity-server`, `VCN_HOST`, `VCN_PORT`, `VCN_DATABASE_PATH`, and `community_notes.db`. `quick-deploy.sh` contains a hardcoded production IP address (`109.205.181.142`).

**Impact:**

1. Running these scripts will deploy nothing useful — the binary they reference (`veracity-server`) no longer exists.
2. The hardcoded production IP is a minor but real security concern: it leaks infrastructure topology to anyone with repository access.
3. Operators new to the project have no clear deployment path for the current architecture.

**Recommendation:**

1. Remove or archive the `deploy/server/` directory entirely. It reflects a removed service.
2. Replace it with deployment documentation and scripts for the current Docker Compose-based deployment.
3. Strip the hardcoded IP from `quick-deploy.sh` before it sits in git history with production infrastructure details. (The IP is already in the repo; consider rotating the server or documenting this as accepted risk.)
4. Create a `deploy/docker/` directory with a `deploy.sh` that handles: pulling the latest images or rebuilding from source, running `docker compose pull && docker compose up -d`, applying TypeDB schema, and verifying health endpoints.

---

## Finding 6: No TypeDB Schema Migration Strategy

- **Category:** Gap
- **Severity:** High

**Finding:** The TypeDB schema (`schemas/typedb/veracity-schema.tql`) exists and is well-structured. There is no mechanism to: (a) apply the schema to a fresh TypeDB instance, (b) detect whether the schema is already loaded (idempotency), (c) apply incremental schema changes as the schema evolves, or (d) run schema migrations as part of the CI/CD pipeline.

TypeDB 3.x's `define` statement is additive (new types and rules can be added), but removing or modifying existing types requires `undefine` followed by `redefine`. This is more complex than SQL migrations and requires explicit orchestration.

**Impact:** First-time deployments require manual schema initialization. Schema changes during deployments risk TypeDB rejecting CDC sync operations with "type not found" errors, causing events to flow to the dead letter queue until the schema is updated. This is the "schema drift" failure mode called out in the CDC pipeline design document.

**Recommendation:**

1. Implement a schema migration runner as a startup step in the API server (or as a standalone tool). At minimum: on startup, connect to TypeDB, check whether the schema is loaded (by querying for a sentinel type), and apply the schema file if not.

2. For schema evolution, adopt a versioned migration file convention (similar to Flyway/Liquibase for SQL): `schemas/typedb/migrations/V001__initial_schema.tql`, `schemas/typedb/migrations/V002__add_lifecycle_events.tql`, etc. Apply migrations in order and track the applied version in a PostgreSQL table (or Redis key) to avoid re-applying.

3. Add schema validation to the CI pipeline: spin up a TypeDB container in CI, apply the schema, run a set of probe queries that exercise the key types, and fail the build if any query returns an unexpected result.

---

## Finding 7: CI Pipeline Cannot Validate the Full Architecture

- **Category:** Gap
- **Severity:** High

**Finding:** The `.github/workflows/ci.yml` runs `cargo check`, `cargo test`, and `cargo clippy` for Rust, and `bun check` + `bun build:web` for the frontend. There are no integration tests, no Docker Compose spin-up in CI, no TypeDB availability test, no Redis connectivity test, no end-to-end CDC pipeline validation. The workflow validates that the code compiles; it cannot validate that the system works.

**Impact:**

1. A broken TypeDB schema (invalid TypeQL) would not be caught in CI.
2. CDC pipeline bugs (wrong ordering, bad TypeQL generation) would not be caught.
3. A misconfigured `docker-compose.yml` (wrong service names, missing health checks) would not be caught until a human attempts a deployment.
4. Database migrations (PostgreSQL schema changes) are not tested against a real PostgreSQL instance in CI.

**Recommendation:**

A phased CI enhancement:

**Phase 1 (immediate):** Add a `docker-compose.yml` validation step to CI: `docker compose config --quiet` fails if the YAML is malformed. Add `cargo clippy -- -D warnings` to make warnings into errors (currently informational only).

**Phase 2 (short-term):** Add an integration test job that spins up PostgreSQL, Redis, and TypeDB via Docker Compose in CI (GitHub Actions supports Docker Compose natively). Run the API server against real services. Execute smoke tests against `/api/health/diagnostics`.

**Phase 3 (medium-term):** Add CDC pipeline integration tests: insert a record into PostgreSQL, trigger the LISTEN/NOTIFY path, assert the entity appears in TypeDB within 30 seconds. This validates the most critical data path in the system.

---

## Finding 8: Resource Requirements for Self-Hosted Deployments Are Undocumented

- **Category:** Risk
- **Severity:** High

**Finding:** The compose file has no memory limits, CPU limits, or resource reservations on any service. TypeDB is a memory-intensive engine — the TypeDB documentation recommends a minimum of 8 GB RAM for production workloads, and the JVM-era TypeDB required explicit heap tuning. TypeDB 3.x is Rust-based (no JVM), which improves memory predictability, but inference workloads over large graphs remain memory-intensive. Combined with PostgreSQL, Redis, SearXNG, GoTrue, and the API server, the full stack requires a minimum of 4–8 GB RAM to run without OOM kills under load.

A developer trying to run this on a 2 GB VPS (a common cheap tier) or a laptop with 8 GB RAM shared with an OS and browser will experience silent failures: OOM kills, Docker container restarts, degraded performance.

**Impact:** Self-hosted operators who spin up the compose file on undersized hardware will encounter non-obvious failures: TypeDB restart loops, PostgreSQL connection pool exhaustion, or SearXNG timeouts — none of which point clearly to a resource constraint.

**Recommendation:**

1. Document minimum and recommended hardware requirements prominently in a `DEPLOYMENT.md` or `README.md`:
   - Minimum: 4 GB RAM, 2 vCPU, 20 GB SSD (for development use without heavy inference workloads)
   - Recommended (production): 8 GB RAM, 4 vCPU, 50+ GB SSD
   - TypeDB data directory growth: estimate 1–5 GB per 100,000 entities depending on relationship density

2. Add `mem_limit` and `mem_reservation` to Docker Compose services as soft guardrails. This does not prevent OOM but makes resource consumption visible via `docker stats`:

```yaml
typedb:
  mem_limit: 4g
  mem_reservation: 2g
redis:
  mem_limit: 512m
postgres:
  mem_limit: 1g
```

3. Document TypeDB 3.x-specific tuning environment variables if any are available (e.g., cache sizes, write batch configuration). Check TypeDB 3.x documentation for Rust-native configuration options equivalent to the JVM heap tuning that was required in TypeDB 2.x.

---

## Finding 9: No Network Segmentation Between Services

- **Category:** Risk
- **Severity:** Medium

**Finding:** `docker-compose.yml` defines no explicit networks. All services therefore share Docker's default bridge network, meaning every container can reach every other container on any port. TypeDB (port 1729), PostgreSQL (5432), Redis (6379), and GoTrue (9999) are all reachable from any container without restriction. PostgreSQL and Redis have no exposed host ports (correct), but internal access is unrestricted.

**Impact:** If the SearXNG container (which makes external HTTP requests to search engines) were compromised, it would have full network access to PostgreSQL, TypeDB, and Redis from within the Docker network. This is a defense-in-depth failure, not an immediate vulnerability — but it violates the principle of least privilege.

**Recommendation:**

Define explicit Docker networks and segment services:

```yaml
networks:
  frontend_net:    # Caddy ↔ frontend ↔ api
  backend_net:     # api ↔ postgres ↔ redis ↔ typedb ↔ gotrue
  search_net:      # api ↔ searxng (searxng cannot reach postgres/typedb)
```

Assign each service to only the networks it needs. SearXNG should only be on `search_net`. PostgreSQL, TypeDB, and Redis should only be on `backend_net`. Caddy should be on `frontend_net` only. This limits the blast radius of a compromised container.

---

## Finding 10: The Prometheus /metrics Endpoint Has No Access Control Plan

- **Category:** Risk
- **Severity:** Medium

**Finding:** ADR-0013 specifies a `GET /metrics` Prometheus endpoint and notes "access control follows the deployment context: typically restricted to the internal network or a configured scrape token." The Caddyfile routes `/health` to the API but has no route for `/metrics`, and there is no documented scrape token mechanism or network restriction for the metrics endpoint. If the API binds to `0.0.0.0:3000` and Caddy does not explicitly block `/metrics`, the endpoint may be reachable externally.

**Impact:** A publicly accessible `/metrics` endpoint leaks operational data: database sizes, LLM token consumption, active session counts, CDC queue depth, and subsystem health. This is useful for an attacker characterizing the system and timing attacks.

**Recommendation:**

1. Add an explicit Caddy rule that blocks `/metrics` from external access:

```
handle /metrics {
    @not_internal not remote_ip 10.0.0.0/8 172.16.0.0/12 192.168.0.0/16
    respond @not_internal 403
    reverse_proxy api:3000
}
```

2. Or: do not route `/metrics` through Caddy at all. Have Prometheus scrape the API container directly on its internal port (3000) within the Docker network, bypassing the public reverse proxy entirely.

3. Add `METRICS_SCRAPE_TOKEN` to `.env.example` with a note that it is required in production.

---

## Finding 11: The API Server depends_on Does Not Include TypeDB or Redis

- **Category:** Gap
- **Severity:** High

**Finding:** The `api` service in `docker-compose.yml` declares `depends_on` for `postgres`, `gotrue`, and `searxng` (all with `condition: service_healthy`). When TypeDB and Redis are added, the API server and the CDC worker will both fail to start or fail silently if those services are not healthy. The startup ordering is currently incomplete for the full architecture.

**Impact:** If TypeDB starts slowly (it has a non-trivial startup time, especially on first run with schema loading), the API server may start, open its connection pool, and begin serving requests before TypeDB is ready. The `typedb_available` AtomicBool in the query router will immediately flip to `false`, and the system will operate in degraded mode unnecessarily for the first minute of startup.

**Recommendation:**

Once TypeDB and Redis services are added, update the `api` and `cdc_worker` service `depends_on` blocks:

```yaml
depends_on:
  postgres:
    condition: service_healthy
  gotrue:
    condition: service_healthy
  searxng:
    condition: service_healthy
  redis:
    condition: service_healthy
  typedb:
    condition: service_healthy
```

The TypeDB health check is the binding constraint here — TypeDB's startup time on first boot (schema-uninitialized, empty data directory) can exceed 30 seconds. Set `start_period: 60s` on the TypeDB health check to avoid false negatives during initialization.

---

## Finding 12: Frontend Build Args Bake API URL at Build Time

- **Category:** Risk
- **Severity:** Medium

**Finding:** `Dockerfile.frontend` accepts `VITE_API_URL` and `VITE_GOTRUE_URL` as build arguments, which Vite bakes into the JavaScript bundle at build time. `docker-compose.yml` passes these from environment variables at `docker compose build` time. This means: (a) the Docker image is not portable across environments without a rebuild, (b) if the API URL changes (e.g., moving from staging to production), a full frontend rebuild and redeployment is required, and (c) CI builds the frontend with potentially different URLs than what production uses.

**Impact:** CI builds (`bun run build:web`) use whatever `VITE_API_URL` is set in the CI environment (likely the default `http://localhost:3000`), producing a bundle that cannot be deployed to production without rebuilding. The production image must be built separately from the CI image. This is a common pattern with Vite but creates a split between what CI validates and what gets deployed.

**Recommendation:**

Two options:

**Option A (simple, acceptable for current scale):** Accept the bake-at-build-time approach but document it clearly. Ensure the CI build step explicitly sets `VITE_API_URL` to a placeholder, and the production build step is a separate CI job that builds with production values. Add a comment to `Dockerfile.frontend` explaining this constraint.

**Option B (more robust):** Use a runtime configuration approach. Serve a `config.js` from the Caddy/nginx layer that sets `window.VERACITY_API_URL` at request time. The Svelte app reads from `window.VERACITY_API_URL` at runtime instead of the Vite-baked env var. This makes the Docker image portable: build once, deploy everywhere with different Caddy configurations.

---

## Finding 13: No Backup or Restore Procedure for TypeDB

- **Category:** Gap
- **Severity:** High

**Finding:** PostgreSQL data is backed up by mounting a named Docker volume (`postgres_data`). Any responsible operator would use `pg_dump` for backups. No equivalent procedure exists or is documented for TypeDB. The design documents describe TypeDB as holding all knowledge graph data — entities, relationships, lifecycle states, working theories, reasoning chains. This is irreplaceable data (the Evidence Graph and Research Graph) that would take hours to reconstruct from PostgreSQL via a full CDC backfill even if the source data survived.

**Impact:** A TypeDB data volume corruption or accidental deletion destroys all knowledge graph data. The backfill scanner described in the CDC pipeline design can reconstruct the Evidence Graph from PostgreSQL source data, but the Research Graph (user working theories, reasoning chains, annotations) may have no PostgreSQL backing store — those are described as "Per-workspace. Mutable as the user's thinking evolves" with no corresponding PG table mentioned in the CDC mapping tables.

**Recommendation:**

1. Document TypeDB backup procedure. TypeDB 3.x has a backup mechanism; identify the correct command and add it to operational runbooks.

2. Clarify in the architecture whether Research Graph data (working theories, reasoning chains, user annotations) has a PostgreSQL backing store. If not, TypeDB is the only copy of this data, making TypeDB backup a P0 operational requirement.

3. Add a `typedb_backup` volume or host-mount path to the compose file. Consider a cron job or a companion container that runs TypeDB backups on a schedule and ships them to object storage (S3, Backblaze, etc.).

4. Test the CDC backfill scanner to verify it can reconstruct the Evidence Graph from a clean TypeDB instance. Until this is tested and documented, the Recovery Time Objective (RTO) is unknown.

---

## Finding 14: No Secrets Management — Secrets Passed as Environment Variables in Plain Text

- **Category:** Risk
- **Severity:** Medium

**Finding:** All secrets (`POSTGRES_PASSWORD`, `JWT_SECRET`, OAuth secrets, SMTP passwords, payment webhook secrets) are passed as environment variables from a `.env` file. This is standard for Docker Compose development but is not a secure production secret management strategy: secrets are visible in `docker inspect`, accessible to any process in the container, and logged in shell history if set via `export`.

**Impact:** A container breakout or `docker inspect` access by a non-root user on the host would expose all credentials. On shared CI/CD infrastructure, environment variables in workflow logs can leak if a step prints its environment.

**Recommendation:**

For initial production deployment, the current approach is acceptable with hardening:
1. Ensure the `.env` file on the production host is owned by root and chmod 600.
2. Use Docker Compose's `secrets:` feature for the most sensitive values (JWT secret, database password) rather than environment variables.
3. Document that `docker inspect <container>` exposes environment variables and restrict Docker socket access accordingly.

For mature production: adopt HashiCorp Vault, AWS Secrets Manager, or equivalent, and inject secrets at container startup via a sidecar or entrypoint script that fetches secrets and exports them. This is not required before initial launch but should be on the roadmap before handling user payment data at scale.

---

## Finding 15: The CI Pipeline Does Not Build the Docker Images

- **Category:** Gap
- **Severity:** Medium

**Finding:** The CI workflow validates that `cargo build` and `bun build:web` succeed. It does not run `docker build` for either `Dockerfile.api` or `Dockerfile.frontend`. A Dockerfile syntax error, a broken `COPY` path, or a missing build dependency would only be caught at deployment time, not in CI.

**Impact:** A broken Dockerfile blocks the entire deployment. Since the CI pipeline gives a green check without validating the Docker build, developers may merge code that breaks the Docker build without knowing it until a deployment attempt fails.

**Recommendation:**

Add a `docker-build` job to `ci.yml` that runs after the `rust` and `frontend` jobs succeed:

```yaml
docker-build:
  name: Docker build validation
  runs-on: ubuntu-latest
  needs: [rust, frontend]
  steps:
    - uses: actions/checkout@v4
    - name: Build API image
      run: docker build -f Dockerfile.api -t veracity-api:ci .
    - name: Build frontend image
      run: docker build -f Dockerfile.frontend -t veracity-frontend:ci .
```

This adds ~5 minutes to CI but catches Dockerfile regressions immediately.

---

## Finding 16: SearXNG Uses a Floating `latest` Image Tag

- **Category:** Risk
- **Severity:** Low

**Finding:** `docker-compose.yml` uses `searxng/searxng:latest` for SearXNG. All other service images are pinned to specific versions: `postgres:16-alpine`, `supabase/gotrue:v2.164.0`, `caddy:2-alpine`. A `latest` tag means the image pulled on one deployment may differ from the image pulled on the next, silently changing behavior.

**Impact:** A SearXNG breaking change (API endpoint change, configuration format change) could appear silently when Docker pulls a newer `latest` image during `docker compose pull`. This is especially relevant because SearXNG's `settings.yml` is mounted from `config/searxng/` — a settings format change in a new SearXNG version would cause the service to fail to start.

**Recommendation:** Pin SearXNG to a specific version tag. Check the current `latest` tag version and lock it:

```yaml
searxng:
  image: searxng/searxng:2024.12.1-1  # pin to a specific release
```

---

## Finding 17: No docker-compose.override.yml for Local TypeDB + Redis Development

- **Category:** Gap
- **Severity:** Low

**Finding:** `docker-compose.override.yml` exists and correctly handles the dev-vs-production Caddyfile difference (plain HTTP vs TLS). When TypeDB and Redis are added to `docker-compose.yml`, developers may want to use cloud-hosted or already-running local instances of these services rather than spinning them up via Docker Compose every time. There is no mechanism to override TypeDB or Redis with external URLs for development.

**Impact:** Low immediate impact, but as TypeDB is added, local developer experience becomes heavier: the full stack (PostgreSQL, Redis, TypeDB, GoTrue, SearXNG, API, frontend, Caddy) on a development machine will consume significant resources and have a slow first-start time (especially TypeDB with schema initialization).

**Recommendation:**

Consider a `docker-compose.dev-light.yml` profile or environment-variable-driven service disabling that allows developers to point the API at externally hosted TypeDB/Redis instances (e.g., TypeDB Cloud for development) without needing them locally. Docker Compose profiles (`--profile typedb`) can conditionally include the TypeDB service. This is a quality-of-life improvement, not a blocking issue.

---

## Finding 18: PostgreSQL Logical Replication Is Not Configured

- **Category:** Gap
- **Severity:** Medium

**Finding:** The CDC pipeline design document's "fallback" section mentions logical replication as an alternative to LISTEN/NOTIFY. More practically: LISTEN/NOTIFY requires a persistent connection from the CDC listener to PostgreSQL. If the CDC worker crashes and reconnects, it misses any NOTIFY events that fired during the disconnection window. The design document addresses this with a "polling backfill scanner" for disaster recovery, but this scanner is documented as Phase E (last phase) of the implementation plan.

For LISTEN/NOTIFY to be reliable, the connection must never drop. If it does drop, the system has a silent gap: events were emitted (PostgreSQL fired NOTIFY), but the listener was not connected, so they are lost. Redis Streams then has no record of those events, and TypeDB never receives them. The only recovery is the backfill scanner.

**Impact:** A CDC consumer restart (routine deployment, OOM, crash) during active extraction causes a gap in TypeDB until the backfill scanner runs. The Research Graph may be queried with stale entity data during this window without any signal to the user beyond `partial_graph: true`. The severity of this depends on how often the CDC worker is restarted — but every deployment of the CDC worker introduces a gap risk if Phase E is not implemented.

**Recommendation:**

1. Prioritize the polling backfill scanner (Phase E in the CDC design) for implementation before the CDC pipeline goes to production. It should not be the last phase — it should be implemented as part of Phase A (Foundation) because it is the recovery mechanism for all subsequent phases.

2. Configure PostgreSQL's `wal_level = logical` in the PostgreSQL init configuration even if logical replication is not used initially. This enables WAL-based fallback without requiring a PostgreSQL restart to enable it later. Add to `config/postgres/init.sql`:

```sql
-- Enable logical replication level WAL (required for pgoutput fallback)
-- Safe to set even when using LISTEN/NOTIFY as primary trigger.
ALTER SYSTEM SET wal_level = logical;
```

3. Implement reconnect logic in the CDC listener with an immediate backfill scan on reconnect: on reconnect, scan the `extracted_entities`, `claims`, and `entity_links` tables for rows created since `last_sync_ts` and re-queue any missed events.

---

## Finding 19: The Prometheus /metrics Endpoint Is Missing from the Caddyfile

- **Category:** Gap
- **Severity:** Low

**Finding:** ADR-0013 specifies `GET /metrics` as a Prometheus scrape endpoint. The Caddyfile (`deploy/Caddyfile`) routes `/api/*`, `/auth/gotrue/*`, `/auth/providers`, `/v1/*`, `/health`, and `/subscriptions/*` to the API. `/metrics` is not in this list. If Prometheus scrapes via the external Caddy URL (e.g., `https://veracity.life/metrics`), it will receive the frontend SPA HTML, not metrics.

**Impact:** Prometheus metrics collection fails silently if configured to scrape via the domain. The endpoint is only accessible by scraping the API container directly on port 3000 within the Docker network. This is actually the correct security behavior (see Finding 10), but it needs to be explicit and documented, not an accidental omission.

**Recommendation:** Add a comment to the Caddyfile explicitly noting that `/metrics` is intentionally not proxied externally. Document in the operational runbook that Prometheus must scrape `http://api:3000/metrics` directly within the Docker network, not via the public Caddy endpoint.

---

## Deployment Readiness Summary

| Area | Current State | Required for Production |
|---|---|---|
| TypeDB service | Absent | Add to Docker Compose |
| Redis service | Absent | Add to Docker Compose |
| CDC worker | Absent | Implement + add to Docker Compose |
| TypeDB schema migration | Manual (no tooling) | Automated init/migration runner |
| CI: Docker image build | Not validated | Add docker-build CI job |
| CI: Integration tests | None | TypeDB + Redis spin-up in CI |
| Backup procedure (TypeDB) | Absent | Document + automate |
| Resource requirements | Undocumented | Document minimums |
| Deploy scripts | Stale (removed service) | Replace with Docker Compose deploy |
| Network segmentation | None (default bridge) | Define explicit Docker networks |
| Secrets management | `.env` plain text | Acceptable initially; plan migration |
| Metrics access control | Not defined | Explicit Caddy block or network restriction |
| Floating image tag (SearXNG) | `latest` | Pin to specific version |

---

## Recommended Sequencing (Order of Operations)

1. **Add TypeDB + Redis to docker-compose.yml** — unblocks all subsequent work.
2. **Implement TypeDB schema init** — apply schema on first startup; validate in CI.
3. **Implement CDC worker Phase A** — LISTEN/NOTIFY → Redis Streams; deploy as API background task initially.
4. **Implement CDC backfill scanner** — do not defer this to Phase E; it is the reliability foundation.
5. **Pin SearXNG image tag** — 15-minute change, eliminates silent breakage risk.
6. **Remove stale deploy/server/ scripts** — eliminate confusion before onboarding contributors.
7. **Add Docker image build to CI** — catches Dockerfile regressions automatically.
8. **Define Docker networks** — network segmentation before production traffic.
9. **Document hardware minimums** — before any self-hosted deployment or public documentation.
10. **Implement TypeDB schema migration runner** — required before any schema changes post-launch.
