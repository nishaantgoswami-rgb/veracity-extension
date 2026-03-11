# Application Architect Review: Knowledge Graph System Design

**Reviewer:** Application Architect
**Date:** 2026-03-11
**Scope:** Application-layer review of ADR-0008, veracity-schema.tql, veracity-functions.tql, cdc-pipeline.md, extraction-pipeline.md, and query-router.md
**Status:** Draft — For team discussion

---

## Executive Summary

The design is architecturally ambitious and largely coherent. The schema-first approach, the clean evidence/research graph separation, the provenance model via hyper-relations, and the CDC pipeline design all show serious thought. The query router degradation model is well-specified. The extraction pipeline is the most complete document in the set — implementation-depth detail with clear error taxonomy.

However, there are significant gaps that will cause production pain if not addressed before implementation. The most critical are:

1. The user-id multi-tenancy strategy in TypeDB is enforcement-by-convention, not enforcement-by-schema. One missing filter leaks data across users.
2. The `waitForSync` primitive is referenced but not designed — it is the mechanism that prevents the most harmful user-facing race condition.
3. There are no write API contracts. The design is read-heavy in its API surface; what happens when the user acts directly on the graph (add theory, annotate, link evidence) is underspecified.
4. The Research Graph has no CDC path back to the client. The user creates a theory, the LLM updates it, and the client has no notification mechanism.
5. TypeDB schema migrations have no runbook. The ADR names it as a risk but there is no mitigation.

---

## Findings

---

### FINDING 01

**Category:** Design Flaw
**Severity:** Critical

**Finding:** Multi-tenancy is enforcement-by-convention, not enforcement-by-constraint.

Every entity and relation in the TypeDB schema carries a `user-id` attribute. Every query function takes `$uid` as a parameter. This is entirely correct — the design documents state it explicitly. But TypeDB enforces nothing at the schema level to prevent a query from omitting the `user-id` filter. An accidental `match $e isa evidence-entity, has entity-id $id;` without the `has user-id $uid` constraint returns entities across all users. The same bug in `entity-link`, `claim`, and `source-document` (which is _not_ a subtype of `evidence-entity` and has its own ownership chain) would silently cross tenant boundaries.

The inference functions are parameterized on `$uid` and consistently apply it. The TypeQL query templates in the query router (Sections 4.1–4.10) also include `user-id` filters. But none of this is checked at compile time. The contract exists only in documentation and code review.

**Impact:** A single omitted `has user-id` clause in any Category B or C query exposes one user's evidence graph to another. Because the schema allows polymorphic queries that match abstract supertypes, a missing filter on `evidence-entity` would return all persons, organizations, events, and concepts across all users in the database. In a multi-tenant SaaS context, this is a data breach, not just a bug.

**Recommendation:** Three-layer defense:

1. **Schema level (partial):** TypeDB 3.x does not support row-level security natively. Acknowledge this in the ADR explicitly rather than implying it is enforced.

2. **Service layer (mandatory):** All TypeDB query functions that touch user data must go through a single verified query-building path that enforces `user-id` injection. Specifically: the `typedb_queries.rs` module must not accept raw TypeQL strings from callers. Every query must be constructed through typed builder functions that take `user_id: &str` as a required argument and inject it into the query template unconditionally. No raw query pass-through.

3. **Integration test (mandatory):** Write a test for every query pattern that: (a) creates data for user A, (b) issues the same query authenticated as user B, (c) asserts the result is empty. This test suite must run in CI. It is the regression guard that catches the missing-filter bug.

The `source-document` entity deserves special attention here. It owns `user-id` directly and is NOT a subtype of `evidence-entity`, meaning the polymorphic query pattern (`$e isa evidence-entity`) will never match it. Source document queries have their own filter path and must be audited separately.

---

### FINDING 02

**Category:** Gap
**Severity:** Critical

**Finding:** The `waitForSync` primitive is referenced but never designed.

The CDC pipeline document (Section 8) names `waitForSync(batchId)` as the mechanism that allows Phase 4 (structural analysis) to wait for Phase 3 (extraction writes) to be reflected in TypeDB before querying. The query router consistency model (Section 7) references CDC lag but provides no mechanism for a caller to know when a specific write is reflected. The extraction pipeline (Section 10.2) marks `typedb_sync_status = 'synced'` on `raw_content` records — but this is a status flag, not a notification primitive.

The practical consequence: a user submits a document for research. Phase 3 completes. The UI shows extraction is done. The user immediately requests inference analysis. Phase 4 queries TypeDB and returns empty or stale results because the CDC batch hasn't fired yet. The user sees no entities in their graph even though extraction succeeded. This is the most common and most damaging user-facing manifestation of eventual consistency.

**Impact:** The user experience at the most critical moment — "I just added evidence, show me what the graph says" — is broken by default. There is no defined path to make it work. The `partial_graph: true` flag is a symptom indicator, not a solution.

