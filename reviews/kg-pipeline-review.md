# KG Pipeline & UX Review — 2026-03-30

## Data Flow Review (Architecture)

### Blocker: Cognee Returns Nothing Usable

`cognify()` in `engine/src/knowledge/engine.py` returns `None`. It calls `cognee.cognify()` and discards the return value. No function exists to retrieve extracted entities/relationships from FalkorDB after cognify runs. `AddToKnowledgeTool` returns only `{success: bool, message: str}`.

**Required:** A new function like `get_extracted_graph(user_id, dataset_name)` that queries FalkorDB after `cognify()` and returns typed nodes and edges.

### Bug: Edge Creation Silently Fails

`escalate.ts:203` uses `source_node_id` / `target_node_id` but the API expects `from_node_id` / `to_node_id` (as defined in `CreateKgEdgeRequest` in `models/focus.rs:138`). Deserialization produces empty strings. **This is why the screenshot shows 0 edges.**

### Entity Resolution Type Mismatch

`entity_resolution.rs::resolve_within_document()` operates on `Vec<KgEntity>` (requires `article_id`, `batch_id`, `workspace_id`, `user_id` as UUIDs). This type is entirely disconnected from the `KgNode`/`KgEdge` types used by the API layer. Needs a lighter interface accepting plain label strings.

### Latency: cognify() Is Synchronous

Cognee's pipeline (chunking, NER, embedding, graph writes) takes 5-30 seconds. Putting this behind a synchronous POST endpoint will time out or leave the user staring at a spinner. Must be async: accept text, enqueue job, return job ID, stream results via SSE.

### Rust→Python Communication

All Python engine calls go through `state.investigation_client` (reqwest) via `state.config.investigation_engine_url`. The new extract endpoint must follow the same HTTP proxy pattern.

### ProvenanceType Missing 'engine' in Frontend

`escalate.ts:188` hardcodes `provenance_type: 'user'`. The Rust backend supports `'engine'` (default in `default_provenance_type()`), but the frontend type definition needs it added for the Investigation auto-commit path.

---

## UX Review

### Critical: No Direct Way to Create a Focus

The sidebar shows empty "Research" and "Investigations" sections with placeholder text but **zero affordance to create a new Focus**. The only creation path is buried escalation buttons beneath completed chat responses in `InquiryChatResponse.svelte:109-128`.

These buttons only appear on `chat`-mode responses. Investigation-depth results render through `ResultMessage` which has no escalation controls. A user who ran a deep investigation cannot escalate to a focus.

### Critical: Entity Extraction Runs Silently on Research Focus

`extractInquiryToKg()` in `escalate.ts:159` runs in background during escalation — no modal, no notification. Entities appear in the KG with no explanation of where they came from. The EntityProposalModal is only triggered by investigation-depth results inside the Research view drawer, unreachable in most normal flows.

### Critical: Review Workflow Is Dead-Ended

Engine nodes in Investigation Focus show an orange "Needs review" badge and pulsing ring, but:
- No approve/reject buttons exist
- The `reviewCount` button in ActivityFeed tries to cross-reference activity IDs with node IDs (almost always fails)
- `focusStore` has full CRUD methods (`addNode`, `updateNode`, `deleteNode`, `addEdge`, `deleteEdge`) — **none are wired to any UI element**

### Dead Code / TODOs

| Location | What's Dead |
|----------|-------------|
| `ResearchWorkspaceView:166` | `handleNewInquiry` — TODO: link new inquiry to focus. Creates locally, never links via API |
| `InvestigationFocusView:173` | `handleNewInquiry` — logs TODO, does nothing |
| `ResearchWorkspaceView:175-181` | `handleTitleSave` — updates local state only, TODO for API call |
| `ResearchWorkspaceView:359-365` | Drawer inquiry handlers all stubbed as `() => {}` — read-only |
| `focusStore` methods | `addNode`, `updateNode`, `deleteNode`, `addEdge`, `deleteEdge` — fully implemented, zero callers |

### Canvas UX Gaps

- **No edge labels** — relationship types invisible on canvas, only viewable in inspector
- **No legend** — 5-color node type coding with no key
- **No filters** — no confidence threshold, no node type filter, no provenance filter
- **Ghost nodes** — tooltip only via SVG `<title>`, invisible in most contexts
- **Empty state message misleading** — says "Start an inquiry" when inquiries may already be linked
- **Gear icon for engine nodes** — 10x10px, near-invisible without zoom

### Activity Feed Issues

- **30-second polling, not SSE** — not real-time for an active engine
- **Raw JSON in detail expansion** — shows `{"confidence": 0.72, "stability": "volatile"}` instead of human-readable summaries
- **Engine status badge goes stale** — never refreshes while user is on the page

### What Works Well (Preserve)

1. Inquiry-highlight filter chips in KG toolbar
2. 2-hop neighborhood dimming on node selection
3. Freshness pulse rings on recently-updated nodes
4. ActivityFeed kind-filters (Cycle / Gap / Evidence / Error)
5. Provenance badge color system (orange=engine, green=user, blue=inquiry)
6. Title double-click editing pattern
7. Instant navigation from escalation into the new focus view
