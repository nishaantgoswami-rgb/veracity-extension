# Consolidated Architecture Review — Findings

Reviewed by: Application Architect, Database Architect, Knowledge Graph Specialist, SRE, DevOps Engineer

## Severity Legend
- **P0** — Must fix before schema deployment / blocks all downstream work
- **P1** — Must fix before production / significant design flaw
- **P2** — Should fix / operational risk
- **P3** — Improvement / nice to have

---

## P0 — Schema & Data Model Fixes

### S-01: Missing `question-theory-link` relation
**Found by**: Application Architect, Database Architect
**Problem**: No schema-level connection between a research question and the theories formed to answer it. `question_has_evidence` and `detect_abandoned_subquestions` check workspace-wide, producing incorrect results in any active workspace.
**Impact**: Two core inference functions are broken by design. Theory completeness feature unusable.
**Fix**: Add `theory-addresses-question` relation. Fix both functions to use it.

### S-02: `entity-link` is a property-graph pattern in a type-theoretic schema
**Found by**: Knowledge Graph Specialist
**Problem**: `entity-link` with a string `link-type` attribute ("affiliated-with", "funded-by", etc.) throws away TypeDB's strongest advantage — typed relations with enforced role constraints. Query planner can't optimize on string attributes. No schema enforcement that "funded-by" has a funder and fundee.
**Impact**: Degrades to a property graph. Inference functions can't query by specific relationship types without string comparison.
**Fix**: Define typed subrelations (e.g., `affiliation`, `funding`, `participation`, `location-link`) as subtypes of `entity-link`. Keep `entity-link` as abstract base. The `extracted-entity` catch-all pattern already exists for entities — apply the same to relations with an `extracted-link` catch-all.

### S-03: `source-document` excluded from evidence hierarchy
**Found by**: Application Architect, Database Architect, Knowledge Graph Specialist
**Problem**: `source-document` is NOT a subtype of `evidence-entity`, but it IS evidence. Functions typed to `evidence-entity` (like `negation_impacted_theories`, `full_theory_impact`) silently exclude documents. Documents can't be directly linked as theory evidence. `entity-id` vs `document-id` inconsistency causes runtime failures in the query router.
**Impact**: Documents are second-class citizens in the graph. Retracted documents don't trigger cascading theory reassessment.
**Fix**: Either (a) make `source-document` a subtype of `evidence-entity` and unify on `entity-id`, or (b) create a common abstract type (e.g., `evidential @abstract`) that both `evidence-entity` and `source-document` extend. Option (a) is simpler.

### S-04: No point-in-time graph querying
**Found by**: Knowledge Graph Specialist
**Problem**: `lifecycle-state` is a mutable attribute tracking current state only. Historical states are captured in transition relations, but there's no mechanism to reconstruct "what did we believe about Entity X at time T?" The graph only knows the present.
**Impact**: Monitor feature (entity-level change detection over time) cannot work. Retroactive investigation ("what was known before the retraction?") is impossible.
**Fix**: Add `valid-from` / `valid-to` datetime attributes on lifecycle-state-bearing entities, or add state-snapshot entities that record each state with timestamps. Transition relations already capture when changes happened — need a query function that traverses them to reconstruct historical state.

### S-05: Multi-tenancy enforced by convention, not constraint
**Found by**: Application Architect, Database Architect, Knowledge Graph Specialist
**Problem**: TypeDB has no row-level security. One missing `has user-id` clause in any query exposes all users' data. Many relation types (e.g., `document-mentions`, `claim-about`, `citation`, `provenance`, lifecycle transitions) don't own `user-id` at all — they're only reachable through entity traversal.
**Impact**: Data leakage between users. Single bug = full exposure. No defense in depth.
**Fix**: (a) Add `user-id` to ALL relation types, not just entities. (b) Mandatory typed query builder in the application layer that injects `user-id` unconditionally. (c) Integration test suite that proves user isolation for every query pattern. (d) Consider TypeDB database-per-user for hard isolation at scale.