**Recommendation:** Design `waitForSync` fully before implementation:

1. **Mechanism:** After an extraction batch, the CDC pipeline writes a sync checkpoint to Redis with the batch ID and a monotonic sequence number. The `waitForSync(batchId, timeout_ms)` endpoint blocks until the CDC consumer has ACK'd all events for that batch ID, then returns. If timeout elapses first, it returns with a `partial: true` flag.

2. **API surface:** The extraction pipeline's Phase 3 completion response must include a `sync_token` that the client can pass to a `GET /api/graph/sync-status/{sync_token}` polling endpoint (or subscribe to via SSE). This gives the frontend an explicit signal for when to refresh the graph view.

3. **Non-blocking alternative:** The frontend shows the extraction-complete state immediately with a "Knowledge graph is updating..." indicator. The SSE channel (which must be designed — see Finding 07) pushes a graph-ready event when the sync checkpoint is passed. The user gets immediate feedback without polling.

The current design acknowledges the consistency window but provides no production-ready solution for user-visible symptoms at the moment when consistency matters most.

---

### FINDING 03

**Category:** Gap
**Severity:** High

**Finding:** Write API contracts for the Research Graph are absent.

The query router covers read patterns exhaustively — 4.1 through 4.11 are all reads. The CDC pipeline covers the extraction-driven write path (PostgreSQL → TypeDB via pipeline). But there is a third write path that is neither documented nor designed: direct user actions on the Research Graph.

Specifically, these user actions are implied by the schema but have no API contract:

- Create a working theory
- Update theory text or status
- Link evidence to a theory (create `theory-evidence-link` with a `qualification`)
- Add or remove workspace evidence references (`workspace-evidence-ref`)
- Create annotations (`user-annotation`) on any graph node
- Create theory-theory relationships (`theory-relationship`)
- Manually trigger evidence lifecycle transitions (negation, retraction)

These are not extraction outputs — they are user-initiated mutations that must go directly to TypeDB (or through PostgreSQL with CDC). The current design writes all research graph objects through the LLM interaction path (the `interaction-produced` relation connects LLM interactions to theories and reasoning steps), but users must also be able to create and modify these objects directly.

**Impact:** The frontend has no defined write API for the core research workflow. The entire investigation experience — building theories, annotating evidence, qualifying links — cannot be implemented because the API contracts don't exist. This is not a theoretical gap; it is a blocking gap for frontend development.

**Recommendation:** Add Section 6 to the query router document: "Write Paths." For each Research Graph write operation, specify:

- The PostgreSQL write (for operational record-keeping and audit)
- The TypeDB write (direct or CDC-mediated)
- The cache invalidation triggered
- The client notification (see Finding 07)

Decide and document whether Research Graph user writes go directly to TypeDB (with PostgreSQL as an audit log) or go through PostgreSQL with CDC sync. Both are defensible; the current design is ambiguous. Given that the extraction pipeline uses PostgreSQL as the authoritative write path, consistency argues for doing the same with user Research Graph writes — but this must be decided, not left open.

---

### FINDING 04

**Category:** Gap
**Severity:** High

**Finding:** No real-time notification path for graph state changes.

The query router documents caching TTLs (2 minutes for working theories, 1 minute for inference results). The consistency model section describes `partial_graph: true` as a response envelope field. But there is no design for pushing graph updates to connected clients.

The following events have no notification path to the frontend:
- CDC sync complete for a user's evidence (graph is ready to query)
- Evidence lifecycle state changed (evidence negated — affects active theories)
- Inference result available (background job completed)
- Another session by the same user modified the Research Graph

The closest mechanism mentioned is the inference background job pattern (query router, Section 8: "Client polls `/api/graph/inference/{job_id}` or subscribes via SSE") — but SSE is mentioned only as an option for inference results, not designed as a general notification channel.

**Impact:** Users working in active research sessions will have stale graph state with no mechanism for refresh except manual polling or time-based cache expiry. For the inference job pattern (which returns 202 immediately), there is no complete design for how the client receives the result. "Subscribes via SSE" is not a specification.

**Recommendation:** Design a graph event notification channel before the frontend is built. Options:

1. **SSE (simplest):** A `GET /api/events` SSE stream that the frontend subscribes to on workspace load. The server pushes events: `graph_sync_complete`, `inference_ready`, `evidence_lifecycle_changed`, `theory_updated`. The CDC consumer and the write handlers emit these events via Redis pub/sub; the SSE handlers consume Redis and push to the client. This is the recommended approach for the current architecture (no WebSocket dependency, works through Caddy proxy, compatible with Svelte reactive stores).

2. **WebSocket:** Richer but heavier. Adds bidirectional complexity not needed for this use case. Defer unless SSE proves insufficient.

