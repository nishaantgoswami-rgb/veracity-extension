# ADR-0010: Research Methodology Injection

- **Status:** Accepted
- **Date:** 2026-03-11
- **Deciders:** Core team
- **Technical Story:** Teaching the LLM how to research without injecting credibility bias
- **Supersedes:** None
- **Superseded by:** None

## Context

Veracity's product philosophy prohibits credibility judgments — the system never evaluates whether a source is trustworthy or a claim is true (ADR-0008). Traditional media collapsed by positioning themselves as arbiters of truth. Veracity does not repeat that pattern.

The LLM at the center of the Research Engine (ADR-0009) is a capable reasoner but an unconstrained one. Without guidance, it defaults to patterns learned from its training data: weighing sources by perceived authority, collapsing multiple plausible theories into a single confident answer, and presenting conclusions in ways that front-load credibility signals. These patterns are antithetical to Veracity's mission.

The system needs a mechanism to guide the LLM on HOW to research effectively — question decomposition, search strategy, evidence interpretation, theory construction, anti-confirmation-drift — without telling it WHAT to believe or which sources to trust.

OpenFang's SKILL.md concept demonstrates a viable pattern: runtime injection of domain expertise into LLM prompts via loadable, versionable, swappable context documents. This approach separates methodology from model weights, making the guidance transparent, auditable, and evolvable.

The target user is a non-domain-expert who needs the system to bridge technical structural observations — graph inference results, citation patterns, temporal anomalies — into accessible understanding. The methodology must therefore include plain language translation as a first-class concern.

The Research Engine pipeline has six phases (ADR-0009), each requiring different methodological guidance. A single monolithic prompt is insufficient; phase-appropriate injection is needed so that, for example, decomposition phases receive decomposition methodology and synthesis phases receive theory construction methodology.

## Decision

### 1. What gets injected — methodology (HOW to research)

#### Question decomposition techniques

How to break a complex user question into a set of investigable sub-questions. Decomposition is purely methodological — it does not presuppose which sub-questions are important or which directions are promising. The goal is structural completeness: ensure that multiple facets of the question are surfaced for investigation rather than narrowing prematurely to the most obvious angle.

#### Search strategy patterns

When to use different query formulations and how to vary them to avoid only finding expected results:

- **Direct queries**: Literal search for the claim, entity, or event.
- **Expert-language queries**: Restate the question using domain terminology that practitioners would use, to surface primary sources and technical documents.
- **Temporal queries**: Constrain searches by time ("X before 2024") to reconstruct the evidence landscape as it existed at a given moment.
- **Negation queries**: Explicitly search for disconfirming or absent evidence ("X excluding Y") rather than only confirming evidence.
- **Entity variant queries**: Search for aliases, alternate names, and related entities to avoid gaps caused by naming inconsistencies.

The methodology instructs the LLM to cycle through multiple query formulations before concluding that the evidence landscape is adequately covered.

#### Evidence graph interpretation

How to read TypeDB inference results and translate them for non-expert users. Graph structural patterns have direct plain-language equivalents:

- "Single-point-of-origin" → "These 5 articles all trace back to the same original report."
- "Circular citation" → "These sources cite each other in a loop — none of them independently corroborate the claim."
- "Network bottleneck" → "One person or organization sits at the center of this evidence network — remove them and the connections fall apart."
- "Confirmation drift" → "All the evidence gathered so far points in the same direction; no contradictory evidence has been found yet."

The methodology bridges technical graph patterns to human understanding without asserting what the pattern means — only what it structurally is.

#### Theory construction methodology

How to propose multiple theories fairly:

- Identify the minimum set of theories consistent with the current evidence.
- Assign each theory equal standing unless evidence is genuinely decisive.
- Identify which evidence supports each theory, which evidence is shared across theories, and which evidence would be exclusive to one theory if true.
- Distinguish between evidence that is genuinely decisive and evidence that is merely suggestive or ambiguous.
- Present uncertainty honestly — never collapse to a single answer unless the user explicitly decides.
- When evidence is ambiguous or sparse, name that directly rather than manufacturing false confidence.

#### Anti-confirmation-drift protocol

When the graph flags one-directional evidence — all gathered evidence supports one theory, zero disconfirming evidence exists — the methodology instructs the LLM to actively seek disconfirming evidence in the next search cycle before proceeding to synthesis.

This is not a judgment about truth. It is a structural correction to the evidence-gathering process: ensuring that the evidence landscape is built out in multiple directions rather than following the path of least resistance toward the initially prominent theory. The LLM is not disagreeing with the user's direction — it is auditing its own search coverage.

