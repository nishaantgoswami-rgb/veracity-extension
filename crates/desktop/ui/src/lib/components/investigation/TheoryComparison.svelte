<script lang="ts">
  // ── Types ────────────────────────────────────────────────────
  export interface ConflictingEvidence {
    claim_id: string;
    relationship_to_a: string;
    relationship_to_b: string;
    strength_for_a: number;
    strength_for_b: number;
  }

  export interface TheoryComparison {
    theory_a_id: string;
    theory_b_id: string;
    theory_a_statement: string;
    theory_b_statement: string;
    shared_evidence: string[];
    unique_to_a: string[];
    unique_to_b: string[];
    conflicting: ConflictingEvidence[];
    verdict_hint: string;
  }

  interface Props {
    comparison: TheoryComparison | null;
    loading?: boolean;
    onClose?: () => void;
  }

  // ── Props ────────────────────────────────────────────────────
  let { comparison, loading = false, onClose }: Props = $props();

  // ── Derived ──────────────────────────────────────────────────
  let sharedCount   = $derived(comparison?.shared_evidence.length ?? 0);
  let uniqueACount  = $derived(comparison?.unique_to_a.length ?? 0);
  let uniqueBCount  = $derived(comparison?.unique_to_b.length ?? 0);
  let conflictCount = $derived(comparison?.conflicting.length ?? 0);

  // ── Helpers ──────────────────────────────────────────────────
  function truncate(s: string, max: number): string {
    return s.length > max ? s.slice(0, max - 1) + '…' : s;
  }

  function strengthLabel(v: number): string {
    if (v >= 0.75) return 'strong';
    if (v >= 0.45) return 'moderate';
    return 'weak';
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape') onClose?.();
  }
</script>

