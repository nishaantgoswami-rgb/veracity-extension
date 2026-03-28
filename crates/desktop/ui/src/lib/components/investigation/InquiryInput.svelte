<script lang="ts">
  import type { InvestigationDepth } from '../../types/investigation';

  let { isRunning, queueLength, showDepth = false, depth = $bindable('quick_check'), onSubmit }: {
    isRunning: boolean;
    queueLength: number;
    showDepth?: boolean;
    depth?: InvestigationDepth;
    onSubmit: (query: string, depth: InvestigationDepth) => void;
  } = $props();

  let query: string = $state('');
  let textareaEl: HTMLTextAreaElement | undefined = $state(undefined);
  let focused = $state(false);

  $effect(() => {
    if (textareaEl) {
      void query;
      textareaEl.style.height = 'auto';
      textareaEl.style.height = Math.min(textareaEl.scrollHeight, 128) + 'px';
    }
  });

  function handleSubmit() {
    if (!query.trim()) return;
    onSubmit(query.trim(), depth ?? 'quick_check');
    query = '';
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'Enter' && !e.shiftKey) {
      e.preventDefault();
      handleSubmit();
    }
  }

  const depthMeta: Record<InvestigationDepth, { label: string; letter: string; title: string; desc: string }> = {
    quick_check: { label: 'Quick', letter: 'Q', title: 'Fast sourced answer in ~5 seconds. Best for quick questions and fact-checking.', desc: '~5 seconds' },
    investigation: { label: 'Standard', letter: 'S', title: 'Claim decomposition and evidence mapping. Takes a few minutes. Best for policy analysis and due diligence.', desc: 'few minutes' },
    deep: { label: 'Deep', letter: 'D', title: 'Autonomous forensic research. Can take hours. Best for complex investigations and ongoing stories.', desc: 'hours' },
  };

  function cycleDepth() {
    const order: InvestigationDepth[] = ['quick_check', 'investigation', 'deep'];
    depth = order[(order.indexOf(depth) + 1) % order.length];
  }
</script>

<div class="ti" class:ti-focused={focused}>
  <div class="ti-chrome">
    <div class="ti-row">
      {#if showDepth}
        <button class="ti-depth-btn" onclick={cycleDepth} title={depthMeta[depth].title}>
          <span class="ti-depth-letter">{depthMeta[depth].letter}</span>
          <span class="ti-depth-text">
            <span class="ti-depth-label">{depthMeta[depth].label}</span>
            <span class="ti-depth-desc">{depthMeta[depth].desc}</span>
          </span>
          <svg class="ti-depth-chevron" width="8" height="8" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"><polyline points="6 9 12 15 18 9"/></svg>
        </button>
      {/if}

      <div class="ti-field" class:ti-field-full={!showDepth}>
        <textarea
          bind:this={textareaEl}
          bind:value={query}
          rows="1"
          placeholder={isRunning ? 'Queue a follow-up...' : 'What do you want to investigate?'}
          onkeydown={handleKeydown}
          onfocus={() => focused = true}
          onblur={() => focused = false}
        ></textarea>
      </div>

      {#if queueLength > 0}
        <span class="ti-queue-badge">{queueLength}</span>
      {/if}

      <button
        class="ti-send"
        class:ti-send-queue={isRunning}
        onclick={handleSubmit}
        disabled={!query.trim()}
      >
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round">
          {#if isRunning}
            <polyline points="22 12 18 12 15 21 9 3 6 12 2 12"/>
          {:else}
            <path d="M5 12h14M12 5l7 7-7 7"/>
          {/if}
        </svg>
      </button>
    </div>
  </div>
</div>

<style>
  .ti {
    flex-shrink: 0;
    padding: 0 16px 14px;
    background: var(--bg-primary);
  }

  .ti-chrome {
    max-width: 760px;
    margin: 0 auto;
    border: 1px solid var(--glass-border);
    border-radius: 14px;
    background: var(--bg-secondary);
    transition: border-color 0.2s, box-shadow 0.2s;
    overflow: hidden;
  }

  .ti-focused .ti-chrome {
    border-color: rgba(255, 255, 255, 0.4);
    box-shadow:
      0 0 0 1px rgba(255, 255, 255, 0.1),
      0 4px 24px -4px rgba(0, 0, 0, 0.3);
  }

  .ti-row {
    display: flex;
    align-items: flex-end;
    gap: 0;
  }

  /* ── Depth toggle ── */
  .ti-depth-btn {
    display: flex;
    align-items: center;
    gap: 4px;
    flex-shrink: 0;
    padding: 10px 8px 10px 12px;
    border: none;
    background: transparent;
    cursor: pointer;
    transition: all 0.15s;
    color: var(--text-muted);
    border-right: 1px solid var(--glass-border);
  }

  .ti-depth-btn:hover {
    color: var(--text-primary);
    background: rgba(255, 255, 255, 0.04);
  }

  .ti-depth-letter {
    width: 20px;
    height: 20px;
    display: flex;
    align-items: center;
    justify-content: center;
    border-radius: 4px;
    background: rgba(255, 255, 255, 0.12);
    color: var(--accent-primary);
    font-size: 0.65rem;
    font-weight: 800;
    letter-spacing: 0;
    font-family: var(--font-mono, monospace);
  }

  .ti-depth-label {
    font-size: 0.7rem;
    font-weight: 600;
    white-space: nowrap;
    letter-spacing: 0.02em;
    display: block;
  }

  .ti-depth-desc {
    font-size: 11px;
    color: var(--text-tertiary, #666);
    display: block;
    line-height: 1.2;
  }

  .ti-depth-chevron {
    opacity: 0.4;
  }

  /* ── Textarea ── */
  .ti-field {
    flex: 1;
    min-width: 0;
  }

  .ti-field-full textarea {
    padding-left: 14px;
  }

  .ti-field textarea {
    display: block;
    width: 100%;
    background: transparent;
    border: none;
    color: var(--text-primary);
    font-size: 0.88rem;
    line-height: 1.55;
    padding: 10px 12px;
    resize: none;
    overflow-y: hidden;
    max-height: 128px;
    font-family: inherit;
    outline: none;
  }

  .ti-field textarea::placeholder {
    color: var(--text-muted);
  }

  /* ── Queue badge ── */
  .ti-queue-badge {
    flex-shrink: 0;
    font-size: 0.58rem;
    font-weight: 800;
    min-width: 18px;
    height: 18px;
    display: flex;
    align-items: center;
    justify-content: center;
    border-radius: 9px;
    background: var(--accent-primary);
    color: var(--bg-primary);
    margin-right: 4px;
    align-self: center;
  }

  /* ── Send button ── */
  .ti-send {
    flex-shrink: 0;
    width: 38px;
    height: 38px;
    margin: 4px 4px 4px 0;
    border: none;
    border-radius: 10px;
    background: var(--accent-primary);
    color: var(--bg-primary);
    cursor: pointer;
    display: flex;
    align-items: center;
    justify-content: center;
    transition: all 0.15s;
  }

  .ti-send:hover:not(:disabled) {
    background: var(--accent-primary-hover);
    transform: scale(1.04);
  }

  .ti-send:active:not(:disabled) {
    transform: scale(0.96);
  }

  .ti-send:disabled {
    opacity: 0.2;
    cursor: not-allowed;
  }

  .ti-send-queue {
    background: rgba(255, 255, 255, 0.15);
    color: var(--accent-primary);
  }

  .ti-send-queue:hover:not(:disabled) {
    background: rgba(255, 255, 255, 0.25);
  }
</style>
