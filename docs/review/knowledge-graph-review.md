# Knowledge Graph Review — Veracity
## TypeDB Schema, Inference Functions, and Architecture

- **Reviewer:** Knowledge Graph Specialist
- **Date:** 2026-03-11
- **Scope:** ADR-0008, veracity-schema.tql, veracity-functions.tql, extraction-pipeline.md
- **TypeDB version target:** 3.x (v3.8+)

---

## Executive Summary

The Veracity knowledge graph design is architecturally sound and demonstrates genuine understanding of TypeDB's strengths: hyper-relations for provenance, polymorphic queries over the `evidence-entity` hierarchy, and tabled recursion for cycle detection. The schema is clean, the 49 inference functions map correctly to ADR-0008's stated patterns, and the extraction pipeline's chain-of-custody discipline is exemplary.

That said, several issues range from critical to low severity and must be addressed before this schema is used in production at any scale. The most significant are: (1) the `entity-link` generic-link-type design is a serious schema smell that will degrade query performance and reduce type safety at scale; (2) three inference functions have logic errors that will produce incorrect results; (3) the provenance hyper-relation cannot express multi-hop attribution chains required by the extraction pipeline's own design; (4) the temporal model has a critical gap — point-in-time querying is not possible; and (5) the `source-document` entity sits outside the `evidence-entity` hierarchy in a way that creates systematic capability gaps.

This review is organized by finding, not by file. Each finding includes the exact schema elements, function names, and ADR sections relevant to it.

---

## Findings

---

### F-01: `entity-link` link-type as string attribute is a schema smell at scale

- **Category:** Design Flaw
- **Severity:** High

**Finding:**

`entity-link` carries a `link-type` string attribute with values like `"investigated_by"`, `"founded_by"`, `"employed_by"`. The extraction pipeline (Appendix C) defines a vocabulary of 25 link types, with `"related_to"` as a fallback for unknowns. All 25 types live in a single relation type distinguished only by a string attribute value.

This is a property-graph pattern (think Neo4j relationship labels as strings) grafted onto a type-theoretic schema. TypeDB's schema is designed precisely to make relationship types first-class: `relation investigated-by sub entity-link` would be a typed subrelation, not a string attribute. The current approach squanders TypeDB's primary type-safety advantage.

**Impact:**

- Cannot write polymorphic queries that are specific to a subset of link types without string filtering: `(subject: $e) isa entity-link, has link-type "investigated_by"` vs. `(subject: $e) isa investigated-by`. The former scans all entity-links; the latter uses the type index.
- TypeDB cannot enforce that `investigated_by` links only connect `person | organization` subjects to `organization` objects. Any entity can be the subject or object of any link type. Invalid extractions silently pass schema validation.
- The inference functions `detect_shared_evidence`, `detect_exclusive_evidence`, and `corroboration_independence` all filter by string equality against link data rather than type structure. This is fragile to typos, vocabulary drift, and schema extension.
- Application-layer code cannot statically enumerate the relationship types present in the schema. They must query for distinct `link-type` values at runtime, which is an operational anti-pattern.

**Recommendation:**

Define typed subrelations for the 25 vocabulary link types. Use the abstract `entity-link` as the base:

```typeql
relation entity-link @abstract,
    relates subject,
    relates object,
    owns link-id @key,
    owns user-id,
    owns lifecycle-state,
    owns created-at,
    plays provenance:evidenced-claim, ...;

relation investigated-by sub entity-link;
relation founded-by sub entity-link;
relation employed-by sub entity-link;
# ... one per vocabulary entry
relation related-to sub entity-link;  # fallback
```

Role constraints enforce domain/range:
```typeql
relation investigated-by sub entity-link,
    relates investigator as object,
    relates investigated as subject;
```

Keep `link-type` as a computed or deprecated attribute only if legacy compatibility is required during migration. The extraction pipeline's vocabulary (Appendix C) maps directly to this typed hierarchy with no information loss.

---

### F-02: `source-document` outside `evidence-entity` hierarchy creates systematic gaps

- **Category:** Design Flaw
- **Severity:** High

**Finding:**

`source-document` is not a subtype of `evidence-entity`. The schema comment acknowledges this ("NOT a subtype of evidence-entity — serves dual role as both evidence and container"). However, this dual-role design has systematic downstream consequences.

Documents cannot participate in:
- `entity-link` relations as subject or object (they play no such roles)
- `theory-evidence-link:evidence` role (only `evidence-entity` subtypes can)
- `negation`, `supersession`, `fabrication-marker`, `recontextualization` lifecycle relations (source-document plays only `retraction` and `supersession`)
- The inference functions `negation_impacted_theories`, `negation_impacted_links`, and `full_theory_impact` operate on `evidence-entity` — documents are invisible to these functions

Yet documents are real investigative subjects. A fabricated document — an entire manufactured source — cannot be marked with `fabrication-marker` because that relation's roles require `evidence-entity`. A superseded document (revised after publication) can play `supersession` roles, but the negation cascade functions won't see it. A theory that depends on a document directly (common in document-heavy investigations: legal filings, government reports) cannot be expressed via `theory-evidence-link` because source-document does not play `theory-evidence-link:evidence`.

The extraction pipeline (Section 8.3) writes theories and reasoning steps that cite documents via `step-evidence-ref`. The schema definition of `step-evidence-ref` correctly allows `source-document` to play `cited-evidence`, but `theory-evidence-link` does not. This asymmetry means documents can appear in reasoning steps but not in theory evidence links, which is an arbitrary and confusing restriction.

**Impact:**

- Fabricated source documents cannot use `fabrication-marker`. The user must work around this with a custom claim.
- `full_theory_impact($e)` and `negation_impacted_theories($e)` will miss theories that depend directly on documents.
- Theory completeness (`question_has_evidence`) is blind to theories whose only evidence is a document reference.
- Cross-workspace document reuse via `workspace-evidence-ref` works (document plays that role) but the inference functions that detect entity convergence (`detect_entity_convergence`) skip documents entirely.

**Recommendation:**

