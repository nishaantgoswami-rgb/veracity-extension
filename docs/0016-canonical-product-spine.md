# ADR-0016: Canonical product spine and vocabulary

- **Status:** Proposed
- **Date:** 2026-04-02
- **Deciders:** Core team
- **Technical Story:** Align the shipped product model with the product source-of-truth docs and remove conflicting top-level concepts
- **Supersedes:** ADR-0015
- **Superseded by:** None

## Context

Veracity's current codebase exposes multiple overlapping mental models at once:

- `Workbench`, `Workspace`, and `Monitor` in the product docs
- `Inquiry`, `Research`, and `Investigation` in ADR-0015 and related UI
- older feed/sourcebook/discover/archive surfaces in the desktop shell
- `Focus` as a durable object in some API and frontend flows

This creates three product risks:

1. users cannot tell which object is the real durable center of gravity,
2. implementation work splits across competing models instead of one spine, and
3. desktop and web parity becomes harder because the transport layer is serving multiple product shapes.

The current source-of-truth product documents are explicit that Veracity succeeds if it closes this loop:

1. explore in Workbench,
2. promote important work into a Workspace,
3. attach evidence and artifacts,
4. enable monitoring when needed,
5. revisit a living, updated body of work.

The architecture needs to reflect that loop directly.

## Decision

Adopt `Workbench -> Workspace -> Monitor` as the canonical product spine.

### 1. Top-level user-facing surfaces are fixed

The top-level product surfaces are:

- `Workbench`
- `Workspaces`
- `Monitor`
- `Settings`

`Engine` remains internal and invisible.

Legacy top-level concepts such as `feed`, `sourcebook`, `discover`, and `archive` may continue to exist as internal implementation states or secondary utilities, but they are not first-class product destinations.

### 2. `Workspace` is the only canonical durable object

`Workspace` is the system-level noun for durable work.

Template labels such as `Investigation`, `Study`, `Matter`, `Dossier`, and `Casefile` are presentation choices layered on top of the workspace object. They do not introduce a second durable-object model.

The term `Focus` is deprecated as a user-facing durable object name. If the current implementation still uses `focus` internally during migration, it must converge into the workspace contract rather than remain a parallel product concept.

### 3. Inquiry/research/investigation are modes, not primary navigation nouns

`Inquiry`, `Research`, and `Investigation` remain valid execution or workflow modes, but they are subordinate to the product spine:

- ad hoc inquiry lives inside Workbench,
- deeper analysis can run inside Workbench or inside a Workspace,
- investigations are specialized workspace behaviors, not a separate top-level object hierarchy.

### 4. Monitor is workspace-scoped, not feed-scoped

Monitor only tracks watched workspaces and returns users to workspace context.

It is not a generic feed reader, source inbox, or separate content universe.

## Consequences

### Positive

- Product planning and implementation converge on one object model.
- Navigation and onboarding become simpler.
- Desktop and web can share a cleaner transport contract.
- Existing work on inquiry/research/investigation can be preserved as mode logic rather than discarded.

### Negative

- Some existing UI surfaces and terminology will need renaming or demotion.
- Existing `focus` APIs and stores will need a migration plan rather than incremental coexistence.
- ADR-0015's sidebar and object model language is no longer the canonical product framing.

### Follow-on requirements

- Navigation, routing, and shell state must be rewritten to reflect the canonical spine.
- Promotion must produce a real workspace object.
- Monitor updates must open directly into workspace re-entry flows.
