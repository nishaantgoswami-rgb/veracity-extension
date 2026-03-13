# ADR-0009: Multi-Phase Research Engine Pipeline

- **Status:** Superseded
- **Date:** 2026-03-11
- **Deciders:** Core team
- **Technical Story:** Structured LLM pipeline for the Engine layer that drives the research process
- **Supersedes:** None
- **Superseded by:** ADR-0014 (Investigation Engine with Cognee Knowledge Memory)

## Context

Veracity's Engine is the invisible intelligence layer that powers search, synthesis, monitoring, and analysis. It is not a chat assistant — it is a research machine that structures information, surfaces patterns, and builds a persistent knowledge artifact over time.

Currently, `research.rs` returns hardcoded markdown templates. No LLM is called to synthesize answers, and no knowledge graph artifacts are produced. The system is a stub.

The surrounding infrastructure is ready:

- The LLM provider abstraction exists with support for 17+ providers.
- Analysis traits (`DeFluffer`, `FactExtractor`) are defined but not wired into the research flow.
- TypeDB and the Evidence Graph / Research Graph architecture are defined in ADR-0008.
- PostgreSQL handles raw content storage.
- SearXNG is available for web search.

The research process flow defined in ADR-0008 describes the intended behavior:

> User presents a query → LLM gathers information → LLM presents a working theory → user and LLM iterate → theory solidifies → hard facts become evidence (Evidence Graph), reasoning becomes the Research Graph.

What is missing is the concrete pipeline that executes this flow — the sequence of phases, their inputs and outputs, the artifact contracts between them, and the rules for iteration.

OpenFang's Researcher Hand demonstrates the value of multi-phase operational prompts over single-shot LLM calls: decomposing a question before searching produces better sub-questions; extracting before synthesizing produces grounded theories rather than confabulations. A single prompt asking an LLM to "research X" collapses all of this into one unchecked step.

The pipeline must integrate with ADR-0008 at both ends: extraction feeds the Evidence Graph, theory construction feeds the Research Graph.

## Decision

The Engine executes research as a six-phase pipeline. The first pass through all six phases runs automatically. After the first pass, iteration is conversational and user-driven, and may re-enter the pipeline at any phase.

### Phase 1: Decomposition

The LLM receives the user's question and breaks it into a set of focused sub-questions. For each sub-question it identifies:

- The entity types likely to be relevant (person, organization, event, location, document, claim).
- What evidence would constitute an answer (a document asserting X, a dated record of Y, a relationship between A and B).
- The scope of the inquiry (narrow factual, broad contextual, temporal, relational).

**Output:** A decomposition manifest — a structured list of sub-questions, each with an inquiry anchor node written to the Research Graph in TypeDB. These anchors are the skeletal frame that subsequent phases attach artifacts to.

**Principle:** The quality of decomposition determines the quality of everything downstream. A vague sub-question produces vague search results, which produce vague extractions, which produce vague theories. This is the phase where minimum model capability requirements matter most.

### Phase 2: Search and Gather

For each sub-question from the decomposition manifest, the Engine searches:

- SearXNG (web search).
- User-provided sources (uploaded documents, linked feeds).
- The existing Evidence Graph in TypeDB (prior research artifacts from this or other workspaces that touch the same entities).

Raw article and document content is stored in PostgreSQL. Each piece of raw content is linked to the sub-question anchor that prompted its retrieval. Deduplication is applied before storage — the same URL or content hash is not stored twice.

**Output:** A set of raw content records in PostgreSQL, each tagged with the sub-question anchor that sourced it.

### Phase 3: Extract

Extraction runs in two layers, following the project principle of deterministic before LLM:

**Layer 1 — Deterministic extraction (NER):** Regex and rule-based named entity recognition over raw text. Extracts:
- Named entities: persons, organizations, locations, dates, monetary values.
- Structural signals: "according to," citation markers, publication dates, author attribution.

This layer is fast, cheap, and produces no hallucinations. It runs before any LLM call.

**Layer 2 — LLM extraction:** The LLM receives the raw text and the deterministic extraction output. It extracts:
- Relationships between entities identified in Layer 1.
- Claims made in the text, with the entity they concern.
- Coreferences (resolving "he," "the company," "the official" to named entities).
- Evidence metadata: whether the document asserts, denies, qualifies, or is silent on each claim.

**Output:** Extracted entities, relationships, and claims flow to TypeDB via CDC, populating the Evidence Graph. Each extracted artifact carries provenance back to the raw content record in PostgreSQL. This phase executes the extraction side of ADR-0008's polyglot persistence contract.

### Phase 4: Structural Analysis

With the Evidence Graph populated, TypeDB inference rules fire automatically. The Engine then queries the graph for patterns relevant to the active inquiry. The full inference catalog from ADR-0008 is available; the Engine queries for:

- **Citation structure:** Single-point-of-origin, circular citation, orphan claims.
- **Temporal patterns:** Coordinated publication, anachronistic evidence, evidence staleness.
- **Entity patterns:** Entity convergence, network bottlenecks, shadowed entities, missing actors.
- **Framing and narrative:** Divergent framing across sources, omission patterns, phrase propagation.
- **Evidence integrity:** Cascading negation blast radius, single-source dependency, corroboration independence.
- **Conflict detection:** Contradictory claims, timeline inconsistencies, attribute conflicts.
- **Gap detection:** Unsourced claims, uncorroborated entities, one-sided evidence.

**Output:** A structural analysis report — a list of pattern observations from the inference catalog, each linked to the specific graph nodes that produced it. This report is not interpretation. It is a structural readout. No observation is labeled "suspicious" or "credible."

### Phase 5: Synthesize Theory

