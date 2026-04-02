# Phase 2: Differentiated Analysis and Investigation Surfaces

## Overview

Phase 2 turns Veracity from a coherent launchable product into a differentiated investigative research system. The goal is not simply to add more screens, but to make evidence-first reasoning, disagreement analysis, provenance visibility, and investigative sensemaking materially better than generic AI search.

## Roadmap Mapping

- Roadmap phase epic: `Veracity-hiq9.2`
- Existing related epics/issues: `Veracity-0ww5`, `Veracity-wjsh`, `Veracity-2m6b`, `Veracity-1vlh`, `Veracity-qhk5`

## References

- `docs/ProductCompletionRoadmap.md`
- `docs/ResearchEngineRoadmap.md`
- `docs/ProductNorthStar.md`
- `docs/ProductConceptModel.md`
- `docs/ProductUserJourney.md`

## Scope

- source tracing and recursive citation following
- claim cards and verdict presentation
- provenance chain display
- evidence-map and narrative-map surfaces
- knowledge graph visualization that serves investigative reasoning
- stronger full-screen research and investigation workspace views
- monitor-driven continuous re-evaluation where it improves investigative work

## Existing Workstreams

### 1. Source traceability and provenance

Current linked work:

- `Veracity-0ww5.4` source tracing
- `Veracity-0ww5.7` provenance chain display

### 2. Structured analytical surfaces

Current linked work:

- `Veracity-0ww5.6` claim cards UI with verdict badges
- `Veracity-0ww5.2` narrative mapping
- `Veracity-0ww5.3` knowledge graph visualization

### 3. Specialized research and investigation environments

Current linked work:

- `Veracity-wjsh` Scholar's Desk
- `Veracity-2m6b` War Room
- `Veracity-qhk5` beyond-chat investigation workspace
- `Veracity-1vlh` advanced views and synchronization

## Desired Outcomes

- users can inspect claims, evidence, and provenance in structured form
- disagreement and framing analysis become visible, not implicit in chat text
- investigative workspaces support graph, map, and war-room style reasoning without losing the canonical workspace model
- the product's moat is obvious from the UI and durable data model

## Acceptance Criteria

- [ ] Evidence provenance is inspectable beyond basic citations.
- [ ] Claim- and narrative-level analysis is represented in first-class UI surfaces.
- [ ] Knowledge graph and investigation views serve concrete reasoning workflows rather than acting as decorative visualizations.
- [ ] Phase 2 work preserves the canonical `Workspace` model rather than introducing a competing durable object.

## Dependencies

- Depends on: V1 critical path completion in `specs/critical-path/`
- Blocks: later collaboration, enterprise, and ecosystem phases from relying on underpowered analytical primitives
