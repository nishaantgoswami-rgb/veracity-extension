# Improve investigation progress visibility

## Target File

`crates/desktop/ui/src/lib/components/investigation/InlineProgress.svelte`

## What To Do

1. Find the status badge area around lines 138-144 that shows "INVESTIGATING" or "SYNTHESIZING".

2. The component already tracks phases and shows activities. The issue is that the initial state just says "Starting investigation..." with no context about what's happening.

3. Find where activities are rendered (lines 180-192). The activity feed shows the last 10 activities in reverse order.

4. Add a phase progression indicator above the activity feed. The investigation phases are: Understanding → Planning → Gathering → Analysis → Synthesis → Critique.

5. Add a phase bar showing all phases with the current one highlighted:
```svelte
<div class="phase-bar">
  {#each ['Understanding', 'Planning', 'Gathering', 'Analysis', 'Synthesis', 'Critique'] as phase, i}
    <div class="phase-step" class:active={isCurrentPhase(phase)} class:done={isPastPhase(phase)}>
      <span class="phase-dot"></span>
      <span class="phase-label">{phase}</span>
    </div>
    {#if i < 5}<div class="phase-connector"></div>{/if}
  {/each}
</div>
```

6. Map the `message.phase` value to the phase bar. Check what values `message.phase` can have (likely 'understanding', 'planning', 'gathering', 'analysis', 'synthesizing', 'critique') and map them.

7. Style the phase bar as a horizontal stepper with dots and connecting lines:
```css
.phase-bar { display: flex; align-items: center; gap: 0; margin-bottom: 12px; overflow-x: auto; }
.phase-step { display: flex; align-items: center; gap: 4px; }
.phase-dot { width: 6px; height: 6px; border-radius: 50%; background: var(--border-primary); }
.phase-step.active .phase-dot { background: var(--accent-primary); box-shadow: 0 0 6px var(--accent-primary); }
.phase-step.done .phase-dot { background: var(--text-success); }
.phase-label { font-size: 10px; font-family: var(--font-mono); color: var(--text-tertiary); white-space: nowrap; }
.phase-step.active .phase-label { color: var(--accent-primary); }
.phase-step.done .phase-label { color: var(--text-success); }
.phase-connector { width: 16px; height: 1px; background: var(--border-primary); flex-shrink: 0; }
```

## What NOT To Do

- Do NOT change the activity feed logic
- Do NOT modify the evidence stream section
- Do NOT change the abort button behavior
- Do NOT change how events are received from the API

## Verification

```bash
cd crates/desktop/ui
npm run check 2>&1 | tail -20
```
