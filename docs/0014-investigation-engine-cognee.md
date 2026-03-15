# ADR-0014: Investigation Engine with Cognee Knowledge Memory

- **Status:** Accepted
- **Date:** 2026-03-13
- **Deciders:** Core team
- **Technical Story:** Replace TypeDB + Rust research pipeline with Cognee-backed Python investigation engine
- **Supersedes:** ADR-0008 (Knowledge Graph Architecture with TypeDB), ADR-0009 (Multi-Phase Research Engine Pipeline)
- **Superseded by:** ADR-0015 (Three-Mode Architecture — Inquiry, Research, Investigation)

## Context

Veracity is an evidence-first AI research engine. Its product promise is to give ordinary people the investigative power of a professional analyst — tracing claims to sources, detecting narrative framing, surfacing contradictions, and building structured understanding from noisy information.

### What changed since ADR-0008 and ADR-0009

The research pipeline (ADR-0009) was designed as a six-phase pipeline writing to TypeDB. Implementation revealed that:

1. **The pipeline was implemented as single-pass search + LLM summarization.** Six research "modes" (Research, Deep Research, De-Fluff, Primary Source, Compare Narratives, Corpus) each ran one SearXNG search, took 10 results, and asked an LLM to summarize with a different system prompt. This produced a search aggregator, not a research engine.

2. **TypeDB added complexity without delivering value.** The 54 inference functions (circular citation detection, cascading negation, corroboration analysis) are powerful structural reasoning, but they require manually-extracted, well-structured graph data to reason over. The extraction pipeline that would feed them was never built. Meanwhile, LLM-based analysis can perform the same reasoning dynamically, improving as models improve.

3. **The knowledge layer needs vector + graph.** Investigation requires both semantic search ("find sources that discuss similar topics") and structural traversal ("trace this claim to its origin"). TypeDB only does structural queries. A separate vector store would mean managing two systems that must stay synchronized.

4. **LLM orchestration belongs in Python.** The AI/ML ecosystem — agent frameworks, embedding models, LLM libraries, Cognee itself — is overwhelmingly Python. Building investigation agents in Rust means fighting the ecosystem instead of leveraging it.

5. **The application is not live.** There are no users, no production data, no migration concerns. This is the right moment for a clean architectural correction.

### What stays from ADR-0008 and ADR-0009

The product philosophy and pipeline design are correct. The specific technology choices are what change.

**Preserved from ADR-0008:**
- No credibility judgments. The system never evaluates whether a source is trustworthy or a claim is true. It shows the shape of evidence. The user decides what it means.
- Structural reasoning only. Inference detects connections, conflicts, gaps, patterns. Not truth.
- Multiple working theories with equal standing. Never collapsed prematurely.
- Evidence lifecycle (active, superseded, retracted, negated, fabricated, recontextualized).
- Provenance on every relationship.
- Multi-tenancy with user-level separation.
- The full inference catalog: citation structure, temporal patterns, entity patterns, framing/narrative, evidence integrity, conflict detection, gap detection, theory-level reasoning, research process patterns.

**Preserved from ADR-0009:**
- Six-phase pipeline concept: Decompose → Search & Gather → Extract → Structural Analysis → Synthesize Theory → Present & Iterate.
- Streaming results as phases complete.
- Artifacts persist across sessions. Future research draws on prior extractions.
- Deterministic extraction before LLM extraction.
- Conversational iteration that can re-enter any phase.

### Why Cognee

