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
  <div class="epm-modal" onclick={(e) => e.stopPropagation()}>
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
    background: rgba(255, 255, 255, 0.08);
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
    background: rgba(255, 255, 255, 0.06);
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
