<script lang="ts">
  import type { KgNodeType } from '../../types/focus';

  // ── Props ──
  interface Props {
    onConfirm: (label: string, nodeType: KgNodeType) => void;
    onCancel: () => void;
  }

  let { onConfirm, onCancel }: Props = $props();

  // ── State ──
  let label = $state('');
  let nodeType: KgNodeType = $state('entity');

  const NODE_TYPES: { value: KgNodeType; label: string; color: string }[] = [
    { value: 'entity', label: 'Entity', color: '#7AB8E6' },
    { value: 'concept', label: 'Concept', color: '#E6C97A' },
    { value: 'claim', label: 'Claim', color: '#7AE6A0' },
    { value: 'source', label: 'Source', color: '#E67A7A' },
    { value: 'event', label: 'Event', color: '#C97AE6' },
  ];

  function handleSubmit() {
    const trimmed = label.trim();
    if (!trimmed) return;
    onConfirm(trimmed, nodeType);
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'Enter' && label.trim()) handleSubmit();
    if (e.key === 'Escape') onCancel();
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

<div class="anm-overlay" role="button" tabindex="0" aria-label="Close add node dialog" onclick={handleOverlayClick} onkeydown={handleOverlayKeydown}>
  <div class="anm-modal">
    <h2 class="anm-title">Add Node</h2>

    <div class="anm-field">
      <label class="anm-label" for="anm-label-input">Label</label>
      <input
        id="anm-label-input"
        class="anm-input"
        bind:value={label}
        onkeydown={handleKeydown}
        placeholder="e.g., Climate Change, IPCC Report..."
      />
    </div>

    <div class="anm-field">
      <span class="anm-label">Type</span>
      <div class="anm-type-grid">
        {#each NODE_TYPES as nt}
          <button
            class="anm-type-btn"
            class:active={nodeType === nt.value}
            style="--type-color: {nt.color}"
            onclick={() => nodeType = nt.value}
          >
            <span class="anm-type-dot" style="background: {nt.color}"></span>
            {nt.label}
          </button>
        {/each}
      </div>
    </div>

    <div class="anm-footer">
      <button class="anm-btn anm-btn--secondary" onclick={onCancel}>Cancel</button>
      <button
        class="anm-btn anm-btn--primary"
        onclick={handleSubmit}
        disabled={!label.trim()}
      >
        Add to Graph
      </button>
    </div>
  </div>
</div>

<style>
  .anm-overlay {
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

  .anm-modal {
    width: 90%;
    max-width: 400px;
    background: var(--bg-primary);
    border: 1px solid var(--glass-border);
    border-radius: 12px;
    box-shadow: var(--shadow-lg);
    padding: 24px;
  }

  .anm-title {
    margin: 0 0 20px;
    font-size: 1.1rem;
    font-weight: 600;
    color: var(--text-primary);
  }

  .anm-field {
    margin-bottom: 16px;
  }

  .anm-label {
    display: block;
    font-size: 0.7rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--text-muted);
    margin-bottom: 6px;
  }

  .anm-input {
    width: 100%;
    padding: 8px 12px;
    border: 1px solid var(--glass-border);
    border-radius: 6px;
    background: var(--bg-secondary);
    color: var(--text-primary);
    font-size: 0.9rem;
    outline: none;
    transition: border-color 0.15s;
    box-sizing: border-box;
  }

  .anm-input:focus {
    border-color: var(--accent-primary);
  }

  .anm-input::placeholder {
    color: var(--text-muted);
  }

  .anm-type-grid {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  .anm-type-btn {
    display: flex;
    align-items: center;
    gap: 5px;
    padding: 5px 10px;
    border: 1px solid var(--glass-border);
    border-radius: 6px;
    background: transparent;
    color: var(--text-secondary);
    font-size: 0.75rem;
    cursor: pointer;
    transition: all 0.12s;
  }

  .anm-type-btn:hover {
    border-color: var(--type-color);
    background: color-mix(in srgb, var(--type-color) 8%, transparent);
  }

  .anm-type-btn.active {
    border-color: var(--type-color);
    background: color-mix(in srgb, var(--type-color) 15%, transparent);
    color: var(--text-primary);
  }

  .anm-type-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    flex-shrink: 0;
  }

  .anm-footer {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 20px;
  }

  .anm-btn {
    padding: 8px 16px;
    border-radius: 6px;
    font-size: 0.8rem;
    font-weight: 500;
    cursor: pointer;
    transition: all 0.15s;
  }

  .anm-btn--secondary {
    border: 1px solid var(--glass-border);
    background: transparent;
    color: var(--text-secondary);
  }

  .anm-btn--secondary:hover {
    background: var(--bg-hover);
  }

  .anm-btn--primary {
    border: none;
    background: var(--accent-primary);
    color: var(--bg-primary);
  }

  .anm-btn--primary:hover:not(:disabled) {
    filter: brightness(1.1);
  }

  .anm-btn--primary:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }
</style>
