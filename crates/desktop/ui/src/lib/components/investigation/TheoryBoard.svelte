<script lang="ts">
  import TheoryCard from './TheoryCard.svelte';
  import type { WorkingTheory } from './TheoryCard.svelte';

  interface Props {
    theories: WorkingTheory[];
    loading?: boolean;
    onCreateTheory?: () => void;
    onCompare?: (theoryAId: string, theoryBId: string) => void;
    onDismiss?: (theoryId: string) => void;
    onSelectTheory?: (theory: WorkingTheory) => void;
  }

  // ── Props ────────────────────────────────────────────────────
  let {
    theories,
    loading = false,
    onCreateTheory,
    onCompare,
    onDismiss,
    onSelectTheory,
  }: Props = $props();

  // ── Compare mode state ───────────────────────────────────────
  // First theory selected for comparison; second click fires onCompare
  let comparingId: string | null = $state(null);

  function handleCompare(theoryId: string) {
    if (!comparingId) {
      // Select first theory for comparison
      comparingId = theoryId;
    } else if (comparingId === theoryId) {
      // Deselect if same card clicked again
      comparingId = null;
    } else {
      // Second theory selected — fire comparison and reset
      onCompare?.(comparingId, theoryId);
      comparingId = null;
    }
  }

  let activeCount = $derived(
    theories.filter(t => t.status !== 'dismissed' && t.status !== 'abandoned').length
  );
</script>

