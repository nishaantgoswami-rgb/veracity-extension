# 86l9.6 — Wire inquiry results to entity extraction and graph proposal

## Overview

When an inquiry linked to a Focus completes, extract entities from the result and show a proposal modal. The user reviews which entities to add to the knowledge graph. Confirmed entities are created as KG nodes + edges via the Focus API.

Anti-pattern guard: Do NOT auto-merge inquiry results into the graph. The user must curate what enters.

## Target Files

1. Create `crates/desktop/ui/src/lib/components/focus/EntityProposalModal.svelte`
2. Modify `crates/desktop/ui/src/lib/components/workspace/ResearchWorkspaceView.svelte` (from 86l9.4)

## Reference

- Read `crates/desktop/ui/src/lib/types/investigation.ts` for `InvestigationResult`, `InvestigationClaim`, `InvestigationSource`
- Read `crates/desktop/ui/src/lib/types/focus.ts` for `KgNode`, `KgEdge`, `KgNodeType`
- Read `crates/desktop/ui/src/lib/components/investigation/ClaimsPanel.svelte` for badge styling patterns
- Read `crates/desktop/ui/src/lib/api/focus.ts` (created in 86l9.5) for `createKgNode`, `createKgEdge`

## What To Do

### Step 1: Create extraction helper

Create `crates/desktop/ui/src/lib/utils/extractEntities.ts`:

```typescript
import type { KgNodeType, ConfidenceLevel } from '../types/focus';

/**
 * A proposed entity extracted from inquiry results.
 * The user reviews these before they become KG nodes.
 */
export interface ProposedEntity {
  tempId: string;               // temporary client-side ID
  label: string;
  displayName: string;
  nodeType: KgNodeType;
  confidenceScore: number;
  confidenceLevel: ConfidenceLevel;
  sourceText: string;           // original text this was extracted from
  selected: boolean;            // whether user has checked it for inclusion
}

/**
 * A proposed relationship between two proposed entities.
 */
export interface ProposedRelationship {
  fromTempId: string;
  toTempId: string;
  relationshipType: string;
  confidenceScore: number;
}

function scoreToLevel(score: number): ConfidenceLevel {
  if (score >= 0.85) return 'very_high';
  if (score >= 0.65) return 'high';
  if (score >= 0.4) return 'medium';
  return 'low';
}

/**
 * Extract proposed entities from an inquiry result.
 *
 * For now this is simple extraction:
 * - Each claim → "claim" node
 * - Each source → "source" node
 * - Claim-source relationships → edges
 *
 * In the future this will use NLP/LLM entity extraction.
 */
export function extractEntitiesFromResult(result: {
  claims?: Array<{ text: string; status?: string; confidence?: number; sources?: string[] }>;
  sources?: Array<{ url: string; title: string; reliability?: number }>;
}): { entities: ProposedEntity[]; relationships: ProposedRelationship[] } {
  const entities: ProposedEntity[] = [];
  const relationships: ProposedRelationship[] = [];

  const claimMap = new Map<number, string>(); // index → tempId
  const sourceMap = new Map<string, string>(); // url → tempId

  // Extract claims
  if (result.claims) {
    result.claims.forEach((claim, i) => {
      const tempId = `prop_claim_${i}_${Date.now()}`;
      claimMap.set(i, tempId);
      const score = claim.confidence ?? 0.5;
      entities.push({
        tempId,
        label: claim.text.slice(0, 100),
        displayName: claim.text.length > 60 ? claim.text.slice(0, 57) + '...' : claim.text,
        nodeType: 'claim',
        confidenceScore: score,
        confidenceLevel: scoreToLevel(score),
        sourceText: claim.text,
        selected: true, // default checked
      });
    });
  }

  // Extract sources
  if (result.sources) {
    result.sources.forEach((source, i) => {
      const tempId = `prop_source_${i}_${Date.now()}`;
      sourceMap.set(source.url, tempId);
      const score = source.reliability ?? 0.5;
      entities.push({
        tempId,
        label: source.title || source.url,
        displayName: source.title || source.url,
        nodeType: 'source',
        confidenceScore: score,
        confidenceLevel: scoreToLevel(score),
        sourceText: source.url,
        selected: true,
      });
    });
  }

  // Create claim → source relationships
  if (result.claims) {
    result.claims.forEach((claim, i) => {
      const claimTempId = claimMap.get(i);
      if (!claimTempId) return;
      if (claim.sources) {
        for (const sourceUrl of claim.sources) {
          const sourceTempId = sourceMap.get(sourceUrl);
          if (sourceTempId) {
            relationships.push({
              fromTempId: claimTempId,
              toTempId: sourceTempId,
              relationshipType: 'sourced_from',
              confidenceScore: claim.confidence ?? 0.5,
            });
          }
        }
      }
    });
  }

  return { entities, relationships };
}
```

