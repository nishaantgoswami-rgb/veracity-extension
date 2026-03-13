<script lang="ts">
  import type { InvestigationPhase } from '../types/investigation';

  interface Props {
    currentPhase: InvestigationPhase;
    sourcesFound: number;
    claimsExtracted: number;
    currentTool: string;
  }

  let { currentPhase, sourcesFound, claimsExtracted, currentTool }: Props = $props();

  const phases: { id: InvestigationPhase; label: string }[] = [
    { id: 'decompose', label: 'Decomposing query' },
    { id: 'search', label: 'Searching sources' },
    { id: 'extract', label: 'Extracting content' },
    { id: 'analyze', label: 'Analyzing evidence' },
    { id: 'synthesize', label: 'Synthesizing findings' },
  ];

  function phaseStatus(phaseId: InvestigationPhase): 'done' | 'active' | 'pending' {
    if (currentPhase === 'complete') return 'done';
    const order = phases.map(p => p.id);
    const currentIdx = order.indexOf(currentPhase);
    const phaseIdx = order.indexOf(phaseId);
    if (phaseIdx < currentIdx) return 'done';
    if (phaseIdx === currentIdx) return 'active';
    return 'pending';
  }
</script>

<div class="inv-progress">
  <div class="inv-phases">
    {#each phases as phase}
      {@const status = phaseStatus(phase.id)}
      <div class="inv-phase" class:done={status === 'done'} class:active={status === 'active'}>
        <span class="inv-phase-dot"></span>
        <span class="inv-phase-label">{phase.label}</span>
      </div>
    {/each}
  </div>

  <div class="inv-stats">
    {#if sourcesFound > 0}
      <span class="inv-stat">{sourcesFound} sources found</span>
    {/if}
    {#if claimsExtracted > 0}
      <span class="inv-stat">{claimsExtracted} claims extracted</span>
    {/if}
    {#if currentTool}
      <span class="inv-tool">Running: {currentTool}</span>
    {/if}
  </div>
</div>

<style>
  .inv-progress {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 16px;
    background: var(--bg-secondary);
    border: 1px solid var(--glass-border);
    border-radius: 12px;
  }

  .inv-phases {
    display: flex;
    gap: 4px;
    flex-wrap: wrap;
  }

  .inv-phase {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 6px 10px;
    border-radius: 6px;
    background: transparent;
    transition: all 0.15s ease;
  }

  .inv-phase-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--text-muted);
    transition: background 0.2s ease;
  }

  .inv-phase.active .inv-phase-dot {
    background: var(--accent-primary);
    animation: inv-pulse 1.5s ease-in-out infinite;
  }

  .inv-phase.done .inv-phase-dot {
    background: var(--accent-success);
  }

  @keyframes inv-pulse {
    0%, 100% { opacity: 1; transform: scale(1); }
    50% { opacity: 0.6; transform: scale(1.2); }
  }

  .inv-phase-label {
    font-size: 0.72rem;
    color: var(--text-muted);
    white-space: nowrap;
  }

  .inv-phase.active .inv-phase-label {
    color: var(--accent-primary);
    font-weight: 500;
  }

  .inv-phase.done .inv-phase-label {
    color: var(--text-secondary);
  }

  .inv-stats {
    display: flex;
    gap: 12px;
    flex-wrap: wrap;
    padding-top: 8px;
    border-top: 1px solid var(--glass-border);
  }

  .inv-stat {
    font-size: 0.75rem;
    color: var(--text-secondary);
    padding: 4px 8px;
    background: var(--bg-tertiary);
    border-radius: 4px;
  }

  .inv-tool {
    font-size: 0.75rem;
    color: var(--accent-primary);
    padding: 4px 8px;
    background: rgba(122, 184, 230, 0.1);
    border-radius: 4px;
    animation: inv-fadein 0.3s ease;
  }

  @keyframes inv-fadein {
    from { opacity: 0; }
    to { opacity: 1; }
  }

  @media (max-width: 768px) {
    .inv-phases {
      gap: 2px;
    }

    .inv-phase {
      padding: 4px 8px;
    }

    .inv-phase-label {
      font-size: 0.65rem;
    }
  }

  @media (max-width: 480px) {
    .inv-phase-label {
      display: none;
    }

    .inv-phase {
      padding: 6px;
    }
  }
</style>