<div class="tb">
  <!-- Header bar -->
  <div class="tb-header">
    <div class="tb-title-row">
      <span class="tb-title">THEORIES</span>
      {#if !loading}
        <span class="tb-count">{activeCount} active</span>
      {/if}
    </div>

    {#if comparingId}
      <span class="tb-compare-hint">Select a second theory to compare</span>
    {/if}

    <button
      class="tb-new-btn"
      onclick={onCreateTheory}
      disabled={loading}
      title="Create new theory"
    >
      + New Theory
    </button>
  </div>

  <!-- Cards area -->
  <div class="tb-scroll-area">
    {#if loading}
      <!-- Shimmer skeleton cards -->
      <div class="tb-cards">
        {#each [1, 2, 3] as _i (_i)}
          <div class="tb-skeleton" aria-hidden="true">
            <div class="sk-header"></div>
            <div class="sk-text sk-text--long"></div>
            <div class="sk-text sk-text--short"></div>
            <div class="sk-bar"></div>
            <div class="sk-text sk-text--medium"></div>
            <div class="sk-actions"></div>
          </div>
        {/each}
      </div>
    {:else if theories.length === 0}
      <div class="tb-empty">
        <p class="tb-empty-text">
          No theories yet. Start an investigation to generate theories, or create your own.
        </p>
        <button class="tb-empty-btn" onclick={onCreateTheory}>
          + Create First Theory
        </button>
      </div>
    {:else}
      <div class="tb-cards">
        {#each theories as theory (theory.id)}
          <TheoryCard
            {theory}
            compareActive={comparingId === theory.id}
            onCompare={onCompare ? handleCompare : undefined}
            onDismiss={onDismiss}
            onSelect={onSelectTheory}
          />
        {/each}
      </div>
    {/if}
  </div>
</div>

<style>
  .tb {
    display: flex;
    flex-direction: column;
    gap: 0;
    width: 100%;
    background: var(--bg-primary);
  }

  /* ── Header ── */
  .tb-header {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 16px;
    border-bottom: 1px solid var(--glass-border);
    background: var(--glass-bg, rgba(14, 14, 14, 0.78));
    backdrop-filter: blur(8px);
    -webkit-backdrop-filter: blur(8px);
    flex-shrink: 0;
  }

  .tb-title-row {
    display: flex;
    align-items: baseline;
    gap: 6px;
  }

  .tb-title {
    font-size: 0.68rem;
    font-weight: 700;
    letter-spacing: 0.1em;
    text-transform: uppercase;
    color: var(--text-secondary);
  }

  .tb-count {
    font-size: 0.65rem;
    font-weight: 600;
    color: var(--text-muted);
    background: var(--glass-border);
    padding: 1px 6px;
    border-radius: 9px;
  }

  .tb-compare-hint {
    flex: 1;
    font-size: 0.7rem;
    color: var(--accent-primary);
    font-style: italic;
    text-align: center;
  }

  .tb-new-btn {
    margin-left: auto;
    padding: 5px 12px;
    font-size: 0.72rem;
    font-weight: 600;
    font-family: var(--font-sans);
    background: var(--bg-tertiary, #1e1e1e);
    border: 1px solid var(--glass-border);
    border-radius: var(--border-radius-sm, 4px);
    color: var(--text-secondary);
    cursor: pointer;
    transition: all var(--transition-fast, 0.15s ease);
    white-space: nowrap;
    flex-shrink: 0;
  }

  .tb-new-btn:hover:not(:disabled) {
    border-color: var(--glass-border-hover);
    color: var(--text-primary);
  }

  .tb-new-btn:disabled {
    opacity: var(--opacity-disabled, 0.5);
    cursor: not-allowed;
  }

  /* ── Scroll area ── */
  .tb-scroll-area {
    overflow-x: auto;
    overflow-y: visible;
    padding: 14px 16px;
    scrollbar-width: thin;
    scrollbar-color: var(--scrollbar-thumb) transparent;
  }

  .tb-scroll-area::-webkit-scrollbar {
    height: 6px;
  }

  .tb-scroll-area::-webkit-scrollbar-track {
    background: transparent;
  }

  .tb-scroll-area::-webkit-scrollbar-thumb {
    background: var(--scrollbar-thumb);
    border-radius: 3px;
  }

  /* ── Cards row ── */
  .tb-cards {
    display: flex;
    flex-direction: row;
    gap: 12px;
    align-items: flex-start;
  }

  /* ── Empty state ── */
  .tb-empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 14px;
    padding: 32px 24px;
    text-align: center;
  }

  .tb-empty-text {
    font-size: 0.82rem;
    color: var(--text-muted);
    max-width: 360px;
    line-height: 1.6;
    margin: 0;
  }

  .tb-empty-btn {
    padding: 6px 16px;
    font-size: 0.78rem;
    font-weight: 600;
    font-family: var(--font-sans);
    background: var(--bg-tertiary, #1e1e1e);
    border: 1px solid var(--glass-border);
    border-radius: var(--border-radius-sm, 4px);
    color: var(--text-secondary);
    cursor: pointer;
    transition: all var(--transition-fast, 0.15s ease);
  }

  .tb-empty-btn:hover {
    border-color: var(--glass-border-hover);
    color: var(--text-primary);
  }

  /* ── Skeleton shimmer ── */
  .tb-skeleton {
    display: flex;
    flex-direction: column;
    gap: 10px;
    width: 240px;
    flex-shrink: 0;
    padding: 14px;
    background: var(--bg-secondary);
    border: 1px solid var(--glass-border);
    border-radius: var(--border-radius-lg, 12px);
  }

  .sk-header,
  .sk-text,
  .sk-bar,
  .sk-actions {
    border-radius: 4px;
    background: linear-gradient(
      90deg,
      var(--bg-tertiary, #1e1e1e) 25%,
      var(--bg-hover, #282828) 50%,
      var(--bg-tertiary, #1e1e1e) 75%
    );
    background-size: 200% 100%;
    animation: shimmer 1.4s infinite linear;
  }

  .sk-header {
    height: 12px;
    width: 60%;
  }

  .sk-text {
    height: 10px;
  }

  .sk-text--long  { width: 100%; }
  .sk-text--short { width: 45%; }
  .sk-text--medium { width: 70%; }

  .sk-bar {
    height: 8px;
    width: 100%;
    border-radius: 4px;
  }

  .sk-actions {
    height: 26px;
    width: 100%;
    border-radius: var(--border-radius-sm, 4px);
  }

  @keyframes shimmer {
    from { background-position: 200% 0; }
    to   { background-position: -200% 0; }
  }
</style>
