<script lang="ts">
  import {
    getWorkspaceTheories,
    createTheory,
    updateTheory,
    deleteTheory,
    linkEvidence,
    unlinkEvidence,
    subscribeToGraphEvents,
  } from '../api';
  import type {
    WorkingTheory,
    EvidenceEntity,
    TheoryStatus,
    TheoryQualification,
    TheoryRelationshipType,
    CreateTheoryInput,
    LinkEvidenceInput,
  } from '../types/kg';

  interface Props {
    workspaceId: string;
    /** Available entities from the workspace graph for linking */
    entities: EvidenceEntity[];
  }

  let { workspaceId, entities }: Props = $props();

  let theories: WorkingTheory[] = $state([]);
  let loading = $state(true);
  let error: string | null = $state(null);
  let selectedTheoryId: string | null = $state(null);
  let showCreateForm = $state(false);
  let createInput: CreateTheoryInput = $state({ theory_text: '', status: 'active' });
  let isCreating = $state(false);
  let createError: string | null = $state(null);

  // Link evidence form
  let linkEntityId = $state('');
  let linkQualification: TheoryQualification = $state('supports');
  let isLinking = $state(false);

  // Delete confirm
  let confirmDelete = $state(false);
  let isDeleting = $state(false);

  // Inline status edit
  let isUpdatingStatus = $state(false);

  async function loadTheories() {
    loading = true;
    error = null;
    try {
      theories = await getWorkspaceTheories(workspaceId);
    } catch (e) {
      error = e instanceof Error ? e.message : 'Failed to load theories.';
    } finally {
      loading = false;
    }
  }

  $effect(() => {
    loadTheories();
  });

  // SSE: reload theories when theory-updated events arrive
  $effect(() => {
    const unsubscribe = subscribeToGraphEvents(workspaceId, {
      onTheoryUpdated: () => {
        getWorkspaceTheories(workspaceId).then(t => { theories = t; }).catch(() => {});
      },
    });
    return unsubscribe;
  });

  let selectedTheory = $derived(
    selectedTheoryId ? theories.find(t => t.theory_id === selectedTheoryId) ?? null : null
  );

  // Entities not yet linked to the selected theory
  let unlinkableEntities = $derived.by(() => {
    if (!selectedTheory) return entities;
    const linkedIds = new Set(selectedTheory.evidence_links.map(l => l.evidence.entity_id));
    return entities.filter(e => !linkedIds.has(e.entity_id));
  });

  function evidenceCounts(theory: WorkingTheory) {
    let s = 0, w = 0, i = 0;
    for (const l of theory.evidence_links) {
      if (l.qualification === 'supports') s++;
      else if (l.qualification === 'weakens') w++;
      else i++;
    }
    return { s, w, i };
  }

  function formatRelTime(iso: string): string {
    try {
      const diff = Date.now() - new Date(iso).getTime();
      const mins = Math.floor(diff / 60000);
      if (mins < 60) return `${mins}m ago`;
      const hrs = Math.floor(mins / 60);
      if (hrs < 24) return `${hrs}h ago`;
      return `${Math.floor(hrs / 24)}d ago`;
    } catch { return iso; }
  }

  function statusColor(status: TheoryStatus): string {
    switch (status) {
      case 'confirmed': return 'var(--provenance-high)';
      case 'abandoned': return 'var(--text-muted)';
      default: return 'var(--accent-primary)';
    }
  }

  function qualColor(q: TheoryQualification): string {
    switch (q) {
      case 'supports': return 'var(--qualification-supports)';
      case 'weakens': return 'var(--qualification-weakens)';
      default: return 'var(--qualification-inconclusive)';
    }
  }

  function relTypeColor(t: TheoryRelationshipType): string {
    switch (t) {
      case 'mutually_exclusive': return 'var(--accent-danger)';
      case 'subsumes': return 'var(--accent-warning)';
      default: return 'var(--accent-primary)';
    }
  }

  async function handleCreate() {
    if (!createInput.theory_text.trim()) return;
    isCreating = true;
    createError = null;
    try {
      const theory = await createTheory(workspaceId, createInput);
      theories = [theory, ...theories];
      createInput = { theory_text: '', status: 'active' };
      showCreateForm = false;
    } catch (e) {
      createError = e instanceof Error ? e.message : 'Failed to create theory.';
    } finally {
      isCreating = false;
    }
  }

  async function handleStatusChange(status: TheoryStatus) {
    if (!selectedTheory) return;
    isUpdatingStatus = true;
    try {
      const updated = await updateTheory(workspaceId, selectedTheory.theory_id, { status });
      theories = theories.map(t => t.theory_id === updated.theory_id ? updated : t);
    } catch {
      // silently fail — status didn't change
    } finally {
      isUpdatingStatus = false;
    }
  }

  async function handleLinkEvidence() {
    if (!selectedTheory || !linkEntityId) return;
    const input: LinkEvidenceInput = { evidence_id: linkEntityId, qualification: linkQualification };
    isLinking = true;
    try {
      await linkEvidence(workspaceId, selectedTheory.theory_id, input);
      // Reload theories to get updated evidence_links
      theories = await getWorkspaceTheories(workspaceId);
      linkEntityId = '';
      linkQualification = 'supports';
    } catch {
      // ignore
    } finally {
      isLinking = false;
    }
  }

  async function handleUnlinkEvidence(evidenceId: string) {
    if (!selectedTheory) return;
    try {
      await unlinkEvidence(workspaceId, selectedTheory.theory_id, evidenceId);
      theories = await getWorkspaceTheories(workspaceId);
    } catch {
      // ignore
    }
  }

  async function handleDelete() {
    if (!selectedTheory) return;
    isDeleting = true;
    try {
      await deleteTheory(workspaceId, selectedTheory.theory_id);
      theories = theories.filter(t => t.theory_id !== selectedTheory!.theory_id);
      selectedTheoryId = null;
      confirmDelete = false;
    } catch {
      // ignore
    } finally {
      isDeleting = false;
    }
  }