### S-06: Multi-hop provenance not expressible
**Found by**: Knowledge Graph Specialist
**Problem**: The `provenance` hyper-relation has two roles: `evidenced-claim` and `source`. This models "Link X was found in Document Y." But the extraction pipeline describes three-level attribution chains: "Document A attributed to 'the DOJ' resolved to Document B citing primary Source C." The schema can't express this chain.
**Impact**: Deep provenance chains (common in investigative journalism) are flattened to one level, losing the full attribution path.
**Fix**: Either (a) allow `provenance` relations to themselves play `provenance:evidenced-claim` (recursive hyper-relations), or (b) add a `provenance-chain` relation that links provenance instances sequentially, or (c) add an `attributed-to` role in the provenance relation for intermediate attributions.

---

## P0 — Function Fixes

### F-01: `question_has_evidence` and `detect_abandoned_subquestions` logic errors
**Found by**: Application Architect, Database Architect
**Problem**: Both check workspace-wide instead of question-specific. Any theory with evidence in a workspace marks ALL questions in that workspace as answered.
**Impact**: Theory completeness feature is broken.
**Fix**: Requires S-01 (add `theory-addresses-question` relation) first, then rewrite both functions.

### F-02: `detect_shared_evidence` has two bugs
**Found by**: Knowledge Graph Specialist
**Problem**: (a) Only checks `primary-theory`/`secondary-theory` direction, missing the reverse — half of all symmetric `mutually_exclusive` relationships are invisible. (b) Type-filters to `evidence-entity`, excluding `claim` and `entity-link` evidence.
**Impact**: Shared evidence detection misses half the cases.
**Fix**: Add `or` branch for reversed roles. Create parallel functions for claim and entity-link evidence types, or restructure the type hierarchy to enable polymorphic queries.