[Cognee](https://github.com/topoteretes/cognee) is an open-source AI memory engine that combines graph, vector, and relational storage in a unified system. It provides:

- **Graph + Vector hybrid search.** 14 retrieval modes including graph completion (find relevant subgraph via vector similarity, then traverse structurally). This is exactly what investigation needs.
- **Automatic entity/relationship extraction.** The `cognify` pipeline uses LLMs to extract entities and relationships from documents — the Content Extractor agent we need.
- **Adaptive memory.** The `memify` operation refines the graph over time: pruning stale nodes, strengthening frequent connections, adding derived facts. Knowledge evolves.
- **Custom data models.** Pydantic-based DataPoint classes with ontology grounding. Domain-specific schemas without a custom query language.
- **Multi-tenancy.** Dataset-level isolation with permission controls.
- **Production proven.** 1M+ pipelines/month, 70+ companies, Apache 2.0, $7.5M funded.

### Why not keep TypeDB alongside Cognee

The application is not live. Running two knowledge systems (TypeDB for existing features, Cognee for new investigation) creates:
- Double operational complexity.
- Two schema models that drift apart.
- Leftover code paths that accumulate as technical debt.
- An artificial boundary between "old features" and "new features" that constrains design.

Clean cut. One knowledge layer. Build forward.

## Decision

### 1. Python investigation engine as a separate service

The investigation engine is a standalone Python service running in its own Docker container. It owns all investigation logic, LLM orchestration, knowledge storage, and analysis.

The Rust API server (axum) handles authentication, real-time connections (SSE/WebSocket), feed management, and CRUD operations against PostgreSQL. It proxies investigation requests to the Python service via HTTP.

```
Client (Web / Desktop / Mobile)
        │
        ↓
┌──────────────────────────────────┐
│  Rust API (axum)                 │
│  Auth · SSE · Feeds · CRUD      │
│  Proxies /investigate/* →        │
└──────────┬───────────────────────┘
           │ HTTP
           ↓
┌──────────────────────────────────┐
│  Investigation Engine (Python)   │
│                                  │
│  Orchestrator (LLM agent)        │
│  Investigation Agents            │
│  Cognee Knowledge Engine         │
│  SearXNG Client                  │
│  Content Scraper                 │
└──────────────────────────────────┘
```

### 2. LLM orchestrator with free reasoning

The orchestrator is an LLM agent, not a fixed code pipeline. It receives the user's query, thinks about what needs to be investigated, and has tools it can call:

- `search_web(query)` — SearXNG search
- `scrape_url(url)` — Full article extraction
- `add_to_knowledge(content)` — Cognee `add` + `cognify`
- `search_knowledge(query)` — Cognee hybrid search (graph + vector)
- `refine_knowledge()` — Cognee `memify`
- `extract_claims(text)` — LLM-powered claim extraction
- `cross_reference(claims)` — Check claims against knowledge graph
- `analyze_narrative(sources)` — Detect framing differences
- `build_timeline(events)` — Chronological ordering

The orchestrator decides when to search more, when to scrape deeper, when analysis is needed, and when it has enough to synthesize. The code provides tools; the LLM provides judgment. As models improve, the orchestrator's reasoning improves without code changes.

Investigation depth is controlled by how much latitude the orchestrator gets:
- **Quick Check**: Orchestrator gets a small tool budget (1-2 search passes, no scraping). Fast factual lookups.
- **Investigation**: Full tool access. The default for substantive queries.
- **Deep Investigation**: Full tool access + iterative refinement. Orchestrator identifies gaps and keeps investigating until confidence thresholds are met or diminishing returns.

### 3. Cognee as the unified knowledge layer

All knowledge storage flows through Cognee:

- **Graph store** (Neo4j or Kuzu): Entities, relationships, evidence chains, working theories.
- **Vector store** (LanceDB or Qdrant): Embeddings for semantic search across all knowledge.
- **Relational store** (PostgreSQL): Document provenance, chunks, metadata.

Custom DataPoint types model the Veracity domain:

```python
class Claim(DataPoint):
    text: str
    status: ClaimStatus  # verified, disputed, unverified, opinion
    confidence: float
    source_refs: list[str]
    evidence_chain: list[EvidenceLink]
    metadata: dict = {"index_fields": ["text"]}

class Source(DataPoint):
    url: str
    title: str
    full_text: str
    source_type: SourceType
    credibility_indicators: dict  # structural, not judgmental
    metadata: dict = {"index_fields": ["title", "full_text"]}

class NarrativeFrame(DataPoint):
    label: str
    emphasis: list[str]
    omissions: list[str]
    source_refs: list[str]
    metadata: dict = {"index_fields": ["label"]}

class WorkingTheory(DataPoint):
    statement: str
    reasoning_chain: str
    evidence_links: list[TheoryEvidenceLink]
    status: TheoryStatus  # active, refined, abandoned
    metadata: dict = {"index_fields": ["statement"]}
```

### 4. Investigation pipeline (six phases, agent-executed)

The six-phase structure from ADR-0009 is preserved. What changes is that the orchestrator LLM drives the pipeline dynamically rather than code executing fixed stages.

**Phase 1 — Decompose:** The orchestrator breaks the query into sub-questions, identifying entity types, evidence requirements, and inquiry scope. Sub-questions become investigation anchors in Cognee.

**Phase 2 — Search & Gather:** The orchestrator dispatches parallel searches via SearXNG for each sub-question. It also queries Cognee for relevant prior knowledge. Full article text is scraped for top sources (quality over speed).

**Phase 3 — Extract:** Content flows through Cognee's `cognify` pipeline for automatic entity/relationship extraction. Additional LLM-powered claim extraction identifies assertions, attributions, and evidence metadata. Deterministic NER runs first (preserved from ADR-0009).

**Phase 4 — Structural Analysis:** Analysis agents query the knowledge graph for patterns from ADR-0008's inference catalog:
- Citation structure (single-point-of-origin, circular citation, orphan claims)
- Temporal patterns (coordinated publication, anachronistic evidence)
- Entity patterns (convergence, bottlenecks, shadowed entities)
- Framing and narrative (divergent framing, omission patterns, phrase propagation)
- Evidence integrity (cascading negation, single-source dependency, corroboration independence)
- Conflict detection (contradictory claims, timeline inconsistencies)
- Gap detection (unsourced claims, uncorroborated entities, one-sided evidence)

These analyses are implemented as agent tools that query Cognee's graph + vector hybrid search, not as database-level inference functions. This means they can use LLM reasoning to detect subtle patterns that rigid rules would miss, while improving as models improve.

**Phase 5 — Synthesize:** The synthesis agent assembles findings into:
- Working theories (multiple, with equal standing)
- Evidence chains (claim → supporting sources → primary origin)
- Structural observations (patterns detected, not interpreted)
- Confidence indicators (per-claim, based on corroboration structure)
- Gaps and open questions

Theories are written to Cognee as WorkingTheory DataPoints linked to evidence.

**Phase 6 — Present & Iterate:** Results stream to the client as phases complete. The user can:
- Drill into any claim to see its evidence chain
- Challenge a theory (re-enters Phase 5)
- Request deeper investigation on a thread (re-enters Phase 2)
- Decompose a new angle (re-enters Phase 1)
- Annotate evidence or add notes (written directly to Cognee)

### 5. What the user sees

The frontend presents an intelligence briefing, not a markdown blob:

- **Executive Summary** with confidence indicators per claim
- **Key Claims** tagged as Verified / Disputed / Unverified / Opinion, each expandable to show evidence chain
- **Narrative Map** showing how different sources frame the story
- **Timeline** of chronologically extracted events
- **Evidence Board** (replaces flat sources list) — sources grouped by type and reliability tier, with descriptions, provenance labels, and citation counts
- **Gaps** — what the investigation couldn't find or verify
- **Follow-up Suggestions** — specific next questions to investigate

The user navigates with zoom/pan semantics:
- **Zoom out**: Executive summary, key stats, confidence overview
- **Zoom in**: Individual claim → evidence chain → raw source text
- **Pan**: Move across claims, narratives, timeline, sources without losing context
- **Lens toggle**: View the same evidence through different analytical perspectives (claims view, source map, timeline, raw sources)

Investigation depth is the zoom preset:
- **Quick Check**: Zoomed out. Fast, factual.
- **Investigation**: Mid-zoom. The default.
- **Deep Investigation**: Maximum zoom. Iterative, thorough.

### 6. What gets removed from the Rust codebase

- `crates/typedb/` — TypeDB driver wrapper. Replaced by Cognee.
- `crates/cdc-worker/` — PostgreSQL → TypeDB CDC pipeline. Replaced by Cognee's ingestion.
- `crates/migrate/` — TypeDB schema deployment. Replaced by Cognee's schema management.
- `crates/service/src/research/` — Single-pass research modes. Replaced by investigation engine.
- `crates/api/src/query_router/` — TypeDB read/write queries. Replaced by Cognee queries in Python.
- `schemas/typedb/` — TypeQL schema and functions. Domain model moves to Cognee DataPoints.
- TypeDB from `docker-compose.yml`.

### 7. Multi-tenancy

Cognee's dataset-level isolation handles user separation. Every investigation, every DataPoint, every evidence chain is scoped to the user's identity. The Rust API passes the authenticated user ID to the investigation engine, which scopes all Cognee operations accordingly.

### 8. PostgreSQL role

PostgreSQL remains the operational database for:
- User accounts and authentication
- Subscriptions, feed configurations
- App settings
- Raw article content storage (articles table)

Cognee uses PostgreSQL as its own relational store for document provenance and chunk management. This may be the same PostgreSQL instance or a separate one, depending on operational preference.

## Consequences

### Positive

- **Graph + Vector in one system.** Semantic search and structural traversal without managing two databases.
- **Automatic extraction.** Cognee's `cognify` handles entity/relationship extraction, reducing custom extraction code.
- **Adaptive memory.** Knowledge improves over time via `memify`, unlike static graph databases.
- **LLM ecosystem access.** Python investigation agents can use any AI library, framework, or model without FFI friction.
- **Clean architecture.** Rust does what it's best at (fast serving, auth, real-time). Python does what it's best at (AI, knowledge processing, LLM orchestration).
- **No legacy code.** Clean cut means no compatibility shims, no dual-system maintenance, no gradual migration debt.
- **Future-proof.** As LLMs improve, the orchestrator and analysis agents improve automatically. No rewriting database-level inference functions.

### Negative

- **Two services to deploy.** The investigation engine adds a Docker container and inter-service communication.
- **Cross-language boundary.** Rust ↔ Python communication adds serialization overhead and debugging complexity.
- **Cognee maturity risk.** Cognee is younger than TypeDB. May encounter limitations or bugs in production use cases.
- **TypeDB investment lost.** ~1,300 LOC in the driver wrapper, 1,427 LOC in schema + functions, 4,122 LOC in query router. This work is discarded.
- **New learning curve.** Team must learn Cognee's data model, pipeline concepts, and retrieval modes.

### Risks

- **Cognee's custom data model flexibility** may not perfectly map all of ADR-0008's inference patterns (hyper-relations, evidence lifecycle state transitions as first-class relationships). Must validate during implementation that the domain model is expressible.
- **Inter-service latency** between Rust API and Python engine must be kept low for streaming investigation results. SSE proxy must forward events with minimal buffering.
- **Cognee's multi-tenancy** must be validated against Veracity's security requirements. The QueryBuilder's compile-time-enforced user-id scoping in the TypeDB wrapper was a strong security boundary. Cognee's dataset isolation must provide equivalent guarantees.
- **Investigation agent quality** depends on LLM capability. Weak models in the orchestrator produce poor investigation strategies. Minimum model requirements must be defined per agent role.
