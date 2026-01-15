<script lang="ts">
  import type { NarrativeClusterInfo } from '../types';
  import { getClusterColor } from '../types';

  // Props
  interface Props {
    clusters: NarrativeClusterInfo[];
    selectedClusterId: number | null;
    onSelect: (id: number) => void;
    onClearFilter: () => void;
    isLoading?: boolean;
  }

  let { 
    clusters, 
    selectedClusterId, 
    onSelect, 
    onClearFilter,
    isLoading = false 
  }: Props = $props();

  // Computed: total articles across all clusters
  const totalArticles = $derived(
    clusters.reduce((sum, c) => sum + c.article_count, 0)
  );
</script>

<aside class="narrative-sidebar">
  <header class="sidebar-header">
    <h2>Narratives</h2>
    {#if selectedClusterId !== null}
      <button class="clear-filter" onclick={onClearFilter} title="Show all articles">
        Clear filter
      </button>
    {/if}
  </header>

  <div class="sidebar-content">
    {#if isLoading}
      <div class="loading-state">
        <div class="spinner"></div>
        <span>Analyzing narratives...</span>
      </div>
    {:else if clusters.length === 0}
      <div class="empty-state">
        <p>No narratives detected yet.</p>
        <p class="hint">Read more articles to discover narrative patterns.</p>
      </div>
    {:else}
      <ul class="cluster-list">
        {#each clusters as cluster, index}
          <li>
            <button
              class="cluster-item"
              class:selected={selectedClusterId === cluster.id}
              onclick={() => onSelect(cluster.id)}
              style="--cluster-color: {getClusterColor(index)}"
            >
              <div class="cluster-header">
                <span class="cluster-indicator"></span>
                <span class="cluster-label">{cluster.label}</span>
              </div>
              
              <div class="cluster-stats">
                <span class="article-count">{cluster.article_count} articles</span>
                <span class="percentage">{cluster.percentage.toFixed(0)}%</span>
              </div>

              {#if cluster.description}
                <p class="cluster-description">{cluster.description}</p>
              {/if}

              <div class="progress-bar">
                <div 
                  class="progress-fill" 
                  style="width: {cluster.percentage}%"
                ></div>
              </div>
            </button>
          </li>
        {/each}
      </ul>

      <footer class="sidebar-footer">
        <span>{totalArticles} articles in {clusters.length} narratives</span>
      </footer>
    {/if}
  </div>
</aside>

<style>
  .narrative-sidebar {
    width: 240px;
    min-width: 200px;
    max-width: 280px;
    height: 100%;
    background: linear-gradient(180deg, var(--glass-bg) 0%, var(--glass-bg-dark) 100%);
    backdrop-filter: blur(16px) saturate(180%);
    -webkit-backdrop-filter: blur(16px) saturate(180%);
    border-left: 1px solid var(--glass-border);
    display: flex;
    flex-direction: column;
    overflow: hidden;
    flex-shrink: 0;
    box-shadow: inset 1px 0 0 rgba(255, 255, 255, 0.03);
  }

  .sidebar-header {
    padding: var(--spacing-md);
    border-bottom: 1px solid var(--glass-border-light);
    display: flex;
    justify-content: space-between;
    align-items: center;
    min-height: 48px; /* Match top-bar height */
    background: linear-gradient(180deg, rgba(255,255,255,0.04) 0%, transparent 100%);
  }

  .sidebar-header h2 {
    margin: 0;
    font-size: var(--font-size-md);
    font-weight: 600;
    color: var(--text-primary);
  }

  .clear-filter {
    font-size: var(--font-size-xs);
    color: var(--text-secondary);
    background: none;
    border: none;
    cursor: pointer;
    padding: var(--spacing-xs);
  }

  .clear-filter:hover {
    color: var(--accent-primary);
    text-decoration: underline;
  }

  .sidebar-content {
    flex: 1;
    overflow-y: auto;
    padding: var(--spacing-sm);
  }

  .loading-state,
  .empty-state {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    padding: var(--spacing-lg);
    text-align: center;
    color: var(--text-secondary);
  }

  .spinner {
    width: 24px;
    height: 24px;
    border: 2px solid var(--border-color);
    border-top-color: var(--accent-primary);
    border-radius: 50%;
    animation: spin 1s linear infinite;
    margin-bottom: var(--spacing-sm);
  }

  @keyframes spin {
    to { transform: rotate(360deg); }
  }

  .hint {
    font-size: var(--font-size-xs);
    margin-top: var(--spacing-xs);
  }

  .cluster-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: var(--spacing-xs);
  }

  .cluster-item {
    width: 100%;
    padding: var(--spacing-sm);
    background: var(--glass-bg-light);
    border: 1px solid var(--glass-border-light);
    border-radius: var(--border-radius);
    cursor: pointer;
    text-align: left;
    transition: all 0.2s ease;
  }

  .cluster-item:hover {
    border-color: var(--cluster-color, var(--accent-primary));
    background: rgba(255, 255, 255, 0.05);
    box-shadow: 0 0 12px color-mix(in srgb, var(--cluster-color, var(--accent-primary)) 20%, transparent);
  }

  .cluster-item.selected {
    border-color: var(--cluster-color, var(--accent-primary));
    background: color-mix(in srgb, var(--cluster-color, var(--accent-primary)) 15%, transparent);
    box-shadow: 0 0 16px color-mix(in srgb, var(--cluster-color, var(--accent-primary)) 25%, transparent);
  }

  .cluster-header {
    display: flex;
    align-items: center;
    gap: var(--spacing-xs);
    margin-bottom: var(--spacing-xs);
  }

  .cluster-indicator {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background-color: var(--cluster-color, var(--accent-primary));
    flex-shrink: 0;
  }

  .cluster-label {
    font-weight: 500;
    font-size: var(--font-size-sm);
    color: var(--text-primary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .cluster-stats {
    display: flex;
    justify-content: space-between;
    font-size: var(--font-size-xs);
    color: var(--text-secondary);
    margin-bottom: var(--spacing-xs);
  }

  .percentage {
    font-weight: 500;
    color: var(--cluster-color, var(--accent-primary));
  }

  .cluster-description {
    font-size: var(--font-size-xs);
    color: var(--text-secondary);
    margin: 0 0 var(--spacing-xs) 0;
    line-height: 1.4;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }

  .progress-bar {
    height: 4px;
    background-color: var(--bg-tertiary);
    border-radius: 2px;
    overflow: hidden;
  }

  .progress-fill {
    height: 100%;
    background-color: var(--cluster-color, var(--accent-primary));
    border-radius: 2px;
    transition: width 0.3s ease;
  }

  .sidebar-footer {
    padding: var(--spacing-sm) var(--spacing-md);
    border-top: 1px solid var(--glass-border-light);
    font-size: var(--font-size-xs);
    color: var(--text-secondary);
    text-align: center;
    background: linear-gradient(0deg, rgba(0,0,0,0.15) 0%, transparent 100%);
  }
</style>