### F-03: O(K³) and O(N²) functions will not complete at scale
**Found by**: Application Architect, Database Architect, Knowledge Graph Specialist
**Functions affected**:
- `is_bridge` / `bridge_pair_count`: O(K³) per entity — 100 neighbors = ~100M operations
- `detect_potential_duplicates`: O(N²) — 10K entities = 100M pairs
- `detect_attribute_conflict_candidates`: O(N²) same problem
- `divergent_framing_candidates`: O(entities × events × documents) — worse than N²
**Impact**: Will timeout, block TypeDB, or OOM. Blocks all concurrent users.
**Fix**: (a) Move `is_bridge` entirely to application layer (use proper Tarjan's algorithm on a subgraph export). (b) Add `limit` clauses to candidate-generating functions. (c) For duplicates, use application-layer fuzzy matching with indexed lookups, not exhaustive cross-product. (d) `divergent_framing_candidates` should take specific entity + event parameters, not scan globally.

---

## P1 — Design Document Updates

### D-01: `waitForSync` referenced but never designed
**Found by**: Application Architect
**Problem**: The mechanism that prevents the most visible UX problem ("I just added evidence, where is it in the graph?") is named in the CDC pipeline doc but has no specification.
**Fix**: Design a concrete mechanism: Redis sync checkpoint per batch, CDC worker publishes completion events, frontend subscribes via SSE for real-time notification when sync is complete.

### D-02: No DELETE propagation in CDC
**Found by**: Database Architect
**Problem**: CDC pipeline documents INSERT exhaustively but never mentions DELETE. Deleted PG rows leave orphaned TypeDB entities.
**Impact**: Corrupts inference results (orphaned entities appear in queries). GDPR right-to-erasure legal gap for account deletion.
**Fix**: Add DELETE event handling to CDC pipeline. Design soft-delete (mark as deleted) vs hard-delete (remove from TypeDB) strategy. Add account deletion procedure that purges all TypeDB data for a user-id.

### D-03: Research Graph write path unresolved
**Found by**: Application Architect
**Problem**: Theories, reasoning steps, and annotations are defined in the TypeDB schema but there's no CDC path for them. The CDC pipeline only handles evidence (extracted from documents). Where does the Research Graph write authoritatively?
**Impact**: Can't implement the investigation workflow.
**Fix**: Research Graph is user-generated (not extracted from documents), so it should write directly to TypeDB via the API layer — NOT through CDC. This is a different write path from evidence. Design the Research Graph write API separately.

### D-04: No backup/recovery strategy
**Found by**: Database Architect, SRE, DevOps
**Problem**: No coordinated backup across PG + TypeDB + Redis. No restore procedures. PG has PITR but TypeDB only has full snapshots — no coordination mechanism.
**Fix**: Design backup strategy: PG `pg_dump`/PITR + TypeDB export + Redis RDB/AOF. Define backup frequency, retention policy, and coordinated restore procedure. Test recovery regularly.

### D-05: Zero-downtime deployment gap
**Found by**: SRE
**Problem**: LISTEN/NOTIFY events are lost during API server restart. Every deployment creates a CDC sync gap.
**Fix**: Replace LISTEN/NOTIFY with persistent queue (Redis Streams already in the stack — use it as the primary trigger, not LISTEN/NOTIFY). Or: run multiple API instances with staggered restarts.

### D-06: No PG↔TypeDB consistency reconciliation
**Found by**: SRE
**Problem**: Silent transformer bugs (wrong data inserted without errors) are undetectable. No mechanism to verify PG and TypeDB are in sync.
**Fix**: Design a reconciliation tool: periodic count comparison per entity type, hash comparison of entity-ids, full reconciliation mode that diffs and repairs. Run as a scheduled job.

### D-07: Redis persistence not configured
**Found by**: SRE
**Problem**: Redis crash loses all unprocessed CDC events. TypeDB silently diverges from PG.
**Fix**: Enable AOF persistence with `appendfsync everysec`. Add Redis to backup strategy.

### D-08: No TypeDB schema migration strategy
**Found by**: Application Architect, Database Architect, SRE, DevOps (all four)
**Problem**: TypeDB schema changes (new entity types, new attributes, new relations) require `define` extensions. Breaking changes (removing types, changing cardinality) require `redefine` or database recreation. No tooling, no versioning, no CI integration.
**Fix**: Build a schema migration tool: numbered migration files, apply in order, track applied migrations in PG, validate in CI. Model after Flyway/Alembic patterns.

### D-09: No document version tracking
**Found by**: Knowledge Graph Specialist
**Problem**: `content-hash` exists on `source-document` but there's no version history. The "retroactive change" pattern from ADR-0008 is unimplemented.
**Fix**: Add a `document-version` entity that tracks content-hash changes over time, linked to `source-document` via a `version-history` relation with timestamps.

---

## P2 — Operational Improvements

### O-01: `lifecycle-state` atomicity
**Found by**: Database Architect
**Fix**: Add `@card(1..1)` on lifecycle-state for entities that must always have a state. Or default to "active" on creation.

### O-02: CDC backfill scanner should be Phase A, not Phase E
**Found by**: SRE
**Fix**: Move backfill/replay capability to Phase A of CDC implementation. It's the recovery mechanism — needed before anything else.

### O-03: TypeDB session pool separation
**Found by**: SRE
**Fix**: Separate read pool (inference queries) from write pool (CDC inserts) to prevent inference queries from starving CDC writes.

### O-04: DLQ stored in Redis (same durability risk as stream)
**Found by**: SRE
**Fix**: Use PostgreSQL table for DLQ, not Redis. DLQ entries must survive Redis crashes.

### O-05: No real-time notification path for frontend
**Found by**: Application Architect
**Fix**: Add SSE/WebSocket endpoint for graph update notifications. Connect to CDC completion events.

---

## P3 — Infrastructure (when building)

- Add TypeDB + Redis to docker-compose.yml
- Add CDC worker as a Docker service
- Document resource requirements (4-8 GB RAM minimum)
- Update stale deploy scripts (reference deleted `veracity-server`)
- Pin SearXNG image version
- Add network segmentation to Docker Compose
- Build CI pipeline with integration tests

---

## Strengths Acknowledged (across all reviews)

- Hyper-relation provenance design is correct and powerful
- Dual-graph architecture (Evidence + Research) is well-reasoned
- Lifecycle transitions as first-class relations (not status flags) is excellent
- Correct use of TypeDB 3.x `or{}` branching and tabled recursion
- `extracted-entity` catch-all pattern is pragmatic
- Workspace-evidence-ref (Option C) is the right scoping model
- No-credibility-judgment principle is consistently maintained
- CDC design (LISTEN/NOTIFY + Redis Streams + topological sort) is sound in structure
- Extraction pipeline's two-layer architecture (deterministic grounding → LLM) prevents hallucination
