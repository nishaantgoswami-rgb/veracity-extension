<script lang="ts">
  interface Props {
  }

  let { }: Props = $props();
</script>

<div class="exports-view">
  <header class="exports-header">
    <h1 class="content-title">Archive Research Output</h1>
    <p class="exports-description">Package your evidence trails, saved analyses, and source inventories for handoff or offline review.</p>
  </header>

  <div class="export-options">
    <div class="export-card">
      <div class="export-icon">
        <svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
          <path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/>
          <polyline points="14 2 14 8 20 8"/>
          <line x1="16" y1="13" x2="8" y2="13"/>
          <line x1="16" y1="17" x2="8" y2="17"/>
          <polyline points="10 9 9 9 8 9"/>
        </svg>
      </div>
      <div class="export-info">
          <h3>Export Saved Analyses</h3>
          <p>Download every saved article and analysis artifact as structured data.</p>
      </div>
      <div class="export-actions">
        <button class="export-btn" disabled title="Coming soon">
          JSON
        </button>
        <button class="export-btn" disabled title="Coming soon">
          CSV
        </button>
      </div>
    </div>

    <div class="export-card">
      <div class="export-icon">
        <svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
          <circle cx="12" cy="12" r="10"/>
          <path d="M9.09 9a3 3 0 0 1 5.83 1c0 2-3 3-3 3"/>
          <line x1="12" y1="17" x2="12.01" y2="17"/>
        </svg>
      </div>
      <div class="export-info">
          <h3>Export Investigations</h3>
          <p>Package workspaces, conversations, and findings for case review.</p>
      </div>
      <div class="export-actions">
        <button class="export-btn" disabled title="Coming soon">
          JSON
        </button>
        <button class="export-btn" disabled title="Coming soon">
          CSV
        </button>
      </div>
    </div>

    <div class="export-card">
      <div class="export-icon">
        <svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
          <path d="M4 19.5A2.5 2.5 0 0 1 6.5 17H20"/>
          <path d="M6.5 2H20v20H6.5A2.5 2.5 0 0 1 4 19.5v-15A2.5 2.5 0 0 1 6.5 2z"/>
        </svg>
      </div>
      <div class="export-info">
          <h3>Export Sourcebook</h3>
          <p>Capture the monitored source list behind your research desk.</p>
      </div>
      <div class="export-actions">
        <button class="export-btn" disabled title="Coming soon">
          JSON
        </button>
        <button class="export-btn" disabled title="Coming soon">
          CSV
        </button>
      </div>
    </div>
  </div>

  <div class="exports-note">
    <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
      <circle cx="12" cy="12" r="10"/>
      <line x1="12" y1="16" x2="12" y2="12"/>
      <line x1="12" y1="8" x2="12.01" y2="8"/>
    </svg>
    <span>Archive export is not wired up yet, but the layout now reflects the research workflow.</span>
  </div>
</div>

<style>
  .exports-view {
    padding: var(--spacing-lg);
    max-width: 800px;
  }

  .exports-header {
    margin-bottom: var(--spacing-xl);
  }

  .content-title {
    font-size: var(--font-size-xl);
    font-weight: 600;
    color: var(--text-primary);
    margin: 0 0 var(--spacing-sm) 0;
  }

  .exports-description {
    color: var(--text-secondary);
    margin: 0;
  }

  .export-options {
    display: flex;
    flex-direction: column;
    gap: var(--spacing-md);
  }

  .export-card {
    display: flex;
    align-items: center;
    gap: var(--spacing-md);
    padding: var(--spacing-lg);
    background: var(--bg-secondary);
    border: 1px solid var(--glass-border);
    border-radius: var(--border-radius);
  }

  .export-icon {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 48px;
    height: 48px;
    background: rgba(88, 166, 255, 0.1);
    border-radius: var(--border-radius-lg);
    color: var(--accent-primary);
    flex-shrink: 0;
  }

  .export-info {
    flex: 1;
  }

  .export-info h3 {
    font-size: var(--font-size-md);
    font-weight: 600;
    color: var(--text-primary);
    margin: 0 0 var(--spacing-xs) 0;
  }

  .export-info p {
    font-size: var(--font-size-sm);
    color: var(--text-secondary);
    margin: 0;
  }

  .export-actions {
    display: flex;
    gap: var(--spacing-sm);
  }

  .export-btn {
    padding: var(--spacing-sm) var(--spacing-md);
    background: var(--bg-tertiary);
    border: 1px solid var(--glass-border);
    border-radius: var(--border-radius);
    color: var(--text-secondary);
    font-size: var(--font-size-sm);
    cursor: not-allowed;
    transition: all 0.15s ease;
  }

  .export-btn:not(:disabled):hover {
    background: var(--accent-primary);
    color: var(--text-primary);
    border-color: var(--accent-primary);
    cursor: pointer;
  }

  .exports-note {
    display: flex;
    align-items: center;
    gap: var(--spacing-sm);
    margin-top: var(--spacing-xl);
    padding: var(--spacing-sm) var(--spacing-md);
    background: rgba(88, 166, 255, 0.1);
    border-radius: var(--border-radius);
    color: var(--text-secondary);
    font-size: var(--font-size-sm);
  }

  .exports-note svg {
    flex-shrink: 0;
    color: var(--accent-primary);
  }
</style>
