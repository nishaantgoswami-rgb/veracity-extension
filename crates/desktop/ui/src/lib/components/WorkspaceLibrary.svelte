<script lang="ts">
  import { getWorkspaces, createWorkspace as apiCreateWorkspace, deleteWorkspace as apiDeleteWorkspace } from '../api';
  import { showError, showSuccess } from '../stores/notifications';
  import { trapFocus } from '../utils/focusTrap';

  interface Props {
    onSelect?: (workspace: { id: string }) => void;
  }

  let { onSelect }: Props = $props();

  interface Workspace {
    id: string;
    name: string;
    description: string | null;
    topics: string[];
    session_count: number;
    template?: string | null;
    status?: string | null;
    created_at: string;
    updated_at: string;
  }

  const templates = [
    { value: 'investigation', label: 'Investigation', desc: 'Track a developing story or event' },
    { value: 'study', label: 'Study', desc: 'Deep dive into a policy or topic' },
    { value: 'matter', label: 'Matter', desc: 'Legal or regulatory matter tracking' },
    { value: 'dossier', label: 'Dossier', desc: 'Profile on a person or organization' },
    { value: 'casefile', label: 'Casefile', desc: 'General evidence collection' },
  ];

  let workspaces: Workspace[] = $state([]);

  let showNewWorkspaceModal = $state(false);
  let workspaceModalEl: HTMLElement;
  let previouslyFocused: HTMLElement | null = null;
  let newWorkspaceName = $state('');
  let newWorkspaceDescription = $state('');
  let newWorkspaceTemplate = $state('casefile');
  let searchQuery = $state('');
  let loading = $state(true);

  async function loadWorkspaces() {
    try {
      workspaces = await getWorkspaces();
    } catch (e) {
      console.error('Failed to load workspaces:', e);
      showError('Failed to load workspaces. Please refresh the page.');
      workspaces = [];
    } finally {
      loading = false;
    }
  }

  $effect(() => {
    loadWorkspaces();
  });

  $effect(() => {
    if (showNewWorkspaceModal && workspaceModalEl) {
      previouslyFocused = document.activeElement as HTMLElement;
      const cleanup = trapFocus(workspaceModalEl);
      return () => {
        cleanup();
        previouslyFocused?.focus();
      };
    }
  });

  function handleModalKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape') showNewWorkspaceModal = false;
  }

  let filteredWorkspaces = $derived(
    searchQuery.trim()
      ? workspaces.filter(w =>
          w.name.toLowerCase().includes(searchQuery.toLowerCase()) ||
          w.description?.toLowerCase().includes(searchQuery.toLowerCase()) ||
          w.topics.some(t => t.toLowerCase().includes(searchQuery.toLowerCase()))
        )
      : workspaces
  );

  function formatDate(dateStr: string): string {
    const date = new Date(dateStr);
    return date.toLocaleDateString('en-US', {
      month: 'short',
      day: 'numeric',
      year: 'numeric'
    });
  }

  async function createWorkspace() {
    if (!newWorkspaceName.trim()) return;

    try {
      const newWorkspace = await apiCreateWorkspace(
        newWorkspaceName.trim(),
        newWorkspaceDescription.trim() || null,
        newWorkspaceTemplate || null,
        newWorkspaceTemplate || 'casefile',
      );
      workspaces = [newWorkspace, ...workspaces];
      newWorkspaceName = '';
      newWorkspaceDescription = '';
      newWorkspaceTemplate = 'casefile';
      showNewWorkspaceModal = false;
      showSuccess(`Created workspace "${newWorkspace.name}"`);
    } catch (e) {
      console.error('Failed to create workspace:', e);
      showError('Failed to create workspace. Please try again.');
    }
  }

  async function deleteWorkspace(id: string) {
    const workspaceToDelete = workspaces.find(w => w.id === id);
    try {
      await apiDeleteWorkspace(id);
      workspaces = workspaces.filter(w => w.id !== id);
      if (workspaceToDelete) {
        showSuccess(`Deleted workspace "${workspaceToDelete.name}"`);
      }
    } catch (e) {
      console.error('Failed to delete workspace:', e);
      showError('Failed to delete workspace. Please try again.');
    }
  }

  function openWorkspace(id: string) {
    if (onSelect) {
      onSelect({ id });
    }
  }
