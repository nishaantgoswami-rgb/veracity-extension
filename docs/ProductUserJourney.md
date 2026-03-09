# Veracity User Journey and Information Architecture

## Default Journey

### 1. Start in Workbench

The user opens Veracity into Workbench.

They can:

- search the web
- ask questions
- compare claims
- upload materials for analysis
- explore without commitment

This stage is intentionally low-friction.

### 2. Decide Whether the Work Matters

The user can keep the session temporary or promote it into a workspace.

Not every search or conversation should become durable.

Promotion should happen when the user wants to:

- preserve context
- track evidence
- revisit the topic later
- collaborate with a stable body of material
- monitor for new developments

### 3. Create or Promote Into a Workspace

The user creates a workspace directly or promotes from Workbench.

At creation time, they can choose a template such as:

- Investigation
- Study
- Matter
- Dossier
- Casefile

### 4. Build the Workspace

Inside the workspace, the user can:

- attach documents, audio, video, notes, and links
- review sources
- capture findings
- generate or refine summaries
- organize analysis

The workspace becomes the durable home for the work.

### 5. Enable Monitoring When Appropriate

Some workspaces should become living workstreams.

Examples:

- active current-affairs investigations
- ongoing policy topics
- evolving legal or research matters

Other workspaces may remain static reference collections or study material.

Monitoring should be optional per workspace.

### 6. Receive Updates Through Monitor

Monitor should work in two ways:

- a persistent widget or rail visible across the app
- a dedicated Monitor page for reviewing all watched developments

Monitor should show:

- new relevant sources
- changes tied to watched topics
- new developments in active workspaces
- signals that may require review

### 7. Return to the Workspace

Users should be able to reopen a workspace and immediately understand:

- what changed
- what matters now
- what evidence exists
- what conclusions or open questions remain

## Information Architecture

See `docs/ProductInformationArchitecture.md` for the canonical IA.

## Top-Level Navigation

- Workbench
- Workspaces
- Monitor
- Settings / Account

`Engine` should not appear as a navigation destination.

## Workbench

Primary actions:

- search
- converse
- compare
- upload
- promote to workspace

## Workspaces

Primary actions:

- browse existing workspaces
- create workspace
- reopen active work
- manage structure and artifacts

## Monitor

Primary actions:

- review watched workspace updates
- filter by urgency or workspace
- jump directly into impacted workspaces
- dismiss, save, or escalate developments

## Workspace Internal Views

Core views:

- Summary
- Analysis
- Sources
- Evidence

Likely future views:

- Timeline
- Claims
- Forensics
- Export

## UX Rules

1. Workbench is the home surface.
2. Workspaces are durable objects, not just saved chats.
3. Monitor is a service layer tied to watched workspaces.
4. Source intake should support work, not define the home experience.
5. Durable work should feel alive, not archived and forgotten.

## MVP Boundaries

See `docs/ProductMVPScope.md` for the authoritative in/out scope.

### In Scope

- Workbench-first experience
- promote-to-workspace flow
- document and link uploads
- workspace views for summary, analysis, and sources
- opt-in monitoring per workspace
- persistent monitor widget

### Later

- premium source account integrations
- advanced audio/video forensics
- legal-specific workflows
- government-grade deployment and audit capabilities
- education-specific study tooling