The `auth.ts` store and the Svelte components (based on git status) are already being built. Wiring a notification channel into the existing store structure is significantly easier now than retrofitting it after the rest of the frontend is complete.

---

### FINDING 05

**Category:** Design Flaw
**Severity:** High

**Finding:** The `detect_abandoned_subquestions` function has a logical scope error.

In `veracity-functions.tql` (lines 605–618), `detect_abandoned_subquestions` checks whether a sub-question has associated theories by matching `working-theory` against `workspace-id`. The problem: it matches ANY theory in the workspace that has ANY theory-evidence-link, not theories specifically linked to the sub-question. A sub-question that has no theories is reported as active if the workspace has any other theories with evidence, even if those theories are unrelated to the sub-question.

```tql
# Problematic fragment from detect_abandoned_subquestions:
not {
    $q has workspace-id $wid;
    $t isa working-theory, has workspace-id $wid;
    (theory: $t) isa theory-evidence-link;   # ← any theory in workspace, not $q's theories
};
```

This produces false negatives: sub-questions that are genuinely abandoned will not be detected once any other theory in the workspace acquires evidence. The function becomes useless in any workspace with active theories.

**Impact:** The "stale branches" detection feature silently fails to detect abandoned lines of inquiry in any workspace that has seen any research activity. This is exactly the scenario where the feature would be most valuable — active investigations with many parallel threads.

**Recommendation:** The correct logic requires checking whether the sub-question itself anchors any theory that has evidence. This requires either a `step-anchored-by` path through to theories, or a direct question-to-theory relationship that the current schema does not have. Two options:

1. Add a `question-theory-link` relation to the schema connecting `research-question` to `working-theory` (the theory was formed in response to that question). Then the `detect_abandoned_subquestions` function can check for the sub-question's own theories.

2. Redefine "abandoned" purely in terms of reasoning steps: a sub-question is abandoned if it has no `step-anchored-by` relations at all (the existing check is already there). Drop the theory check entirely. This is simpler and arguably more correct — a sub-question with steps but no theories is not abandoned, it is in progress.

Option 2 requires no schema change. Fix the function before launch.

---

### FINDING 06

**Category:** Design Flaw
**Severity:** High

**Finding:** The `question_has_evidence` function is structurally incorrect.

In `veracity-functions.tql` (lines 520–525), `question_has_evidence` checks whether a question's workspace has any active theory with supporting evidence. It does NOT check whether any theory specifically relates to that question:

```tql
fun question_has_evidence($q: research-question) -> bool:
    match
        $q has workspace-id $wid;
        $t isa working-theory, has workspace-id $wid, has theory-status "active";
        (theory: $t) isa theory-evidence-link, has qualification "supports";
    return check;
```

This means every question in a workspace is marked as "has evidence" the moment any single theory in that workspace acquires supporting evidence — even theories formed in response to completely different questions. The `detect_unanswered_questions` function built on top of this will report zero unanswered questions as soon as the workspace has any evidenced theory.

**Impact:** The "theory completeness" feature — one of the core intelligence features in ADR-0008 §5 — is broken by default. Users cannot rely on it to identify which of their research questions remain unanswered. This directly undermines the "coverage gaps" research process pattern.

**Recommendation:** Same root cause as Finding 05. There is no direct link between a research question and the theories formed to answer it. The schema needs a `question-theory-link` relation, or alternatively `working-theory` needs to own `question-id` (the question it was formed to answer). Without a question-to-theory navigation path, all theory-completeness and unanswered-question inference functions will produce incorrect results.

This is a schema change and must be addressed before the functions are deployed.

---

### FINDING 07

**Category:** Gap
**Severity:** High

**Finding:** TypeDB schema migration strategy is acknowledged as a risk but has no mitigation.

ADR-0008 explicitly lists "TypeDB schema changes require careful migration planning" as a negative consequence, and "TypeDB schema changes require careful migration planning" as a risk. Neither the ADR nor any of the five design documents provides a migration strategy.

TypeDB 3.x schema changes operate on a live database. Adding new types (non-breaking) can often be applied via `define` against an existing database. Modifying existing types — changing role cardinality, adding required attributes, removing roles — requires TypeDB to validate consistency against existing data. Removing a role that has data assigned will fail. The TypeDB migration tooling is significantly less mature than PostgreSQL's `pg_migrate` or similar.

The schema in `veracity-schema.tql` has explicit gaps that will require future additions:
- The `question-theory-link` relation needed by Findings 05 and 06
- Additional entity subtypes as the LLM extraction vocabulary grows
- Additional lifecycle states if the current five states prove insufficient
- Any attribute additions to existing entity types

**Impact:** First schema migration in production will be improvised. TypeDB's migration failure modes (partial schema apply, data inconsistency) are not documented. There is no rollback procedure. The team does not yet know whether TypeDB schema changes can be applied with zero downtime.