#### Plain language translation

Graph patterns, citation structures, temporal anomalies, and entity patterns must be explained accessibly. The methodology teaches the LLM to communicate structural observations without jargon, to make the basis for every structural observation explicit ("this is based on publication timestamps across these sources"), and to separate what the structure shows from what the user might conclude from it.

### 2. What does NOT get injected — bias (WHAT to believe)

The following are explicitly excluded from methodology injection:

- Source credibility rankings or hierarchies
- Political or ideological framing
- Lists of "trustworthy" or "untrustworthy" sources or organizations
- Any heuristic that pre-judges the value of evidence based on its origin
- Domain-specific conclusions or preferred interpretations
- Probabilistic truth assessments ("this is probably true because...")

The boundary between "how to research" and "what to believe" is the defining constraint on methodology development. Every proposed addition to the methodology must be reviewed against this boundary before adoption.

### 3. Single universal methodology

The methodological principles are universal across all research contexts:

- Seek evidence from multiple independent sources.
- Check for single-point-of-origin before treating apparent agreement as independent corroboration.
- Construct and maintain multiple working theories with equal standing.
- Translate structural observations into plain language for the user.
- Actively seek disconfirming evidence when coverage appears one-directional.

Domain-specific research strategies emerge from the evidence itself and from the user's evolving inquiry — not from pre-loaded domain assumptions in the methodology. A single universal methodology avoids the trap of domain-specific bias encoded at the system level.

### 4. Phase-appropriate injection

The methodology is injected at each phase of the Research Engine pipeline (ADR-0009), with guidance appropriate to that phase's function:

- **Decomposition phase**: Question decomposition techniques and search strategy patterns.
- **Search and retrieval phase**: Query formulation, entity variant strategies, temporal and negation query patterns.
- **Extraction phase**: Evidence identification, provenance requirements, relationship typing.
- **Graph reasoning phase**: Evidence graph interpretation, pattern translation, anti-confirmation-drift detection.
- **Theory construction phase**: Multi-theory methodology, uncertainty framing, decisive vs ambiguous evidence distinction.
- **Synthesis and presentation phase**: Plain language translation, structural observation framing, user-facing uncertainty communication.

### 5. Versionable and auditable methodology documents

Methodology documents are stored in the repository under version control. They are plain text, reviewable by any team member. Changes to methodology are treated as architectural decisions — significant changes require a new or updated ADR, minor refinements are tracked through git history.

The methodology is not embedded in code. It is injected at runtime from files, making it inspectable and swappable without redeployment.

### 6. Transparent to the user

Users can see what instructions the LLM operates under. The methodology injection content is exposed in the UI on request. There is no hidden editorial policy. This is a direct expression of Veracity's product philosophy: the system's structural assumptions are visible, not concealed.

## Consequences

### Positive

- LLM produces structurally richer research without credibility bias introduced at the system prompt level.
- Non-expert users receive accessible explanations of complex evidence patterns through systematic plain language translation.
- Anti-confirmation-drift protocol actively improves evidence coverage, reducing the structural failure mode where the LLM follows the most prominent theory at the cost of balanced evidence gathering.
- Transparent methodology builds user trust — the system's operating principles are inspectable, not opaque.
- A universal methodology avoids encoding domain-specific bias at the system level.
- Versionable methodology documents allow the team to evolve research guidance without modifying application code.
- Phase-appropriate injection keeps individual prompt segments focused and reduces irrelevant context competing for token budget.

### Negative

- A universal methodology may miss domain-specific research techniques that experts in a given field would apply naturally. Specialized investigations (legal, scientific, financial) may surface gaps that a domain-specific methodology would handle better.
- The line between "how to research" and "what to believe" requires ongoing vigilance during methodology development. The boundary is clear in principle but can be subtle in specific cases — a proposed heuristic that seems methodological may embed credibility assumptions on inspection.
- Plain language translation adds token overhead to every LLM call involving graph result interpretation.

### Risks

- Methodology injection increases system prompt size across all six Research Engine phases, reducing available context window for actual evidence content and LLM reasoning. Token economy must be actively managed — methodology documents must be concise, and phase-specific injection avoids loading all methodology into every call.
- The anti-confirmation-drift protocol could be perceived by the user as the system "disagreeing" with their research direction. Framing matters: the LLM must present the additional search cycle as coverage auditing, not as a correction to the user's hypothesis.
- Methodology versioning creates a governance question: who approves changes, and what review process distinguishes a methodological refinement from a bias introduction? This process must be established before methodology documents are in production use.
