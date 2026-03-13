# ADR-0008: Knowledge Graph Architecture with TypeDB

- **Status:** Superseded
- **Date:** 2026-03-11
- **Deciders:** Core team
- **Technical Story:** Unified knowledge graph for evidence tracking, research reasoning, and structural inference
- **Supersedes:** ADR-0003 (Local-first storage via SQLite — architecture is now server-side only)
- **Superseded by:** ADR-0014 (Investigation Engine with Cognee Knowledge Memory)

## Context

Veracity is an AI-native investigative workspace for evidence-based knowledge work. The core product promise is to redefine the research process, making it accessible for everyday non-domain-experts to edify themselves through evidence.

The system needs a knowledge representation layer that can:

1. Track entities, relationships, and evidence extracted from sources
2. Model the user's evolving research process — including multiple parallel working theories
3. Detect structural patterns (conflicts, gaps, single-point-of-origin, framing differences) without making credibility judgments
4. Handle evidence lifecycle (superseded, retracted, negated, fabricated, recontextualized)
5. Maintain provenance on every relationship (hyper-relations)
6. Surface cross-investigation connections automatically
7. Reason over evidence structure as it changes over time

Traditional relational databases (SQLite, PostgreSQL) cannot express the traversal, inference, and polymorphic query patterns required. A purpose-built knowledge graph engine with native reasoning is essential.

### Evaluated alternatives

- **Neo4j**: Mature property graph with Cypher. Strong traversal but no native type-theoretic reasoning or inference engine. JVM-dependent.
- **SurrealDB**: Rust-native, multi-model (document + graph + relational). Graph capabilities still maturing. No native inference.
- **SQL adjacency tables + recursive CTEs**: Lightweight, no new dependency. Inadequate for the depth of traversal, inference, and polymorphic querying required. A hack, not a foundation.
- **TypeDB**: Type-theoretic schema with native reasoning, polymorphic queries, hyper-relations (relations on relations). Strongest fit for schema-enforced structural inference over evidence.

### Product philosophy constraints

- **No credibility judgments.** The system never evaluates whether a source is trustworthy or a claim is true. Traditional media collapsed by positioning themselves as arbiters of truth. Veracity does not repeat that pattern.
- **Structural reasoning only.** Inference rules detect connections, conflicts, gaps, patterns, and changes. The user — optionally assisted by the LLM — draws their own conclusions.
- **Multiple working theories.** The system supports parallel hypotheses with equal standing. It never collapses them into a single answer unless the user decides to.

## Decision

### 1. TypeDB as the knowledge graph engine

Use TypeDB (latest version, self-hosted) as the knowledge graph and reasoning engine. Deploy alongside PostgreSQL in the existing Docker Compose infrastructure.

### 2. Server-side only architecture

All graph operations happen server-side. Desktop, mobile, and web applications are thin clients consuming the same API. This eliminates embedded database constraints and enables heavy model inference for entity extraction.

This supersedes ADR-0003 (local-first SQLite). SQLite may still be used for client-side caching but is no longer the primary data store.

### 3. PostgreSQL + TypeDB polyglot persistence

- **PostgreSQL**: Operational data — user accounts, authentication, subscriptions, payments, rate limits, feed configurations, app settings, raw article content storage.
- **TypeDB**: Knowledge data — entities, relationships, evidence lifecycle, working theories, research process, inference rules.
- **CDC pattern**: PostgreSQL is the write path for article ingestion. Extracted entities and relationships sync to TypeDB. (Pattern proven in production in the Yantra project.)
- **Query router**: Directs queries to the appropriate database based on type — CRUD and full-text search to PostgreSQL, graph traversal and inference to TypeDB.

### 4. Two interlinked graphs

#### Evidence Graph
- Contains entities, documents, relationships, and citations extracted from sources.
- **Temporally versioned.** Evidence has lifecycle states: `active`, `superseded`, `retracted`, `negated`, `fabricated`, `recontextualized`.
- **State transitions are first-class relationships.** "Evidence X was negated by Evidence Y on this date" is modeled as a graph relation, not a status flag.
- **Historical states are preserved.** The graph remembers what was believed and when. Prior states are never deleted.
- Shared across workspaces. The same evidence can appear in multiple investigations.

#### Research Graph
- Contains user queries, multiple parallel working theories, reasoning chains, LLM interactions, and user annotations.
- Per-workspace. Mutable as the user's thinking evolves.
- Theories link to evidence with qualified relationships: `supports`, `weakens`, `inconclusive`.
- Theories relate to each other: `mutually_exclusive_with`, `overlaps_with`, `subsumes`.
- The LLM helps maintain and compare theories but never collapses them prematurely.

#### Connective tissue
- Every relationship has provenance via hyper-relations ("A is connected to B according to Source C, paragraph 3").
- The user's question or hypothesis anchors the research graph; evidence orbits the inquiry.
- Evidence lifecycle changes trigger theory reassessment through inference rules.

### 5. Inference rules — structural only

All inference rules operate on evidence structure, never on credibility or truth. The system shows the shape of evidence. The user decides what it means.

