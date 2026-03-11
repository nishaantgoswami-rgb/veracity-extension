# ADR-0012: LLM Cost Routing

- **Status:** Accepted
- **Date:** 2026-03-11
- **Deciders:** Core team
- **Technical Story:** Intelligent routing of LLM requests to appropriate models based on task requirements
- **Supersedes:** ADR-0004 (Local LLM inference by default — architecture is now server-side with provider routing)
- **Superseded by:** None

## Context

Veracity's Research Engine makes multiple LLM calls per research query — query decomposition, search query generation, entity extraction, structural analysis interpretation, theory synthesis, plain language translation, and conversational iteration. These phases span a wide range of complexity: extracting entities from clean text is a fundamentally simpler task than synthesizing evidence across multiple competing theories.

The existing `ProviderRegistry` supports 17+ LLM providers but applies no routing logic — every call goes to whatever model the user configured. With the move to a server-side architecture (ADR-0008), LLM costs are borne by the platform rather than the user's hardware. Sending every call through the most capable (and expensive) model is not sustainable as query volume grows.

Additionally, different subscription tiers create a natural access model. The routing layer is the right place to express that, rather than threading tier logic through each pipeline phase.

This ADR supersedes ADR-0004. Local LLM inference is no longer the default. All inference happens server-side, and the cost question is about provider routing, not hardware.

### What routing must not do

Routing must not silently degrade reasoning quality. A free-tier user should get fewer queries — not worse reasoning per query. The routing layer differentiates on access and rate limits, not on capability per-call.

## Decision

### 1. Phase-aware capability routing

Each Research Engine pipeline phase declares a capability requirement: `high`, `medium`, or `low`. The router maps that requirement to a configured model, not to a heuristic score.

| Phase | Capability | Rationale |
|---|---|---|
| Query decomposition | High | Requires strong reasoning to identify sub-questions and information gaps |
| Search query generation | Low | Mechanical translation of intent into search strings |
| Deterministic extraction | None | Regex/pattern-based — no LLM call |
| LLM entity extraction | Medium | Structured output from clean text; moderate complexity |
| Structural analysis interpretation | Medium | Translating TypeDB query results into natural language; clarity over brilliance |
| Theory synthesis | High | Multi-perspective reasoning over conflicting evidence; highest-stakes output |
| Plain language translation | Medium | Needs clarity and coherence; does not require frontier reasoning |
| Conversational iteration | Medium → High | Starts at medium; escalates to high if conversation complexity increases |

### 2. Routing mechanism

Provider configuration maps each capability level to one or more specific models, ordered by preference:

```
capability_map:
  high:   [claude-opus-4, gpt-4o, ...]
  medium: [claude-sonnet-4-5, gpt-4o-mini, ...]
  low:    [claude-haiku-3-5, gpt-4o-mini, ...]
```

At call time, the router selects the first available provider at the required capability level.

**Fallback chain**: If the primary model at a capability level is unavailable (rate limited, provider outage, timeout), the router tries the next configured model at the same capability level. This is a horizontal fallback — same capability, different provider.

**No capability downgrade**: If a high-capability task cannot find any available high-capability model, the call fails with an explicit error. The router does not silently route a high-capability task to a medium model. Silent capability degradation would undermine the research quality guarantee without any signal to the user or operator.

### 3. Subscription tier integration

Tier routing is about access gates, not reasoning quality:

- **Free tier**: Rate-limited query volume. May use mid-tier models across all phases to manage platform cost. High-capability phases may be queued or throttled rather than executed immediately.
- **Premium tier**: Full phase-aware routing. High-capability models used for reasoning phases. Priority queue access.

Free users receive fewer queries per period — not structurally weaker reasoning on the queries they do run.

### 4. ProviderRegistry integration

The existing `ProviderRegistry` is extended with capability-level metadata on each registered provider and model. The router is a new component that:

1. Receives the pipeline phase identifier from the Research Engine
2. Looks up the declared capability requirement for that phase
3. Applies tier gating if applicable
4. Selects the appropriate model from the capability map
5. Executes the fallback chain on provider failure
6. Logs the model used, latency, and token counts per phase for cost attribution

## Consequences

### Positive

- Significant cost reduction by avoiding expensive frontier models for low-complexity phases (search query generation, entity extraction).
- Better latency for simple tasks — cheaper models are typically faster.
- Fallback chains reduce single-provider reliability risk without requiring manual failover configuration.
- Phase-based routing is predictable and debuggable. Unlike heuristic scoring, the capability level for any given call is determined at development time and visible in configuration.
- Subscription tiers get a natural differentiation model that is honest about what they're actually differentiating (access volume, not reasoning quality per call).
- Cost attribution per phase enables data-driven tuning of the capability map over time.

### Negative

- Adds configuration complexity: the capability map must be defined and maintained per deployment. New providers must be categorized.
- Phase capability requirements may need tuning as the pipeline evolves. A phase that is medium-complexity today may require high-capability as research queries grow more sophisticated.
- More components in the LLM call path — phase lookup, capability resolution, tier gate, fallback logic — means more failure modes to test and monitor.

### Risks

- Model capability boundaries are not fixed. A model that qualifies as "medium" today may outperform last year's "high" model. The capability map requires periodic review as the provider landscape changes.
- Fallback chains can mask provider degradation if not monitored. A provider that is consistently rate-limiting will appear to work fine via fallback — but at the cost of always hitting secondary providers. Observability on fallback frequency is required.
- The no-downgrade rule means that high-capability task failures are loud. During provider incidents, high-capability phases will surface errors rather than silently degrade. This is the correct failure mode, but it requires operators to configure adequate redundancy at the high capability level.
