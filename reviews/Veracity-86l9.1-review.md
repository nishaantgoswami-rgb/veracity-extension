### Status: NEEDS_CHANGES

### Issue 1 (highest priority)
File: crates/desktop/ui/src/lib/components/focus/KnowledgeGraphCanvas.svelte
Problem: The file exists but is completely empty (0 bytes). The component was never created — only an empty placeholder file was created.
Fix: Write the full KnowledgeGraphCanvas.svelte component as specified in the spec, using D3-force simulation with SVG rendering, node dragging, zoom/pan, and 2-hop neighborhood highlighting.

### Issue 2
File: crates/desktop/ui/src/lib/types/focus.ts
Problem: The file exists but its content differs from the spec in several ways:
- Missing `KgNodeType` type alias (the spec defines it, the file uses `NodeType` directly)
- `EngineStatus` in the file is non-nullable (`'active' | 'paused' | 'complete'`) but spec requires nullable (`'active' | 'paused' | 'complete' | null`)
- `FocusStatus` in the file has 4 variants (`'active' | 'paused' | 'completed' | 'archived'`) but spec has only 2 (`'active' | 'archived'`)
- The comment header differs from the spec's exact text
- The file contains extra types not in the spec: `FocusCreate`, `FocusUpdate`, `KgSubgraph`, `Hypothesis`, `EngineActivity`
Fix: Overwrite the file with the exact TypeScript content specified in the spec.

### Issue 3
File: crates/desktop/ui/src/lib/components/focus/KnowledgeGraphCanvas.svelte (once created)
Problem: The component imports from `../../types/focus`, but the focus.ts types may not match what the component expects. Specifically, the spec's `KgNodeType` alias must exist for the component's `NODE_COLORS: Record<KgNodeType, string>` to compile correctly.
Fix: Fix focus.ts first (Issue 2), then create the component using the spec's exact code.

### Summary
The primary implementation is missing — the KnowledgeGraphCanvas.svelte file is empty. The focus.ts types file exists but was created from a different spec (likely a prior bead) and contains mismatched type definitions. Both files must be corrected to match the spec exactly before the D3-force knowledge graph canvas can function.
