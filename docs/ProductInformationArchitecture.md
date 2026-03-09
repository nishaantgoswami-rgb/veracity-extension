# Veracity Information Architecture

## Purpose

Define a clean navigation and screen hierarchy that matches the product model:

- Workbench for exploration
- Workspace for durable work
- Monitor for ongoing updates
- Engine as an invisible backend layer

## Global Navigation

Top-level navigation should be:

1. Workbench
2. Workspaces
3. Monitor
4. Settings

Do not expose `Engine` as a top-level destination.

## Surface Definitions

## Workbench (Default Home)

Primary job:

- let users search, chat, compare, and think quickly

Primary actions:

- Search web and attached materials
- Converse with AI
- Add quick notes
- Upload files
- Promote session output into a workspace

Key UI zones:

- Main conversation/search pane
- Source and citation side panel
- Quick actions (Promote, Save excerpt, Attach artifact)
- Persistent Monitor widget

## Workspaces (Durable Objects)

Primary job:

- hold long-lived investigations/studies/matters

List view actions:

- Create workspace
- Open workspace
- Filter by template, status, and activity

Workspace detail structure:

- Header: title, template, status, watch toggle
- Tabs:
  - Summary
  - Analysis
  - Sources
  - Evidence
- Utilities:
  - Add artifact
  - Generate refresh summary
  - Export (later)

## Monitor (Update Intelligence)

Primary job:

- show meaningful updates for watched workspaces

Dedicated page sections:

- High-priority alerts
- Recent developments
- By workspace feed
- Dismissed/archived updates

Each update card should include:

- impacted workspace
- source and timestamp
- why it matters
- quick action (Open workspace, Save as evidence, Dismiss)

## Persistent Monitor Widget (Cross-App)

The widget appears in Workbench and Workspace surfaces.

It should show:

- unseen updates count
- top 1-3 urgent updates
- direct jump into full Monitor page

Behavior:

- non-blocking by default
- unobtrusive in reading/analysis mode
- can collapse or pin

## Object Hierarchy

- App
  - Workbench
    - Session
      - prompts/messages
      - temporary findings
      - references
  - Workspaces
    - Workspace
      - Summary
      - Analysis
      - Sources
      - Evidence
      - Artifacts (docs/audio/video/links/notes)
      - Monitoring settings
  - Monitor
    - Update stream
    - Alert detail

## State Transitions

Core transitions:

- Workbench session -> Promote -> Workspace
- Workspace -> Watch enabled -> Monitor tracks updates
- Monitor alert -> Open -> Workspace context
- Workbench ad hoc use -> no promotion -> remains ephemeral

## Routing Model (Desktop App Conceptual)

- `/workbench`
- `/workspaces`
- `/workspaces/:id/summary`
- `/workspaces/:id/analysis`
- `/workspaces/:id/sources`
- `/workspaces/:id/evidence`
- `/monitor`
- `/settings`

Note: route names are conceptual and can map to view state in current desktop implementation.

## Navigation Rules

1. Launch into Workbench.
2. Workspaces are explicit durable objects.
3. Monitor only tracks watched workspaces/topics.
4. Source management is contextual, not primary home nav.
5. Promotion from Workbench to Workspace should be one clear action.

## Anti-Patterns to Avoid

- Feed-reader-first home experience
- Parallel top-level sections that duplicate each other
- Forcing all sessions to become durable
- Making source ingestion the center of the product
- Exposing internal engine concepts as user-facing navigation