## Step 2: Create EntityProposalModal

Create `crates/desktop/ui/src/lib/components/focus/EntityProposalModal.svelte`:

```svelte
<script lang="ts">
  import type { ProposedEntity, ProposedRelationship } from '../../utils/extractEntities';
  import type { KgNodeType } from '../../types/focus';

  // ── Props ──
  interface Props {
    entities: ProposedEntity[];
    relationships: ProposedRelationship[];
    onConfirm: (selectedEntities: ProposedEntity[], relationships: ProposedRelationship[]) => void;
    onCancel: () => void;
  }

  let { entities, relationships, onConfirm, onCancel }: Props = $props();

  // ── State ──
  let localEntities = $state<ProposedEntity[]>([...entities]);

  // ── Derived ──
  let selectedCount = $derived(localEntities.filter(e => e.selected).length);
  let totalCount = $derived(localEntities.length);

  // Group by node type
  let groupedEntities = $derived(() => {
    const groups: Record<string, ProposedEntity[]> = {};
    for (const entity of localEntities) {
      if (!groups[entity.nodeType]) groups[entity.nodeType] = [];
      groups[entity.nodeType].push(entity);
    }
    return groups;
  });

  // ── Constants ──
  const NODE_TYPE_LABELS: Record<KgNodeType, string> = {
    entity: 'Entity',
    concept: 'Concept',
    claim: 'Claim',
    source: 'Source',
    event: 'Event',
  };

  const NODE_TYPE_COLORS: Record<KgNodeType, string> = {
    entity: '#7AB8E6',
    concept: '#E6C97A',
    claim: '#7AE6A0',
    source: '#E67A7A',
    event: '#C97AE6',
  };

  // ── Handlers ──
  function toggleEntity(tempId: string) {
    localEntities = localEntities.map(e =>
      e.tempId === tempId ? { ...e, selected: !e.selected } : e
    );
  }

  function selectAll() {
    localEntities = localEntities.map(e => ({ ...e, selected: true }));
  }

  function deselectAll() {
    localEntities = localEntities.map(e => ({ ...e, selected: false }));
  }

  function handleConfirm() {
    const selected = localEntities.filter(e => e.selected);
    const selectedIds = new Set(selected.map(e => e.tempId));
    // Only include relationships where both endpoints are selected
    const validRels = relationships.filter(r =>
      selectedIds.has(r.fromTempId) && selectedIds.has(r.toTempId)
    );
    onConfirm(selected, validRels);
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events a11y_no_static_element_interactions -->
<div class="epm-overlay" onclick={onCancel}>
  <div class="epm-modal" onclick|stopPropagation>
    <div class="epm-header">
      <h2 class="epm-title">Review Extracted Entities</h2>
      <p class="epm-subtitle">
        {totalCount} entities found. Select which to add to your knowledge graph.
      </p>
    </div>

    <div class="epm-actions-top">
      <button class="epm-action-btn" onclick={selectAll}>Select All</button>
      <button class="epm-action-btn" onclick={deselectAll}>Deselect All</button>
      <span class="epm-selected-count">{selectedCount} / {totalCount} selected</span>
    </div>

    <div class="epm-body">
      {#each Object.entries(groupedEntities()) as [type, items]}
        <div class="epm-group">
          <div class="epm-group-header">
            <span
              class="epm-group-dot"
              style="background: {NODE_TYPE_COLORS[type as KgNodeType]}"
            ></span>
            <span class="epm-group-label">{NODE_TYPE_LABELS[type as KgNodeType]}</span>
            <span class="epm-group-count">{items.length}</span>
          </div>

          {#each items as entity}
            <label class="epm-entity" class:checked={entity.selected}>
              <input
                type="checkbox"
                checked={entity.selected}
                onchange={() => toggleEntity(entity.tempId)}
                class="epm-checkbox"
              />
              <div class="epm-entity-info">
                <span class="epm-entity-name">{entity.displayName}</span>
                <span class="epm-entity-confidence">
                  {Math.round(entity.confidenceScore * 100)}% confidence
                </span>
              </div>
            </label>
          {/each}
        </div>
      {/each}
    </div>

    <div class="epm-footer">
      <button class="epm-btn epm-btn--secondary" onclick={onCancel}>Cancel</button>
      <button
        class="epm-btn epm-btn--primary"
        onclick={handleConfirm}
        disabled={selectedCount === 0}
      >
        Add {selectedCount} to Graph
      </button>
    </div>
  </div>
</div>

<style>
  .epm-overlay {
    position: fixed;
    inset: 0;
    z-index: 1000;
    display: flex;
    align-items: center;
    justify-content: center;
    background: rgba(0, 0, 0, 0.6);
    backdrop-filter: blur(4px);
    -webkit-backdrop-filter: blur(4px);
  }

  .epm-modal {
    width: 90%;
    max-width: 600px;
    max-height: 80vh;
    display: flex;
    flex-direction: column;
    background: var(--bg-primary);
    border: 1px solid var(--glass-border);
    border-radius: 12px;
    box-shadow: 0 16px 48px rgba(0, 0, 0, 0.5);
  }

  .epm-header {
    padding: 20px 24px 12px;
  }

  .epm-title {
    margin: 0;
    font-size: 1.1rem;
    font-weight: 600;
    color: var(--text-primary);
  }

  .epm-subtitle {
    margin: 6px 0 0;
    font-size: 0.8rem;
    color: var(--text-muted);
  }

  .epm-actions-top {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 24px 12px;
    border-bottom: 1px solid var(--glass-border);
  }

  .epm-action-btn {
    padding: 4px 10px;
    border: 1px solid var(--glass-border);
    border-radius: 4px;
    background: transparent;
    color: var(--text-secondary);
    font-size: 0.7rem;
    cursor: pointer;
  }

  .epm-action-btn:hover {
    background: var(--bg-hover);
  }

  .epm-selected-count {
    margin-left: auto;
    font-size: 0.7rem;
    color: var(--text-muted);
  }

  .epm-body {
    flex: 1;
    overflow-y: auto;
    padding: 12px 24px;
  }

  .epm-group {
    margin-bottom: 16px;
  }

  .epm-group:last-child {
    margin-bottom: 0;
  }

  .epm-group-header {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-bottom: 8px;
  }

  .epm-group-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    flex-shrink: 0;
  }

  .epm-group-label {
    font-size: 0.7rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--text-secondary);
  }

  .epm-group-count {
    font-size: 0.6rem;
    font-weight: 700;
    color: var(--text-muted);
    min-width: 18px;
    height: 18px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    border-radius: 9px;
    background: rgba(122, 184, 230, 0.08);
  }

  .epm-entity {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 10px;
    border-radius: 6px;
    cursor: pointer;
    transition: background 0.12s;
  }

  .epm-entity:hover {
    background: var(--bg-hover);
  }

  .epm-entity.checked {
    background: rgba(122, 184, 230, 0.06);
  }

  .epm-checkbox {
    width: 16px;
    height: 16px;
    flex-shrink: 0;
    accent-color: var(--accent-primary);
  }

  .epm-entity-info {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .epm-entity-name {
    font-size: 0.85rem;
    color: var(--text-primary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .epm-entity-confidence {
    font-size: 0.7rem;
    color: var(--text-muted);
  }

  .epm-footer {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    padding: 12px 24px;
    border-top: 1px solid var(--glass-border);
  }

  .epm-btn {
    padding: 8px 16px;
    border-radius: 6px;
    font-size: 0.8rem;
    font-weight: 500;
    cursor: pointer;
    transition: all 0.15s;
  }

  .epm-btn--secondary {
    border: 1px solid var(--glass-border);
    background: transparent;
    color: var(--text-secondary);
  }

  .epm-btn--secondary:hover {
    background: var(--bg-hover);
  }

  .epm-btn--primary {
    border: none;
    background: var(--accent-primary);
    color: var(--bg-primary);
  }

  .epm-btn--primary:hover:not(:disabled) {
    filter: brightness(1.1);
  }

  .epm-btn--primary:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }
</style>
```