Either:
1. Make `source-document` a subtype of `evidence-entity`, accepting that its "container" function is an additional responsibility (not a contradiction). Many documents are themselves evidence: court filings, congressional testimony, leaked memos. The container function is implemented through `document-mentions` and `claim-source` regardless of the hierarchy.
2. Or introduce a second abstract type `evidence-artifact @abstract` that both `evidence-entity` and `source-document` extend, so lifecycle and theory-evidence relations can reference either.

Option 1 is simpler and aligns with investigative practice. Option 2 requires more schema refactoring. Either is preferable to the current gap.

---

### F-03: Provenance hyper-relation cannot express multi-hop attribution chains

- **Category:** Design Flaw
- **Severity:** Critical

**Finding:**

The `provenance` relation models "this entity-link was found in this source document." Its roles are `evidenced-claim` (played by `entity-link`) and `source` (played by `source-document`). This captures one hop: link → document.

The extraction pipeline (Section 6.3) explicitly describes multi-hop attribution chains: "a claim in Document A attributed to 'the DOJ' may resolve to a specific DOJ document B, which itself cites a primary source C — building the attribution chain that the provenance layer traverses." The ADR states the goal: "A is connected to B according to Source C, paragraph 3 according to Author D who cited Source E."

The current schema cannot represent this. `provenance` has exactly two roles: claim and source. There is no mechanism for `provenance` to chain to another `provenance`, nor for `source` to point to another `entity-link` in the graph. The attribution chain described in Section 6.3 can only be traversed by following `citation` relations — which is the document-citation graph, not a provenance chain.

The distinction matters: citation shows that Document A references Document B. Provenance shows that a specific claim X in Document A was sourced from Document B. These are different graph structures and support different queries ("what is the ultimate source of this claim?" vs. "what documents cite this document?").

**Impact:**

- The `citation_chain` recursive function can traverse document citations but cannot answer "what is the original evidentiary source of this specific claim?"
- `detect_single_point_of_origin` detects when multiple documents sharing a claim all cite the same origin, but cannot distinguish between direct citation and second-hand attribution.
- An investigation asking "was this claim about Goldman Sachs originally sourced from a single DOJ press release or from independent investigations?" cannot be answered without multi-hop provenance.

**Recommendation:**

Extend `provenance` to support chaining. One approach: allow `source` to also be played by `provenance` itself (a hyper-hyper-relation, which TypeDB 3.x supports):

```typeql
relation provenance,
    relates evidenced-claim,
    relates source,
    ...;

# Allow provenance to play source in another provenance (chain)
relation provenance,
    plays provenance:source;
```

Alternatively, introduce a dedicated `attribution-chain` relation with ordered roles:

```typeql
relation attribution-chain,
    relates chain-claim,
    relates intermediate-source @card(0..),
    relates ultimate-source,
    owns chain-depth value integer;
```

This is a non-trivial schema addition but is necessary to fulfill the ADR's stated provenance goal and the pipeline's attribution chain following behavior.

---

### F-04: Logic error in `detect_shared_evidence` — misses indirect evidence sharing

- **Category:** Risk
- **Severity:** High

**Finding:**

`detect_shared_evidence` finds mutually exclusive theories sharing the same evidence entity:

```typeql
fun detect_shared_evidence($uid: string) -> { working-theory, working-theory, evidence-entity }:
    match
        (primary-theory: $t1, secondary-theory: $t2) isa theory-relationship,
            has relationship-type "mutually_exclusive";
        $t1 has user-id $uid;
        (theory: $t1, evidence: $e) isa theory-evidence-link, has qualification "supports";
        (theory: $t2, evidence: $e) isa theory-evidence-link, has qualification "supports";
        $e isa evidence-entity;
    return { $t1, $t2, $e };
```

Two bugs:

**Bug 1 — Asymmetric relation traversal.** `theory-relationship` has `primary-theory` and `secondary-theory` roles. The function only checks `(primary-theory: $t1, secondary-theory: $t2)`. If the relation was inserted with $t1 as secondary and $t2 as primary (which is valid per the schema), this function returns nothing. For `mutually_exclusive` (a symmetric relationship), this direction dependency produces false negatives. The ADR says "mutually_exclusive" is a bidirectional semantic concept; the schema models it with an ordered relation but provides no constraint that forces consistent insertion order.

