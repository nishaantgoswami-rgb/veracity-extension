<script lang="ts">
  import {
    getWorkspaceDetail,
    getWorkspaceNotes,
    addWorkspaceSource,
    addWorkspaceNote,
    getMonitorUpdates,
    acknowledgeUpdate,
    acknowledgeAllUpdates,
    toggleMonitoring,
  } from '../api';
  import { showError, showSuccess } from '../stores/notifications';
  import type { WorkspaceDetail, WorkspaceNoteInfo, MonitorUpdate } from '../types';

  interface Props {
    workspaceId: string;
    onBack?: () => void;
  }

  let { workspaceId, onBack }: Props = $props();

  let detail: WorkspaceDetail | null = $state(null);
  let notes: WorkspaceNoteInfo[] = $state([]);
  let loading = $state(true);
  let activeTab: 'summary' | 'analysis' | 'sources' | 'evidence' = $state('summary');

  // Monitor state (kept in header, not a tab)
  let monitorUpdates: MonitorUpdate[] = $state([]);
  let monitoringEnabled = $state(false);

  // Add source form
  let showAddSource = $state(false);
  let newSourceUrl = $state('');
  let newSourceTitle = $state('');
  let newSourceType = $state('');

  // Add note form
  let showAddNote = $state(false);
  let newNoteContent = $state('');
  let newNoteType = $state('observation');

  async function loadDetail() {
    loading = true;
    try {
      detail = await getWorkspaceDetail(workspaceId);
      notes = await getWorkspaceNotes(workspaceId);
      monitoringEnabled = detail?.monitoring_enabled ?? false;
      try { monitorUpdates = await getMonitorUpdates(workspaceId); } catch { /* silent */ }
    } catch (e) {
      console.error('Failed to load workspace detail:', e);
      showError('Failed to load workspace details.');
    } finally {
      loading = false;
    }
  }

  $effect(() => {
    loadDetail();
  });

  function formatDate(dateStr: string): string {
    const date = new Date(dateStr);
    return date.toLocaleDateString('en-US', {
      month: 'short',
      day: 'numeric',
      year: 'numeric',
      hour: 'numeric',
      minute: '2-digit',
    });
  }

  async function handleAddSource() {
    if (!newSourceUrl.trim()) return;
    try {
      const source = await addWorkspaceSource(
        workspaceId,
        newSourceUrl.trim(),
        newSourceTitle.trim() || null,
        newSourceType.trim() || null,
      );
      if (detail) {
        detail = { ...detail, sources: [source, ...detail.sources] };
      }
      newSourceUrl = '';
      newSourceTitle = '';
      newSourceType = '';
      showAddSource = false;
      showSuccess('Source added');
    } catch (e) {
      console.error('Failed to add source:', e);
      showError('Failed to add source. It may already exist in this workspace.');
    }
  }

  async function handleAddNote() {
    if (!newNoteContent.trim()) return;
    try {
      const note = await addWorkspaceNote(
        workspaceId,
        newNoteContent.trim(),
        newNoteType || null,
      );
      notes = [note, ...notes];
      newNoteContent = '';
      newNoteType = 'observation';
      showAddNote = false;
      showSuccess('Note added');
    } catch (e) {
      console.error('Failed to add note:', e);
      showError('Failed to add note.');
    }
  }

  function getNoteTypeLabel(type: string | null): string {
    switch (type) {
      case 'observation': return 'Observation';
      case 'evidence': return 'Evidence';
      case 'question': return 'Question';
      default: return 'Note';
    }
  }

  function getNoteTypeColor(type: string | null): string {
    switch (type) {
      case 'observation': return 'var(--accent-primary)';
      case 'evidence': return 'var(--accent-success)';
      case 'question': return 'var(--accent-warning)';
      default: return 'var(--text-tertiary)';
    }
  }

  let unacknowledgedCount = $derived(monitorUpdates.filter(u => !u.acknowledged).length);

  async function handleToggleMonitoring() {
    try {
      const newState = !monitoringEnabled;
      await toggleMonitoring(workspaceId, newState);
      monitoringEnabled = newState;
      showSuccess(newState ? 'Monitoring enabled' : 'Monitoring disabled');
    } catch (e) {
      console.error('Failed to toggle monitoring:', e);
      showError('Failed to toggle monitoring.');
    }
  }

  async function handleAcknowledgeUpdate(id: string) {
    try {
      await acknowledgeUpdate(id);
      monitorUpdates = monitorUpdates.map(u => u.id === id ? { ...u, acknowledged: true } : u);
    } catch (e) {
      showError('Failed to acknowledge update.');
    }
  }

  async function handleAcknowledgeAll() {
    try {
      await acknowledgeAllUpdates(workspaceId);
      monitorUpdates = monitorUpdates.map(u => ({ ...u, acknowledged: true }));
      showSuccess('All updates acknowledged');
    } catch (e) {
      showError('Failed to acknowledge updates.');
    }
  }
