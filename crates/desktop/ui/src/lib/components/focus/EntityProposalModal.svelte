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
  let localEntities = $state<ProposedEntity[]>([]);
  let localRelationships = $state<(ProposedRelationship & { selected: boolean })[]>([]);

  $effect(() => {
    localEntities = entities.map((entity) => ({ ...entity }));
    localRelationships = relationships.map((relationship) => ({ ...relationship, selected: true }));
  });

  // ── Derived ──
  let selectedCount = $derived(localEntities.filter(e => e.selected).length);
  let totalCount = $derived(localEntities.length);
  // Build a lookup from tempId → displayName for relationship labels
  let entityNameMap = $derived(() => {
    const map = new Map<string, string>();
    for (const e of localEntities) {
      map.set(e.tempId, e.displayName);
    }
    return map;
  });

  // Group by node type
  let groupedEntities = $derived(() => {
    const groups: Record<string, ProposedEntity[]> = {};
    for (const entity of localEntities) {
      if (!groups[entity.nodeType]) groups[entity.nodeType] = [];
      groups[entity.nodeType].push(entity);
    }
    return groups;
  });

  // Only show relationships whose both endpoints are selected
  let visibleRelationships = $derived(
    localRelationships.filter(r => {
      const selectedIds = new Set(localEntities.filter(e => e.selected).map(e => e.tempId));
      return selectedIds.has(r.fromTempId) && selectedIds.has(r.toTempId);
    })
  );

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

  function toggleRelationship(index: number) {
    localRelationships = localRelationships.map((r, i) =>
      i === index ? { ...r, selected: !r.selected } : r
    );
  }

  function selectAll() {
    localEntities = localEntities.map(e => ({ ...e, selected: true }));
    localRelationships = localRelationships.map(r => ({ ...r, selected: true }));
  }

  function deselectAll() {
    localEntities = localEntities.map(e => ({ ...e, selected: false }));
    localRelationships = localRelationships.map(r => ({ ...r, selected: false }));
  }

  function handleConfirm() {
    const selected = localEntities.filter(e => e.selected);
    const selectedIds = new Set(selected.map(e => e.tempId));
    // Only include relationships where both endpoints are selected AND relationship is checked
    const validRels: ProposedRelationship[] = localRelationships
      .filter(r => r.selected && selectedIds.has(r.fromTempId) && selectedIds.has(r.toTempId))
      .map(({ selected: _sel, ...r }) => r);
    onConfirm(selected, validRels);
  }

  function formatRelType(type: string): string {
    return type.replace(/_/g, ' ');
  }

  function handleOverlayClick(e: MouseEvent) {
    if (e.target === e.currentTarget) {
      onCancel();
    }
  }

  function handleOverlayKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape' || e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      onCancel();
    }
  }
</script>

<div class="epm-overlay" role="button" tabindex="0" aria-label="Close entity review" onclick={handleOverlayClick} onkeydown={handleOverlayKeydown}>
  <div class="epm-modal">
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

      {#if visibleRelationships.length > 0}
        <div class="epm-group epm-rel-group">
          <div class="epm-group-header">
            <span class="epm-group-dot" style="background: var(--text-muted)"></span>
            <span class="epm-group-label">Relationships</span>
            <span class="epm-group-count">{visibleRelationships.length}</span>
          </div>

          {#each visibleRelationships as rel}
            {@const nameMap = entityNameMap()}
            <label class="epm-entity epm-rel" class:checked={rel.selected}>
              <input
                type="checkbox"
                checked={rel.selected}
                onchange={() => toggleRelationship(localRelationships.indexOf(rel))}
                class="epm-checkbox"
              />
              <div class="epm-rel-info">
                <span class="epm-rel-edge">
                  <span class="epm-rel-node">{nameMap.get(rel.fromTempId) ?? '?'}</span>
                  <span class="epm-rel-arrow">&rarr;</span>
                  <span class="epm-rel-type">{formatRelType(rel.relationshipType)}</span>
                  <span class="epm-rel-arrow">&rarr;</span>
                  <span class="epm-rel-node">{nameMap.get(rel.toTempId) ?? '?'}</span>
                </span>
              </div>
            </label>
          {/each}
        </div>
      {/if}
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
    background: var(--overlay-bg);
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
    box-shadow: var(--shadow-lg);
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
    background: var(--glass-border);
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
    background: var(--glass-border-light);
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

  /* ── Relationship styles ── */
  .epm-rel-group {
    border-top: 1px solid var(--glass-border);
    padding-top: 12px;
  }

  .epm-rel-info {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .epm-rel-edge {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 0.8rem;
    flex-wrap: wrap;
  }

  .epm-rel-node {
    color: var(--text-primary);
    font-weight: 500;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    max-width: 140px;
  }

  .epm-rel-arrow {
    color: var(--text-muted);
    flex-shrink: 0;
    font-size: 0.7rem;
  }

  .epm-rel-type {
    color: var(--accent-primary);
    font-size: 0.7rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    flex-shrink: 0;
  }
</style>
