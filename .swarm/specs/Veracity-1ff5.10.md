# Remove or disable non-functional research mode buttons

## Target File

`crates/desktop/ui/src/lib/components/workspace/ResearchWorkspaceView.svelte`

## What To Do

1. Read the component to find any mode buttons, tabs, or mode selector UI.

2. The research workspace currently shows Claims and Sources sections. There may be references to additional modes (analysis, map, timeline, defluff, primary, compare, corpus) that are not implemented.

3. If mode buttons/tabs exist that don't do anything when clicked:
   - Option A (preferred): Remove the non-functional buttons entirely. Only show what works (Claims + Sources).
   - Option B: Add `disabled` attribute and a "Coming soon" badge to non-functional buttons.

4. If there are mode buttons that ARE functional (e.g., toggling between Claims and Sources view), keep those.

5. Search the component for any click handlers that are empty stubs (e.g., `() => {}` or `console.log(...)`) and either remove the button or implement minimal behavior.

6. If there's a mode state variable with unused values, simplify it to only the working modes.

## What NOT To Do

- Do NOT remove the Claims or Sources sections — they work
- Do NOT change the research streaming logic
- Do NOT modify the input/submit handler
- Do NOT refactor the component layout

## Verification

```bash
cd crates/desktop/ui
npm run check 2>&1 | tail -20
```
