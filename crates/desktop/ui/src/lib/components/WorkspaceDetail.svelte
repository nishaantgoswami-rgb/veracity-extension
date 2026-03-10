<script lang="ts">
  import {
    getWorkspaceDetail,
    getWorkspaceSources,
    getWorkspaceNotes,
    addWorkspaceSource,
    addWorkspaceNote,
  } from '../api';
  import { showError, showSuccess } from '../stores/notifications';
  import type { WorkspaceDetail, WorkspaceSourceInfo, WorkspaceNoteInfo } from '../types';

  interface Props {
    workspaceId: string;
    onBack?: () => void;
  }

  let { workspaceId, onBack }: Props = $props();

  let detail: WorkspaceDetail | null = $state(null);
  let sources: WorkspaceSourceInfo[] = $state([]);
  let notes: WorkspaceNoteInfo[] = $state([]);
  let loading = $state(true);
  let activeTab: 'summary' | 'sources' | 'notes' = $state('summary');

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
      sources = await getWorkspaceSources(workspaceId);
      notes = await getWorkspaceNotes(workspaceId);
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
      sources = [source, ...sources];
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
      case 'evidence': return '#10b981';
      case 'question': return '#f59e0b';
      default: return 'var(--text-tertiary)';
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
          <span class="stat-value">{sources.length}</span>
          <span class="stat-label">Sources</span>
        </div>
        <div class="stat">
          <span class="stat-value">{notes.length}</span>
          <span class="stat-label">Notes</span>
        </div>
        <div class="stat">
          <span class="stat-value">{detail.session_count}</span>
          <span class="stat-label">Sessions</span>
        </div>
        {#if detail.monitoring_enabled}
          <div class="stat monitoring">
            <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
              <circle cx="12" cy="12" r="10"/>
              <path d="M12 6v6l4 2"/>
            </svg>
            <span class="stat-label">Monitoring</span>
          </div>
        {/if}
      </div>

      {#if detail.topics.length > 0}
        <div class="topic-tags">
          {#each detail.topics as topic}
            <span class="topic-tag">{topic}</span>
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
        class:active={activeTab === 'sources'}
        role="tab"
        aria-selected={activeTab === 'sources'}
        onclick={() => activeTab = 'sources'}
      >Sources ({sources.length})</button>
      <button
        class="tab-btn"
        class:active={activeTab === 'notes'}
        role="tab"
        aria-selected={activeTab === 'notes'}
        onclick={() => activeTab = 'notes'}
      >Notes ({notes.length})</button>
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
              <dt>Status</dt>
              <dd>{detail.status}</dd>
            </dl>
          </div>

          {#if sources.length > 0}
            <div class="info-card">
              <h3>Recent Sources</h3>
              <ul class="preview-list">
                {#each sources.slice(0, 5) as source}
                  <li>
                    <a href={source.url} target="_blank" rel="noopener noreferrer">{source.title || source.url}</a>
                    {#if source.source_type}
                      <span class="type-label">{source.source_type}</span>
                    {/if}
                  </li>
                {/each}
              </ul>
              {#if sources.length > 5}
                <button class="see-all-btn" onclick={() => activeTab = 'sources'}>
                  See all {sources.length} sources
                </button>
              {/if}
            </div>
          {/if}

          {#if notes.length > 0}
            <div class="info-card">
              <h3>Recent Notes</h3>
              <ul class="preview-list notes-preview">
                {#each notes.slice(0, 3) as note}
                  <li>
                    <span class="note-badge" style="color: {getNoteTypeColor(note.note_type)}">
                      {getNoteTypeLabel(note.note_type)}
                    </span>
                    <p>{note.content.slice(0, 120)}{note.content.length > 120 ? '...' : ''}</p>
                  </li>
                {/each}
              </ul>
              {#if notes.length > 3}
                <button class="see-all-btn" onclick={() => activeTab = 'notes'}>
                  See all {notes.length} notes
                </button>
              {/if}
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

          {#if sources.length === 0}
            <div class="empty-tab">
              <p>No sources attached yet. Add URLs to track evidence.</p>
            </div>
          {:else}
            <div class="source-list">
              {#each sources as source (source.id)}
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
    background: rgba(16, 185, 129, 0.15);
    color: #10b981;
  }

  .status-badge.archived {
    background: rgba(245, 158, 11, 0.15);
    color: #f59e0b;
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

  .stat.monitoring {
    flex-direction: row;
    gap: 6px;
    color: #10b981;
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

  @keyframes spin {
    to { transform: rotate(360deg); }
  }
  .spin {
    animation: spin 1.2s linear infinite;
  }
</style>