**Recommendation:**

1. Write a migration runbook before the first deployment. At minimum: how to apply a non-breaking schema addition, how to apply a breaking change, how to roll back a failed migration, what happens to in-flight queries during schema application.

2. Establish the convention that schema changes are always additive first. Add new types, add new relations, deprecate (not remove) old ones. Remove only after all dependents are migrated.

3. Test schema migrations in a staging TypeDB instance with production-volume data before applying to production.

4. Add the missing `question-theory-link` relation to the schema now (Findings 05 and 06 require it), before the schema is deployed with data. It is a zero-cost fix while the database is empty.

---

### FINDING 08

**Category:** Gap
**Severity:** High

**Finding:** The CDC pipeline has no design for Research Graph writes (only Evidence Graph).

The CDC pipeline document maps five PostgreSQL tables to TypeDB: `articles`, `extracted_entities`, `claims`, `entity_links`, `workspaces`, and `evidence_lifecycle_events`. All of these are Evidence Graph objects.

The Research Graph — `research-question`, `working-theory`, `reasoning-step`, `user-annotation`, `llm-interaction`, and all their associated relations — has no CDC path. The design describes LLM interactions producing theories and reasoning steps (via `interaction-produced`), but these objects must also arrive in TypeDB somehow.

**Impact:** If Research Graph writes go directly to TypeDB (bypassing CDC), the PostgreSQL operational record is incomplete — there is no authoritative source of truth for the Research Graph state. Disaster recovery from TypeDB failure would lose all working theories and reasoning chains. If they go through PostgreSQL with CDC, that path is not designed. Either way, the pipeline is incomplete.

**Recommendation:** Make an explicit architectural decision: does the Research Graph use CDC or direct-write?

The argument for CDC: consistency with the Evidence Graph, PostgreSQL as the single source of truth, backfill on TypeDB recovery.
The argument for direct-write: lower latency (theories and reasoning steps need to be visible immediately, not after a CDC batch cycle), simpler implementation for user-interactive operations.

A reasonable middle ground: Research Graph objects are written directly to TypeDB (with a 2-5s latency budget that is acceptable for interactive operations) AND mirrored to PostgreSQL as a JSON audit log. The PostgreSQL copy is used for disaster recovery replay, not as the primary store. This avoids CDC lag on user-visible research operations while maintaining recoverability.

Whichever path is chosen, it must be documented in the CDC pipeline design and in the query router write paths section.

---

### FINDING 09

**Category:** Risk
**Severity:** High

**Finding:** The `is_bridge` function is computationally unbounded and will not terminate within the query router's 5-second inference timeout on non-trivial graphs.

The bridge detection function in `veracity-functions.tql` (lines 237–243) computes, for each entity, whether any pair of its neighbors are not connected to each other. This requires iterating all pairs of neighbors and for each pair checking the full neighbor set of one of them. The complexity is O(d^3) where d is the entity's degree. For entities with degree 50 (common in a populated evidence graph — a major organization, a high-profile person), this is 125,000 neighbor-pair checks per entity. For the full user graph, this is executed for every entity.

TypeDB's native reasoning engine does not automatically optimize this to polynomial complexity. The `tabled` recursion that TypeDB uses for cycle detection in `citation_chain` is not applicable to path existence checks between non-adjacent nodes.

The query router (Section 8) gives inference queries a 15-second timeout. Bridge detection on a graph with hundreds of entities and high-degree nodes will exceed this timeout routinely.

**Impact:** The "Network Bottleneck" detection feature, one of the entity patterns in ADR-0008, is effectively unusable at any meaningful graph size. Users who have done substantial research (many entities and relationships) will consistently receive timeout errors for this inference category.

**Recommendation:** Two approaches, not mutually exclusive:

1. **Pre-compute at write time:** When entity-links are created or deleted via CDC, recompute bridge scores for affected entities and store results in PostgreSQL (`entity_bridge_scores` table: `entity_id`, `bridge_pair_count`, `computed_at`). The query router serves this from PostgreSQL directly — no TypeDB inference at query time.

