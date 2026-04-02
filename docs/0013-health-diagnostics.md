# ADR-0013: Health Diagnostics and System Observability

- **Status:** Accepted
- **Date:** 2026-03-11
- **Deciders:** Core team
- **Technical Story:** Diagnostic health checks and observability for the polyglot server infrastructure
- **Supersedes:** None
- **Superseded by:** None

## Context

Veracity's current server-side architecture includes multiple services: PostgreSQL, GoTrue (auth), SearXNG (search), the Axum API server, the Python investigation engine, and LLM providers. When something goes wrong, users receive cryptic errors and no diagnostic tooling exists to pinpoint which subsystem is degraded.

The current runtime also spans multiple execution paths: deterministic extraction in the core/service layer, canonical API routes, optional desktop adapters, and investigation-specific engine workflows. If one of these subsystems degrades, users need actionable diagnostics rather than generic request failures.

LLM providers can be rate-limited, down, or misconfigured. The LLM routing layer (ADR-0012) supports 17+ providers — a misconfigured or unreachable provider that is selected by the router will silently degrade the research pipeline without explanation.

Operational complexity increases with every layer added: the investigation engine architecture (ADR-0014), methodology injection (ADR-0010), and shared runtime/transport concerns (ADR-0021). The system cannot self-diagnose failures, operators lack observability into subsystem state, and users receive no actionable guidance when something breaks.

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

#### Investigation Engine
- Service reachable (HTTP health or lightweight status endpoint returns success)
- Control path functional (engine status request succeeds for a known workspace or a diagnostic probe)
- Streaming path available (SSE endpoint responds or a lightweight stream preflight succeeds)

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

#### Workspace and monitor continuity
- Workspace repository reachable (workspace list/detail query succeeds)
- Monitor repository reachable (monitor status or update query succeeds)
- Optional artifact storage reachable when configured

A continuity check is reported `degraded` if workspace or monitor reads are succeeding but artifact or auxiliary storage is unavailable. It is `unhealthy` if core workspace detail retrieval fails.

#### Disk and Storage
- Available disk space on the data volume(s)
- PostgreSQL database size
- Managed/local artifact storage size where applicable

A disk check is reported `degraded` if available space falls below a configurable warning threshold (default: 20%) and `unhealthy` if it falls below a critical threshold (default: 5%).

### 3. Response format

Each subsystem entry in the diagnostics response follows a consistent structure:

```json
{
  "name": "investigation_engine",
  "status": "unhealthy",
  "latency_ms": 5000,
  "message": "Investigation engine unreachable — check that the engine service is running and the configured base URL is correct"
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
| `subsystem_health` | Gauge | 1 = healthy, 0.5 = degraded, 0 = unhealthy, per subsystem label |
| `active_sessions_total` | Gauge | Number of active authenticated sessions |
| `db_size_bytes` | Gauge | Database size by store |
| `artifact_storage_bytes` | Gauge | Artifact storage usage by backend |
| `disk_available_bytes` | Gauge | Available disk space by mount point |

Prometheus metrics are computed lazily — `subsystem_health` gauges are updated on each diagnostics run, not on every scrape. A scrape of `/metrics` does not trigger subsystem health checks. This keeps scrape latency low and avoids hammering downstream services at the Prometheus scrape interval.

### 6. Timeout and retry policy

Health checks use a short timeout (5 seconds default, configurable per subsystem) with no retry. Health checks are meant to be fast and cheap — retries hide flapping services and inflate latency measurements. If a check fails once, it is reported as failed. Operators relying on Prometheus alerting should configure appropriate evaluation windows to avoid alerting on single-sample failures.

## Consequences

### Positive

- Faster debugging for both operators and users. When a subsystem is failing, the diagnostics endpoint pinpoints it immediately rather than requiring log trawling.
- Self-service diagnostics reduce support burden. Users can check their own environment state and follow actionable messages before filing a support request.
- Prometheus integration enables alerting on provider availability, engine reachability, and disk thresholds — failure modes that would otherwise go undetected until they affect users.
- Workspace and monitor continuity checks catch core product-path failures before they become visible only as vague UI breakage.
- LLM provider health checks surface misconfiguration at the provider level rather than mid-research-pipeline when the user is waiting for results.
- Actionable messages in the UI give non-technical users concrete next steps rather than opaque status codes.

### Negative

- Health checks add load on downstream services. Database pings, investigation-engine probes, SearXNG test queries, and LLM provider API calls consume real resources. The design mitigates this with short timeouts, no auto-refresh in the UI, and lazy Prometheus metric computation — but the load is not zero.
- The diagnostics endpoint must be carefully scoped. Returning infrastructure topology (hostnames, ports, internal addresses) to authenticated non-admin users requires review. The default implementation returns only service name, status, latency, and a pre-written message — no raw connection details.
- Prometheus metrics add an operational dependency if external monitoring is configured. A missing `/metrics` endpoint will alert on the monitoring side, not the application side.
- Each new subsystem added to the architecture (future ADRs) must ship with a corresponding health check implementation. This is a convention that must be enforced in code review, not a technical guarantee.

### Risks

- Health check false positives during service restarts could alarm users. An investigation-engine restart or temporary storage outage will briefly cause the diagnostics panel to show red. Prometheus alerting rules should use evaluation windows (e.g., `for: 2m`) to avoid paging on transient failures. The UI diagnostics panel should note the timestamp of the last check so users can interpret the result in context.
- The LLM provider "key valid" check consumes API quota and incurs minor cost. On providers that charge per token, even a minimal check call has a cost. The check should use the cheapest available model and minimal token count. Frequency must be bounded — the UI does not auto-refresh, but the endpoint could be called in a loop by a misconfigured client.
- Actionable messages are written at development time against the current deployment topology. If the deployment changes (e.g., TypeDB moves to a different port), the messages may become incorrect. Messages should reference configuration variables rather than hardcoded values where possible.
