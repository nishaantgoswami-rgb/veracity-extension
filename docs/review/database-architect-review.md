# Database Architecture Review: Veracity Polyglot Persistence
**Reviewer:** Senior Database Architect
**Date:** 2026-03-11
**Scope:** PostgreSQL + TypeDB 3.x design — ADR-0008, veracity-schema.tql, veracity-functions.tql, CDC pipeline design, query router design
**Verdict:** Promising design with several critical and high-severity gaps that must be addressed before production deployment.

---

## Summary Scorecard

| Area | Rating | Notes |
|---|---|---|
| TypeDB Schema Design | B+ | Solid foundation; specific cardinality and structural gaps |
| TypeDB Function Correctness | B | Logic is mostly sound; four significant correctness problems |
| Polyglot Consistency | C+ | Acknowledged but specific failure modes under-addressed |
| Query Performance | C | Several functions will be catastrophically slow at scale |
| Data Integrity | C | Cross-database orphan risk not fully resolved |
| Schema Migration Strategy | D | Essentially absent — one sentence in the ADR consequences |
| Backup and Recovery | D | Not addressed anywhere across all five documents |
| Connection Management | B- | TypeDB session model misunderstood in one critical place |
| Data Volume Projections | C | No concrete numbers; "load test" is not a plan |

---

## Findings

---

### Finding 01

**Category:** Design Flaw
**Severity:** Critical
**Area:** TypeDB Schema — Missing `@key` Cardinality Enforcement on Multi-Valued Attributes

**Finding:**
The `alias` attribute on `evidence-entity` is declared `owns alias @card(0..)`, which is correct for multi-valued ownership. However, `alias` is defined as a plain `attribute alias value string` with no uniqueness constraint. In TypeDB 3.x, `@key` can only be applied to single-valued attributes. The schema uses `@key` only on ID attributes (`entity-id`, `document-id`, etc.), which is correct.

The problem is the opposite: several attributes that should be single-valued per entity are not constrained. Specifically, `lifecycle-state`, `name`, `theory-status`, and `theory-text` are all owned with default cardinality (`@card(0..1)` is the TypeDB 3.x default for non-`@card`-annotated ownership). However, the CDC pipeline's lifecycle update pattern explicitly deletes the old `lifecycle-state` and inserts a new one (the negation transition example in the CDC doc). This pattern is correct, but it is fragile: if the delete step fails midway, an entity ends up with two `lifecycle-state` values. TypeDB does not prevent this because `@card(0..1)` means "zero or one", and having zero is valid transiently — but there is no atomic replace in a single operation.

**Impact:**
A failed lifecycle transition (TypeDB write partially applied, connection drops mid-transaction) can leave an entity with no `lifecycle-state` at all, or — if the delete succeeds but the insert is retried — with a `lifecycle-state` that does not match the PostgreSQL authoritative record. Inference functions like `detect_single_source_theories` filter by `has theory-status "active"`, so a theory stuck with no `theory-status` silently disappears from all analysis.

**Recommendation:**
1. Make lifecycle state transitions atomic by using a single TypeDB update transaction that uses `match ... delete ... insert` in one atomic block, not two separate transactions. The CDC pipeline's current example splits this across separate TypeQL statements — merge them.
2. Add explicit `@card(1..1)` to `lifecycle-state` on entities that must always have it: `evidence-entity`, `source-document`, `claim`, and `entity-link`. This forces TypeDB to enforce the invariant at the schema level, making partial writes fail loudly rather than silently corrupting data.
3. Apply `@card(1..1)` similarly to `name` on `evidence-entity` (an entity without a name is useless for graph analysis) and `theory-status` on `working-theory`.

---

### Finding 02

**Category:** Critical Performance Risk
**Severity:** Critical
**Area:** TypeDB Functions — `is_bridge` and `bridge_pair_count` Are O(N²) Cartesian Products

**Finding:**
The `is_bridge` function and `bridge_pair_count` function both enumerate all pairs of neighbors of a given entity:

```typeql
fun is_bridge($e: evidence-entity) -> bool:
    match
        let $a in neighbors($e);
        let $b in neighbors($e);
        $a != $b;
        not { let $n in neighbors($a); $n == $b; };
    return check;
```

`neighbors($e)` returns all entities reachable via `entity-link` in either direction. For a high-degree node with K neighbors, this generates K² rows before the `not` filter, and then for each pair it calls `neighbors($a)` — another traversal. This is O(K² × K) = O(K³) in the worst case.

For a well-connected entity in an investigative graph — a politician, a large corporation, a widely-cited event — K could easily be 50-500. At K=100, this is 1,000,000 evaluations × another 100 each = 100 million operations in a single TypeDB function call. TypeDB's query planner does not rewrite these into efficient graph algorithms.

`bridge_pair_count` makes this worse: it runs the same O(K³) logic and asks for `count`, which means TypeDB must enumerate the full result set before returning a single integer.

Both functions are called in the context of `workspace_entity_degrees` indirectly, and would need to run for every entity in a workspace for a coverage gap analysis — multiplying the cost by the number of entities in the workspace.

**Impact:**
Any request that calls `is_bridge` or `bridge_pair_count` on a high-degree node will either time out (15s inference timeout) or degrade TypeDB for all concurrent users by holding a long read transaction. At 10K users with moderately active graphs, these functions will make the TypeDB inference tier effectively unusable.