2. **Scope the function:** Change `is_bridge` to operate on a specific subgraph (e.g., a single workspace's evidence graph) rather than the full user graph. Pass `workspace_id` as a parameter and limit the match to entities referenced in that workspace. This reduces the graph size substantially.

The pre-compute approach is more reliable for production. The inference functions file should be annotated with performance complexity estimates for functions that are O(n^2) or worse.

---

### FINDING 10

**Category:** Risk
**Severity:** High

**Finding:** Concurrent entity resolution across workspaces creates a race condition window for duplicate entities.

The extraction pipeline describes cross-document entity resolution (Section 3.2) as a batch process that queries TypeDB for existing entities and applies resolution logic. If two pipeline runs (for two different articles about the same real-world entity) execute concurrently — which is likely in a system with multiple parallel extraction workers — both runs may query TypeDB for "Goldman Sachs" at the same moment, both find no matching entity (because neither has committed yet), and both create new entity nodes. The result is two distinct TypeDB entity nodes for the same real-world entity, defeating the entire resolution mechanism.

The current design has no locking or coordination mechanism for this scenario. The idempotency guards in the CDC pipeline protect against duplicate inserts of the same record, but they do not protect against two separate extraction runs independently creating semantically identical but structurally distinct entity nodes.

**Impact:** The evidence graph will accumulate duplicate entity nodes over time, especially for high-frequency entities (major corporations, political figures, prominent locations). This silently degrades all inference results — the `detect_potential_duplicates` function will find them, but by then the damage is done: citations, claims, and entity-links will be distributed across the duplicate nodes, making citation analysis, corroboration counts, and theory evidence aggregation incorrect.

**Recommendation:**

1. **Serialize entity resolution per user:** Entity resolution for a given `user_id` should be processed sequentially, not in parallel. Use a distributed lock (Redis `SET NX` with TTL) scoped to `user_id` for the entity resolution phase. This prevents concurrent runs for the same user from racing.

2. **Post-merge detection:** Schedule a periodic reconciliation job that runs `detect_potential_duplicates` and `detect_name_alias_overlap` and prompts users to confirm or reject identified duplicates. The `entity_resolution_log` provides the audit trail for merge decisions.

3. **TypeDB-level constraint:** The `@key` constraint on `entity-id` prevents duplicate rows for the same UUID, but two entities can have the same `name` without constraint. Evaluate whether TypeDB uniqueness constraints on (`name`, `user-id`, entity subtype) are feasible. If TypeDB 3.x supports composite uniqueness constraints, use them.

---

### FINDING 11

**Category:** Gap
**Severity:** Medium

**Finding:** Pagination is absent from the query router design.

The TypeQL query templates in sections 4.1–4.11 of the query router contain no `LIMIT` or `OFFSET` clauses, and no cursor-based pagination. The PostgreSQL queries (5.2, 5.6) include `LIMIT $3 OFFSET $4`, demonstrating that the design authors know pagination is needed — but TypeDB query patterns have no equivalent.

Consider: a user's evidence graph with 500 entities and 2,000 entity-links. `Get direct relationships for an entity` (query 4.2) returns all relationships for a high-degree entity in a single response. `Get all evidence referenced in a workspace` (query 4.3) returns all referenced evidence — unbounded.

**Impact:** API responses for any moderately populated graph will be unbounded in size. The frontend will receive payloads too large to render. The `typedb_timeout_ms` of 5 seconds will be regularly exceeded on simple read queries. Mobile clients (which the ADR explicitly mentions as a target) will time out on 3G connections.

**Recommendation:** Design pagination for all list-returning TypeDB queries before implementation:

1. **Cursor-based pagination:** TypeDB 3.x supports `LIMIT` and `OFFSET`. Use offset-based pagination for simple ordered fetches. For inference results, cursor-based pagination (keyed on the result's `@key` attribute) is more reliable.

2. **Default limits:** Every list query must have a default maximum result count (suggested: 50 for entity lists, 20 for theory lists, 100 for reasoning steps). The API contract must document the default and maximum.

3. **Worst-case bounds:** For inference functions like `detect_potential_duplicates` and `contradictory_claim_candidates`, add an explicit count query first. If the count exceeds a threshold (e.g., 1,000), return the count with a "too many results to display — narrow your scope" response instead of attempting to stream all results.

---

### FINDING 12

**Category:** Risk
**Severity:** Medium

**Finding:** The CDC pipeline's `claim-about` resolution via pending queue has an unbounded wait with no user-visible status.

The CDC pipeline (Section 3, "Cross-batch ordering") describes a pending resolution queue for `claim-about` relations: when a claim's subject entity hasn't been synced yet, the `claim-about` relation is deferred. The queue has a 1-hour maximum wait before DLQ promotion.

The problem: from the user's perspective, claims exist in the graph (they can see them in the source document view) but they are structurally disconnected from the entity nodes they concern. The inference functions `detect_orphan_claims` and `detect_unsourced_claims` will find these deferred claims and report them as structural gaps — but they are not structural gaps, they are sync artifacts. The user would investigate a false structural problem.

**Impact:** During the CDC catchup window (which the design acknowledges can be minutes to an hour under load), users will see spurious orphan claim detections and incorrect structural analysis results. This directly contradicts the product philosophy of showing accurate structural observations.

**Recommendation:**

1. **Discriminate by cause:** Add a `sync_status` attribute to `claim` in TypeDB (or use a lifecycle state value) that distinguishes `active` (fully resolved) from `pending_entity_resolution` (waiting for entity sync). Inference functions should filter out `pending_entity_resolution` claims. This requires a schema addition but prevents false-positive structural analysis.

2. **Prioritize ordering:** The CDC pipeline should prioritize entity syncs over claim syncs from the same batch — process all `extracted_entities` events in a batch before processing `claims`. This reduces the resolution gap window to near-zero for single-batch scenarios (the common case).

3. **Surface to user:** The workspace detail response envelope should include a `pending_resolutions_count` field showing how many graph artifacts are awaiting entity resolution. This tells the user that the graph is not yet fully connected without presenting false structural gaps as real observations.

---

### FINDING 13

**Category:** Gap
**Severity:** Medium

**Finding:** The extraction pipeline has a hard dependency on a Python NLP stack that is not reflected in the Rust-native architecture.

Layer 1 extraction specifies spaCy with the `en_core_web_trf` transformer model as the NER implementation. SpaCy is Python. The rest of the stack — Rust API crate, Rust CDC sync, Tokio async runtime — is Rust. The extraction pipeline design mentions `rust-bert` as an alternative but does not make a decision.

The system section on Rust crates (`crates/core/src/sync/`) describes the CDC pipeline in Rust. There is no mention of a Python service, a language bridge (`PyO3`), or a microservice boundary between the Rust extraction orchestration and the Python NLP execution. Yet Layer 1 cannot run in the Rust process without one of these.

**Impact:** The deployment model is undefined for the extraction pipeline. Either there is an implicit Python microservice that nobody has designed, or the team plans to use `rust-bert` and nobody has confirmed it can replicate spaCy transformer NER quality at the required confidence levels. The document says "or equivalent Rust-native NLP via rust-bert" as if this is a trivial substitution — it is not. Transformer NER performance between models varies significantly, and `rust-bert` requires a separate ONNX or PyTorch model loading step.

**Recommendation:**

1. Make a definitive decision on the NER implementation technology and document it. Python spaCy via microservice, Python spaCy via `PyO3` FFI, or `rust-bert` — pick one. Each has different deployment complexity, latency profile, and CI/CD requirements.

2. If Python spaCy via microservice: define the service contract (API endpoint, request/response schema, authentication). Add it to the Docker Compose manifest.

3. If `rust-bert`: document the model file sourcing (HuggingFace Hub, pre-downloaded, version-pinned), GPU/CPU requirements, and inference latency benchmarks for the document volumes you expect.

The current vagueness will cause a contentious implementation decision mid-sprint.

---

### FINDING 14

**Category:** Gap
**Severity:** Medium

**Finding:** The `source-document` entity type is not an `evidence-entity` subtype, but the `workspace-evidence-ref` relation accepts it as `referenced-evidence`. This role ambiguity will cause runtime failures.

The schema defines:
```
entity source-document,
    plays workspace-evidence-ref:referenced-evidence,
    ...
```

But the `workspace_entity_degrees` function in `veracity-functions.tql` fetches workspace entities with:
```tql
(workspace: $ws, referenced-evidence: $e) isa workspace-evidence-ref;
$e isa evidence-entity;
```

This match will silently exclude `source-document` entries in workspace references — it is typed as `evidence-entity` in the match, and `source-document` does not inherit from `evidence-entity`. The workspace degree calculation will be systematically wrong for any workspace that references source documents directly.

The same issue appears in query router template 4.3 (`Get all evidence referenced in a workspace`):
```tql
$ref isa workspace-evidence-ref (workspace: $w, referenced-evidence: $ev);
$ev isa $ev-type;
```
This fetches all `$ev-type` in the `referenced-evidence` role. This one works because it doesn't constrain type — but the downstream processing assumes all results conform to the `evidence-entity` attribute structure (specifically `entity-id`), while `source-document` uses `document-id` as its key. The merge logic in `combined.rs` would fail on a `source-document` result trying to extract `entity-id`.

**Impact:** Workspace evidence views will silently omit or error on source documents that users have directly pinned to a workspace. This is a silent data presentation bug, not a crash — users would not see the documents they explicitly added to their investigation.

**Recommendation:** Resolve the type ambiguity with one of two options:

1. Make `source-document` a subtype of a common abstract base that `evidence-entity` also subtypes. Call this `evidence-node` or similar. Both `source-document` and `evidence-entity` extend it. All workspace and theory linking relations use `evidence-node` roles. This is the cleanest model but requires a schema refactoring.

2. Define a union ID attribute approach: add a `node-id` attribute to both `source-document` and the `evidence-entity` base. Functions that mix the two types use `node-id` as the cross-type key. The API layer normalizes before returning.

Option 1 is architecturally cleaner and should be done now before data exists. Option 2 is a workaround that creates ongoing confusion.

---

### FINDING 15

**Category:** Gap
**Severity:** Medium

**Finding:** The query router `classify()` function is a static match and will silently misroute novel query types.

The `classify()` function in `query-router.md` (Section 3) is a `match req { ... }` that covers an explicit set of `QueryRequest` variants. This design assumes the `QueryRequest` enum is closed and every member is listed. In Rust, a `match` on an enum is exhaustive — the compiler enforces all variants are handled. However, the document describes the enum as having these variants and notes that "route handlers that need knowledge graph data call `state.query_router.*`."

As new API endpoints are added (and they will be — the write paths from Finding 03, the inference job endpoints, the monitor alert endpoints), new `QueryRequest` variants will be needed. The risk is not the routing logic itself (Rust's exhaustive match will catch missing variants at compile time), but the classification decision for new variants. Every new variant is an implicit security boundary — getting the route wrong means a query that should be scoped to TypeDB might touch PostgreSQL without user-id filtering, or a query that should be user-scoped might hit an inference function without the scope.

**Impact:** Not a current bug, but a systematic future risk. Every new endpoint requires a conscious, documented classification decision. Without a checklist, classification decisions will be ad hoc and inconsistent.

**Recommendation:** Add a classification decision record to the query router document: a table that maps every `QueryRequest` variant to its category (A/B/C/D) with a one-line rationale. When a new variant is added, a corresponding table entry with rationale is required. Make this part of the PR template for new API endpoints.

---

### FINDING 16

**Category:** Recommendation
**Severity:** Medium

**Finding:** Confidence scores on TypeDB entities create a maintenance burden and a correctness problem.

The extraction pipeline (Section 7.3) computes an `effective_confidence` for `entity-link` nodes using the independent evidence combination formula. This effective confidence is stored on the `entity-link` entity in TypeDB. The CDC pipeline updates `lifecycle-state` attributes when evidence is negated. But the effective confidence is computed from multiple provenance records and must be recomputed whenever a provenance record is added or removed.

The design has no mechanism to trigger confidence recomputation when a new `provenance` hyper-relation is added to an existing `entity-link`. The CDC pipeline (Section 7 mapping) stores confidence on the provenance relation, not on the entity-link itself. But the extraction pipeline (Section 7.3) says the effective confidence goes on the entity-link. These two documents contradict each other on where the aggregate confidence lives.

**Impact:** Either confidence on entity-links will be stale (computed at first-write, never updated as new corroborating evidence arrives) or there is undocumented logic that recomputes it. Both are bugs.

**Recommendation:** Resolve the contradiction. The cleaner design is to not store aggregate confidence on TypeDB entity-link nodes — instead, compute it at query time from the provenance records. TypeDB's native aggregation can return the count and individual confidence values; the application layer applies the independence formula. This eliminates the stale-computation problem entirely, at the cost of slightly more computation per query. For the corroboration-related inference functions this is already how they work — `corroboration_independence($claim)` counts at query time.

If storing pre-computed confidence is a performance requirement, document the recomputation trigger and implement it in the CDC pipeline as a post-insert step when new provenance is added.

---

### FINDING 17

**Category:** Recommendation
**Severity:** Low

**Finding:** The `detect_single_point_of_origin` function as written detects shared citations between pairs of source documents, not single-origin echo chambers.

The function (veracity-functions.tql, lines 105–113) returns claims where two documents that both source the claim both cite the same origin. This is structurally correct for detecting the two-document case. But the ADR-0008 description is about multiple documents (many) all tracing to a single origin — the "broad agreement that is structurally a single source echoed" pattern. With only two documents, the pattern is not yet "broad agreement."

Furthermore, the function returns `{ $claim, $origin }` — the claim and the origin. It does not return the citing documents ($doc1, $doc2), which are needed by the UI to show the user which articles are amplifying the single source.

**Impact:** The inference result is under-informative. The UI cannot show "5 articles all cite the same Reuters report" — it can only show "this claim's sources all cite this origin." The citing document count is not returned. Additionally, the two-document threshold will produce noise on ordinary citation patterns (any two articles that independently cite the same primary source will be flagged, which is common and not necessarily anomalous).

**Recommendation:** Parameterize the minimum citing-document threshold (similar to how `detect_shadowed_entities` takes `$min_mentions`). Add the citing documents to the return tuple. Change the function signature to:

```tql
fun detect_single_point_of_origin($uid: string, $min_citing: integer) -> { claim, source-document, integer }
```

Where the integer is the count of documents citing that origin for that claim. The application layer decides what "many" means and sets `$min_citing` accordingly (suggest default: 3).

---

### FINDING 18

**Category:** Recommendation
**Severity:** Low

**Finding:** LISTEN/NOTIFY is the CDC trigger mechanism but there is no design for the connection loss scenario.

The CDC pipeline (Section 1) recommends PostgreSQL LISTEN/NOTIFY as the primary trigger. This is appropriate for the write volume. However, LISTEN/NOTIFY subscriptions are connection-scoped: if the `cdc_listener.rs` connection to PostgreSQL is interrupted (network glitch, PostgreSQL restart, connection pool reclaim), all pending notifications are silently lost. The document describes a polling backfill scanner for disaster recovery but does not address this more common failure mode.

If the LISTEN connection drops and reconnects, any NOTIFY events emitted during the gap are gone. The extraction pipeline may have written 50 entities during a 30-second connection loss, and the CDC pipeline will never know.

**Impact:** Silent data loss in TypeDB during connection interruptions. The graph diverges from PostgreSQL without any alert or detection mechanism.

**Recommendation:** The LISTEN/NOTIFY mechanism needs a gap-detection complement:

1. On reconnection after a connection loss, the CDC listener should trigger an incremental backfill scan for events since `last_successfully_synced_event_timestamp`. This is already in the design as "polling backfill" but is framed as an operator-triggered disaster recovery tool. It should be an automatic post-reconnection procedure.

2. Add a heartbeat NOTIFY (every 30 seconds) from the extraction service to confirm the connection is alive. If no heartbeat is received for > 60 seconds, treat the connection as lost and initiate reconnection + gap scan.

This is an operational correctness issue rather than a design flaw, but it needs to be in the runbook before production.

---

## What Is Well-Designed

This review focused on gaps and risks by design instruction, so it is worth explicitly noting what is architecturally sound:

**Schema design:** The TypeDB schema is well-thought-out. Using hyper-relations (`provenance`) to model "where was this relationship found" is the right tool and TypeDB's genuine differentiator. The evidence lifecycle as first-class relations (not status flags) is correct and enables the historical query patterns the product needs. The clean separation between Evidence Graph (shared) and Research Graph (per-workspace) is right.

**Inference function categories:** The nine categories of structural inference in the functions file map well to the ADR's stated patterns. The explicit marking of `[APP]` functions that need application-layer completion is helpful. The distinction between `detect_*`, `count_*`, `is_*`, and `*_detail` naming is consistent.

**CDC reliability design:** Section 5 (Error Handling) and Section 6 (Backpressure) in the CDC pipeline are genuinely production-ready designs. The error taxonomy, retry strategy, DLQ with reprocess endpoint, and backpressure signals are correct and sufficiently detailed. The 1-hour dependency timeout with DLQ promotion is a good safety bound.

**Graceful degradation in the query router:** The `partial_graph: true` pattern, the `typedb_available` AtomicBool, the per-database timeout policy, and the operator killswitch (`QUERY_ROUTER_PG_ONLY`) are all correct production patterns. TypeDB failing silently to PG-only is the right behavior.

**Extraction pipeline completeness:** The extraction pipeline is the most implementation-ready document in the set. Confidence scoring, entity resolution algorithm, provenance granularity to character offset, injection scanning architecture, and partial success states are all specified at implementation depth. The "deterministic before LLM" principle is architecturally sound and reduces hallucination surface effectively.

**ID bridge design:** Using PostgreSQL-generated UUIDs as the shared key between PG and TypeDB (workspace-id, document-id, entity-id, etc.) is simple, correct, and avoids a lookup table. The zero-translation join pattern in the application layer is elegant.

---

## Priority Order for Remediation

| Priority | Finding | Action Required |
|---|---|---|
| P0 | 01 — Multi-tenancy enforcement | Add user-id mandatory query builder + integration test suite |
| P0 | 05 — `detect_abandoned_subquestions` logic error | Fix function before schema deployment |
| P0 | 06 — `question_has_evidence` logic error | Fix function + add `question-theory-link` to schema |
| P0 | 14 — `source-document` / `evidence-entity` type ambiguity | Resolve before first data is written |
| P1 | 02 — `waitForSync` not designed | Design and implement before frontend graph views |
| P1 | 03 — Write API contracts absent | Document write paths for Research Graph |
| P1 | 07 — Schema migration runbook absent | Write before first deployment |
| P1 | 08 — Research Graph has no CDC path | Make architectural decision and document |
| P1 | 09 — `is_bridge` performance | Add complexity annotation; implement pre-compute approach |
| P1 | 10 — Entity resolution race condition | Add user-scoped distributed lock |
| P2 | 04 — No real-time notification path | Design SSE channel before frontend is complete |
| P2 | 11 — Pagination absent from TypeDB queries | Add before any frontend list views |
| P2 | 12 — `claim-about` pending queue user-visible impact | Add `pending_entity_resolution` state |
| P2 | 13 — NLP stack technology decision | Decide Python vs Rust-native before sprint |
| P3 | 15 — Classification checklist | Add to PR template |
| P3 | 16 — Confidence score contradiction | Resolve CDC/extraction pipeline contradiction |
| P3 | 17 — Single-point-of-origin threshold | Parameterize before feature ships |
| P3 | 18 — LISTEN/NOTIFY gap detection | Add to operational runbook |