## Step 3: Wire into ResearchFocusView

In `crates/desktop/ui/src/lib/components/workspace/ResearchWorkspaceView.svelte` (the version from 86l9.4), add these changes:

### Add imports (at top of `<script>` block, after existing imports):

```typescript
import EntityProposalModal from '../focus/EntityProposalModal.svelte';
import { extractEntitiesFromResult, type ProposedEntity, type ProposedRelationship } from '../../utils/extractEntities';
import { createKgNode, createKgEdge } from '../../api/focus';
```

### Add state variables (after the existing state declarations):

```typescript
// Entity proposal state
let showProposal = $state(false);
let proposedEntities: ProposedEntity[] = $state([]);
let proposedRelationships: ProposedRelationship[] = $state([]);
```

### Add handler functions (after the existing handlers):

```typescript
function handleInquiryComplete(result: Record<string, unknown>) {
  const { entities, relationships } = extractEntitiesFromResult(result as any);
  if (entities.length > 0) {
    proposedEntities = entities;
    proposedRelationships = relationships;
    showProposal = true;
  }
}

async function handleProposalConfirm(
  selectedEntities: ProposedEntity[],
  relationships: ProposedRelationship[]
) {
  showProposal = false;

  // Create nodes, collecting tempId → real id mapping
  const idMap = new Map<string, string>();

  for (const entity of selectedEntities) {
    try {
      const node = await createKgNode(focusId, {
        label: entity.label,
        node_type: entity.nodeType,
        display_name: entity.displayName,
        confidence_score: entity.confidenceScore,
        confidence_level: entity.confidenceLevel,
        provenance_type: 'inquiry',
        provenance_id: activeInquiryId,
        metadata: { source_text: entity.sourceText },
      });
      idMap.set(entity.tempId, node.id);
    } catch (e) {
      console.error('Failed to create node:', e);
    }
  }

  // Create edges
  for (const rel of relationships) {
    const fromId = idMap.get(rel.fromTempId);
    const toId = idMap.get(rel.toTempId);
    if (fromId && toId) {
      try {
        await createKgEdge(focusId, {
          from_node_id: fromId,
          to_node_id: toId,
          relationship_type: rel.relationshipType,
          confidence_score: rel.confidenceScore,
          provenance_type: 'inquiry',
          provenance_id: activeInquiryId,
        });
      } catch (e) {
        console.error('Failed to create edge:', e);
      }
    }
  }

  // Reload KG data
  await loadFocusData();
}

function handleProposalCancel() {
  showProposal = false;
  proposedEntities = [];
  proposedRelationships = [];
}
```

