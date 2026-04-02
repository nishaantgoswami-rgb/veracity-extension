<script lang="ts">
  import { workspaceStore } from '../../stores/workspaces.svelte';
  import { linkInquiryToWorkspace } from '../../actions/escalate';

  let { inquiryId, onClose }: { inquiryId: string; onClose: () => void } = $props();

  // Get all workspaces (research and investigation), sorted by most recent
  let workspaces = $derived(
    [...workspaceStore.getByType('research'), ...workspaceStore.getByType('investigation')]
      .sort((a, b) => b.updatedAt - a.updatedAt)
  );

  function handleSelect(workspaceId: string) {
    linkInquiryToWorkspace(inquiryId, workspaceId);
    onClose();
  }
</script>

<div class="link-menu">
  <div class="link-menu-header">
    <span>Link to workspace</span>
    <button class="link-menu-close" onclick={onClose}>×</button>
  </div>
  {#if workspaces.length === 0}
    <p class="link-menu-empty">No workspaces yet. Create one by clicking "Research this" or "Investigate this".</p>
  {:else}
    <ul class="link-menu-list">
      {#each workspaces as ws}
        <li>
          <button class="link-menu-item" onclick={() => handleSelect(ws.id)}>
            <span 
              class="link-menu-type" 
              class:research={ws.type === 'research'} 
              class:investigation={ws.type === 'investigation'}
            >
              {ws.type === 'research' ? 'R' : 'I'}
            </span>
            <span class="link-menu-title">{ws.title}</span>
            {#if ws.type === 'investigation' && ws.researcherEngineStatus === 'active'}
              <span class="link-menu-status active" title="Engine active"></span>
            {/if}
          </button>
        </li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .link-menu {
    position: absolute;
    right: 0;
    top: 100%;
    width: 280px;
    background: var(--bg-secondary);
    border: 1px solid var(--glass-border);
    border-radius: 8px;
    box-shadow: 0 4px 12px rgba(0, 0, 0, 0.3);
    z-index: 100;
    overflow: hidden;
  }

  .link-menu-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 10px 12px;
    font-size: 12px;
    font-weight: 600;
    color: var(--text-secondary);
    border-bottom: 1px solid var(--glass-border);
  }

  .link-menu-close {
    background: none;
    border: none;
    color: var(--text-muted);
    font-size: 16px;
    cursor: pointer;
    padding: 0;
    line-height: 1;
  }

  .link-menu-close:hover {
    color: var(--text-primary);
  }

  .link-menu-list {
    list-style: none;
    margin: 0;
    padding: 4px 0;
    max-height: 240px;
    overflow-y: auto;
  }

  .link-menu-item {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    padding: 8px 12px;
    background: none;
    border: none;
    cursor: pointer;
    text-align: left;
    color: var(--text-primary);
    font-size: 13px;
  }

  .link-menu-item:hover {
    background: var(--bg-hover);
  }

  .link-menu-type {
    width: 20px;
    height: 20px;
    display: flex;
    align-items: center;
    justify-content: center;
    border-radius: 4px;
    font-size: 10px;
    font-weight: 700;
    flex-shrink: 0;
  }

  .link-menu-type.research {
    background: color-mix(in srgb, var(--accent-primary) 15%, transparent);
    color: var(--accent-primary);
  }

  .link-menu-type.investigation {
    background: color-mix(in srgb, var(--accent-warning) 15%, transparent);
    color: var(--accent-warning);
  }

  .link-menu-title {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .link-menu-status {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    flex-shrink: 0;
  }

  .link-menu-status.active {
    background: var(--accent-success);
    box-shadow: 0 0 4px var(--accent-success);
    animation: pulse 2s ease-in-out infinite;
  }

  @keyframes pulse {
    0%, 100% { opacity: 1; }
    50% { opacity: 0.5; }
  }

  .link-menu-empty {
    padding: 12px;
    font-size: 12px;
    color: var(--text-muted);
  }
</style>