**Bug 2 — Missing claim evidence.** `theory-evidence-link:evidence` can be played by `evidence-entity`, `claim`, `entity-link`, or `source-document` (per the schema's plays declarations). This function filters `$e isa evidence-entity`, which excludes claims, entity-links, and source-documents. The sibling function `detect_shared_claim_evidence` covers claims, but entity-links used directly as evidence (which the schema permits and the pipeline writes) are completely missed. A theory built on a relationship ("Goldman Sachs was investigated by the SEC") will not appear in shared evidence detection.

**Impact:**

- Investigators receive an incomplete picture of structural overlap between supposedly independent theories.
- The pattern "these two 'mutually exclusive' theories actually both depend on the same entity-link" — arguably the most interesting version of shared evidence — is never surfaced.

**Recommendation:**

Fix Bug 1 by checking both directions:
```typeql
{ (primary-theory: $t1, secondary-theory: $t2) isa theory-relationship, has relationship-type "mutually_exclusive"; }
or
{ (primary-theory: $t2, secondary-theory: $t1) isa theory-relationship, has relationship-type "mutually_exclusive"; };
```

Fix Bug 2 by removing the `$e isa evidence-entity` type filter and allowing the relation to return any evidence type, or create a third sibling `detect_shared_link_evidence` for the entity-link case and update the application layer to call all three.

---

### F-05: Logic error in `detect_orphan_claims` / `detect_unsourced_claims` — semantic collapse

- **Category:** Risk
- **Severity:** Medium

**Finding:**

Both functions have identical implementations:

```typeql
fun detect_orphan_claims($uid: string) -> { claim }:
    match
        $c isa claim, has user-id $uid;
        not { (asserted-claim: $c) isa claim-source; };
    return { $c };

fun detect_unsourced_claims($uid: string) -> { claim }:
    match
        $c isa claim, has user-id $uid;
        not { (asserted-claim: $c) isa claim-source; };
    return { $c };
```

The schema comment acknowledges this: "Structurally identical to orphan_claims (§1); both describe the same deficiency from different analytical angles. ADR-0008 lists both; single implementation, dual semantics."

This is a documentation problem that will become a maintenance problem. Duplicate functions with identical implementations and different names will diverge over time when one is updated and the other is not. More importantly, the ADR intended a distinction: "orphan claims" (§1 Citation Structure) captures claims with no source attribution, while "unsourced claims" (§7 Gap Detection) captures claims with no evidence chain. These are not the same thing at the data model level: a claim can have a `claim-source` document but have the document removed from the workspace, or have a source that itself has no citations. The functions as written do not capture these nuances — they both check only for the absence of `claim-source`.

**Impact:**

The duplicate implementation creates false confidence that both ADR patterns are covered when they are covered by a single check. When an investigator asks "what claims have no source?" and separately "what claims are orphaned from any evidence chain?", they get the same answer regardless of their workspace state.

**Recommendation:**

Differentiate the implementations:

- `detect_orphan_claims`: Claims with no `claim-source` relation (no document linked at all). The current implementation is correct for this.
- `detect_unsourced_claims`: Claims where all linked source documents have no `citation` relations (no chain back to any other document — complete dead ends in the citation graph).

```typeql
fun detect_unsourced_claims($uid: string) -> { claim }:
    match
        $c isa claim, has user-id $uid;
        (asserted-claim: $c, source-doc: $doc) isa claim-source;
        not { (citing-document: $doc) isa citation; };
        not { (cited-document: $doc) isa citation; };
    return { $c };
```

This gives investigators genuinely different analytical signals, not relabeled duplicates.

---

### F-06: `is_bridge` function has quadratic complexity and incorrect semantics

- **Category:** Risk
- **Severity:** High

**Finding:**

```typeql
fun is_bridge($e: evidence-entity) -> bool:
    match
        let $a in neighbors($e);
        let $b in neighbors($e);
        $a != $b;
        not { let $n in neighbors($a); $n == $b; };
    return check;
```

**Semantic error:** This function checks that some pair of $e's neighbors are not direct neighbors of each other. This is the definition of $e being part of a graph with non-clique neighborhoods — it identifies that $e has two neighbors who aren't directly connected. But this is NOT the definition of a bridge node (network bottleneck). A bridge node in graph theory is a node whose removal disconnects the graph. The current check only verifies that two neighbors of $e aren't directly connected to each other; it does not verify that they can't reach each other through any other path. In a graph where A-E-B and A-C-B, even if A and B aren't directly connected, neither is a bridge because E and C provide alternative paths.

**Performance issue:** The function calls `neighbors($e)` twice (materializing all neighbors), then for each pair calls `neighbors($a)` to check connectivity. If $e has degree D, this is O(D²) neighbor calls, each of which is itself O(D). For a high-degree entity (a central political figure appearing in hundreds of documents), this is O(D³) — extremely expensive at scale.

`bridge_pair_count` has the same quadratic structure and will be called in `workspace_entity_degrees` traversal loops.

**Impact:**

- `detect_entity_convergence` and the bridge pattern will return false positives: entities that merely have non-clique neighborhoods will be flagged as bridges even when they're not structural bottlenecks.
- Performance will degrade severely on graphs with high-degree entities.
- Application-layer code relying on `is_bridge` to identify structurally critical nodes will surface the wrong entities to investigators.

**Recommendation:**

True bridge detection in a database context requires either betweenness centrality (expensive: O(VE) for unweighted) or finding articulation points (efficient: O(V+E) via DFS). TypeDB functions cannot run the DFS articulation point algorithm directly. The correct approach is:

1. Rename the current function to `has_unconnected_neighbor_pair` to accurately describe what it computes.
2. Implement a proxy metric for bridge importance: degree centrality (already implemented as `entity_degree`) combined with low clustering coefficient (neighbor connectivity ratio).
3. Return the neighbor connectivity ratio as an application-layer metric:

```typeql
fun neighbor_pair_count($e: evidence-entity) -> integer:
    match
        let $a in neighbors($e);
        let $b in neighbors($e);
        $a != $b;
    return count;

fun connected_neighbor_pair_count($e: evidence-entity) -> integer:
    match
        let $a in neighbors($e);
        let $b in neighbors($e);
        $a != $b;
        { (subject: $a, object: $b) isa entity-link; }
        or { (subject: $b, object: $a) isa entity-link; };
    return count;
```

The application layer computes `1 - (connected_pairs / total_pairs)` as a clustering coefficient proxy. Entities with high degree and low clustering are structural bottleneck candidates.

---

### F-07: Temporal model lacks point-in-time querying capability

- **Category:** Gap
- **Severity:** Critical

**Finding:**

The ADR (§4) states: "Historical states are preserved. The graph remembers what was believed and when." The design (§5, Temporal Patterns) includes temporal reasoning over evidence. However, the schema has no mechanism for answering: **"What did we know about Entity X at time T?"**

The lifecycle model stores transition history via relations (`supersession`, `negation`, `retraction`, etc.) with `transitioned-at` timestamps, and entities carry a `lifecycle-state` attribute for current state. But there is no inference function that reconstructs historical state, and the schema offers no way to materialize what the graph looked like at a past instant.

Specifically:
- `lifecycle-state` on `evidence-entity` reflects the current state after all transitions. If entity E was `active` at T₀, `superseded` at T₁, and `retracted` at T₂, querying it today returns `retracted`. There is no function to ask "was this entity active at T₁-1?"
- The inference functions that depend on lifecycle state (`detect_single_source_theories` uses `has theory-status "active"`) only operate on current state. They cannot answer "what theories were fragile at time T?"
- The ADR's Monitor feature ("entity-level change detection") implies temporal comparison, but there is no function implementing "what changed about Entity X between time T₁ and T₂?"

**Impact:**

- The Monitor feature described in the ADR's positive consequences cannot be fully implemented with the current schema.
- Retroactive analysis — "given what we knew at the time of publication, was this theory well-supported?" — is impossible.
- Investigating how a narrative evolved over time (a core investigative journalism need) requires application-layer reconstruction from event logs rather than graph queries.
- The pattern "retroactive change" (ADR §5, Temporal Patterns) requires comparing document state before and after modification. The schema stores `content-hash` but has no version history of documents.

**Recommendation:**

Two complementary additions:

1. Add `valid-from` and `valid-to` datetime attributes to the lifecycle transition relations. `supersession` already has `transitioned-at`; add `valid-from` to the superseded evidence and `valid-to` to mark when it ceased being current. With these, a point-in-time query becomes: "find all evidence-entity nodes where valid-from <= T and (valid-to > T or valid-to is absent)."

2. Add an inference function `entity_state_at($e: evidence-entity, $t: datetime) -> string`:

```typeql
fun entity_state_at($e: evidence-entity, $t: datetime) -> string:
    match
        # Find the most recent transition before time T
        $trans isa supersession | negation | retraction | recontextualization,
            has transitioned-at $ts;
        $ts <= $t;
        # Return the resulting lifecycle state
        ...
    return { $state };
```

This requires the transition relations to record the resulting state (not just the transition event), which is a small schema addition: `owns lifecycle-state` on each lifecycle relation type.

---

### F-08: `detect_single_point_of_origin` does not detect multi-level echo chains

- **Category:** Gap
- **Severity:** Medium

**Finding:**

```typeql
fun detect_single_point_of_origin($uid: string) -> { claim, source-document }:
    match
        $claim isa claim, has user-id $uid;
        (asserted-claim: $claim, source-doc: $doc1) isa claim-source;
        (asserted-claim: $claim, source-doc: $doc2) isa claim-source;
        $doc1 != $doc2;
        (citing-document: $doc1, cited-document: $origin) isa citation;
        (citing-document: $doc2, cited-document: $origin) isa citation;
    return { $claim, $origin };
```

This function finds the pattern where two documents both directly cite the same origin. It detects one-hop echo: Origin → Doc1, Origin → Doc2. But the ADR describes single-point-of-origin as "Multiple articles supporting a claim all trace back to one original source" — the key word is "trace back," implying transitive reachability, not just direct citation.

In real media ecosystems, the pattern is: Origin publishes → Tier-1 outlet cites Origin → Tier-2 outlets cite Tier-1 → Tier-3 cites Tier-2. All tier-3 documents trace back to Origin, but none directly cite it. The current function will not detect this pattern because it checks `citation` directly (one hop) rather than using the existing `citation_chain` recursive function.

**Impact:**

- The most common real-world single-point-of-origin pattern (the telephone-game echo) is not detected.
- Investigators are not warned when apparent consensus is actually a transitive amplification of one source.

**Recommendation:**

Use the existing `citation_chain` recursive function:

```typeql
fun detect_single_point_of_origin($uid: string) -> { claim, source-document }:
    match
        $claim isa claim, has user-id $uid;
        (asserted-claim: $claim, source-doc: $doc1) isa claim-source;
        (asserted-claim: $claim, source-doc: $doc2) isa claim-source;
        $doc1 != $doc2;
        let $chain1 in citation_chain($doc1);
        let $chain2 in citation_chain($doc2);
        $chain1 == $chain2;
        # The shared origin should not itself be a secondary source
        not { (citing-document: $chain1) isa citation; };
    return { $claim, $chain1 };
```

The last constraint ("not a citing document") attempts to find leaf nodes in the citation graph (documents that cite nothing — likely primary sources). This heuristic may need refinement but is more accurate than direct citation only.

---

### F-09: Missing pattern — `retraction` relation is not linked to the retracted source's author/publisher

- **Category:** Gap
- **Severity:** Medium

**Finding:**

The `retraction` relation models "a source retracts previously published evidence." Its roles are `retracting-source` (played by `source-document`) and `retracted-evidence` (played by `evidence-entity`). This is correct for the case where the same publisher retracts their own story.

However, the ADR and the extraction pipeline describe a richer scenario: a publisher retracts a claim they sourced from another publisher, or a primary source retracts data that was cited by multiple secondary sources. The `retraction` relation only captures the retracting document, not the chain of documents that relied on the retracted evidence.

More critically, the ADR's "cascading negation" pattern (§5, Evidence Integrity) says: "When evidence is negated, trace the impact through everything that depended on it." The `negation_impacted_theories` function does this for negation but there is no equivalent `retraction_impacted_theories` function. A retraction is a distinct lifecycle event (publisher-initiated vs. evidentially-negated) but should trigger the same blast-radius analysis.

**Impact:**

- A retraction by a major outlet of a key source will not automatically surface the theories and evidence that depend on the retracted source's claims.
- Cross-document retraction impact (Document A retracts, Documents B, C, D cited A, theories T1, T2 depend on B, C, D's claims) requires application-layer traversal rather than a single graph query.

**Recommendation:**

Add a `retraction_impacted_theories` function mirroring `negation_impacted_theories`, taking a retracted `source-document` as input and traversing `claim-source` to `claim` to `theory-evidence-link`:

```typeql
fun retraction_impacted_theories($retracted: source-document) -> { working-theory }:
    match
        (source-doc: $retracted, asserted-claim: $c) isa claim-source;
        (theory: $t, evidence: $c) isa theory-evidence-link;
    return { $t };
```

Also add a `retraction_impacted_links` function following entity-links that have provenance from the retracted document.

---

### F-10: `detect_stale_evidence` queries `evidence-entity` but not `source-document` or `claim`

- **Category:** Gap
- **Severity:** Medium

**Finding:**

```typeql
fun detect_stale_evidence($uid: string, $cutoff: datetime) -> { evidence-entity }:
    match
        $e isa evidence-entity, has user-id $uid, has created-at $created;
        $created < $cutoff;
        not {
            (mentioned: $e) isa document-mentions, has extracted-at $recent;
            $recent >= $cutoff;
        };
    return { $e };
```

This function correctly identifies entities not recently corroborated. However, the ADR's "evidence staleness" pattern applies to evidence broadly — "A working theory rests on evidence with no recent corroboration." A theory can rest on:
- An `evidence-entity` (covered)
- A `claim` (not covered — claims have no `document-mentions` relation, they have `claim-source`)
- A `source-document` (not covered — documents have `ingested-at` but staleness means no new citing documents)
- An `entity-link` (not covered — links have `created-at` but no recency measure)

The function also uses `extracted-at` on `document-mentions` as the recency signal, which measures when the mention was extracted (pipeline processing time), not when the new document was published. A document published in 2020 but ingested today would reset the staleness clock despite being old evidence.

**Impact:**

- Theories resting entirely on claims (common in document-heavy investigations) are never flagged as stale regardless of how old the claims are.
- The staleness signal uses extraction time rather than publication time, making the detection misleading.

**Recommendation:**

Change the recency signal from `extracted-at` to `published-at` on the mentioning document:

```typeql
not {
    (mentioned: $e) isa document-mentions;
    (mentioning-document: $doc, mentioned: $e) isa document-mentions;
    $doc has published-at $pub-date;
    $pub-date >= $cutoff;
};
```

Add parallel functions for claim staleness and source-document staleness. For claims, the recency signal is whether any new `claim-source` documents have been published since `$cutoff`.

---

### F-11: `question_has_evidence` uses workspace-id join that can fail silently

- **Category:** Risk
- **Severity:** Medium

**Finding:**

```typeql
fun question_has_evidence($q: research-question) -> bool:
    match
        $q has workspace-id $wid;
        $t isa working-theory, has workspace-id $wid, has theory-status "active";
        (theory: $t) isa theory-evidence-link, has qualification "supports";
    return check;
```

This function finds theories in the same workspace as $q and checks if any have supporting evidence. There is no direct structural link between the question and the theories — the function relies on the `workspace-id` attribute being identical across both entities.

This creates two problems:

1. A workspace can have active theories with evidence that are completely unrelated to question $q (investigating a different sub-question or a tangentially related topic). The function will return `true` for $q even if no evidence specifically supports theories that address $q. "Does this workspace have any active theory with any supporting evidence?" is a much weaker predicate than "does this question have evidence chains connecting to it?"

2. If a `working-theory` was created with the wrong `workspace-id` (a data quality issue that the schema cannot prevent since `workspace-id` is just a string attribute), theories will incorrectly appear to belong to a question's workspace.

The correct structural query would traverse `workspace-anchored-by` to find the workspace, then find theories and steps that are structurally connected to the question via `question-decomposition` or `step-anchored-by`.

**Impact:**

- `detect_unanswered_questions` will underreport unanswered questions (false negatives) in workspaces with multiple research threads.
- An investigator who has gathered evidence for Theory A (which addresses Sub-question 1) will incorrectly see Sub-question 2 as answered.

**Recommendation:**

Add a direct structural link between `working-theory` and `research-question`. The simplest approach: add a `theory-answers-question` relation:

```typeql
relation theory-addresses-question,
    relates addressing-theory,
    relates addressed-question;
```

With this relation, `question_has_evidence` traverses the direct link rather than inferring workspace co-location.

---

### F-12: `detect_abandoned_subquestions` logic is too loose

- **Category:** Risk
- **Severity:** Low

**Finding:**

```typeql
fun detect_abandoned_subquestions($uid: string) -> { research-question }:
    match
        ...
        # And has no theories
        not {
            $q has workspace-id $wid;
            $t isa working-theory, has workspace-id $wid;
            (theory: $t) isa theory-evidence-link;
        };
    return { $q };
```

The "has no theories" check finds theories in the same workspace with any evidence link — not theories specifically addressing this sub-question (same issue as F-11). Additionally, this function uses `or` implicitly: a sub-question is abandoned if it has no reasoning steps AND no workspace theories with evidence. But the two conditions are checked with `and` (both must hold). A sub-question could have reasoning steps that dead-end (steps with no evidence citations) and this function would not surface it as abandoned.

**Impact:**

Low severity on its own but compounds with F-11. Stale branches and abandoned sub-questions are core research process health signals — together these gaps mean the research process patterns category is the weakest section of the inference function suite.

**Recommendation:**

Separate the two conditions into two distinct functions: `detect_unrefined_subquestions` (has no reasoning steps) and `detect_unevidenced_subquestions` (has reasoning steps but no evidence citations in those steps). More precise signals produce more actionable UI.

---

### F-13: `theory-relationship` is not symmetric — `mutually_exclusive` can be stored in either direction

- **Category:** Design Flaw
- **Severity:** Medium

**Finding:**

The `theory-relationship` relation has `primary-theory` and `secondary-theory` roles. The ADR specifies three relationship types: `mutually_exclusive`, `overlaps`, `subsumes`. The schema comment notes that `subsumes` is asymmetric (primary acts on secondary). But `mutually_exclusive` and `overlaps` are symmetric — if T1 mutually excludes T2, T2 mutually excludes T1.

The schema provides no enforcement that symmetric types are stored consistently. The application layer must insert a convention (e.g., always use lower theory-id as primary), but the schema cannot enforce this. Inference functions that traverse `theory-relationship` will miss half of all symmetric relations if insertion is inconsistent.

Functions affected: `detect_shared_evidence`, `detect_shared_claim_evidence` (both check `primary-theory: $t1`). As noted in F-04, this is a source of false negatives.

**Impact:**

Every function that reasons about mutually exclusive or overlapping theories is unreliable if insertion conventions are not perfectly maintained. Given that the extraction pipeline and LLM reasoning layer both write theory relationships, consistent convention maintenance is difficult to guarantee operationally.

**Recommendation:**

For symmetric relationship types, either:
1. Store two relations (both directions) at write time and query either direction.
2. Replace the ordered roles with symmetric roles: `relation theory-relationship, relates theory @card(2)` for symmetric types, and create separate `theory-subsumption` with ordered roles for the asymmetric case.

Option 2 is cleaner. TypeDB 3.x supports role cardinality constraints (`@card(2)` for symmetric binary) that enforce exactly two distinct participants without implied order.

---

### F-14: Missing ADR pattern — `phrase_propagation` has no structural graph support

- **Category:** Gap
- **Severity:** Medium

**Finding:**

The ADR (§5, Framing and Narrative) includes "Phrase propagation: A specific unusual phrase appears in one source first, then migrates to other sources over time." The functions file correctly marks phrase propagation as application-layer (requiring NLP/semantic analysis) and provides `documents_by_date` as a helper.

However, there is no schema support for storing the result of phrase propagation analysis. When the application layer detects that phrase P appeared first in Document A and then in Documents B, C, D, there is no relation type to record this finding in the graph. The finding would need to be stored as a user annotation (free text) or discarded — neither of which enables subsequent graph queries.

The same gap applies to divergent framing: the function `divergent_framing_candidates` surfaces candidates for application-layer semantic comparison, but when the application layer determines that Documents A and B frame Entity E differently, there is no schema type to record "Documents A and B divergently frame E."

**Impact:**

- Structural findings from application-layer NLP analysis cannot be persisted as first-class graph objects.
- Once the application layer identifies phrase propagation or framing divergence, this insight cannot be queried by subsequent inference functions (e.g., to detect whether all theories built on the divergently-framed documents are structurally distinct from theories built on the other documents).
- The investigative workspace has no persistent memory of NLP-derived structural signals.

**Recommendation:**

Add schema types for persisting application-layer structural findings:

```typeql
relation framing-divergence,
    relates divergently-framed-entity,
    relates framing-document @card(2..),
    owns description,
    owns created-at,
    owns user-id;

relation phrase-propagation,
    relates origin-document,
    relates propagated-to @card(1..),
    owns description,  # the propagated phrase
    owns created-at,
    owns user-id;
```

These allow the application layer to write its findings as graph facts, not just return them as query results. Subsequent inference functions can then traverse these relations.

---

### F-15: `workspace_entity_degrees` returns global degrees, not workspace-local degrees

- **Category:** Risk
- **Severity:** Medium

**Finding:**

```typeql
fun workspace_entity_degrees($wid: string) -> { evidence-entity, integer }:
    match
        $ws isa workspace, has workspace-id $wid;
        (workspace: $ws, referenced-evidence: $e) isa workspace-evidence-ref;
        $e isa evidence-entity;
        let $deg = entity_degree($e);
    return { $e, $deg };
```

`entity_degree` counts entity-links across the entire evidence graph for all workspaces belonging to the user. The function returns workspace-local entities but global degrees. This means entity E, referenced by workspace W1 with 2 local connections, will show degree 47 if it has 45 connections in other workspaces. Comparing degrees within W1 to identify coverage gaps will produce meaningless results — entities that are heavily investigated in other contexts will dominate even if they're barely connected within the current workspace.

**Impact:**

- The "coverage gaps" research process pattern (ADR §5) will incorrectly flag as well-connected entities that are well-connected globally but sparse in the local workspace.
- Workspace-level structural analysis cannot be performed correctly.

**Recommendation:**

Add a workspace-scoped degree function:

```typeql
fun entity_degree_in_workspace($e: evidence-entity, $wid: string) -> integer:
    match
        $ws isa workspace, has workspace-id $wid;
        (workspace: $ws, referenced-evidence: $e2) isa workspace-evidence-ref;
        { (subject: $e, object: $e2) isa entity-link; }
        or { (subject: $e2, object: $e) isa entity-link; };
    return count;
```

Then replace the `entity_degree($e)` call in `workspace_entity_degrees` with `entity_degree_in_workspace($e, $wid)`.

---

### F-16: `citation_chain` terminates correctly but its behavior with self-citations is undefined

- **Category:** Risk
- **Severity:** Low

**Finding:**

```typeql
fun citation_chain($start: source-document) -> { source-document }:
    match
        { (citing-document: $start, cited-document: $end) isa citation; }
        or
        { (citing-document: $start, cited-document: $via) isa citation;
          let $end in citation_chain($via); };
    return { $end };
```

TypeDB 3.x uses tabling (memoization) for recursive functions, which correctly terminates circular chains. `detect_circular_citation` relies on this: it calls `citation_chain($doc)` and checks if `$doc` is in the result set.

However, the behavior when a document cites itself (`$start == $end` in the base case) is unspecified. If a document has a self-citation relation (a data quality issue, but not prevented by the schema), the base case `(citing-document: $start, cited-document: $end)` would match with `$start == $end`. `detect_circular_citation` would then flag this document as a cycle participant, which is technically correct but semantically misleading (a self-citation is a data error, not an investigative finding).

More importantly: `citation_chain` includes `$start` in its reachable set (via the $start → $start self-citation path or via `detect_circular_citation`'s exact equality check). This means `detect_circular_citation` will always return every document in any cycle, including the origin document used to call `citation_chain`. This is actually the correct behavior for circular citation detection, but it means the results include the starting document, which may surprise application-layer code expecting only documents other than the start to be returned.

**Impact:**

Low severity. Self-citations are rare in real data but possible. The function behaves as expected for true cycles. The subtlety should be documented for application-layer developers.

**Recommendation:**

Add a schema constraint preventing self-citations (a document cannot cite itself):

```typeql
# In TypeDB 3.x, unique constraints can enforce this:
# This requires application-layer enforcement since TypeDB
# doesn't support general inequality constraints on same-type roles.
```

In practice, enforce at the write layer (CDC worker) that `citing-document != cited-document` before inserting `citation` relations.

---

### F-17: Missing pattern — no inference for retroactive document change detection

- **Category:** Gap
- **Severity:** High

**Finding:**

The ADR (§5, Temporal Patterns) explicitly lists "Retroactive change: Source content changed after publication (when version tracking is available)." The schema stores `content-hash` on `source-document`. The extraction pipeline (Section 1) reads `content_hash` from `raw_content`. But there is no schema mechanism for storing multiple versions of a document or detecting content hash changes.

The schema has no `document-version` entity, no `version-chain` relation, and no inference function for retroactive change detection. The `content-hash` attribute is a point-in-time value. If a document is re-fetched and its content hash changes, the pipeline would overwrite the existing `source-document` node (or create a duplicate). There is no graph structure for "Document A was modified on Date D; here is the hash before and after."

**Impact:**

- One of the ADR's explicitly listed temporal patterns is completely unimplemented.
- The Monitor feature (described in the ADR's positive consequences as "entity-level change detection enabled by evidence lifecycle versioning") cannot detect document content changes — only entity state transitions.
- An investigation involving a document that was silently edited after its claims informed theories will have no structural signal of the edit.

**Recommendation:**

Add a `document-version` entity and a `version-chain` relation:

```typeql
entity document-version,
    owns user-id,
    owns document-id,
    owns content-hash @key,
    owns fetched-at,
    owns version-number value integer;

relation version-chain,
    relates prior-version,
    relates next-version,
    owns changed-at,
    owns change-description;
```

The CDC worker should detect hash changes at re-ingestion and write a new `document-version` node with a `version-chain` relation to the prior version. Add an inference function `detect_retroactively_changed_documents` that returns documents with more than one version node.

---

### F-18: Multi-tenancy enforcement is incomplete — workspace and user scope are inconsistent

- **Category:** Risk
- **Severity:** High

**Finding:**

The schema uses `user-id` as the primary multi-tenancy attribute. Most entities own `user-id`. However, consistency is imperfect:

1. `research-question`, `working-theory`, `reasoning-step`, `user-annotation`, and `llm-interaction` own both `user-id` AND `workspace-id` as string attributes. This redundancy is not enforced: a research-question can have `user-id = "U1"` and `workspace-id = "W2"` where workspace W2 belongs to a different user.

2. `citation` owns `user-id` but the cited-document and citing-document may belong to different users. In a shared evidence library, can User A's citation traversal reach User B's documents? The schema does not prevent this.

3. `provenance`, `supersession`, `negation`, `fabrication-marker`, `recontextualization` own `user-id`, but the roles they connect may have different `user-id` values. A provenance relation linking User A's entity-link to User B's source document is not prevented by the schema.

4. `claim-about`, `claim-source`, `document-mentions`, `question-decomposition`, `reasoning-chain`, `step-evidence-ref`, `step-anchored-by`, `annotation-on`, `interaction-produced` own NO `user-id` at all. User isolation for these relations depends entirely on the user-ids of the entities they connect, not on any direct enforcement.

**Impact:**

- Without application-layer enforcement, cross-user data leakage is possible. An inference function that starts from a user-owned entity and traverses unscoped relations could reach entities owned by other users.
- The inference functions add `has user-id $uid` filters only to entity fetches. If a relation traversal reaches an entity owned by a different user, the function will silently include it in results.
- This is a critical security concern for a multi-tenant SaaS platform.

**Recommendation:**

TypeDB 3.x does not have row-level security built in. For genuine multi-tenant isolation, consider one of:
1. Separate TypeDB databases per user (strong isolation, high operational overhead).
2. Add `user-id` to all relation types (comprehensive but verbose).
3. Enforce multi-tenancy at the API layer: all TypeDB queries are parameterized by `user-id` and the application layer verifies that traversals never cross user boundaries through strict query structure.

Option 3 is pragmatic but requires disciplined API design and cannot be enforced by the schema itself. Document the boundary explicitly in the architecture: "TypeDB does not enforce user isolation; the API layer is the sole enforcement mechanism."

---

### F-19: `extracted-entity` as catch-all will accumulate schema debt

- **Category:** Design Flaw
- **Severity:** Medium

**Finding:**

The extraction pipeline (Section 2.1) maps NER labels to TypeDB entity types. `DATE`, `TIME`, `MONEY`, `PERCENT`, `QUANTITY`, `ORDINAL` all map to `extracted-entity`. This creates a heterogeneous bucket: `$5 billion` and `January 6th` and `47 percent` and `the third quarter` all become `extracted-entity` nodes distinguished only by an `entity-type` string attribute.

The same problem as F-01 (link-type as string) applies here: these are meaningfully different concepts that would benefit from typed distinctions. More practically:
- Temporal values (`DATE`, `TIME`) should probably be attributes on `event` or `claim` nodes, not standalone entities.
- Monetary values (`MONEY`) are typically attributes of claims, not independent investigative entities.
- `extracted-entity` conflates "entity types we haven't modeled yet" (weapon, legislation, technology) with "value types that should be attributes" (dates, amounts, percentages).

The current mapping produces `extracted-entity` nodes that will be connected to `person` and `organization` nodes via `entity-link` with types like `participated_in` and `related_to`. A graph where "Barack Obama" `participated_in` "47 percent" is structurally nonsensical but schema-valid.

**Impact:**

- Graph quality degrades over time as value-type extractions accumulate as entity nodes.
- Entity resolution (Section 3) will attempt to deduplicate `$5 billion` and `$5B` as two references to the same "entity," which is a category error.
- Inference functions that traverse entity-link neighborhoods will traverse links to value-type nodes, producing noisy results in bridge detection, shadowed entity detection, and coverage gap analysis.

**Recommendation:**

Split `extracted-entity` into two types:
1. `named-entity sub evidence-entity` — for entity types not yet modeled as dedicated subtypes (weapon, legislation, technology, product). These are legitimate investigative entities.
2. Keep quantitative values (`MONEY`, `PERCENT`, `QUANTITY`, `DATE`, `TIME`) as `claim` attributes or as literal attribute values on the entities and relations that express them, not as standalone entity nodes.

For the NER pipeline, filter out pure value-type extractions from entity node creation and instead promote them to claim attributes when they appear in attribution contexts ("Goldman Sachs paid `$5 billion`" → the $5 billion is an attribute of the payment claim, not an independent entity).

---

### F-20: Missing pattern — no cross-user entity convergence for shared evidence library

- **Category:** Gap
- **Severity:** Medium

**Finding:**

`detect_entity_convergence` detects when a single user's entity appears across their own multiple workspaces. The ADR (§5, Entity Patterns) includes this as an investigative signal. But the ADR also states: "Surface cross-investigation connections automatically" and "Shared across workspaces. The same evidence can appear in multiple investigations."

If the evidence library is intended to be shared across users (as the ADR implies — "The same evidence can appear in multiple investigations"), then entity convergence across different users' workspaces is a potentially powerful signal: "User B is independently investigating the same entity that User A has been researching." This cross-user convergence is not only absent from the inference functions — it's structurally impossible under the current `user-id` scoping of `workspace-evidence-ref`.

The design seems to intend per-user evidence libraries (`user-id` scoped everywhere), but the ADR's language about shared evidence is ambiguous about whether sharing is within-user (across workspaces) or across-user.

**Impact:**

If the intent is within-user sharing only, this gap is lower severity. If cross-user entity convergence is a product goal (which would be a significant differentiating feature — "someone else is already investigating this"), the current schema has no path to support it.

**Recommendation:**

Clarify the product intent in ADR-0008 §4 (Multi-tenancy): explicitly state whether the evidence library is per-user or shared, and what the privacy model is for cross-user entity convergence (opt-in, anonymized counts, explicit sharing). The schema and inference functions should then be updated to match the decided model.

---

### F-21: Confirmed strengths worth preserving

The following design choices are correct and should be maintained:

- **Category:** Strength — The hyper-relation approach for `provenance` is idiomatic TypeDB and correctly models independent corroboration as multiple `provenance` instances on a single `entity-link`. The extraction pipeline's multi-source corroboration model (Section 4.4) maps cleanly to this design.

- **Category:** Strength — The dual-graph separation (Evidence Graph / Research Graph) with clear connecting tissue via `theory-evidence-link` is architecturally clean. The Research Graph is genuinely mutable and per-workspace while the Evidence Graph accumulates shared facts.

- **Category:** Strength — Lifecycle transitions as first-class relations (not status flag mutations) is the correct design for historical preservation. The ability to query the full transition history of a piece of evidence is essential for the Monitor feature.

- **Category:** Strength — The `or{}` branching in recursive functions (`citation_chain`, `negation_impacted_theories`, `full_theory_impact`) is idiomatic TypeDB 3.x and will benefit from the query planner's branch optimization. The pattern `{ base_case; } or { recursive_case; }` is the correct structure for tabled recursion in TypeDB 3.x.

- **Category:** Strength — The extraction pipeline's decision to use `confidence` as a `double` attribute on `provenance` and `document-mentions` relations (not on entity nodes) correctly models confidence as a property of the extraction event, not of the entity's existence. An entity may be high-confidence in Document A and lower-confidence in Document B — per-provenance confidence captures this correctly.

- **Category:** Strength — The 49 functions cover all 9 ADR pattern categories. The [APP] annotations correctly identify which patterns require application-layer semantic analysis (framing, phrase propagation) vs. which are purely structural. This is a philosophically correct separation that respects the "structural inference only" product principle.

---

## Summary Table

| # | Category | Severity | Finding |
|---|---|---|---|
| F-01 | Design Flaw | High | `entity-link` with string `link-type` attribute vs. typed subrelations |
| F-02 | Design Flaw | High | `source-document` outside `evidence-entity` hierarchy creates gaps |
| F-03 | Design Flaw | Critical | Provenance cannot express multi-hop attribution chains |
| F-04 | Risk | High | `detect_shared_evidence` has direction bias and misses entity-link evidence |
| F-05 | Risk | Medium | `detect_orphan_claims` / `detect_unsourced_claims` are semantic duplicates |
| F-06 | Risk | High | `is_bridge` has incorrect semantics and quadratic complexity |
| F-07 | Gap | Critical | No point-in-time querying of historical graph state |
| F-08 | Gap | Medium | `detect_single_point_of_origin` detects only direct citation, not transitive |
| F-09 | Gap | Medium | `retraction` has no blast-radius function (unlike `negation`) |
| F-10 | Gap | Medium | `detect_stale_evidence` misses claims/links; uses extraction time not publication time |
| F-11 | Risk | Medium | `question_has_evidence` uses workspace-id join, not structural link |
| F-12 | Risk | Low | `detect_abandoned_subquestions` conditions are too loose |
| F-13 | Design Flaw | Medium | `theory-relationship` symmetric types have no direction enforcement |
| F-14 | Gap | Medium | No schema types for persisting NLP-derived structural findings |
| F-15 | Risk | Medium | `workspace_entity_degrees` returns global degrees, not workspace-local |
| F-16 | Risk | Low | `citation_chain` behavior on self-citations is undefined |
| F-17 | Gap | High | No schema support for retroactive document change detection |
| F-18 | Risk | High | Multi-tenancy enforcement is inconsistent across relation types |
| F-19 | Design Flaw | Medium | `extracted-entity` conflates named entities with value types |
| F-20 | Gap | Medium | Cross-user entity convergence intent is ambiguous in schema and ADR |

### Priority order for remediation

1. **F-03** (Critical): Multi-hop provenance — required for attribution chain following described in extraction-pipeline.md §6.3.
2. **F-07** (Critical): Point-in-time querying — required for the Monitor feature and temporal investigation.
3. **F-17** (High): Document version tracking — required for retroactive change detection pattern.
4. **F-18** (High): Multi-tenancy consistency — security concern for production deployment.
5. **F-01** (High): Typed subrelations — performance and type safety at scale.
6. **F-02** (High): `source-document` in hierarchy — functional gaps in lifecycle and theory functions.
7. **F-04** (High): `detect_shared_evidence` logic errors — incorrect analytical output.
8. **F-06** (High): `is_bridge` semantics and complexity — incorrect and expensive.
9. **F-08** / **F-09** / **F-10** / **F-11** / **F-13** / **F-14** / **F-15** / **F-19**: Medium-severity gaps and risks, addressable in a second pass.

---

*Review completed against schema commit state as of 2026-03-11.*