### Add modal to template (just before the closing `{/if}` for `{:else if focus}`):

```svelte
    {#if showProposal}
      <EntityProposalModal
        entities={proposedEntities}
        relationships={proposedRelationships}
        onConfirm={handleProposalConfirm}
        onCancel={handleProposalCancel}
      />
    {/if}
```

## What NOT to Do

- Do NOT auto-add entities to the graph without user review — the proposal modal is mandatory
- Do NOT use a toast or notification for extracted entities — use a full modal dialog
- Do NOT call the extraction during inquiry streaming — only on completion
- Do NOT import from `workspaceStore` — use the Focus API client directly
- Do NOT do NLP entity extraction in the browser — the simple claim/source extraction is sufficient for this phase
- Do NOT create edges between entities that the user deselected

## Verification

```bash
cd /home/nishantg/Projects/MCPL/Veracity/crates/desktop/ui

# Check files exist
test -f src/lib/utils/extractEntities.ts && echo "OK"
test -f src/lib/components/focus/EntityProposalModal.svelte && echo "OK"

# Check extraction function is exported
grep "export function extractEntitiesFromResult" src/lib/utils/extractEntities.ts

# Check modal is imported in ResearchFocusView
grep "EntityProposalModal" src/lib/components/workspace/ResearchWorkspaceView.svelte

# Type check
npx svelte-check --tsconfig ./tsconfig.json 2>&1 | tail -5
```