</script>

<div class="workspace-library">
  <header class="library-header">
    <div class="header-left">
      <h1>Case Library</h1>
      <p class="subtitle">Saved investigations, working dossiers, and reusable research contexts</p>
    </div>
    <div class="header-right">
      <div class="search-box">
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
          <circle cx="11" cy="11" r="8"/>
          <path d="m21 21-4.3-4.3"/>
        </svg>
        <input 
          type="text" 
          placeholder="Search workspaces..." 
          bind:value={searchQuery}
        />
      </div>
      <button class="primary-btn" onclick={() => showNewWorkspaceModal = true}>
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
          <path d="M12 5v14M5 12h14"/>
        </svg>
        New Casefile
      </button>
    </div>
  </header>

  <div class="workspace-grid">
    {#if loading}
      <div class="empty-state">
        <svg width="48" height="48" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" class="spin">
          <path d="M12 2v4M12 18v4M4.93 4.93l2.83 2.83M16.24 16.24l2.83 2.83M2 12h4M18 12h4M4.93 19.07l2.83-2.83M16.24 7.76l2.83-2.83"/>
        </svg>
        <h3>Loading workspaces...</h3>
      </div>
    {:else if filteredWorkspaces.length === 0}
      <div class="empty-state">
        <svg width="48" height="48" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5">
          <path d="M3 7v10a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2V9a2 2 0 0 0-2-2h-6l-2-2H5a2 2 0 0 0-2 2z"/>
        </svg>
         <h3>No casefiles found</h3>
         <p>Create a new casefile to start organizing your research.</p>
         <button class="primary-btn" onclick={() => showNewWorkspaceModal = true}>
           Create Casefile
         </button>
      </div>
    {:else}
      {#each filteredWorkspaces as workspace (workspace.id)}
        <div class="workspace-card">
          <div class="card-header">
            <h3>{workspace.name}</h3>
            <button class="icon-btn" aria-label="Delete workspace" onclick={() => deleteWorkspace(workspace.id)} title="Delete">
              <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                <path d="M3 6h18M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6m3 0V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/>
              </svg>
            </button>
          </div>
          
          {#if workspace.template}
            <span class="template-badge">{workspace.template}</span>
          {/if}

          {#if workspace.description}
            <p class="description">{workspace.description}</p>
          {/if}
          
          <div class="topics">
            {#each workspace.topics as topic}
              <span class="topic-tag">{topic}</span>
            {/each}
          </div>
          
          <div class="card-footer">
             <span class="session-count">{workspace.session_count} sessions</span>
             <span class="date">Updated {formatDate(workspace.updated_at)}</span>
           </div>
           
           <button class="open-btn" onclick={() => openWorkspace(workspace.id)}>Open Casefile</button>
        </div>
      {/each}
    {/if}
  </div>
</div>

{#if showNewWorkspaceModal}
  <div class="modal-overlay" aria-hidden="true" onclick={() => showNewWorkspaceModal = false}>
    <div class="modal" role="dialog" aria-modal="true" aria-labelledby="new-workspace-title" tabindex="-1" bind:this={workspaceModalEl} onkeydown={handleModalKeydown} onclick={(e) => e.stopPropagation()}>
      <div class="modal-header">
        <h2 id="new-workspace-title">Create New Casefile</h2>
        <button class="icon-btn" aria-label="Close modal" onclick={() => showNewWorkspaceModal = false}>
          <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
            <path d="M18 6L6 18M6 6l12 12"/>
          </svg>
        </button>
      </div>
      
      <div class="modal-body">
        <div class="form-group">
          <label for="workspace-name">Casefile Name</label>
          <input
            id="workspace-name"
            type="text"
            bind:value={newWorkspaceName}
            placeholder="e.g., Climate policy evidence trail"
          />
        </div>

        <div class="form-group">
          <label>Template</label>
          <div class="template-grid">
            {#each templates as tmpl}
              <button
                class="template-option"
                class:selected={newWorkspaceTemplate === tmpl.value}
                onclick={() => newWorkspaceTemplate = tmpl.value}
                type="button"
              >
                <span class="template-label">{tmpl.label}</span>
                <span class="template-desc">{tmpl.desc}</span>
              </button>
            {/each}
          </div>
        </div>

        <div class="form-group">
          <label for="workspace-description">Description (optional)</label>
          <textarea
            id="workspace-description"
            bind:value={newWorkspaceDescription}
            placeholder="What question or investigation does this casefile cover?"
            rows="3"
          ></textarea>
        </div>
      </div>
      
      <div class="modal-footer">
        <button class="secondary-btn" onclick={() => showNewWorkspaceModal = false}>Cancel</button>
        <button class="primary-btn" onclick={createWorkspace} disabled={!newWorkspaceName.trim()}>
          Create Casefile
        </button>
      </div>
    </div>
  </div>
{/if}

<style>
  .workspace-library {
    padding: 24px;
    height: 100%;
    overflow-y: auto;
  }

  .library-header {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    margin-bottom: 32px;
    gap: 24px;
    flex-wrap: wrap;
  }

  .header-left h1 {
    font-size: 1.5rem;
    font-weight: 600;
    color: var(--text-primary);
    margin: 0 0 4px 0;
  }

  .subtitle {
    font-size: 0.875rem;
    color: var(--text-tertiary);
    margin: 0;
  }

  .header-right {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .search-box {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 12px;
    background: var(--bg-secondary);
    border: 1px solid var(--glass-border);
    border-radius: 8px;
    color: var(--text-tertiary);
  }

  .search-box input {
    border: none;
    background: transparent;
    color: var(--text-primary);
    font-size: 0.875rem;
    outline: none;
    width: 200px;
  }

  .search-box input::placeholder {
    color: var(--text-tertiary);
  }

  .primary-btn {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 16px;
    background: var(--accent-primary);
    color: white;
    border: none;
    border-radius: 8px;
    font-size: 0.875rem;
    font-weight: 500;
    cursor: pointer;
    transition: all 0.15s;
  }

  .primary-btn:hover:not(:disabled) {
    background: var(--accent-primary);
  }

  .primary-btn:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }

  .secondary-btn {
    padding: 10px 16px;
    background: var(--bg-tertiary);
    color: var(--text-secondary);
    border: 1px solid var(--glass-border);
    border-radius: 8px;
    font-size: 0.875rem;
    font-weight: 500;
    cursor: pointer;
    transition: all 0.15s;
  }

  .secondary-btn:hover {
    background: var(--bg-secondary);
    color: var(--text-primary);
  }

  .workspace-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(300px, 1fr));
    gap: 20px;
  }

  .empty-state {
    grid-column: 1 / -1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    padding: 64px 24px;
    text-align: center;
    color: var(--text-tertiary);
  }

  .empty-state svg {
    margin-bottom: 16px;
    opacity: 0.5;
  }

  .empty-state h3 {
    font-size: 1.125rem;
    color: var(--text-secondary);
    margin: 0 0 8px 0;
  }

  .empty-state p {
    font-size: 0.875rem;
    margin: 0 0 24px 0;
  }

  .workspace-card {
    background: var(--bg-secondary);
    border: 1px solid var(--glass-border);
    border-radius: 12px;
    padding: 20px;
    display: flex;
    flex-direction: column;
    gap: 12px;
    transition: all 0.15s;
  }

  .workspace-card:hover {
    border-color: var(--glass-border-hover);
    box-shadow: var(--shadow-md);
  }

  .card-header {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 12px;
  }

  .card-header h3 {
    font-size: 1rem;
    font-weight: 600;
    color: var(--text-primary);
    margin: 0;
  }

  .icon-btn {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 28px;
    height: 28px;
    border: none;
    border-radius: 6px;
    background: transparent;
    color: var(--text-tertiary);
    cursor: pointer;
    transition: all 0.15s;
    flex-shrink: 0;
  }

  .icon-btn:hover {
    background: var(--bg-tertiary);
    color: var(--text-secondary);
  }

  .description {
    font-size: 0.8rem;
    color: var(--text-secondary);
    margin: 0;
    line-height: 1.5;
  }

  .topics {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 4px;
  }

  .topic-tag {
    font-size: 0.7rem;
    padding: 3px 8px;
    background: var(--bg-tertiary);
    color: var(--text-tertiary);
    border-radius: 4px;
  }

  .card-footer {
    display: flex;
    justify-content: space-between;
    font-size: 0.75rem;
    color: var(--text-tertiary);
    margin-top: auto;
    padding-top: 12px;
    border-top: 1px solid var(--glass-border);
  }

  .open-btn {
    width: 100%;
    padding: 10px;
    background: var(--accent-primary);
    color: white;
    border: none;
    border-radius: 8px;
    font-size: 0.875rem;
    font-weight: 500;
    cursor: pointer;
    transition: all 0.15s;
    margin-top: 8px;
  }

  .open-btn:hover {
    background: var(--accent-primary);
  }

  /* Modal */
  .modal-overlay {
    position: fixed;
    inset: 0;
    background: var(--overlay-bg);
    backdrop-filter: blur(4px);
    z-index: 100;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 24px;
  }

  .modal {
    background: var(--bg-secondary);
    border: 1px solid var(--glass-border);
    border-radius: 12px;
    width: 100%;
    max-width: 480px;
    box-shadow: var(--shadow-lg);
  }

  .modal-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 16px 20px;
    border-bottom: 1px solid var(--glass-border);
  }

  .modal-header h2 {
    font-size: 1rem;
    font-weight: 600;
    color: var(--text-primary);
    margin: 0;
  }

  .modal-body {
    padding: 20px;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  .form-group {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .form-group label {
    font-size: 0.8rem;
    font-weight: 500;
    color: var(--text-secondary);
  }

  .form-group input,
  .form-group textarea {
    padding: 10px 12px;
    background: var(--bg-tertiary);
    border: 1px solid var(--glass-border);
    border-radius: 8px;
    color: var(--text-primary);
    font-size: 0.875rem;
    font-family: inherit;
    resize: none;
    outline: none;
    transition: border-color 0.15s;
  }

  .form-group input:focus,
  .form-group textarea:focus {
    border-color: var(--accent-primary);
  }

  .form-group input::placeholder,
  .form-group textarea::placeholder {
    color: var(--text-tertiary);
  }

  .template-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(140px, 1fr));
    gap: 8px;
  }

  .template-option {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 10px 12px;
    border: 1px solid var(--glass-border);
    border-radius: 8px;
    background: var(--bg-tertiary);
    cursor: pointer;
    text-align: left;
    transition: all 0.15s;
  }

  .template-option:hover {
    border-color: var(--accent-primary);
    background: color-mix(in srgb, var(--source-government) 5%, transparent);
  }

  .template-option.selected {
    border-color: var(--accent-primary);
    background: color-mix(in srgb, var(--source-government) 12%, transparent);
  }

  .template-label {
    font-size: 0.8rem;
    font-weight: 600;
    color: var(--text-primary);
  }

  .template-desc {
    font-size: 0.7rem;
    color: var(--text-tertiary);
    line-height: 1.3;
  }

  .template-badge {
    font-size: 0.65rem;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    padding: 2px 8px;
    border-radius: 4px;
    background: color-mix(in srgb, var(--source-government) 10%, transparent);
    color: var(--accent-primary);
    align-self: flex-start;
  }

  .modal-footer {
    display: flex;
    justify-content: flex-end;
    gap: 12px;
    padding: 16px 20px;
    border-top: 1px solid var(--glass-border);
  }
</style>