{#if loading || comparison !== null}
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <div
    class="tc-overlay"
    role="dialog"
    aria-modal="true"
    aria-label="Theory comparison"
    tabindex="-1"
    onkeydown={handleKeydown}
  >
    <!-- svelte-ignore a11y_click_events_have_key_events -->
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="tc-backdrop" onclick={onClose}></div>

    <div class="tc-panel">
      <!-- Close button -->
      <button class="tc-close" onclick={onClose} aria-label="Close comparison">✕</button>

      {#if loading}
        <!-- ── Loading state ── -->
        <div class="tc-loading">
          <div class="tc-shimmer tc-shimmer--heading"></div>
          <div class="tc-cols">
            <div class="tc-shimmer tc-shimmer--block"></div>
            <div class="tc-shimmer tc-shimmer--block"></div>
          </div>
          <div class="tc-shimmer tc-shimmer--section"></div>
          <div class="tc-shimmer tc-shimmer--section tc-shimmer--short"></div>
          <p class="tc-loading-label">Comparing theories…</p>
        </div>
      {:else if comparison}
        <!-- ── Column headers ── -->
        <div class="tc-cols tc-cols--header">
          <div class="tc-theory-header tc-theory-header--a">
            <span class="tc-theory-label">Theory A</span>
            <p class="tc-theory-stmt">{truncate(comparison.theory_a_statement, 100)}</p>
          </div>
          <div class="tc-divider-v"></div>
          <div class="tc-theory-header tc-theory-header--b">
            <span class="tc-theory-label">Theory B</span>
            <p class="tc-theory-stmt">{truncate(comparison.theory_b_statement, 100)}</p>
          </div>
        </div>

        <div class="tc-divider-h"></div>

        <!-- ── Shared evidence (full-width) ── -->
        {#if sharedCount > 0}
          <div class="tc-section tc-section--shared">
            <span class="tc-section-label">Shared Evidence <span class="tc-badge">{sharedCount}</span></span>
            <ul class="tc-claim-list">
              {#each comparison.shared_evidence as id (id)}
                <li class="tc-claim tc-claim--shared">{id}</li>
              {/each}
            </ul>
          </div>
          <div class="tc-divider-h"></div>
        {/if}

        <!-- ── Unique evidence (side-by-side) ── -->
        {#if uniqueACount > 0 || uniqueBCount > 0}
          <div class="tc-cols tc-cols--unique">
            <div class="tc-section">
              <span class="tc-section-label">Unique to A <span class="tc-badge">{uniqueACount}</span></span>
              {#if uniqueACount > 0}
                <ul class="tc-claim-list">
                  {#each comparison.unique_to_a as id (id)}
                    <li class="tc-claim tc-claim--unique-a">{id}</li>
                  {/each}
                </ul>
              {:else}
                <p class="tc-empty-note">None</p>
              {/if}
            </div>
            <div class="tc-divider-v"></div>
            <div class="tc-section">
              <span class="tc-section-label">Unique to B <span class="tc-badge">{uniqueBCount}</span></span>
              {#if uniqueBCount > 0}
                <ul class="tc-claim-list">
                  {#each comparison.unique_to_b as id (id)}
                    <li class="tc-claim tc-claim--unique-b">{id}</li>
                  {/each}
                </ul>
              {:else}
                <p class="tc-empty-note">None</p>
              {/if}
            </div>
          </div>
          <div class="tc-divider-h"></div>
        {/if}

        <!-- ── Conflicting evidence ── -->
        {#if conflictCount > 0}
          <div class="tc-section tc-section--conflict">
            <span class="tc-section-label tc-section-label--conflict">
              Conflicting <span class="tc-badge tc-badge--conflict">{conflictCount}</span>
            </span>
            <ul class="tc-conflict-list">
              {#each comparison.conflicting as c (c.claim_id)}
                <li class="tc-conflict-row">
                  <code class="tc-claim-id">{c.claim_id}</code>
                  <span class="tc-conflict-rel">
                    <span class="tc-rel tc-rel--a" title="Relationship to Theory A ({strengthLabel(c.strength_for_a)})">{c.relationship_to_a}</span>
                    <span class="tc-conflict-sep">·</span>
                    <span class="tc-rel tc-rel--b" title="Relationship to Theory B ({strengthLabel(c.strength_for_b)})">{c.relationship_to_b}</span>
                  </span>
                </li>
              {/each}
            </ul>
          </div>
          <div class="tc-divider-h"></div>
        {/if}

        <!-- ── Verdict hint ── -->
        {#if comparison.verdict_hint}
          <div class="tc-verdict">
            <span class="tc-verdict-icon" aria-hidden="true">◈</span>
            <p class="tc-verdict-text">{comparison.verdict_hint}</p>
          </div>
        {/if}
      {/if}
    </div>
  </div>
{/if}

<style>
  /* ── Overlay ── */
  .tc-overlay {
    position: absolute;
    inset: 0;
    z-index: var(--z-modal, 1000);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 24px;
  }

  .tc-backdrop {
    position: absolute;
    inset: 0;
    background: rgba(0, 0, 0, 0.55);
    backdrop-filter: blur(4px);
    -webkit-backdrop-filter: blur(4px);
  }

  /* ── Panel ── */
  .tc-panel {
    position: relative;
    z-index: 1;
    width: 100%;
    max-width: 720px;
    max-height: 80vh;
    overflow-y: auto;
    background: var(--glass-bg-dark, rgba(8, 8, 8, 0.92));
    border: 1px solid var(--glass-border);
    border-radius: var(--border-radius-lg, 12px);
    box-shadow: var(--shadow-lg);
    scrollbar-width: thin;
    scrollbar-color: var(--scrollbar-thumb) transparent;
    animation: panel-enter 0.15s ease forwards;
  }

  .tc-panel::-webkit-scrollbar { width: 5px; }
  .tc-panel::-webkit-scrollbar-thumb {
    background: var(--scrollbar-thumb);
    border-radius: 3px;
  }

  @keyframes panel-enter {
    from { opacity: 0; transform: scale(0.97) translateY(-6px); }
    to   { opacity: 1; transform: scale(1) translateY(0); }
  }

  @media (prefers-reduced-motion: reduce) {
    .tc-panel { animation: none; }
  }

  /* ── Close ── */
  .tc-close {
    position: absolute;
    top: 10px;
    right: 10px;
    z-index: 2;
    width: 28px;
    height: 28px;
    padding: 0;
    border-radius: 6px;
    border: 1px solid var(--glass-border);
    background: var(--bg-tertiary, #1e1e1e);
    color: var(--text-muted);
    font-size: 0.7rem;
    cursor: pointer;
    display: flex;
    align-items: center;
    justify-content: center;
    transition: all var(--transition-fast, 0.15s ease);
    line-height: 1;
  }

  .tc-close:hover {
    color: var(--text-primary);
    border-color: var(--glass-border-hover);
    background: var(--bg-hover, #282828);
  }

  /* ── Columns layout helper ── */
  .tc-cols {
    display: grid;
    grid-template-columns: 1fr auto 1fr;
    align-items: stretch;
  }

  /* ── Theory headers ── */
  .tc-theory-header {
    padding: 16px 20px 14px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .tc-theory-label {
    font-size: 0.6rem;
    font-weight: 700;
    letter-spacing: 0.1em;
    text-transform: uppercase;
    color: var(--text-muted);
  }

  .tc-theory-header--a .tc-theory-label { color: color-mix(in srgb, var(--accent-primary) 80%, var(--text-muted)); }
  .tc-theory-header--b .tc-theory-label { color: color-mix(in srgb, var(--accent-warning) 80%, var(--text-muted)); }

  .tc-theory-stmt {
    font-size: 0.8rem;
    font-weight: 500;
    color: var(--text-primary);
    line-height: 1.4;
    margin: 0;
  }

  /* ── Dividers ── */
  .tc-divider-h {
    height: 1px;
    background: var(--glass-border);
    width: 100%;
  }

  .tc-divider-v {
    width: 1px;
    background: var(--glass-border);
    align-self: stretch;
  }

  /* ── Sections ── */
  .tc-section {
    padding: 12px 20px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .tc-section--shared,
  .tc-section--conflict {
    width: 100%;
  }

  .tc-section-label {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 0.62rem;
    font-weight: 700;
    letter-spacing: 0.09em;
    text-transform: uppercase;
    color: var(--text-tertiary);
  }

  .tc-section-label--conflict {
    color: var(--accent-warning);
  }

  /* ── Badges ── */
  .tc-badge {
    font-size: 0.6rem;
    font-weight: 700;
    padding: 1px 5px;
    border-radius: 8px;
    background: var(--glass-border);
    color: var(--text-muted);
    letter-spacing: 0;
    text-transform: none;
  }

  .tc-badge--conflict {
    background: color-mix(in srgb, var(--accent-warning) 16%, transparent);
    color: var(--accent-warning);
  }

  /* ── Claim lists ── */
  .tc-claim-list {
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .tc-claim {
    font-size: 0.72rem;
    font-family: var(--font-mono, monospace);
    padding: 3px 8px;
    border-radius: 4px;
    color: var(--text-secondary);
    background: var(--bg-tertiary, #1e1e1e);
    border-left: 2px solid transparent;
    line-height: 1.4;
  }

  .tc-claim::before { content: '·  '; color: var(--text-muted); }

  .tc-claim--shared {
    border-left-color: var(--glass-border-hover);
  }

  .tc-claim--unique-a {
    border-left-color: var(--accent-primary);
  }

  .tc-claim--unique-b {
    border-left-color: var(--accent-warning);
  }

  /* ── Conflict rows ── */
  .tc-conflict-list {
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .tc-conflict-row {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 10px;
    border-radius: 6px;
    background: color-mix(in srgb, var(--accent-warning) 8%, var(--bg-tertiary, #1e1e1e));
    border: 1px solid color-mix(in srgb, var(--accent-warning) 20%, transparent);
  }

  .tc-claim-id {
    font-size: 0.68rem;
    font-family: var(--font-mono, monospace);
    color: var(--text-secondary);
    flex-shrink: 0;
    max-width: 160px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .tc-conflict-rel {
    display: flex;
    align-items: center;
    gap: 6px;
    flex: 1;
    flex-wrap: wrap;
    font-size: 0.7rem;
  }

  .tc-rel {
    padding: 2px 6px;
    border-radius: 3px;
    font-size: 0.67rem;
    font-weight: 600;
    text-transform: capitalize;
  }

  .tc-rel--a {
    background: color-mix(in srgb, var(--accent-primary) 14%, transparent);
    color: var(--accent-primary);
  }

  .tc-rel--b {
    background: color-mix(in srgb, var(--accent-warning) 14%, transparent);
    color: var(--accent-warning);
  }

  .tc-conflict-sep {
    color: var(--text-muted);
    font-size: 0.7rem;
  }

  /* ── Verdict ── */
  .tc-verdict {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    padding: 14px 20px;
    background: color-mix(in srgb, var(--accent-primary) 5%, var(--bg-secondary, #181818));
    border-top: 1px solid var(--glass-border);
  }

  .tc-verdict-icon {
    font-size: 0.9rem;
    color: var(--text-muted);
    flex-shrink: 0;
    line-height: 1.5;
  }

  .tc-verdict-text {
    font-size: 0.78rem;
    color: var(--text-secondary);
    line-height: 1.55;
    margin: 0;
    font-style: italic;
  }

  /* ── Unique columns ── */
  .tc-cols--unique {
    align-items: start;
  }

  /* ── Empty note ── */
  .tc-empty-note {
    font-size: 0.7rem;
    color: var(--text-muted);
    font-style: italic;
    margin: 0;
  }

  /* ── Loading state ── */
  .tc-loading {
    padding: 20px 24px 24px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .tc-loading-label {
    font-size: 0.72rem;
    color: var(--text-muted);
    text-align: center;
    font-style: italic;
    margin: 4px 0 0;
  }

  .tc-shimmer {
    border-radius: 5px;
    background: linear-gradient(
      90deg,
      var(--bg-tertiary, #1e1e1e) 25%,
      var(--bg-hover, #282828) 50%,
      var(--bg-tertiary, #1e1e1e) 75%
    );
    background-size: 200% 100%;
    animation: shimmer 1.4s infinite linear;
  }

  .tc-shimmer--heading { height: 18px; width: 40%; }
  .tc-shimmer--block   { height: 60px; width: 100%; }
  .tc-shimmer--section { height: 40px; width: 100%; }
  .tc-shimmer--short   { width: 65%; }

  @keyframes shimmer {
    from { background-position: 200% 0; }
    to   { background-position: -200% 0; }
  }
</style>