</script>

<div class="tm">
  {#if loading}
    <div class="tm-loading"><div class="spinner"></div></div>
  {:else if error}
    <p class="tm-error">{error}</p>
  {:else if selectedTheoryId && selectedTheory}
    <!-- ── Theory detail ── -->
    <div class="tm-detail">
      <button class="tm-back" onclick={() => { selectedTheoryId = null; confirmDelete = false; }}>
        <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
          <path d="M19 12H5M12 5l-7 7 7 7"/>
        </svg>
        Back to theories
      </button>

      <p class="tm-theory-text">{selectedTheory.theory_text}</p>

      <!-- Status inline edit -->
      <div class="tm-field">
        <label class="tm-label" for="tm-status">Status</label>
        <select
          id="tm-status"
          class="tm-select"
          value={selectedTheory.theory_status}
          disabled={isUpdatingStatus}
          onchange={(e) => handleStatusChange((e.target as HTMLSelectElement).value as TheoryStatus)}
        >
          <option value="active">Active</option>
          <option value="confirmed">Confirmed</option>
          <option value="abandoned">Abandoned</option>
        </select>
      </div>

      <!-- Evidence links -->
      <div class="tm-section">
        <h3 class="tm-section-title">Evidence</h3>
        {#if selectedTheory.evidence_links.length === 0}
          <p class="tm-muted">No evidence linked yet.</p>
        {:else}
          <ul class="tm-ev-list">
            {#each selectedTheory.evidence_links as link (link.evidence.entity_id)}
              <li class="tm-ev-item">
                <span class="tm-ev-name">{link.evidence.name}</span>
                <span class="tm-qual-badge" style="color: {qualColor(link.qualification)}; border-color: {qualColor(link.qualification)}">
                  {link.qualification}
                </span>
                <button
                  class="tm-unlink-btn"
                  onclick={() => handleUnlinkEvidence(link.evidence.entity_id)}
                  title="Unlink"
                >
                  <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                    <path d="M18 6L6 18M6 6l12 12"/>
                  </svg>
                </button>
              </li>
            {/each}
          </ul>
        {/if}

        <!-- Link evidence form -->
        {#if unlinkableEntities.length > 0}
          <div class="tm-link-form">
            <select class="tm-select" bind:value={linkEntityId}>
              <option value="">Select entity...</option>
              {#each unlinkableEntities as e (e.entity_id)}
                <option value={e.entity_id}>{e.name}</option>
              {/each}
            </select>
            <select class="tm-select" bind:value={linkQualification}>
              <option value="supports">Supports</option>
              <option value="weakens">Weakens</option>
              <option value="inconclusive">Inconclusive</option>
            </select>
            <button
              class="tm-btn tm-btn--primary"
              onclick={handleLinkEvidence}
              disabled={isLinking || !linkEntityId}
            >
              {isLinking ? 'Linking...' : 'Link'}
            </button>
          </div>
        {/if}
      </div>

      <!-- Related theories -->
      {#if selectedTheory.relationships.length > 0}
        <div class="tm-section">
          <h3 class="tm-section-title">Related Theories</h3>
          <ul class="tm-rel-list">
            {#each selectedTheory.relationships as rel (rel.related_theory_id)}
              <li class="tm-rel-item">
                <span class="tm-rel-type-badge" style="color: {relTypeColor(rel.relationship_type)}; border-color: {relTypeColor(rel.relationship_type)}">
                  {rel.relationship_type.replace(/_/g, ' ')}
                </span>
                <button
                  class="tm-rel-text"
                  onclick={() => { selectedTheoryId = rel.related_theory_id; }}
                >
                  {rel.related_theory_text}
                </button>
              </li>
            {/each}
          </ul>
        </div>
      {/if}

      <!-- Delete -->
      <div class="tm-delete-section">
        {#if !confirmDelete}
          <button class="tm-btn tm-btn--danger-outline" onclick={() => { confirmDelete = true; }}>
            Delete Theory
          </button>
        {:else}
          <p class="tm-confirm-text">Are you sure? This cannot be undone.</p>
          <div class="tm-confirm-actions">
            <button
              class="tm-btn tm-btn--danger"
              onclick={handleDelete}
              disabled={isDeleting}
            >
              {isDeleting ? 'Deleting...' : 'Yes, delete'}
            </button>
            <button class="tm-btn tm-btn--secondary" onclick={() => { confirmDelete = false; }}>
              Cancel
            </button>
          </div>
        {/if}
      </div>
    </div>

  {:else if showCreateForm}
    <!-- ── Create form ── -->
    <div class="tm-create-form">
      <h3 class="tm-form-title">New Theory</h3>
      <textarea
        class="tm-textarea"
        bind:value={createInput.theory_text}
        placeholder="State your working theory..."
        rows="4"
      ></textarea>
      <select class="tm-select" bind:value={createInput.status}>
        <option value="active">Active</option>
        <option value="confirmed">Confirmed</option>
        <option value="abandoned">Abandoned</option>
      </select>
      {#if createError}
        <p class="tm-error-inline">{createError}</p>
      {/if}
      <div class="tm-form-actions">
        <button
          class="tm-btn tm-btn--primary"
          onclick={handleCreate}
          disabled={isCreating || !createInput.theory_text.trim()}
        >
          {isCreating ? 'Creating...' : 'Create'}
        </button>
        <button class="tm-btn tm-btn--secondary" onclick={() => { showCreateForm = false; createError = null; }}>
          Cancel
        </button>
      </div>
    </div>

  {:else}
    <!-- ── Theory list ── -->
    <div class="tm-topbar">
      <button class="tm-btn tm-btn--primary" onclick={() => { showCreateForm = true; }}>
        + New Theory
      </button>
    </div>

    {#if theories.length === 0}
      <p class="tm-empty">No theories yet. Start building your analysis.</p>
    {:else}
      <ul class="tm-list">
        {#each theories as theory (theory.theory_id)}
          {@const counts = evidenceCounts(theory)}
          <li>
            <button class="tm-card" onclick={() => { selectedTheoryId = theory.theory_id; }}>
              <div class="tm-card-header">
                <span class="tm-card-status" style="color: {statusColor(theory.theory_status)}; border-color: {statusColor(theory.theory_status)}">
                  {theory.theory_status}
                </span>
                <span class="tm-card-time">{formatRelTime(theory.created_at)}</span>
              </div>
              <p class="tm-card-text">{theory.theory_text}</p>
              <div class="tm-card-counts">
                <span class="tm-count-chip" style="color: var(--qualification-supports)">
                  {counts.s} supporting
                </span>
                <span class="tm-count-sep">·</span>
                <span class="tm-count-chip" style="color: var(--qualification-weakens)">
                  {counts.w} weakening
                </span>
                <span class="tm-count-sep">·</span>
                <span class="tm-count-chip" style="color: var(--qualification-inconclusive)">
                  {counts.i} inconclusive
                </span>
              </div>
            </button>
          </li>
        {/each}
      </ul>
    {/if}
  {/if}
</div>

<style>
  .tm {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
  }

  .tm-loading {
    display: flex;
    justify-content: center;
    padding: 24px;
  }

  .spinner {
    width: 24px;
    height: 24px;
    border: 2px solid var(--glass-border);
    border-top-color: var(--accent-primary);
    border-radius: 50%;
    animation: spin 0.7s linear infinite;
  }

  @keyframes spin {
    to { transform: rotate(360deg); }
  }

  .tm-error {
    padding: 12px;
    font-size: 0.82rem;
    color: var(--accent-danger);
  }

  .tm-error-inline {
    font-size: 0.78rem;
    color: var(--accent-danger);
    margin: 0;
  }

  .tm-empty {
    padding: 24px 12px;
    font-size: 0.82rem;
    color: var(--text-muted);
    text-align: center;
  }

  .tm-muted {
    font-size: 0.78rem;
    color: var(--text-muted);
    margin: 0;
  }

  .tm-topbar {
    padding: 10px 12px;
    border-bottom: 1px solid var(--glass-border);
    flex-shrink: 0;
  }

  .tm-list {
    list-style: none;
    overflow-y: auto;
    flex: 1;
    min-height: 0;
  }

  .tm-card {
    width: 100%;
    text-align: left;
    background: var(--bg-secondary);
    border: 1px solid var(--glass-border);
    border-radius: var(--border-radius);
    padding: 14px 16px;
    margin: 8px 12px;
    width: calc(100% - 24px);
    cursor: pointer;
    transition: border-color var(--transition-fast);
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .tm-card:hover {
    border-color: var(--glass-border-hover);
  }

  .tm-card-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .tm-card-status {
    font-size: 0.62rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    padding: 2px 6px;
    border-radius: var(--border-radius-sm);
    border: 1px solid currentColor;
  }

  .tm-card-time {
    font-size: 0.7rem;
    color: var(--text-muted);
  }

  .tm-card-text {
    font-size: 0.85rem;
    color: var(--text-primary);
    margin: 0;
    line-height: var(--line-height-normal);
    line-clamp: 3;
    display: -webkit-box;
    -webkit-line-clamp: 3;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }

  .tm-card-counts {
    display: flex;
    align-items: center;
    gap: 4px;
    flex-wrap: wrap;
  }

  .tm-count-chip {
    font-size: 0.68rem;
    font-weight: 500;
  }

  .tm-count-sep {
    font-size: 0.65rem;
    color: var(--text-muted);
    opacity: 0.5;
  }

  /* Detail view */
  .tm-detail {
    display: flex;
    flex-direction: column;
    gap: 16px;
    padding: 12px;
    overflow-y: auto;
    flex: 1;
  }

  .tm-back {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    background: none;
    border: none;
    cursor: pointer;
    color: var(--text-muted);
    font-size: 0.75rem;
    font-family: var(--font-sans);
    padding: 0;
    transition: color var(--transition-fast);
  }

  .tm-back:hover {
    color: var(--text-primary);
  }

  .tm-theory-text {
    font-size: 0.9rem;
    color: var(--text-primary);
    line-height: var(--line-height-normal);
    margin: 0;
  }

  .tm-field {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .tm-label {
    font-size: 0.72rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--text-muted);
    flex-shrink: 0;
  }

  .tm-select {
    background: var(--bg-tertiary);
    border: 1px solid var(--glass-border);
    border-radius: var(--border-radius-sm);
    color: var(--text-primary);
    font-size: 0.8rem;
    font-family: var(--font-sans);
    padding: 4px 8px;
    cursor: pointer;
    flex: 1;
  }

  .tm-select:focus {
    outline: none;
    border-color: var(--accent-primary);
  }

  .tm-section {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .tm-section-title {
    font-size: 0.72rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--text-muted);
    margin: 0;
  }

  .tm-ev-list {
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .tm-ev-item {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 10px;
    background: var(--bg-secondary);
    border: 1px solid var(--glass-border);
    border-radius: var(--border-radius-sm);
  }

  .tm-ev-name {
    flex: 1;
    font-size: 0.82rem;
    color: var(--text-primary);
  }

  .tm-qual-badge {
    font-size: 0.6rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    padding: 2px 6px;
    border-radius: var(--border-radius-sm);
    border: 1px solid currentColor;
    flex-shrink: 0;
  }

  .tm-unlink-btn {
    background: none;
    border: none;
    cursor: pointer;
    color: var(--text-muted);
    display: flex;
    align-items: center;
    padding: 2px;
    border-radius: 2px;
    transition: color var(--transition-fast);
    flex-shrink: 0;
  }

  .tm-unlink-btn:hover {
    color: var(--accent-danger);
  }

  .tm-link-form {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
    align-items: center;
  }

  .tm-rel-list {
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .tm-rel-item {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .tm-rel-type-badge {
    font-size: 0.6rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    padding: 2px 6px;
    border-radius: var(--border-radius-sm);
    border: 1px solid currentColor;
    flex-shrink: 0;
  }

  .tm-rel-text {
    background: none;
    border: none;
    cursor: pointer;
    color: var(--text-secondary);
    font-size: 0.82rem;
    font-family: var(--font-sans);
    padding: 0;
    text-align: left;
    transition: color var(--transition-fast);
  }

  .tm-rel-text:hover {
    color: var(--text-primary);
  }

  .tm-delete-section {
    margin-top: 8px;
    padding-top: 12px;
    border-top: 1px solid var(--glass-border);
  }

  .tm-confirm-text {
    font-size: 0.82rem;
    color: var(--text-secondary);
    margin: 0 0 8px;
  }

  .tm-confirm-actions {
    display: flex;
    gap: 8px;
  }

  /* Buttons */
  .tm-btn {
    display: inline-flex;
    align-items: center;
    padding: 6px 14px;
    border-radius: var(--border-radius-sm);
    font-size: 0.78rem;
    font-weight: 500;
    font-family: var(--font-sans);
    cursor: pointer;
    border: 1px solid transparent;
    transition: all var(--transition-fast);
  }

  .tm-btn:disabled {
    opacity: var(--opacity-disabled);
    cursor: not-allowed;
  }

  .tm-btn--primary {
    background: var(--accent-primary);
    color: var(--bg-primary);
    border-color: var(--accent-primary);
  }

  .tm-btn--primary:hover:not(:disabled) {
    background: var(--accent-primary-hover);
    border-color: var(--accent-primary-hover);
  }

  .tm-btn--secondary {
    background: var(--bg-secondary);
    color: var(--text-secondary);
    border-color: var(--glass-border);
  }

  .tm-btn--secondary:hover:not(:disabled) {
    border-color: var(--glass-border-hover);
    color: var(--text-primary);
  }

  .tm-btn--danger {
    background: var(--accent-danger);
    color: var(--text-inverse);
    border-color: var(--accent-danger);
  }

  .tm-btn--danger-outline {
    background: transparent;
    color: var(--accent-danger);
    border-color: var(--accent-danger);
  }

  .tm-btn--danger-outline:hover:not(:disabled) {
    background: color-mix(in srgb, var(--accent-danger) 10%, transparent);
  }

  /* Create form */
  .tm-create-form {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 16px;
  }

  .tm-form-title {
    font-size: 0.9rem;
    font-weight: 600;
    color: var(--text-primary);
    margin: 0;
  }

  .tm-textarea {
    background: var(--bg-secondary);
    border: 1px solid var(--glass-border);
    border-radius: var(--border-radius-sm);
    color: var(--text-primary);
    font-size: 0.85rem;
    font-family: var(--font-sans);
    padding: 10px 12px;
    resize: vertical;
    line-height: var(--line-height-normal);
  }

  .tm-textarea:focus {
    outline: none;
    border-color: var(--accent-primary);
  }

  .tm-form-actions {
    display: flex;
    gap: 8px;
  }
</style>
