# Docker Compose: Add Investigation Engine Service

## Bead: Veracity-2x7.2

## Goal
Add the investigation engine and its dependencies (Neo4j, LanceDB volume) to docker-compose.yml. The engine must be reachable by the Rust API server on the `backend` network and must be able to reach PostgreSQL and Neo4j on the `data` network.

## Files to Modify
- `docker-compose.yml` — add services and volumes

## Requirements

### 1. Neo4j Service

Add a Neo4j service for Cognee's graph store:

```yaml
  # ============================================================================
  # Neo4j 5 — graph store for Cognee knowledge engine
  # ============================================================================
  neo4j:
    image: neo4j:5-community
    restart: unless-stopped
    ports:
      - "7474:7474"   # HTTP browser
      - "7687:7687"   # Bolt protocol
    environment:
      NEO4J_AUTH: neo4j/${NEO4J_PASSWORD:-veracity_graph}
      NEO4J_PLUGINS: '["apoc"]'
      NEO4J_server_memory_heap_initial__size: 512m
      NEO4J_server_memory_heap_max__size: 1G
    volumes:
      - neo4j_data:/data
    healthcheck:
      test: ["CMD", "cypher-shell", "-u", "neo4j", "-p", "${NEO4J_PASSWORD:-veracity_graph}", "RETURN 1"]
      interval: 15s
      timeout: 10s
      retries: 5
    networks:
      - data
```

### 2. Investigation Engine Service

```yaml
  # ============================================================================
  # Investigation Engine (Python + Cognee)
  # ============================================================================
  investigation-engine:
    build:
      context: ./engine
      dockerfile: Dockerfile
    restart: unless-stopped
    depends_on:
      postgres:
        condition: service_healthy
      neo4j:
        condition: service_healthy
    environment:
      VERACITY_HOST: 0.0.0.0
      VERACITY_PORT: 8000
      VERACITY_POSTGRES_URL: postgresql://veracity:${POSTGRES_PASSWORD}@postgres:5432/veracity
      VERACITY_NEO4J_URL: bolt://neo4j:7687
      VERACITY_NEO4J_USER: neo4j
      VERACITY_NEO4J_PASSWORD: ${NEO4J_PASSWORD:-veracity_graph}
      VERACITY_LANCEDB_PATH: /app/data/lancedb
      VERACITY_LLM_API_KEY: ${LLM_API_KEY:-}
      VERACITY_LLM_MODEL: ${LLM_MODEL:-gpt-4o-mini}
      SEARXNG_URL: http://searxng:8080
    volumes:
      - engine_data:/app/data
    expose:
      - "8000"
    healthcheck:
      test: ["CMD", "python", "-c", "import httpx; r = httpx.get('http://localhost:8000/health'); assert r.status_code == 200"]
      interval: 15s
      timeout: 5s
      retries: 5
      start_period: 30s
    networks:
      - backend
      - data
```

### 3. Volumes

Add to the `volumes:` section:
```yaml
  neo4j_data:
  engine_data:
```

### 4. API Service Update

Add to the `api:` service:
- Environment variable: `INVESTIGATION_ENGINE_URL: http://investigation-engine:8000`
- Add `investigation-engine` to `depends_on` (but without `condition: service_healthy` to avoid circular waits — investigation-engine depends on postgres which api also depends on)

### 5. Network Connectivity

The investigation engine must be on both `backend` (so Rust API can reach it) and `data` (so it can reach PostgreSQL and Neo4j).

The SearXNG service is already on `backend`, so the engine can reach it.

## Acceptance Criteria
- [ ] `docker compose config` validates without errors
- [ ] `docker compose build investigation-engine` succeeds
- [ ] `docker compose up investigation-engine neo4j postgres` starts all three services
- [ ] Investigation engine health check passes: `curl http://localhost:8000/health`
- [ ] Neo4j is accessible at `bolt://neo4j:7687` from inside the investigation-engine container
- [ ] PostgreSQL is accessible at `postgres:5432` from inside the investigation-engine container
- [ ] SearXNG is accessible at `http://searxng:8080` from inside the investigation-engine container
- [ ] Rust API has `INVESTIGATION_ENGINE_URL` environment variable set

## Reference
See `docs/0014-investigation-engine-cognee.md` section 1 for the service architecture diagram.
See existing `docker-compose.yml` for the service pattern to follow.