**Recommendation:**
1. Do not implement bridge detection inside TypeDB. True bridge / articulation point detection requires a DFS-based algorithm (Tarjan's or Hopcroft-Tarjan). This is an application-layer concern, not a graph query. Have TypeDB return the adjacency list (`neighbors` per entity), then run bridge detection in Rust in the application layer.
2. If TypeDB-based approximation is required, limit `is_bridge` to entities where `entity_degree($e) <= 10` and document this threshold explicitly. Flag high-degree entities as "bridge analysis requires application-layer computation."
3. Cap `bridge_pair_count` with an explicit `limit` clause. A count > some threshold (e.g., 20) is sufficient to establish bridgeness — exact counts are not needed.

---

### Finding 03

**Category:** Critical Performance Risk
**Severity:** Critical
**Area:** TypeDB Functions — `detect_potential_duplicates` and `detect_attribute_conflict_candidates` Are Unguarded Cross Products

**Finding:**
`detect_potential_duplicates` generates all pairs of entities sharing the same name, for a given user:

```typeql
fun detect_potential_duplicates($uid: string) -> { evidence-entity, evidence-entity, string }:
    match
        $e1 isa evidence-entity, has user-id $uid, has name $shared-name;
        $e2 isa evidence-entity, has user-id $uid, has name $shared-name;
        $e1 != $e2;
    return { $e1, $e2, $shared-name };
```

This is a self-join on the full entity table for a user. If a user has N entities, this scans N² pairs. For 10,000 entities (not unreasonable for an active research user with dozens of investigations), that is 100 million candidate pairs before filtering by `$e1 != $e2` and shared name.

`detect_attribute_conflict_candidates` has the same problem:
```typeql
$m1 isa document-mentions, links (mentioning-document: $doc1, mentioned: $e), has mention-context $ctx1;
$m2 isa document-mentions, links (mentioning-document: $doc2, mentioned: $e), has mention-context $ctx2;
$doc1 != $doc2;
$ctx1 != $ctx2;
```

For an entity mentioned in D documents, this generates D² pairs. A widely-covered entity (say a head of state mentioned in 500 documents) produces 250,000 pairs with full `mention-context` strings materialized for comparison.

`divergent_framing_candidates` multiplies the cardinality by two: it joins entities AND events to document-mentions, producing `|entities| × |events| × |docs|²` candidate rows.

**Impact:**
These functions will not complete within the 15-second inference timeout for any active user with a meaningful research corpus. They will not silently degrade — they will timeout and return errors, making duplicate detection, conflict detection, and framing analysis completely unavailable at scale.

**Recommendation:**
1. For `detect_potential_duplicates`: add a mandatory workspace scope parameter (`$wid`) to limit the entity set. A cross-workspace duplicate scan should be a background job, not an inline query.
2. For `detect_attribute_conflict_candidates`: return only the entity and document pair count, not all context strings. Let the application layer fetch individual contexts for the top-N pairs.
3. For `divergent_framing_candidates`: require a specific `$entity` parameter (not a full-user scan). The current signature scans all entities and events for a user simultaneously, which is a full cross-product of the user's entire graph.
4. All three functions should be marked as background-job-only (not suitable for synchronous inference queries) and dispatched via the existing job dispatch pattern described in the query router.

---

### Finding 04

**Category:** Design Flaw
**Severity:** Critical
**Area:** CDC Pipeline — No Deletion Propagation Strategy

**Finding:**
The CDC pipeline documents INSERT handling thoroughly (5 phases, topological sort, idempotency). It does not mention DELETE handling anywhere. PostgreSQL DELETE events on `articles`, `extracted_entities`, `claims`, or `entity_links` have no defined CDC propagation path to TypeDB.

The ADR states "Historical states are preserved. Prior states are never deleted." This is the evidence lifecycle philosophy — but it applies to *evidence lifecycle state changes* (negation, retraction, etc.), not to hard deletes at the database level. A user may delete their account. A workspace may be deleted. GDPR right-to-erasure requires actual data deletion. An operator may delete test data or fix a data corruption.

When a row is deleted in PostgreSQL and no corresponding TypeDB delete fires, TypeDB retains orphaned entities, claims, and entity-links that no longer have a PostgreSQL source of truth. These orphans participate in inference — they affect `detect_single_point_of_origin`, `detect_uncorroborated_entities`, `detect_orphan_claims`, etc. — producing structurally incorrect inference results based on data that no longer exists in the operational system.

**Impact:**
- User deletion without TypeDB purge violates GDPR/right-to-erasure (a legal risk, not just a data quality issue).
- Orphaned entities inflate corroboration counts, producing false confidence signals.
- Orphaned entity-links maintain graph connections that should no longer exist, corrupting bridge detection, network bottleneck analysis, and cascading negation blast radius.
- Account deletion + re-registration with the same email could result in new user data being associated with prior user's graph entities via the shared `user-id` scope.

**Recommendation:**
1. Define explicit delete propagation for each table. At minimum: soft delete (mark `lifecycle-state` as `deleted` in TypeDB) for evidence objects, hard delete (TypeQL `delete` statement) for workspace and user-scoped entities when the user account is removed.
2. Add `DELETE` event handling to the CDC pipeline's event taxonomy alongside INSERT and UPDATE.
3. Implement a GDPR purge flow: when a user account is deleted in PostgreSQL, enqueue a TypeDB purge job that deletes all TypeDB entities and relations with `user-id = <deleted_user_id>`. This must complete before acknowledging the deletion to the user.
4. Add `content_hash` comparison and stale data audit: periodically cross-check PostgreSQL record counts against TypeDB entity counts by user to detect orphan accumulation.

---

### Finding 05

**Category:** Gap
**Severity:** Critical
**Area:** Backup and Recovery — Completely Unaddressed

**Finding:**
None of the five documents — the ADR, schema, functions, CDC design, or query router design — contains any discussion of backup strategy, recovery procedures, or point-in-time recovery (PITR) for either database, let alone for the coordinated two-database case.

This is not a minor omission. The specific operational problems that arise from the polyglot setup are:

1. **Backup coordination**: PostgreSQL PITR (WAL archiving to S3) produces a point-in-time snapshot at timestamp T. TypeDB has its own backup mechanism (TypeDB Enterprise has scheduled backups; open-source TypeDB uses file-level snapshots). If PostgreSQL is restored to T, TypeDB must also be restored to T — otherwise TypeDB contains entities and relations that reference PostgreSQL rows that no longer exist (forward-time orphans), or TypeDB is missing entities that PostgreSQL already has.

2. **TypeDB open-source backup**: TypeDB open-source does not support PITR. It supports full database exports (`.typedb` format). This means any disaster recovery scenario that requires PITR on PostgreSQL also requires accepting that TypeDB can only be restored to the last full backup point — which may be hours or days prior to the PostgreSQL recovery point.

3. **Recovery divergence window**: After a PostgreSQL restore, the CDC pipeline will attempt to sync data from PostgreSQL to TypeDB. But if TypeDB was restored to an earlier point, it may have stale entities with correct IDs but outdated attributes. The CDC pipeline's idempotency guards (match-insert by key) will silently skip these, never updating the stale TypeDB state, because the key already exists.

4. **Consistency gap after recovery**: No backfill mechanism is triggered automatically after a recovery event. The polling backfill scanner described in the CDC design must be manually triggered, and its cursor would need to be reset to the PostgreSQL restore point — but there is no mechanism described for cross-database cursor coordination.

**Impact:**
A database restore event (hardware failure, data corruption, operator error) will leave the system in an undefined state where PostgreSQL and TypeDB are out of sync by an unknown amount. The knowledge graph will silently serve incorrect inference results. There is no documented procedure to detect or resolve this.

**Recommendation:**
1. Define a formal backup coordination protocol: PostgreSQL backup + TypeDB backup must be tagged with the same logical timestamp. Automate this via a backup orchestration script.
2. Accept the TypeDB PITR limitation explicitly in the ADR. Document the maximum recovery point objective (RPO): TypeDB RPO is bounded by backup frequency (e.g., every 4 hours → maximum 4 hours of TypeDB data loss after a restore, requiring a full CDC backfill to catch up).
3. After any restore event, require a mandatory backfill run: `backfill.rs` from the CDC design must be triggered with cursor reset to the restore timestamp. Automate this in the restore runbook.
4. Implement a reconciliation query (PostgreSQL count by user + table vs. TypeDB count by user + type) that runs post-restore and reports divergence before the system is declared healthy.
5. Test backup and restore as a first-class operational procedure before going to production — not after.

---

### Finding 06

**Category:** Design Flaw
**Severity:** High
**Area:** TypeDB Schema — `source-document` Is Not a Subtype of `evidence-entity`; Lifecycle Lifecycle Relations Are Incomplete

**Finding:**
The schema comment on `source-document` states: "NOT a subtype of evidence-entity — serves dual role as both evidence and container." However, `source-document` independently declares roles in `supersession` (`superseding-evidence`, `superseded-evidence`) but does NOT play the roles `negation:negating-evidence`, `negation:negated-evidence`, `retraction:retracted-evidence` (it plays `retraction:retracting-source` but not `retracted-evidence`), `fabrication-marker:fabricated-evidence`, or `recontextualization` roles.

This is asymmetric and incomplete. A source document can:
- Be superseded (correct — plays supersession roles)
- Be the retracting party in a retraction (correct — plays `retracting-source`)
- **Cannot** be negated
- **Cannot** be fabricated
- **Cannot** be recontextualized

But consider: a source document can be discovered to be fabricated (e.g., a forged government document). The schema cannot represent this. It can only represent a source document being superseded. The fabrication must be modeled as a lifecycle state change on the `lifecycle-state` attribute, but without a corresponding `fabrication-marker` relation, the graph loses the structural connection to the evidence proving the fabrication.

Additionally, `source-document` cannot play the `workspace-evidence-ref:referenced-evidence` role — wait, it can (it is declared). But `source-document` cannot play `theory-evidence-link:evidence` or `step-evidence-ref:cited-evidence` directly. The research graph can only link theories and reasoning steps to `evidence-entity` subtypes and `claim` and `entity-link` instances — not to source documents themselves.

This means a reasoning step cannot directly cite a source document as evidence. It must go through a claim. This is sometimes correct (the claim is the specific assertion, the document is the container) but it is an artificial constraint in cases where the source document itself is the evidence (e.g., "Theory X is supported by the existence of Document Y").

**Impact:**
- Fabricated source documents cannot be fully represented in the graph; fabrication status is reduced to a lifecycle attribute with no structural proof chain.
- Reasoning steps and theories cannot directly reference source documents as evidence — only entities, claims, and entity-links. This constrains what research reasoning can express.
- The inconsistency in role declarations means code that generically handles evidence lifecycle transitions must have special cases for `source-document` vs. `evidence-entity` subtypes.

**Recommendation:**
1. Make `source-document` play all lifecycle relation roles: `negation:negating-evidence`, `negation:negated-evidence`, `fabrication-marker:fabricated-evidence`, `fabrication-marker:marker-evidence`, and both `recontextualization` roles. The design comment "NOT a subtype" is fine — explicit role declarations achieve the same result.
2. Allow `source-document` to play `theory-evidence-link:evidence` and `step-evidence-ref:cited-evidence`. A document is a valid evidence object in a reasoning chain.
3. Alternatively, if the design intent is strict (documents are containers, not evidence), document this constraint explicitly and update the inference functions to explain why document-level fabrication is out of scope.

---

### Finding 07

**Category:** Design Flaw
**Severity:** High
**Area:** TypeDB Functions — `detect_circular_citation` Correctness and Termination

**Finding:**
The `detect_circular_citation` function uses `citation_chain` (a recursive function) and checks if a document is reachable from itself:

```typeql
fun detect_circular_citation($uid: string) -> { source-document }:
    match
        $doc isa source-document, has user-id $uid;
        let $reachable in citation_chain($doc);
        $reachable == $doc;
    return { $doc };
```

The `citation_chain` function uses set-based recursion (TypeDB tabling prevents infinite loops). However, the function as written has two correctness issues:

**Issue 1: `$reachable == $doc` compares TypeDB concept instances.** In TypeDB 3.x, the `==` operator on entity variables checks conceptual identity (same internal ID), not attribute equality. This should work correctly. However, `citation_chain` returns `{ $end }` where `$end` is the concept reached — so `$reachable == $doc` is comparing whether the traversal end equals the traversal start. This is correct logically, but TypeDB's tabling for recursive functions prevents `citation_chain($doc)` from returning `$doc` itself in the first iteration (tabling starts the result set empty). Verify this behavior explicitly with the TypeDB 3.8 documentation — if tabling excludes the start node from results, `$reachable == $doc` will never be true and the function will always return empty.

**Issue 2: User scoping is broken.** `citation_chain($start)` is not user-scoped. It follows citation links without checking `user-id`. If two users' documents happen to cite each other (which should not happen in a multi-tenant system but could via shared public sources), the recursive traversal crosses tenant boundaries. More practically: `citation_chain` traverses the entire citation graph accessible from `$start`, including documents belonging to other users. Only the outer `$doc` is user-filtered — the traversal itself is not. A circular citation detected by `detect_circular_citation` might be a cycle that exists only because it traverses another user's documents.

**Impact:**
- The circular citation detection function may silently return zero results for all actual cycles, making it appear the graph has no circular citations when it does.
- Inference results for circular citation cross tenant boundaries in multi-tenant deployments.

**Recommendation:**
1. Test `citation_chain` explicitly with a known cycle in a TypeDB 3.8 instance. Verify that `let $reachable in citation_chain($doc); $reachable == $doc` actually produces results. If tabling excludes the seed, rewrite as a non-recursive pattern using a `depth-bounded` chain check.
2. Add `user-id` scoping to `citation_chain`: add `$end has user-id $uid` to both the base case and recursive case, and thread `$uid` as a parameter.
3. Add an explicit comment documenting the tabling behavior relied upon for termination guarantee.

---

### Finding 08

**Category:** Design Flaw
**Severity:** High
**Area:** TypeDB Functions — `question_has_evidence` Has a Logic Error (Wrong Join)

**Finding:**
```typeql
fun question_has_evidence($q: research-question) -> bool:
    match
        $q has workspace-id $wid;
        $t isa working-theory, has workspace-id $wid, has theory-status "active";
        theory-evidence-link (theory: $t), has qualification "supports";
    return check;
```

This function is supposed to answer: "Does this specific research question have at least one theory with supporting evidence?" But it does not connect the theory to the question. It asks: "Does any active theory in the same workspace have any supporting evidence?" The `$q` parameter only contributes `$wid` — its identity is not used in the rest of the match.

Two consequences:
1. If workspace W has 10 questions and 1 theory with supporting evidence, ALL 10 questions will report `question_has_evidence = true` — even questions that have no theories at all, and even questions whose theories have only weakening or inconclusive evidence.
2. `detect_unanswered_questions` inverts this: it returns questions where `question_has_evidence == false`. With the bug above, only questions in workspaces with zero total active supporting evidence will be flagged as unanswered — which is almost never, once any research has been done in the workspace.

**Impact:**
`detect_unanswered_questions` will systematically under-report unanswered questions (returning near-zero results) once any workspace has any evidence. Theory completeness analysis becomes meaningless. The ADR's "theory completeness" pattern — which questions have evidence chains vs. which remain open — cannot function correctly.

**Recommendation:**
The function needs to join the question to its theories. The schema has `step-anchored-by` connecting steps to questions and theories, and `theory-evidence-link` connecting theories to evidence. However, there is no direct relation between a `research-question` and a `working-theory`. Both `research-question` and `working-theory` carry `workspace-id`, but a workspace can have multiple independent questions and theories.

The fix requires either:
1. Adding a `theory-addresses-question` relation to the schema that explicitly connects a `working-theory` to the `research-question` it was formulated to answer, then rewriting `question_has_evidence` to traverse `theory-addresses-question` → `theory-evidence-link`.
2. Or scoping theories to questions via the `step-anchored-by` relation: use reasoning steps as the connective tissue (a theory's reasoning chain is anchored to a question).

Without a schema change, the function cannot be correctly implemented. This is a schema design gap, not just a function bug.

---

### Finding 09

**Category:** Design Flaw
**Severity:** High
**Area:** TypeDB Schema — Multi-Tenancy Via `user-id` Attribute Is Not Enforced at the Schema Level

**Finding:**
The multi-tenancy strategy is `user-id` attribute on every entity and relation. This is the right approach for TypeDB (no row-level security equivalent). However:

1. `user-id` is declared as a plain string attribute with no uniqueness enforcement within an entity type. Any entity can have multiple `user-id` values (`@card(0..)` is the default for attribute ownership). An entity shared across users would have two `user-id` values — the schema permits this accidentally.

2. Certain relations do not carry `user-id`: `question-decomposition`, `reasoning-chain`, `step-anchored-by`, `annotation-on`, `interaction-produced`, `document-mentions`, `claim-source`, `claim-about`, and `citation`. These are reached via traversals from user-scoped entities. If a function fails to start from a user-scoped root, it can traverse into another user's subgraph via these unscoped relations.

3. The inference functions that take `$uid` as a parameter enforce user scoping at the outermost match variable (`$e isa evidence-entity, has user-id $uid`), but functions like `negation_impacted_theories` take an entity directly (`$negated: evidence-entity`) with no user scope check. If the caller passes an entity that belongs to user A while running in user B's session (e.g., due to a bug in the query router's entity ID validation), the function traverses user A's theory graph.

**Impact:**
- Data leakage between users if the application layer makes an entity ID resolution error.
- Accidental cross-user data inclusion in inference results.
- `user-id` multi-valuedness means an entity that somehow gets two `user-id` values appears in both users' queries.

**Recommendation:**
1. Add `@card(1..1)` to `user-id` ownership on all entity types that require exactly one owner: `evidence-entity` (abstract — inherited by all subtypes), `source-document`, `claim`, `workspace`, `research-question`, `working-theory`, `reasoning-step`, `user-annotation`, `llm-interaction`.
2. Add `@card(0..1)` (at most one) on relations that optionally carry `user-id` (`supersession`, `negation`, etc.).
3. Document which functions are safe to call with an unchecked entity parameter (none — always validate that the entity's `user-id` matches the authenticated user before passing it to a TypeDB function that doesn't scope internally).

---

### Finding 10

**Category:** Risk
**Severity:** High
**Area:** CDC Pipeline — LISTEN/NOTIFY Misses Events During Reconnect Window

**Finding:**
The CDC design selects LISTEN/NOTIFY as the primary trigger mechanism. PostgreSQL LISTEN/NOTIFY has a known operational characteristic: if the listening connection drops and reconnects, all NOTIFY events emitted during the disconnected window are permanently lost. NOTIFY is not transactional from the listener's perspective — it fires and forgets.

The design acknowledges this by routing notifications through Redis Streams for durability. But the gap is between NOTIFY firing and the listener receiving it: if the CDC listener's PostgreSQL connection is down (network hiccup, PostgreSQL restart, listener crash), events emitted during that window are not delivered. The Redis Streams buffer only helps if the event reaches it first.

The design notes a "polling-based backfill scanner" as a fallback but describes it as an "operational recovery" tool, not an automatic gap-fill mechanism. There is no described mechanism that automatically detects a NOTIFY gap (e.g., by comparing event sequence numbers) and triggers backfill.

**Impact:**
Any connection interruption — even a 10-second one — silently drops CDC events. Extracted entities, claims, and entity-links written to PostgreSQL during the window never reach TypeDB. The knowledge graph has gaps that the system does not detect. Inference results are incomplete with no indication to the user.

**Recommendation:**
1. Add a watermark table in PostgreSQL: each NOTIFY emits with a monotonically increasing sequence number. After reconnect, the CDC listener queries for the maximum sequence it last saw and requests a backfill scan for the gap range.
2. Alternatively, promote the polling backfill scanner to a regular (low-frequency, e.g., every 5 minutes) background process rather than a manual tool — not for normal operation but to catch any missed events within the previous window.
3. Add a `cdc_sync_cursors` comparison: the CDC design mentions this table. Use it to verify that `max(created_at)` in PostgreSQL source tables is no more than `lag_threshold` ahead of the last synced cursor. Alert if it is.

---

### Finding 11

**Category:** Gap
**Severity:** High
**Area:** Schema Migration — No Strategy Defined

**Finding:**
The ADR consequences section contains one sentence: "TypeDB schema changes require careful migration planning." No migration strategy, tooling, procedure, or constraint analysis is provided in any of the five documents.

TypeDB 3.x schema changes have the following operational constraints that are not trivial:

1. **Adding new entity subtypes**: TypeDB allows adding new subtypes to an existing abstract type. Existing data is not affected. Safe, but requires CDC updates to produce the new subtype from PostgreSQL rows.

2. **Adding new attributes**: Adding `owns new-attr` to an entity type is additive and safe. However, if the attribute is added with `@card(1..1)` (required), existing entities have zero values for it — they fail to match queries that require the attribute. TypeDB will not block reads but will produce empty results for those entities.

3. **Adding new relation types**: Safe — new relations can be inserted without affecting existing data.

4. **Renaming types or attributes**: TypeDB 3.x does not support in-place rename. Rename requires: add new type with new name, backfill all data from old type to new type (read all, insert new, delete old), update all functions and queries, drop old type. During this window, queries using old names fail.

5. **Changing cardinality constraints**: Tightening cardinality (from `@card(0..)` to `@card(1..1)`) on a type that already has zero-valued instances will fail the constraint check and block the schema update until all instances are corrected.

6. **TypeDB does not support transactional schema migrations**: A schema `define` statement that partially succeeds leaves the database in an inconsistent state.

**Impact:**
Without a migration strategy, the first time the schema needs to change (adding a new entity subtype for a new extraction type, adding a `resolution-date` attribute to events, changing a cardinality constraint), the team will attempt it without a procedure and risk data loss or extended downtime.

**Recommendation:**
1. Write a `SCHEMA-MIGRATION.md` that covers the five scenarios above with step-by-step procedures.
2. Establish a schema versioning convention: embed a `schema-version` attribute on a `schema-metadata` entity (a singleton) or track versions in PostgreSQL's migration table alongside CDC cursor state.
3. For any migration involving backfill, write a migration script that can be run against a TypeDB backup first, validated, then run in production with a maintenance window.
4. Define the maintenance window policy: TypeDB schema changes that require a `define` block must pause the CDC consumer to prevent writes during the migration.

---

### Finding 12

**Category:** Risk
**Severity:** High
**Area:** Query Router — TypeDB Session Model Misrepresented

**Finding:**
The query router design states:

> "TypeDB data sessions are opened per-request for read queries. Sessions are not shared across concurrent requests (TypeDB's session model differs from PG connection semantics). The TypeDB Rust driver handles session recycling internally."

This is partially incorrect and the misunderstanding leads to a problematic pooling configuration:

```toml
[typedb]
max_sessions = 10
```

In TypeDB 3.x, a **session** is a long-lived connection to a database (analogous to a PostgreSQL connection). A **transaction** is a shorter-lived read or write context opened within a session. Sessions are expensive to create (involve a round-trip to establish). Transactions are cheap to open within a session.

Opening a new session per-request — as the design implies — means creating a new session for every HTTP request that touches TypeDB. At 100 requests/second, that is 100 session creations per second, each involving TypeDB's session establishment overhead. TypeDB's session limits are per-database, and `max_sessions = 10` would severely throttle concurrent requests, not because of connection pool exhaustion but because of the overhead of per-request session creation.

The correct pattern is to maintain a pool of 10 sessions and open **transactions** within them per-request. The TypeDB Rust driver (`typedb-driver`) provides a `Session` type that should be pooled. Transactions (`Transaction`) are opened from the session, used for the query, and closed — not the session itself.

**Impact:**
If sessions are opened per-request (rather than transactions), the effective concurrency for TypeDB queries is much lower than expected, and session establishment latency adds to every request's response time. Under load, TypeDB's session limit becomes a bottleneck that looks like a capacity problem but is actually a usage pattern problem.

**Recommendation:**
1. Correct the query router design: maintain a pool of N sessions (connections to TypeDB), open transactions within each session for individual queries, close transactions after the query.
2. Implement a session health check — TypeDB sessions can become stale after network interruptions. The pool manager should test sessions before returning them.
3. For write transactions (CDC consumer), use a dedicated session separate from the read query session pool to avoid long-running writes blocking reads.

---

### Finding 13

**Category:** Design Flaw
**Severity:** High
**Area:** TypeDB Functions — `detect_stale_evidence` Conflates Entity Creation with Last Corroboration

**Finding:**
```typeql
fun detect_stale_evidence($uid: string, $cutoff: datetime) -> { evidence-entity }:
    match
        $e isa evidence-entity, has user-id $uid, has created-at $created;
        $created < $cutoff;
        not {
            document-mentions (mentioned: $e), has extracted-at $recent;
            $recent >= $cutoff;
        };
    return { $e };
```

The first condition (`$created < $cutoff`) checks when the entity was created in the system, not when it was last active or corroborated. An entity created 180 days ago but actively cited in a document 2 days ago will still pass the first filter (`$created < $cutoff` for a 90-day cutoff). The second filter (`not { ... document-mentions ... $recent >= $cutoff }`) then correctly checks for recent mentions.

The logic is: "entities created before the cutoff AND not recently mentioned." But "created before the cutoff" includes every entity ever created, and for a well-maintained knowledge graph the `not` clause should correctly handle exclusion. The first condition is actually doing nothing useful — all evidence that is genuinely stale already satisfies `$created < $cutoff` because if it was created recently it would also have recent mentions. The condition just adds a full-table filter that TypeDB must evaluate before the `not` subquery.

More importantly, the function checks `document-mentions` for staleness signals. But a working theory can still actively rely on old evidence without new documents mentioning the evidence entity. The ADR's intent for evidence staleness is "a working theory rests on evidence with no recent corroboration." A theory depending on a 2-year-old entity-link with no new documents confirming that relationship is stale, but the function only checks `document-mentions` — not `theory-evidence-link` activity or new `provenance` instances on entity-links.

**Impact:**
Stale evidence detection is systematically incomplete — it only catches entities with no recent document mentions, not entities whose relationships (entity-links) have no recent corroboration. Theories built on old structural connections with no new supporting documents are invisible to this check.

**Recommendation:**
1. Remove the `$created < $cutoff` filter — it is redundant and misleading.
2. Add a second staleness check against `provenance` relations: an entity-link with no `provenance` records having `extracted-at >= $cutoff` is stale in the relationship dimension.
3. Consider a third axis: `theory-evidence-link` recency. Evidence that is actively added to new theories recently is not stale regardless of when the original entity was created.

---

### Finding 14

**Category:** Risk
**Severity:** High
**Area:** Polyglot Consistency — No Mechanism to Detect or Recover From Divergence

**Finding:**
The CDC pipeline and query router both acknowledge eventual consistency between PostgreSQL and TypeDB. The query router surfaces `graph_lag_ms` to clients. The CDC pipeline has lag alerts. However, there is no mechanism to detect **correctness** divergence — cases where TypeDB has data that is wrong, not just delayed.

Divergence scenarios not covered by lag monitoring:

1. **Failed idempotency guard**: The CDC pipeline uses `not { $rel isa entity-link, has link-id "link-uuid"; }` before inserting. If an entity-link is partially inserted (some attributes written but not others), the `not` check finds the relation and skips the insert on retry, leaving the entity-link with missing attributes. The data exists but is structurally incomplete.

2. **Schema drift**: If the CDC transformer is updated to produce a new attribute, but the TypeDB schema has not yet been updated to define it, the insert fails and the event goes to DLQ. New entities after the schema update are correctly formed; existing entities (re-synced during backfill) may be skipped if the DLQ is not reprocessed.

3. **Update vs. Insert confusion**: The CDC design states the transformer "selects between match-update and insert based on whether the event action is CREATE or UPDATE." But the NOTIFY payload does not include the event action — it includes `event_type: 'extraction_batch_ready'`, `batch_id`, and row range. The actual row INSERT vs. UPDATE distinction requires reading the PostgreSQL row's `created_at` vs. `updated_at` timestamps, which may not reliably distinguish a first-time insert from an update in all cases.

4. **No reconciliation query**: The design mentions a `content_hash` on `source-document` for change detection. But there is no periodic reconciliation job that compares PostgreSQL row counts, checksums, or last-modified timestamps against TypeDB state. Divergence can only be detected by observable user-facing anomalies (missing entities in search results, wrong inference outputs) — not by system monitoring.

**Impact:**
Silent data divergence that is undetected by lag metrics. Inference results are wrong, not just delayed, with no signal to operators or users.

**Recommendation:**
1. Implement a lightweight daily reconciliation job: for each table in the CDC pipeline, compare `COUNT(*)` in PostgreSQL (scoped by user/workspace) against `match $x isa <type>, has user-id $uid; return count;` in TypeDB. Significant discrepancies trigger an alert.
2. Implement attribute completeness checks: periodically scan TypeDB for entities missing required attributes (e.g., `evidence-entity` with no `lifecycle-state`, `claim` with no `claim-text`) and log/alert.
3. Fix the NOTIFY payload to include event action (`INSERT`, `UPDATE`, `DELETE`) so the transformer can make correct decisions without heuristics.

---

### Finding 15

**Category:** Gap
**Severity:** Medium
**Area:** TypeDB Schema — No Temporal Versioning of Entity Attributes

**Finding:**
The ADR states the Evidence Graph is "temporally versioned" and that "the graph remembers what was believed and when." However, the schema only tracks the current state of entity attributes. There is no mechanism to record that an entity's `name` was "Acme Corp" until 2023 and became "Vertex Holdings" in 2024.

Lifecycle *transitions* (supersession, negation, etc.) are first-class relations — this is correct. But attribute changes are not. A `source-document`'s `content-hash` changes if the article is updated post-publication (retroactive change detection is listed as an inference rule in ADR-0008). The schema stores only the current `content-hash`. There is no `content-hash-history` relation or attribute versioning mechanism.

**Impact:**
- Retroactive change detection (ADR-0008 §5: "Retroactive change: Source content changed after publication") cannot be implemented as described. The current and prior `content-hash` values are not both present in the graph.
- Entity attribute conflicts across time (an organization renamed, a person's title changed) are not trackable structurally — only the current value is queryable.

**Recommendation:**
1. For `source-document`, add `content-hash-history` as a relation (or a versioned attribute pair: `content-hash` + `content-hash-at`) to track prior values. This is the minimal requirement for retroactive change detection.
2. For entity name/alias changes, the existing `alias` multi-value attribute partially covers this but loses temporal ordering. Consider whether the product needs full temporal attribute versioning or just current + original values.
3. Accept that full bitemporal versioning is out of scope for v1 and document this explicitly as a known limitation.

---

### Finding 16

**Category:** Design Flaw
**Severity:** Medium
**Area:** TypeDB Functions — Duplicate Functions `detect_orphan_claims` and `detect_unsourced_claims`

**Finding:**
The functions file contains this comment:
> "Structurally identical to orphan_claims (§1); both describe the same deficiency from different analytical angles. ADR-0008 lists both; single implementation, dual semantics."

The two functions have identical implementations:
```typeql
fun detect_orphan_claims($uid: string) -> { claim }
fun detect_unsourced_claims($uid: string) -> { claim }
```

Both match claims with no `claim-source` relation. They are byte-for-byte equivalent except for the function name. This is acknowledged in the comment as intentional ("dual semantics").

This is the wrong approach. If they are semantically distinct (orphan claims = extraction artifact with no source; unsourced claims = legitimate assertion with no attribution), then they should have different match conditions. If they are truly identical, only one should exist. Having both creates:

1. Confusion about which to call in which context (the comment says "dual semantics" but both return the same data).
2. Maintenance risk: if the semantics ever actually diverge, one implementation will be updated and the other forgotten, leading to inconsistency.
3. False sense of completeness in the function library.

**Impact:**
Low immediate risk, but long-term maintenance debt and confusion for developers implementing the inference endpoints.

**Recommendation:**
If the distinction matters (extraction artifact vs. analytical observation), implement it structurally: `detect_orphan_claims` matches claims where `extraction-method` is not null (indicating an NLP/LLM extraction that produced no source link — a pipeline defect), while `detect_unsourced_claims` matches claims without regard to extraction method. This makes the distinction real. Otherwise, remove one and document the alias as a named constant in the application layer.

---

### Finding 17

**Category:** Risk
**Severity:** Medium
**Area:** CDC Pipeline — Redis Streams As Single Point of Failure

**Finding:**
The CDC pipeline uses Redis Streams as the durability layer between NOTIFY receipt and TypeDB write. The design correctly identifies that Redis Streams provides persistence, consumer groups, and delivery acknowledgment. However:

1. Redis (or Valkey) is described as a single instance ("Single `redis::Client`"). No replication, no clustering, no sentinels are mentioned.
2. If Redis becomes unavailable, the CDC pipeline has no fallback. NOTIFY events are received but cannot be published to Redis. The design does not describe what happens in this case — presumably the notification is dropped.
3. The query router uses the same Redis instance for caching (on a separate logical database index). A Redis failure simultaneously kills CDC reliability and the cache layer. The cache layer failure degrades inference query performance; the CDC failure silently stops the knowledge graph from updating.

**Impact:**
Redis failure = CDC stops = TypeDB diverges from PostgreSQL silently, while also = cache misses increase TypeDB load at the worst possible time (TypeDB under higher load just as CDC is trying to catch up on recovery).

**Recommendation:**
1. Configure Redis with at minimum one replica (Redis Sentinel for automatic failover, or Redis Cluster for sharding + HA). This is a production baseline, not an optimization.
2. Separate CDC stream Redis from the query cache Redis. Use different connection strings. This allows Redis cache failures to be handled gracefully (cache bypass mode) independently of CDC failures.
3. Add a local in-process buffer in the CDC listener: if Redis is unavailable, buffer events in a bounded in-memory queue (e.g., 10,000 events) and retry Redis publication with backoff. On buffer overflow, alert immediately — do not silently drop.

---

### Finding 18

**Category:** Gap
**Severity:** Medium
**Area:** TypeDB Schema — `annotation-on` Target Type Is Unconstrained

**Finding:**
The `annotation-on` relation allows `user-annotation` to target any entity:

```typeql
relation annotation-on,
    relates annotation,
    relates target;
```

The `target` role is played by: `evidence-entity` subtypes (via abstract declaration), `source-document`, `claim`, `entity-link`, `research-question`, `working-theory`, and `reasoning-step`.

The `target` role is NOT declared as played by `workspace`, `llm-interaction`, `user-annotation` (self-annotation), `relation` types like `theory-relationship`, `citation`, `provenance`, or any lifecycle relation.

TypeDB enforces role-player constraints: only types that declare they `play annotation-on:target` can be used as the target role-player. This is correctly restricting the type set. However:

1. `entity-link` (a relation type) plays `annotation-on:target` — annotating a relation is correct and valuable. But `citation`, `theory-relationship`, `provenance`, and lifecycle relations do not. A user cannot annotate a citation ("this citation seems suspicious") or a provenance record ("the extraction confidence here is wrong") or a theory-relationship ("I disagree that these theories are mutually exclusive").
2. `llm-interaction` plays `interaction-produced` but cannot be annotated. A user cannot note "this LLM session went off track" at the graph level.

**Impact:**
Medium — the annotation system is functional but less expressive than the product philosophy implies ("free-form user notes on any entity or relation").

**Recommendation:**
1. Add `plays annotation-on:target` to `citation`, `theory-relationship`, `provenance`, and the lifecycle relations (`supersession`, `negation`, etc.) and `llm-interaction`.
2. Or, if the scope is intentionally limited, update the entity comment from "free-form user notes on any entity or relation" to "free-form user notes on selected entity and relation types" and list them explicitly.

---

### Finding 19

**Category:** Risk
**Severity:** Medium
**Area:** Data Volume — No Projection, No Partitioning Strategy

**Finding:**
ADR-0008 lists as a risk: "TypeDB performance at scale (millions of entities across many users) is less proven than Neo4j or PostgreSQL. Requires load testing." No concrete projections appear in any of the five documents.

Working through the math: A moderately active research user generates ~20 articles/week, each extracting ~10 entities, ~15 claims, and ~8 entity-links. That is 200 entity inserts, 300 claim inserts, and 160 entity-link inserts per week per user, plus provenance relations (160), document-mention relations (~200), and claim-source relations (~300). Approximately 1,320 TypeDB operations per week per active user.

At 1,000 active users: ~1.3 million TypeDB operations per week, ~185K per day, ~2 per second average (burst considerably higher during active research sessions).

At 10,000 active users: ~18.5 million TypeDB operations per day, ~214 per second average. TypeDB community benchmarks suggest write throughput of 500-2,000 simple operations per second depending on transaction size. This is within range but leaves little headroom.

More critically: the evidence graph accumulates. After 1 year at 1,000 active users, the TypeDB database holds ~68 million entities and relations. The user-scoped inference functions that scan all entities for a user (like `detect_potential_duplicates`, `detect_unsourced_claims`) will run against an increasingly large per-user entity set. No partitioning, sharding, or data archival strategy is described.

**Impact:**
Without a partitioning strategy, TypeDB becomes a single point of scale failure. When an individual user's graph reaches tens of thousands of entities (a power user after 1-2 years), the per-user inference functions approach the O(N²) complexity threshold identified in Finding 03.

**Recommendation:**
1. Define concrete scale targets: how many entities per user before inference functions are capped or paginated? 10,000? 50,000?
2. Add workspace-scope enforcement to all `$uid`-scoped inference functions. Requiring a `workspace-id` parameter limits the scan to one investigation's entities (typically hundreds, not thousands).
3. Plan for TypeDB archival: inactive workspaces (no activity in N months) should be archivable. Archived workspaces are removed from the active TypeDB instance and stored as a TypeDB export. This bounds the active graph size.
4. Design the load test before 1,000 users, not after.

---

### Finding 20

**Category:** Gap
**Severity:** Medium
**Area:** Query Router — `classify()` Has Non-Exhaustive Pattern Matching

**Finding:**
The `classify()` function uses a Rust `match` expression on `QueryRequest` variants. The implementation shown has two `CitationGraph` arms:

```rust
QueryRequest::CitationGraph { depth, .. } if *depth <= 2 => {
    RouteDecision::TypeDBOnly { use_inference: false }
}
QueryRequest::CitationGraph { depth, .. } if *depth > 2 => {
    RouteDecision::TypeDBOnly { use_inference: true }
}
```

Rust `match` requires exhaustive coverage. Two guards that are `<= 2` and `> 2` do cover all integer values, but the Rust compiler cannot verify that guards are exhaustive — it will emit a "non-exhaustive patterns" warning unless there is a catch-all arm. More importantly, a `depth == 0` or negative depth would technically match the `<= 2` arm but is semantically invalid and should be rejected at the classification layer.

A more subtle issue: the `QueryRequest` enum is defined in `types.rs` and the `classify()` function must match it exhaustively. If a new `QueryRequest` variant is added to `types.rs` (e.g., `QueryRequest::MonitorAlertHistory`) without updating `classify()`, the Rust compiler will emit a warning but the code will compile — if there is a catch-all `_ => RouteDecision::PostgresOnly` at the end, new variants silently route to PostgreSQL without the developer noticing. The code shown does not include a catch-all, which means the Rust compiler will require a new arm — this is good. But it is worth explicitly documenting that `classify()` must be updated for every new query type.

**Impact:**
Low immediate risk in a compiled language (Rust catches non-exhaustive matches). Medium risk during development velocity: new request types silently routed incorrectly if a catch-all is ever added.

**Recommendation:**
1. Do not add a catch-all arm to `classify()`. Rely on Rust's exhaustive matching to force explicit routing decisions for every new request type.
2. Add a property-based test that creates every `QueryRequest` variant and asserts it produces a valid, non-default `RouteDecision`. This creates a test-time reminder to update the classifier when new request types are added.
3. Validate `depth >= 1` before classification; return `BadRequest` for zero or negative depth values.

---

## Summary of Critical Actions Required

The following must be resolved before production deployment. These are not recommendations — they are blockers.

| # | Finding | Action |
|---|---|---|
| 01 | `lifecycle-state` not atomic; cardinality not enforced | Add `@card(1..1)` to `lifecycle-state`, `name`, `theory-status`; merge lifecycle transition into single atomic TypeQL block |
| 02 | `is_bridge` / `bridge_pair_count` are O(K³) | Remove from TypeDB; implement in application layer |
| 03 | `detect_potential_duplicates` et al. are N² cross-products | Scope to workspace; move to background jobs only |
| 04 | No DELETE propagation from PostgreSQL to TypeDB | Define and implement delete handling in CDC pipeline |
| 05 | No backup/recovery strategy for coordinated restore | Write backup protocol and restore runbook before production |
| 08 | `question_has_evidence` has a logic error | Fix requires schema change: add `theory-addresses-question` relation |

The remaining findings are high and medium priority and should be addressed before reaching meaningful user scale (>100 active users).

---

*Review based on: ADR-0008 (2026-03-11), veracity-schema.tql, veracity-functions.tql, cdc-pipeline.md (draft 2026-03-11), query-router.md (draft 2026-03-11). TypeDB version assumed: 3.8+. PostgreSQL version assumed: 16+.*
