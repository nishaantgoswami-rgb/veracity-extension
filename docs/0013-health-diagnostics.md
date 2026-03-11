# ADR-0013: Health Diagnostics and System Observability

- **Status:** Accepted
- **Date:** 2026-03-11
- **Deciders:** Core team
- **Technical Story:** Diagnostic health checks and observability for the polyglot server infrastructure
- **Supersedes:** None
- **Superseded by:** None

## Context

Veracity's server-side architecture (ADR-0008) now includes multiple services: PostgreSQL, TypeDB, GoTrue (auth), SearXNG (search), the Axum API server, and LLM providers. When something goes wrong, users receive cryptic errors — no diagnostic tooling exists to pinpoint which service is the issue.

The polyglot persistence model (PostgreSQL + TypeDB) with CDC sync introduces failure modes specific to the sync pipeline. If CDC falls behind or stops, new evidence extractions from the research pipeline (ADR-0009) become inconsistent between the two stores without any visible signal to operators or users.

LLM providers can be rate-limited, down, or misconfigured. The LLM routing layer (ADR-0012) supports 17+ providers — a misconfigured or unreachable provider that is selected by the router will silently degrade the research pipeline without explanation.

Operational complexity increases with every layer added: TypeDB (ADR-0008), the research engine pipeline (ADR-0009), methodology injection (ADR-0010), and LLM routing (ADR-0012). The system cannot self-diagnose failures, operators lack observability into subsystem state, and users receive no actionable guidance when something breaks.

## Decision

### 1. Two-tier health API

The API exposes two endpoints with distinct audiences and access controls:

**`GET /api/health`** — Public, no authentication required. Returns HTTP 200 if the API server is running. Response body contains only the server version and uptime. No subsystem details, no infrastructure information. Suitable for load balancer health probes and uptime monitoring.

**`GET /api/health/diagnostics`** — Authenticated. Requires a valid session (admin role or the requesting user checking their own environment). Returns detailed status of all subsystems. This endpoint never leaks infrastructure topology to unauthenticated callers.

### 2. Subsystem checks

Each check runs independently with a per-subsystem timeout (default: 5 seconds). A timed-out check is reported as `unhealthy` with `latency_ms` equal to the timeout value.

#### PostgreSQL
- Connection alive (pool checkout succeeds)
- Migration version current (current schema version matches embedded expected version)
- Write test (insert and delete a sentinel row in a health check table)

#### TypeDB
- Connection alive (session opens successfully)
- Schema loaded (type count exceeds minimum threshold — detects an empty or partially initialized schema)
- Query test (execute a trivial TypeQL `match` returning a known entity count)

#### GoTrue (Auth)
- Service reachable (HTTP GET to GoTrue health endpoint returns 200)
- Token validation functional (validate a known test token or perform a settings fetch that requires auth)

#### SearXNG (Search)
- Service reachable (HTTP GET to SearXNG health endpoint returns 200)
- Query execution (execute a fixed test query and confirm a non-empty result set is returned)

