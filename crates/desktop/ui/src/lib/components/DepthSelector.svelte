<script lang="ts">
  import type { InvestigationDepth } from '../types/investigation';
  import { DEPTH_CONFIGS } from '../types/investigation';

  interface Props {
    depth: InvestigationDepth;
    onDepthChange: (depth: InvestigationDepth) => void;
    disabled?: boolean;
  }

  let { depth, onDepthChange, disabled = false }: Props = $props();

  const depths: InvestigationDepth[] = ['quick_check', 'investigation', 'deep'];
</script>

<div class="depth-selector">
  {#each depths as d}
    {@const config = DEPTH_CONFIGS[d]}
    <button
      class="depth-option"
      class:active={depth === d}
      onclick={() => onDepthChange(d)}
      {disabled}
      style={depth === d ? `--depth-accent: ${config.accent}` : ''}
    >
      <span class="depth-icon">{config.icon}</span>
      <span class="depth-label">{config.label}</span>
      <span class="depth-desc">{config.description}</span>
    </button>
  {/each}
</div>

<style>
  .depth-selector {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }

  .depth-option {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 2px;
    padding: 10px 14px;
    border: 1px solid var(--glass-border);
    border-radius: 8px;
    background: transparent;
    cursor: pointer;
    transition: all 0.15s ease;
    min-width: 140px;
    text-align: left;
  }

  .depth-option:hover:not(:disabled) {
    border-color: var(--glass-border-hover);
    background: var(--bg-hover);
  }

  .depth-option.active {
    border-color: var(--depth-accent, var(--accent-primary));
    background: color-mix(in srgb, var(--depth-accent, var(--accent-primary)) 10%, transparent);
  }

  .depth-option:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }

  .depth-icon {
    font-size: 1rem;
    line-height: 1;
  }

  .depth-label {
    font-size: 0.8rem;
    font-weight: 600;
    color: var(--text-primary);
    line-height: 1.3;
  }

  .depth-option.active .depth-label {
    color: var(--depth-accent, var(--accent-primary));
  }

  .depth-desc {
    font-size: 0.68rem;
    color: var(--text-tertiary);
    line-height: 1.3;
    max-width: 180px;
  }

  @media (max-width: 640px) {
    .depth-selector {
      flex-direction: column;
    }

    .depth-option {
      width: 100%;
      min-width: unset;
    }

    .depth-desc {
      max-width: none;
    }
  }
</style>