#### Citation structure
- **Single-point-of-origin**: Multiple articles supporting a claim all trace back to one original source. Appears as broad agreement but is structurally a single source echoed.
- **Citation cascade timing**: Source A publishes, Sources B, C, D follow within a tight window with substantially similar content. The graph surfaces the temporal pattern.
- **Circular citation**: A cites B, B cites C, C cites A. Appears as independent corroboration but is a closed loop.
- **Orphan claims**: Assertions appearing in articles with zero attribution — no "according to," no citation, no linked source.

#### Temporal patterns
- **Coordinated publication**: Multiple unrelated sources publish about the same entity/event within an unusually tight window.
- **Anachronistic evidence**: A claim is dated before the evidence cited to support it. The timeline doesn't work structurally.
- **Evidence staleness**: A working theory rests on evidence with no recent corroboration.
- **Retroactive change**: Source content changed after publication (when version tracking is available).

#### Entity patterns
- **Entity convergence**: An entity appears across multiple independent workspaces/investigations, surfaced automatically.
- **Network bottleneck**: Removing one entity disconnects large graph clusters. Structurally significant bridge node.
- **Shadowed entities**: Entities mentioned in many documents but never as the primary subject — always peripheral.
- **Missing actors**: Events that logically require participants (approver, signer, funder) but no entity fills that role in the evidence.

#### Framing and narrative
- **Divergent framing**: Multiple sources describe the same event with different language and framing. Entity + event overlap detected with divergent descriptions.
- **Omission patterns**: Sources covering the same topic but an entity present in some is conspicuously absent from others.
- **Phrase propagation**: A specific unusual phrase appears in one source first, then migrates to other sources over time.

#### Evidence integrity
- **Cascading negation**: When evidence is negated, trace the impact through everything that depended on it — other evidence, theories, reasoning chains. Surface the full blast radius.
- **Single-source dependency**: A working theory depends on one piece of evidence. Structurally fragile.
- **Corroboration independence**: A claim supported by N documents from M independent organizations. The graph shows count and independence separately.
- **Contradictory evidence ratio**: For a given claim, the distribution of supporting vs contradicting documents — shown as structure, not probability.

#### Conflict detection
- **Contradictory claims**: Two documents making opposing assertions about the same entity.
- **Timeline inconsistencies**: Event dates that don't align across sources.
- **Entity attribute conflicts**: Different sources assign different properties to the same entity (e.g., different titles, affiliations, dates).

#### Gap detection
- **Unsourced claims**: Claims with no evidence chain at all.
- **Uncorroborated entities**: Entities mentioned by only a single source.
- **One-sided evidence**: All evidence for a claim originates from the same publisher, author, or organization.

#### Theory-level reasoning
- **Shared evidence**: Mutually exclusive theories that both rely on the same evidence — structurally they may not be as different as they appear.
- **Exclusive evidence**: Evidence that supports one theory but directly contradicts another. These are the decisive structural pieces.
- **Theory completeness**: Which of the user's original questions have evidence chains connecting to them, and which remain open with no evidence gathered.
- **Confirmation drift**: All recently gathered evidence aligns with the leading theory; zero disconfirming evidence exists in the graph. Structural observation of one-directional evidence.
- **Cascading theory impact**: When underlying evidence changes state (negated, superseded), surface which theories are affected and how.

#### Research process patterns
- **Stale branches**: Lines of inquiry that were active but stopped while the rest of the research continued. Something was abandoned.
- **Coverage gaps**: Structural unevenness — some entity types or areas are well-mapped while others have minimal representation.

### 6. Multi-tenancy

User-level separation on every entity and relationship in TypeDB. Each user's evidence and research graphs are scoped to their identity.

### 7. Research process flow

1. User presents a query to the LLM.
2. LLM gathers information from the web or user-provided sources.
3. LLM presents a working theory with reasoning behind it.
4. User and LLM iterate — back-and-forth discussion, additional research, refinement.
5. Working theory solidifies through this process.
6. Hard facts become evidence (Evidence Graph). The working theory and reasoning chain become the research process model (Research Graph).

## Consequences

### Positive
- TypeDB's type-theoretic schema enforces valid relationship patterns at the database level.
- Native reasoning engine handles inference without application-level graph traversal code.
- Hyper-relations model provenance naturally (relations about relations).
- Polymorphic queries enable abstract questions ("what evidence relates to this entity?") without enumerating relationship types.
- Evidence lifecycle versioning enables the Monitor feature with entity-level change detection.
- Multiple working theories as first-class objects reflect how real investigation works.

### Negative
- TypeDB adds operational complexity (another service to deploy, monitor, back up).
- TypeDB's ecosystem is smaller than PostgreSQL or Neo4j — fewer community resources and tooling.
- CDC sync between PostgreSQL and TypeDB introduces eventual consistency — evidence extraction results are not immediately queryable in TypeDB.
- TypeDB schema changes require careful migration planning.
- Team must learn TypeQL if not already familiar.

### Risks
- TypeDB performance at scale (millions of entities across many users) is less proven than Neo4j or PostgreSQL. Requires load testing.
- The boundary between "structural observation" and "credibility judgment" in inference rules must be carefully maintained during development. Every proposed rule should be reviewed against the product philosophy.