#### LLM Providers
For each configured provider:
- Reachable (TCP connect or HTTP OPTIONS within timeout)
- API key valid (make a minimal, low-cost API call — e.g., list models or a single-token completion)
- Model available (the configured model ID exists in the provider's model list)
- Latency measured (`latency_ms` recorded from request start to first token received)

Providers not configured are omitted from the response. Providers are checked in parallel to avoid serializing latency.

#### CDC Pipeline
- Last sync timestamp (time of the most recent successful PostgreSQL → TypeDB sync event)
- Queue depth (number of unprocessed events waiting in the CDC queue)
- Error count (number of failed sync attempts since last reset)

A CDC check is reported `degraded` if the last sync timestamp exceeds a configurable lag threshold (default: 5 minutes) and `unhealthy` if it exceeds a hard limit (default: 30 minutes) or if the error count is non-zero.

#### Disk and Storage
- Available disk space on the data volume(s)
- PostgreSQL database size
- TypeDB data directory size

A disk check is reported `degraded` if available space falls below a configurable warning threshold (default: 20%) and `unhealthy` if it falls below a critical threshold (default: 5%).

### 3. Response format

Each subsystem entry in the diagnostics response follows a consistent structure:

```json
{
  "name": "typedb",
  "status": "unhealthy",
  "latency_ms": 5000,
  "message": "TypeDB connection refused — check that the TypeDB service is running on port 1729"
}
```

`status` is one of: `healthy`, `degraded`, `unhealthy`.

The top-level response carries an `overall_status` field set to the worst status across all subsystems. If any subsystem is `unhealthy`, the overall is `unhealthy`. If all are `healthy` or `degraded`, the overall is the worst of those. The HTTP response code for `/api/health/diagnostics` is always 200 — the status is communicated in the body, not via HTTP codes, so monitoring systems do not misinterpret a degraded state as a server error.

Messages are actionable, not descriptive. "TypeDB unhealthy" is not a message. "TypeDB connection refused — check that the TypeDB service is running on port 1729" is a message. Each check's failure path carries a pre-written actionable message.

### 4. UI integration

The Settings panel includes a "System Health" section. It calls `/api/health/diagnostics` on open and displays each subsystem as a row with a status indicator:

- Green: `healthy`
- Amber: `degraded`
- Red: `unhealthy`

Each row shows the subsystem name, status, latency, and the actionable message if status is not `healthy`. LLM provider rows are grouped under a collapsible "LLM Providers" section to avoid overwhelming the panel when many providers are configured.

The UI does not auto-refresh diagnostics. The user triggers a refresh manually. This avoids creating continuous load from repeated health probes.

### 5. Prometheus-compatible metrics endpoint

**`GET /metrics`** — Exposes a Prometheus-compatible text format metrics scrape endpoint. Access control follows the deployment context: typically restricted to the internal network or a configured scrape token.

Key metrics exported:

| Metric | Type | Description |
|---|---|---|
| `http_request_duration_seconds` | Histogram | Request latency by endpoint and method |
| `http_requests_total` | Counter | Request count by endpoint, method, and status code |
| `llm_tokens_total` | Counter | Tokens consumed by provider and model |
| `llm_request_duration_seconds` | Histogram | LLM request latency by provider and model |
| `cdc_sync_lag_seconds` | Gauge | Time since last successful CDC sync |
| `cdc_queue_depth` | Gauge | Current CDC event queue depth |
| `cdc_errors_total` | Counter | CDC sync error count |
| `subsystem_health` | Gauge | 1 = healthy, 0.5 = degraded, 0 = unhealthy, per subsystem label |
| `active_sessions_total` | Gauge | Number of active authenticated sessions |
| `db_size_bytes` | Gauge | Database size by store (postgresql, typedb) |
| `disk_available_bytes` | Gauge | Available disk space by mount point |

Prometheus metrics are computed lazily — `subsystem_health` gauges are updated on each diagnostics run, not on every scrape. A scrape of `/metrics` does not trigger subsystem health checks. This keeps scrape latency low and avoids hammering downstream services at the Prometheus scrape interval.

### 6. Timeout and retry policy

Health checks use a short timeout (5 seconds default, configurable per subsystem) with no retry. Health checks are meant to be fast and cheap — retries hide flapping services and inflate latency measurements. If a check fails once, it is reported as failed. Operators relying on Prometheus alerting should configure appropriate evaluation windows to avoid alerting on single-sample failures.

## Consequences

### Positive

- Faster debugging for both operators and users. When a subsystem is failing, the diagnostics endpoint pinpoints it immediately rather than requiring log trawling.
- Self-service diagnostics reduce support burden. Users can check their own environment state and follow actionable messages before filing a support request.
- Prometheus integration enables alerting on CDC sync lag, LLM provider availability, and disk thresholds — failure modes that would otherwise go undetected until they affect users.
- CDC sync monitoring catches data consistency issues early. A growing queue depth or recent sync failures are surfaced before the PostgreSQL/TypeDB divergence becomes visible in research results.
- LLM provider health checks surface misconfiguration at the provider level rather than mid-research-pipeline when the user is waiting for results.
- Actionable messages in the UI give non-technical users concrete next steps rather than opaque status codes.

### Negative

- Health checks add load on downstream services. Database pings, TypeDB query tests, SearXNG test queries, and LLM provider API calls consume real resources. The design mitigates this with short timeouts, no auto-refresh in the UI, and lazy Prometheus metric computation — but the load is not zero.
- The diagnostics endpoint must be carefully scoped. Returning infrastructure topology (hostnames, ports, internal addresses) to authenticated non-admin users requires review. The default implementation returns only service name, status, latency, and a pre-written message — no raw connection details.
- Prometheus metrics add an operational dependency if external monitoring is configured. A missing `/metrics` endpoint will alert on the monitoring side, not the application side.
- Each new subsystem added to the architecture (future ADRs) must ship with a corresponding health check implementation. This is a convention that must be enforced in code review, not a technical guarantee.

### Risks

- Health check false positives during service restarts could alarm users. A TypeDB pod restarting for a routine update will briefly cause the diagnostics panel to show red. Prometheus alerting rules should use evaluation windows (e.g., `for: 2m`) to avoid paging on transient failures. The UI diagnostics panel should note the timestamp of the last check so users can interpret the result in context.
- The LLM provider "key valid" check consumes API quota and incurs minor cost. On providers that charge per token, even a minimal check call has a cost. The check should use the cheapest available model and minimal token count. Frequency must be bounded — the UI does not auto-refresh, but the endpoint could be called in a loop by a misconfigured client.
- Actionable messages are written at development time against the current deployment topology. If the deployment changes (e.g., TypeDB moves to a different port), the messages may become incorrect. Messages should reference configuration variables rather than hardcoded values where possible.
