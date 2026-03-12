# QA Report: Veracity-mol-rctx.4
## Block 4d — Redis Cache & Combined Query Orchestration

**Branch:** `kg/Veracity-mol-rctx.4`
**Reviewer:** Claude Sonnet QA Pass
**Date:** 2026-03-12
**Verdict:** NEEDS_CHANGES

---

## Build Status

`cargo check -p veracity-api` — **PASS** (warnings only, no errors)

---

## Acceptance Criteria Checklist

| Criterion | Status | Notes |
|---|---|---|
| `RedisCache` uses `tokio::time::timeout` (200ms read, 500ms write) | ✅ PASS | All ops wrapped correctly |
| Cache timeout does NOT cause request failure | ✅ PASS | All timeouts return `Ok(())` or `None` |
| Combined queries use `tokio::join!` for parallel PG + TypeDB | ✅ PASS | All 5 functions |
| PG failure in combined query returns 500 | ✅ PASS | `map_err` propagates fatal |
| TypeDB failure returns PG data with `partial_graph: true` | ✅ PASS | Graceful degradation in all 5 |
| CDC lag threshold rules applied correctly | ✅ PASS | `apply_cdc_threshold()` correct |
| Cache key patterns match documented table | ⚠️ PARTIAL | See issue #2 below |
| `QueryRouter::new()` spawns background TypeDB health check | ✅ PASS | 30s loop, updates `AtomicBool` |
| All PG query functions use `sqlx::query_as!` or `sqlx::query!` | ⚠️ NOTE | Uses non-macro `query_as()` — documented, intentional |
| No `unwrap()` or `expect()` in production paths | ✅ PASS | Hot paths clean; see note |
| Doc comments on all public types and functions | ✅ PASS | |
| `cargo check -p veracity-api` passes | ✅ PASS | |

---

## Issues Found

### FIXED by QA Pass

**F1 — `query_ms` always 0 for `UserEntityGraph` (mod.rs:428)**
`dispatch_combined` received `_start: Instant` but a new `start = Instant::now()` was created *after* the TypeDB query completed, making `query_ms` always ~0ms. Fixed by removing the shadowing `let start = Instant::now()` and using the passed-in parameter.

**F2 — Unused import warning in pg_queries.rs (line 8)**
`use super::QueryRouterError;` was imported but never referenced. Removed.

---

### NEEDS_CHANGES (must be resolved before merge)

**NC1 — Stub TypeDB implementations in 2 of 5 combined functions**

`get_monitor_alerts` (combined.rs:423-429):
```rust
// Returns dummy JSON — NOT a real TypeDB query
Ok::<_, QueryRouterError>(serde_json::json!({ "note": "lifecycle events pending" }))
```

`get_llm_interaction_provenance` (combined.rs:518-523):
```rust
// Returns dummy JSON — NOT a real TypeDB query
Ok::<_, QueryRouterError>(serde_json::json!({ "interaction_id": interaction_id }))
```

Both stubs always return `GraphData::Full(...)` with placeholder data — no real TypeDB query is executed. The spec requires:
- `get_monitor_alerts`: "TypeDB half: Lifecycle state changes for monitored entities"
- `get_llm_interaction_provenance`: "TypeDB half: Produced artifact graph"

**Root cause:** No `typedb_queries` functions exist for these use cases. The existing `fetch_evidence_lifecycle(entity_id)` takes a single entity and cannot be called in a `tokio::join!` before knowing the monitor entity IDs from PG.

**Resolution options:**
1. Add `typedb_queries::fetch_user_lifecycle_events(user_id)` — a user-scoped bulk lifecycle query, callable without PG results. Combined result can correlate with monitors.
2. Accept sequential pattern for these two (PG → TypeDB) and adjust the implementation accordingly.
3. Leave stubs with explicit `GraphData::Partial` (not `Full`) and a clear note — acceptable if filed as a follow-up issue with a concrete TypeDB query spec.

---

### MINOR (non-blocking, but should be noted)

**M1 — Cache key deviation for `get_source_document_view`**
Spec table documents `qr:article:{article_id}` (1800s TTL) for article content. Implementation caches the combined source-document response under `qr:src-doc:{document_id}:{user_id}` with `cache_ttl_evidence_s` (300s default). This is not necessarily wrong (different scope — combined vs raw content), but the undocumented key pattern won't be invalidated by the write-through rules in the spec's invalidation table.

**M2 — `sqlx::query_as!` macro not used**
Spec acceptance criterion says `sqlx::query_as!` or `sqlx::query!` (macro forms). Implementation uses runtime `sqlx::query_as()`. The comment explains this avoids needing a live DB at compile-time. This is a pragmatic and documented deviation — acceptable for a service without a CI database, but does lose compile-time SQL validation.

**M3 — Semantic TTL mismatch for `get_workspace_detail`**
`combined.rs:178` uses `router.config.cache_ttl_theories_s` for the `qr:ws-detail` cache entry. This coincidentally matches the spec (both 120s default), but semantically should use a dedicated `cache_ttl_ws_detail_s` or at least `cache_ttl_ws_meta_s`. No functional impact with current defaults.

**M4 — `unwrap_or_default()` swallowing serialization errors**
`combined.rs:250,344`: `serde_json::to_value(citations).unwrap_or_default()` silently returns `null` on serialization failure. In the TypeDB graceful-degradation path this is acceptable, but a `tracing::warn!` on error would improve observability.

---

## Security Review

| Check | Status |
|---|---|
| Multi-tenancy: all TypeDB queries go through `QueryBuilder::for_user_result()` | ✅ |
| `ScopedQuery::new()` visibility | ✅ (in veracity-typedb crate) |
| PG queries all filter by `user_id` | ✅ |
| Article content cache key has no `user_id` (`qr:article:{id}`) | ✅ intentional — articles are shared, access controlled by subscription gate |
| No hardcoded credentials or connection strings | ✅ |
| No SQL injection vectors (all parameterized) | ✅ |

---

## Architecture Notes

The `RedisCache` struct diverges from the spec's `deadpool_redis::Pool` design: it uses `redis::aio::MultiplexedConnection` directly. This is a coherent implementation choice — the multiplexed connection provides the same concurrent access pattern. The `Cargo.toml` correctly lists `redis` (not `deadpool-redis`) as the dependency.

The `QueryRouter::new()` signature takes `redis::Client` instead of `Arc<deadpool_redis::Pool>`. Callers must adjust accordingly.

The `dispatch()` function is fully implemented (not a `todo!()` stub as the spec example showed). The degraded-mode logic correctly checks both `config.degraded_mode_pg_only` and the live `typedb_available` AtomicBool.

---

## Verdict

**NEEDS_CHANGES** — NC1 must be resolved. The two stub TypeDB implementations produce placeholder data that will be served to clients as real graph data, which is worse than returning `partial_graph: true` with `GraphData::Unavailable`. Either implement real queries or explicitly mark these as unavailable with a filed follow-up issue.

All other issues are minor and non-blocking.