</script>

<div class="workspace-detail">
  {#if loading}
    <div class="loading-state">
      <svg width="32" height="32" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" class="spin">
        <path d="M12 2v4M12 18v4M4.93 4.93l2.83 2.83M16.24 16.24l2.83 2.83M2 12h4M18 12h4M4.93 19.07l2.83-2.83M16.24 7.76l2.83-2.83"/>
      </svg>
      <p>Loading workspace...</p>
    </div>
  {:else if detail}
    <header class="detail-header">
      <div class="header-top">
        <button class="back-btn" onclick={() => onBack?.()}>
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
            <path d="M19 12H5M12 19l-7-7 7-7"/>
          </svg>
          Case Library
        </button>
        <span class="status-badge" class:active={detail.status === 'active'} class:archived={detail.status === 'archived'}>
          {detail.status}
        </span>
      </div>

      <div class="header-main">
        <h1>{detail.name}</h1>
        {#if detail.description}
          <p class="description">{detail.description}</p>
        {/if}
      </div>

      <div class="header-stats">
        <div class="stat">
          <span class="stat-value">{detail.sources.length}</span>
          <span class="stat-label">Sources</span>
        </div>
        <div class="stat">
          <span class="stat-value">{detail.evidence.length}</span>
          <span class="stat-label">Evidence</span>
        </div>
        <div class="stat">
          <span class="stat-value">{detail.article_count}</span>
          <span class="stat-label">Articles</span>
        </div>
        {#if detail.engine_status}
          <div class="stat engine-status">
            <span class="stat-value">{detail.engine_status}</span>
            <span class="stat-label">Engine</span>
          </div>
        {/if}
        <button class="monitoring-toggle" class:enabled={monitoringEnabled} onclick={handleToggleMonitoring} title={monitoringEnabled ? 'Disable monitoring' : 'Enable monitoring'}>
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
            <circle cx="12" cy="12" r="10"/>
            <path d="M12 6v6l4 2"/>
          </svg>
          <span class="stat-label">{monitoringEnabled ? 'Monitoring On' : 'Monitoring Off'}</span>
          {#if unacknowledgedCount > 0}
            <span class="update-badge">{unacknowledgedCount}</span>
          {/if}
        </button>
      </div>

      {#if detail.summary?.focus_areas?.length > 0}
        <div class="topic-tags">
          {#each detail.summary.focus_areas as area}
            <span class="topic-tag">{area}</span>
          {/each}
        </div>
      {/if}
      {#if detail.summary?.tags?.length > 0}
        <div class="topic-tags">
          {#each detail.summary.tags as tag}
            <span class="topic-tag tag">{tag}</span>
          {/each}
        </div>
      {/if}
    </header>

    <nav class="tab-nav" role="tablist">
      <button
        class="tab-btn"
        class:active={activeTab === 'summary'}
        role="tab"
        aria-selected={activeTab === 'summary'}
        onclick={() => activeTab = 'summary'}
      >Summary</button>
      <button
        class="tab-btn"
        class:active={activeTab === 'analysis'}
        role="tab"
        aria-selected={activeTab === 'analysis'}
        onclick={() => activeTab = 'analysis'}
      >Analysis</button>
      <button
        class="tab-btn"
        class:active={activeTab === 'sources'}
        role="tab"
        aria-selected={activeTab === 'sources'}
        onclick={() => activeTab = 'sources'}
      >Sources ({detail.sources.length})</button>
      <button
        class="tab-btn"
        class:active={activeTab === 'evidence'}
        role="tab"
        aria-selected={activeTab === 'evidence'}
        onclick={() => activeTab = 'evidence'}
      >Evidence ({detail.evidence.length})</button>
    </nav>

    <div class="tab-content">
      {#if activeTab === 'summary'}
        <div class="summary-tab">
          <div class="info-card">
            <h3>Workspace Info</h3>
            <dl class="info-grid">
              <dt>Created</dt>
              <dd>{formatDate(detail.created_at)}</dd>
              <dt>Last Updated</dt>
              <dd>{formatDate(detail.updated_at)}</dd>
              {#if detail.template}
                <dt>Template</dt>
                <dd>{detail.template}</dd>
              {/if}
              <dt>Type</dt>
              <dd>{detail.workspace_type}</dd>
              <dt>Status</dt>
              <dd>{detail.status}</dd>
              {#if detail.engine_status}
                <dt>Engine Status</dt>
                <dd>{detail.engine_status}</dd>
              {/if}
            </dl>
          </div>

          {#if detail.summary?.overview}
            <div class="info-card">
              <h3>Overview</h3>
              <p class="overview-text">{detail.summary.overview}</p>
            </div>
          {/if}

          {#if detail.analysis?.primary_claim}
            <div class="info-card">
              <h3>Primary Claim</h3>
              <p class="claim-text">{detail.analysis.primary_claim}</p>
            </div>
          {/if}

          {#if detail.sources.length > 0}
            <div class="info-card">
              <h3>Recent Sources</h3>
              <ul class="preview-list">
                {#each detail.sources.slice(0, 5) as source}
                  <li>
                    <a href={source.url} target="_blank" rel="noopener noreferrer">{source.title || source.url}</a>
                    {#if source.source_type}
                      <span class="type-label">{source.source_type}</span>
                    {/if}
                  </li>
                {/each}
              </ul>
              {#if detail.sources.length > 5}
                <button class="see-all-btn" onclick={() => activeTab = 'sources'}>
                  See all {detail.sources.length} sources
                </button>
              {/if}
            </div>
          {/if}

          {#if detail.evidence.length > 0}
            <div class="info-card">
              <h3>Evidence Summary</h3>
              <ul class="preview-list">
                {#each detail.evidence.slice(0, 3) as ev}
                  <li>
                    {#if ev.claim}
                      <p>{ev.claim.slice(0, 120)}{ev.claim.length > 120 ? '...' : ''}</p>
                    {/if}
                    {#if ev.credibility_score !== null}
                      <span class="type-label">Credibility: {ev.credibility_score}%</span>
                    {/if}
                  </li>
                {/each}
              </ul>
              {#if detail.evidence.length > 3}
                <button class="see-all-btn" onclick={() => activeTab = 'evidence'}>
                  See all {detail.evidence.length} evidence items
                </button>
              {/if}
            </div>
          {/if}
        </div>

      {:else if activeTab === 'analysis'}
        <div class="analysis-tab">
          <div class="info-card">
            <h3>Analysis</h3>
            <dl class="info-grid">
              {#if detail.analysis?.primary_claim}
                <dt>Primary Claim</dt>
                <dd class="claim-text">{detail.analysis.primary_claim}</dd>
              {/if}
              {#if detail.analysis?.confidence_level}
                <dt>Confidence Level</dt>
                <dd class="confidence-badge" class:high={detail.analysis.confidence_level === 'high'} class:medium={detail.analysis.confidence_level === 'medium'} class:low={detail.analysis.confidence_level === 'low'}>
                  {detail.analysis.confidence_level}
                </dd>
              {/if}
            </dl>
          </div>

          {#if detail.analysis?.key_findings?.length > 0}
            <div class="info-card">
              <h3>Key Findings</h3>
              <ul class="findings-list">
                {#each detail.analysis.key_findings as finding}
                  <li>{finding}</li>
                {/each}
              </ul>
            </div>
          {/if}

          {#if notes.length > 0}
            <div class="info-card">
              <h3>Notes</h3>
              <ul class="preview-list notes-preview">
                {#each notes.slice(0, 5) as note}
                  <li>
                    <span class="note-badge" style="color: {getNoteTypeColor(note.note_type)}">
                      {getNoteTypeLabel(note.note_type)}
                    </span>
                    <p>{note.content.slice(0, 150)}{note.content.length > 150 ? '...' : ''}</p>
                  </li>
                {/each}
              </ul>
            </div>
          {/if}
        </div>

      {:else if activeTab === 'sources'}
        <div class="sources-tab">
          <div class="tab-header">
            <h2>Sources</h2>
            <button class="primary-btn" onclick={() => showAddSource = !showAddSource}>
              <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                <path d="M12 5v14M5 12h14"/>
              </svg>
              Add Source
            </button>
          </div>

          {#if showAddSource}
            <div class="add-form">
              <div class="form-row">
                <input
                  type="url"
                  placeholder="Source URL *"
                  bind:value={newSourceUrl}
                />
                <input
                  type="text"
                  placeholder="Title (optional)"
                  bind:value={newSourceTitle}
                />
                <select bind:value={newSourceType}>
                  <option value="">Type (optional)</option>
                  <option value="web">Web</option>
                  <option value="document">Document</option>
                  <option value="rss">RSS Feed</option>
                  <option value="government">Government</option>
                  <option value="academic">Academic</option>
                </select>
              </div>
              <div class="form-actions">
                <button class="secondary-btn" onclick={() => showAddSource = false}>Cancel</button>
                <button class="primary-btn" onclick={handleAddSource} disabled={!newSourceUrl.trim()}>Add</button>
              </div>
            </div>
          {/if}

          {#if detail.sources.length === 0}
            <div class="empty-tab">
              <p>No sources attached yet. Add URLs to track evidence.</p>
            </div>
          {:else}
            <div class="source-list">
              {#each detail.sources as source (source.id)}
                <div class="source-item">
                  <div class="source-info">
                    <a href={source.url} target="_blank" rel="noopener noreferrer" class="source-url">
                      {source.title || source.url}
                    </a>
                    {#if source.title}
                      <span class="source-url-small">{source.url}</span>
                    {/if}
                  </div>
                  <div class="source-meta">
                    {#if source.source_type}
                      <span class="type-label">{source.source_type}</span>
                    {/if}
                    <span class="date-label">{formatDate(source.added_at)}</span>
                  </div>
                </div>
              {/each}
            </div>
          {/if}
        </div>

      {:else if activeTab === 'evidence'}
        <div class="evidence-tab">
          <div class="tab-header">
            <h2>Evidence</h2>
          </div>

          {#if detail.evidence.length === 0}
            <div class="empty-tab">
              <p>No evidence items yet. Evidence will appear here as claims are assessed.</p>
            </div>
          {:else}
            <div class="evidence-list">
              {#each detail.evidence as ev (ev.id)}
                <div class="evidence-item">
                  {#if ev.claim}
                    <p class="evidence-claim">{ev.claim}</p>
                  {/if}
                  <div class="evidence-meta">
                    {#if ev.credibility_score !== null}
                      <span class="credibility-score" class:high={ev.credibility_score >= 70} class:medium={ev.credibility_score >= 40 && ev.credibility_score < 70} class:low={ev.credibility_score < 40}>
                        Credibility: {ev.credibility_score}%
                      </span>
                    {/if}
                    {#if ev.has_primary_source}
                      <span class="primary-source-badge">Has Primary Source</span>
                    {/if}
                  </div>
                </div>
              {/each}
            </div>
          {/if}
        </div>

      {:else if activeTab === 'notes'}
        <div class="notes-tab">
          <div class="tab-header">
            <h2>Notes</h2>
            <button class="primary-btn" onclick={() => showAddNote = !showAddNote}>
              <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                <path d="M12 5v14M5 12h14"/>
              </svg>
              Add Note
            </button>
          </div>

          {#if showAddNote}
            <div class="add-form">
              <div class="form-col">
                <select bind:value={newNoteType}>
                  <option value="observation">Observation</option>
                  <option value="evidence">Evidence</option>
                  <option value="question">Question</option>
                </select>
                <textarea
                  placeholder="Write your note..."
                  bind:value={newNoteContent}
                  rows="4"
                ></textarea>
              </div>
              <div class="form-actions">
                <button class="secondary-btn" onclick={() => showAddNote = false}>Cancel</button>
                <button class="primary-btn" onclick={handleAddNote} disabled={!newNoteContent.trim()}>Add Note</button>
              </div>
            </div>
          {/if}

          {#if notes.length === 0}
            <div class="empty-tab">
              <p>No notes yet. Add observations, evidence, or questions.</p>
            </div>
          {:else}
            <div class="note-list">
              {#each notes as note (note.id)}
                <div class="note-item">
                  <div class="note-header">
                    <span class="note-badge" style="color: {getNoteTypeColor(note.note_type)}">
                      {getNoteTypeLabel(note.note_type)}
                    </span>
                    <span class="note-date">{formatDate(note.created_at)}</span>
                  </div>
                  <p class="note-content">{note.content}</p>
                </div>
              {/each}
            </div>
          {/if}
        </div>
      {/if}
    </div>
  {/if}
</div>

<style>
  .workspace-detail {
    padding: 24px;
    height: 100%;
    overflow-y: auto;
    max-width: 960px;
    margin: 0 auto;
  }

  .loading-state {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    height: 200px;
    color: var(--text-tertiary);
    gap: 12px;
  }

  /* Header */
  .detail-header {
    margin-bottom: 24px;
  }

  .header-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 16px;
  }

  .back-btn {
    display: flex;
    align-items: center;
    gap: 6px;
    background: none;
    border: none;
    color: var(--text-tertiary);
    font-size: 0.8rem;
    cursor: pointer;
    padding: 4px 0;
    transition: color 0.15s;
  }

  .back-btn:hover {
    color: var(--text-primary);
  }

  .status-badge {
    font-size: 0.7rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    padding: 3px 10px;
    border-radius: 999px;
    background: var(--bg-tertiary);
    color: var(--text-tertiary);
  }

  .status-badge.active {
    background: color-mix(in srgb, var(--accent-success) 15%, transparent);
    color: var(--accent-success);
  }

  .status-badge.archived {
    background: color-mix(in srgb, var(--accent-warning) 15%, transparent);
    color: var(--accent-warning);
  }

  .header-main h1 {
    font-size: 1.5rem;
    font-weight: 700;
    color: var(--text-primary);
    margin: 0 0 6px 0;
  }

  .header-main .description {
    font-size: 0.875rem;
    color: var(--text-secondary);
    margin: 0;
    line-height: 1.6;
  }

  .header-stats {
    display: flex;
    gap: 24px;
    margin-top: 16px;
    padding: 12px 0;
    border-top: 1px solid var(--glass-border);
    border-bottom: 1px solid var(--glass-border);
  }

  .stat {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 2px;
  }

  .monitoring-toggle {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 4px 12px;
    border: 1px solid var(--glass-border);
    border-radius: 999px;
    background: var(--bg-tertiary);
    color: var(--text-tertiary);
    font-size: 0.7rem;
    cursor: pointer;
    transition: all 0.15s;
  }

  .monitoring-toggle:hover {
    border-color: var(--accent-primary);
    color: var(--text-secondary);
  }

  .monitoring-toggle.enabled {
    border-color: color-mix(in srgb, var(--accent-success) 40%, transparent);
    background: color-mix(in srgb, var(--accent-success) 10%, transparent);
    color: var(--accent-success);
  }

  .stat-value {
    font-size: 1.25rem;
    font-weight: 700;
    color: var(--text-primary);
  }

  .stat-label {
    font-size: 0.7rem;
    color: var(--text-tertiary);
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }

  .topic-tags {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 12px;
  }

  .topic-tag {
    font-size: 0.7rem;
    padding: 3px 10px;
    background: var(--bg-tertiary);
    color: var(--text-tertiary);
    border-radius: 4px;
  }

  /* Tabs */
  .tab-nav {
    display: flex;
    gap: 0;
    border-bottom: 1px solid var(--glass-border);
    margin-bottom: 24px;
  }

  .tab-btn {
    padding: 10px 20px;
    background: none;
    border: none;
    border-bottom: 2px solid transparent;
    color: var(--text-tertiary);
    font-size: 0.875rem;
    font-weight: 500;
    cursor: pointer;
    transition: all 0.15s;
  }

  .tab-btn:hover {
    color: var(--text-secondary);
  }

  .tab-btn.active {
    color: var(--accent-primary);
    border-bottom-color: var(--accent-primary);
  }

  /* Tab content */
  .tab-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 16px;
  }

  .tab-header h2 {
    font-size: 1rem;
    font-weight: 600;
    color: var(--text-primary);
    margin: 0;
  }

  .empty-tab {
    text-align: center;
    padding: 48px 24px;
    color: var(--text-tertiary);
    font-size: 0.875rem;
  }

  /* Summary tab */
  .summary-tab {
    display: flex;
    flex-direction: column;
    gap: 20px;
  }

  .info-card {
    background: var(--bg-secondary);
    border: 1px solid var(--glass-border);
    border-radius: 10px;
    padding: 20px;
  }

  .info-card h3 {
    font-size: 0.85rem;
    font-weight: 600;
    color: var(--text-primary);
    margin: 0 0 12px 0;
    text-transform: uppercase;
    letter-spacing: 0.03em;
  }

  .info-grid {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 8px 16px;
  }

  .info-grid dt {
    font-size: 0.8rem;
    color: var(--text-tertiary);
  }

  .info-grid dd {
    font-size: 0.8rem;
    color: var(--text-secondary);
    margin: 0;
  }

  .preview-list {
    list-style: none;
    padding: 0;
    margin: 0;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .preview-list li {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .preview-list a {
    font-size: 0.8rem;
    color: var(--accent-primary);
    text-decoration: none;
  }

  .preview-list a:hover {
    text-decoration: underline;
  }

  .notes-preview li {
    flex-direction: column;
    align-items: flex-start;
    gap: 4px;
  }

  .notes-preview p {
    font-size: 0.8rem;
    color: var(--text-secondary);
    margin: 0;
    line-height: 1.5;
  }

  .see-all-btn {
    margin-top: 12px;
    background: none;
    border: none;
    color: var(--accent-primary);
    font-size: 0.8rem;
    cursor: pointer;
    padding: 0;
  }

  .see-all-btn:hover {
    text-decoration: underline;
  }

  .type-label {
    font-size: 0.65rem;
    padding: 2px 8px;
    background: var(--bg-tertiary);
    color: var(--text-tertiary);
    border-radius: 4px;
    text-transform: uppercase;
    letter-spacing: 0.03em;
  }

  /* Source list */
  .source-list {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .source-item {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 12px 16px;
    background: var(--bg-secondary);
    border: 1px solid var(--glass-border);
    border-radius: 8px;
  }

  .source-info {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .source-url {
    font-size: 0.85rem;
    color: var(--accent-primary);
    text-decoration: none;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .source-url:hover {
    text-decoration: underline;
  }

  .source-url-small {
    font-size: 0.7rem;
    color: var(--text-tertiary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .source-meta {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-shrink: 0;
  }

  .date-label {
    font-size: 0.7rem;
    color: var(--text-tertiary);
    white-space: nowrap;
  }

  /* Note list */
  .note-list {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .note-item {
    padding: 16px;
    background: var(--bg-secondary);
    border: 1px solid var(--glass-border);
    border-radius: 8px;
  }

  .note-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 8px;
  }

  .note-badge {
    font-size: 0.7rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }

  .note-date {
    font-size: 0.7rem;
    color: var(--text-tertiary);
  }

  .note-content {
    font-size: 0.85rem;
    color: var(--text-secondary);
    margin: 0;
    line-height: 1.6;
    white-space: pre-wrap;
  }

  /* Forms */
  .add-form {
    background: var(--bg-secondary);
    border: 1px solid var(--glass-border);
    border-radius: 8px;
    padding: 16px;
    margin-bottom: 16px;
  }

  .form-row {
    display: flex;
    gap: 8px;
    margin-bottom: 12px;
  }

  .form-col {
    display: flex;
    flex-direction: column;
    gap: 8px;
    margin-bottom: 12px;
  }

  .form-row input,
  .form-row select,
  .form-col select,
  .form-col textarea {
    padding: 8px 12px;
    background: var(--bg-tertiary);
    border: 1px solid var(--glass-border);
    border-radius: 6px;
    color: var(--text-primary);
    font-size: 0.8rem;
    font-family: inherit;
    outline: none;
    transition: border-color 0.15s;
  }

  .form-row input {
    flex: 1;
  }

  .form-col textarea {
    resize: vertical;
    min-height: 80px;
  }

  .form-row input:focus,
  .form-row select:focus,
  .form-col select:focus,
  .form-col textarea:focus {
    border-color: var(--accent-primary);
  }

  .form-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }

  /* Buttons */
  .primary-btn {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 8px 14px;
    background: var(--accent-primary);
    color: white;
    border: none;
    border-radius: 6px;
    font-size: 0.8rem;
    font-weight: 500;
    cursor: pointer;
    transition: opacity 0.15s;
  }

  .primary-btn:hover:not(:disabled) {
    opacity: 0.9;
  }

  .primary-btn:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }

  .secondary-btn {
    padding: 8px 14px;
    background: var(--bg-tertiary);
    color: var(--text-secondary);
    border: 1px solid var(--glass-border);
    border-radius: 6px;
    font-size: 0.8rem;
    font-weight: 500;
    cursor: pointer;
    transition: all 0.15s;
  }

  .secondary-btn:hover {
    background: var(--bg-secondary);
    color: var(--text-primary);
  }

  /* Monitor tab */
  .tab-badge {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 16px;
    height: 16px;
    padding: 0 4px;
    border-radius: 8px;
    background: var(--accent-danger);
    color: white;
    font-size: 0.6rem;
    font-weight: 700;
    margin-left: 4px;
  }

  .update-list {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .update-item {
    padding: 14px 16px;
    background: var(--bg-secondary);
    border: 1px solid var(--glass-border);
    border-radius: 8px;
    border-left: 3px solid var(--accent-primary);
  }

  .update-item.acknowledged {
    opacity: 0.6;
    border-left-color: var(--glass-border);
  }

  .update-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .update-source {
    font-size: 0.85rem;
    color: var(--accent-primary);
    text-decoration: none;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .update-source:hover {
    text-decoration: underline;
  }

  .update-summary {
    font-size: 0.8rem;
    color: var(--text-secondary);
    margin: 6px 0 0 0;
    line-height: 1.5;
  }

  .update-time {
    font-size: 0.7rem;
    color: var(--text-tertiary);
    margin-top: 6px;
    display: block;
  }

  .ack-btn {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 28px;
    height: 28px;
    border: 1px solid var(--glass-border);
    border-radius: 6px;
    background: transparent;
    color: var(--text-tertiary);
    cursor: pointer;
    flex-shrink: 0;
    transition: all 0.15s;
  }

  .ack-btn:hover {
    background: color-mix(in srgb, var(--accent-success) 10%, transparent);
    border-color: var(--accent-success);
    color: var(--accent-success);
  }

  @keyframes spin {
    to { transform: rotate(360deg); }
  }
  .spin {
    animation: spin 1.2s linear infinite;
  }

  /* Analysis tab */
  .analysis-tab {
    display: flex;
    flex-direction: column;
    gap: 20px;
  }

  .overview-text {
    font-size: 0.875rem;
    color: var(--text-secondary);
    margin: 0;
    line-height: 1.6;
  }

  .claim-text {
    font-size: 0.875rem;
    color: var(--text-primary);
    font-weight: 500;
    margin: 0;
    line-height: 1.6;
  }

  .confidence-badge {
    display: inline-block;
    font-size: 0.7rem;
    font-weight: 600;
    padding: 2px 10px;
    border-radius: 4px;
    text-transform: uppercase;
    letter-spacing: 0.03em;
  }

  .confidence-badge.high {
    background: color-mix(in srgb, var(--accent-success) 15%, transparent);
    color: var(--accent-success);
  }

  .confidence-badge.medium {
    background: color-mix(in srgb, var(--accent-warning) 15%, transparent);
    color: var(--accent-warning);
  }

  .confidence-badge.low {
    background: color-mix(in srgb, var(--accent-danger) 15%, transparent);
    color: var(--accent-danger);
  }

  .findings-list {
    list-style: disc;
    padding-left: 20px;
    margin: 0;
  }

  .findings-list li {
    font-size: 0.85rem;
    color: var(--text-secondary);
    margin-bottom: 8px;
    line-height: 1.5;
  }

  /* Engine status */
  .engine-status .stat-value {
    font-size: 0.85rem;
    color: var(--accent-primary);
    text-transform: capitalize;
  }

  .update-badge {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 16px;
    height: 16px;
    padding: 0 4px;
    border-radius: 8px;
    background: var(--accent-danger);
    color: white;
    font-size: 0.6rem;
    font-weight: 700;
    margin-left: 4px;
  }

  .topic-tag.tag {
    background: color-mix(in srgb, var(--accent-primary) 15%, transparent);
    color: var(--accent-primary);
  }

  /* Evidence tab */
  .evidence-tab {
    display: flex;
    flex-direction: column;
    gap: 20px;
  }

  .evidence-list {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .evidence-item {
    padding: 16px;
    background: var(--bg-secondary);
    border: 1px solid var(--glass-border);
    border-radius: 8px;
  }

  .evidence-claim {
    font-size: 0.875rem;
    color: var(--text-secondary);
    margin: 0 0 10px 0;
    line-height: 1.6;
  }

  .evidence-meta {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }

  .credibility-score {
    font-size: 0.7rem;
    font-weight: 600;
    padding: 2px 8px;
    border-radius: 4px;
    text-transform: uppercase;
    letter-spacing: 0.03em;
  }

  .credibility-score.high {
    background: color-mix(in srgb, var(--accent-success) 15%, transparent);
    color: var(--accent-success);
  }

  .credibility-score.medium {
    background: color-mix(in srgb, var(--accent-warning) 15%, transparent);
    color: var(--accent-warning);
  }

  .credibility-score.low {
    background: color-mix(in srgb, var(--accent-danger) 15%, transparent);
    color: var(--accent-danger);
  }

  .primary-source-badge {
    font-size: 0.65rem;
    padding: 2px 8px;
    background: color-mix(in srgb, var(--accent-primary) 15%, transparent);
    color: var(--accent-primary);
    border-radius: 4px;
    text-transform: uppercase;
    letter-spacing: 0.03em;
  }
</style>