The LLM receives the decomposition manifest, the structural analysis report, and a summary of the entities and relationships in the Evidence Graph. It proposes one or more working theories.

Each theory:
- Is expressed as an interpretation of the evidence gathered, not as a statement of fact.
- Is linked in the Research Graph to the evidence nodes that support it, with qualified relationships: `supports`, `weakens`, `inconclusive`.
- Is accompanied by the LLM's reasoning chain — not "this is true" but "based on the evidence gathered, here are possible interpretations, and here is what each rests on."

Multiple theories are supported with equal standing. The LLM is instructed not to collapse competing interpretations prematurely. Where structural analysis surfaces contradictions or gaps, the LLM is expected to reflect those in the theories rather than paper over them.

**Output:** One or more working theory nodes written to the Research Graph in TypeDB, each with a reasoning chain and evidence links. The Research Graph now contains the full first-pass research artifact.

### Phase 6: Present and Iterate

The user receives:
- The working theories, with their reasoning chains.
- The evidence map — entities, relationships, and the sources they came from.
- The structural observations from Phase 4.
- Open inquiry anchors — sub-questions for which no satisfying evidence was found.

The first pass is complete. From this point, research continues through conversational iteration:

- User pushes back on a theory → re-enters Phase 5 with the user's objection as additional context.
- User requests more research on a thread → re-enters Phase 2 with a targeted query, then Phase 3 and Phase 4 over new content, then Phase 5 with updated graph state.
- User identifies a new angle → re-enters Phase 1 to decompose the new angle, then proceeds through all subsequent phases.
- User annotates evidence or adds their own notes → written directly to the Research Graph without re-running LLM phases.

The pipeline is not a fixed waterfall. Any phase can be re-entered. Completed artifact from prior runs persist — re-running Phase 3 over new content does not discard previously extracted entities.

### Streaming

Results stream to the client as phases complete. The client does not wait for all six phases to finish before displaying output. Phase 2 results (sources found) stream as they are gathered. Phase 3 results (entities extracted) stream as documents are processed. Phase 5 results (theories) stream as the LLM generates them.

### Artifact Contracts

| Phase | Writes to | Reads from |
|---|---|---|
| Decomposition | TypeDB (Research Graph — inquiry anchors) | — |
| Search & Gather | PostgreSQL (raw content) | TypeDB (Evidence Graph — existing entities) |
| Extract | TypeDB (Evidence Graph — entities, relations, claims) | PostgreSQL (raw content) |
| Structural Analysis | — (read-only query) | TypeDB (Evidence Graph — inference results) |
| Synthesize Theory | TypeDB (Research Graph — theories, reasoning chains) | TypeDB (Evidence Graph + inference results) |
| Present & Iterate | TypeDB (Research Graph — annotations, user input) | TypeDB (both graphs) |

### Multi-tenancy

All graph writes are scoped to the user's identity per ADR-0008's multi-tenancy model. A user's inquiry anchors, extracted evidence, and working theories are not visible to other users unless explicitly shared.

## Consequences

### Positive

- Structured pipeline produces richer results than single-shot prompts — each phase adds a layer of structure that the next phase can reason over.
- Each phase is independently testable. Phase 3 (extraction) can be evaluated against known entity sets. Phase 4 (structural analysis) can be verified against constructed graph fixtures. Phase 5 (theory synthesis) can be evaluated against held-out evidence.
- Artifacts persist in PostgreSQL and TypeDB after the pipeline completes. Future research queries touching the same entities can draw on prior extractions without re-processing.
- Multiple working theories with equal standing prevent premature convergence — a structural property of the system, not a prompt instruction that can be talked around.
- Streaming provides a responsive UX: the user sees sources appearing, then entities, then structural observations, then theories — rather than a long wait followed by a wall of text.
- The deterministic-before-LLM extraction order (Phase 3) reduces hallucination surface. The LLM extracts relationships between entities the NER layer already confirmed exist in the text.

### Negative

- Multi-phase pipeline is more complex to implement and debug than a single LLM call. Phase orchestration, error recovery, and state management between phases require careful engineering.
- LLM costs multiply. A research query invokes at minimum three LLM calls (Decomposition, Extract Layer 2, Synthesize Theory), and more with iteration. Cost per research session is significantly higher than single-shot approaches.
- Partial failures must not discard completed work. If Phase 5 fails after Phase 3 has written to TypeDB, the extracted evidence must be preserved and Phase 5 must be retryable. Error handling strategy must be designed around this constraint.
- CDC sync between PostgreSQL and TypeDB introduces eventual consistency. Phase 4 queries the graph immediately after Phase 3 extraction — there may be a lag before TypeDB reflects all extracted entities. The pipeline must account for this with appropriate synchronization.

### Risks

- LLM quality varies significantly by provider. A weak model in Phase 1 (Decomposition) produces poor sub-questions that cascade through all subsequent phases — poor sub-questions produce poor search queries, poor search queries produce irrelevant content, irrelevant content produces sparse extractions, sparse extractions produce weak theories. Minimum model capability requirements must be defined per phase. Decomposition and Theory Synthesis require the strongest models; deterministic NER in Phase 3 Layer 1 requires none.
- The boundary between structural observation and interpretation in Phase 4's output must be maintained carefully. If the structural analysis report includes language that implies credibility judgments ("this source is suspicious"), Phase 5's LLM synthesis will amplify those judgments into the theories. Phase 4 output must be reviewed against ADR-0008's product philosophy constraint: structural reasoning only, no credibility judgments.
- As the Evidence Graph grows across users and time, Phase 2's query of existing graph entities may surface connections from other users' workspaces unless multi-tenancy boundaries are strictly enforced. The shared Evidence Graph (per ADR-0008) requires careful access control — extracted entities are shared, but provenance and workspace linkage remain scoped.
