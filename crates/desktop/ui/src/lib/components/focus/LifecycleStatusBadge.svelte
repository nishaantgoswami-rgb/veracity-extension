<script lang="ts">
  interface Props {
    status: 'active' | 'synthesizing' | 'dormant' | 'concluded';
  }

  let { status }: Props = $props();

  const STATUS_CONFIG = {
    active: { color: '#4ade80', label: 'Active', pulse: true },
    synthesizing: { color: '#818cf8', label: 'Synthesizing', pulse: true },
    dormant: { color: '#fbbf24', label: 'Dormant', pulse: false },
    concluded: { color: '#9ca3af', label: 'Concluded', pulse: false },
  } as const;

  let config = $derived(STATUS_CONFIG[status]);
</script>

<span
  class="lifecycle-badge"
  class:pulse={config.pulse}
  style="--badge-color: {config.color}"
>
  <span class="badge-dot"></span>
  <span class="badge-label">{config.label}</span>
</span>

<style>
  .lifecycle-badge {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 4px 12px;
    border-radius: 12px;
    background: color-mix(in srgb, var(--badge-color) 15%, transparent);
    font-size: 12px;
    font-weight: 500;
    color: var(--badge-color);
  }

  .badge-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--badge-color);
  }

  .pulse .badge-dot {
    animation: badge-pulse 2s ease-in-out infinite;
  }

  @keyframes badge-pulse {
    0%, 100% { opacity: 1; transform: scale(1); }
    50% { opacity: 0.5; transform: scale(0.8); }
  }

  .badge-label {
    text-transform: uppercase;
    letter-spacing: 0.5px;
  }
</style>
