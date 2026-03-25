# Clean up dead code and duplicate components

## Target Files

- `crates/desktop/ui/src/lib/components/ResearchWorkspace.svelte` — DELETE
- `crates/desktop/ui/src/lib/components/ModeAnswer.svelte` — DELETE (if exists)
- `crates/desktop/ui/src/lib/components/EvidencePanel.svelte` — MODIFY

## What To Do

1. Verify `ResearchWorkspace.svelte` (root level, NOT `workspace/ResearchWorkspaceView.svelte`) is not imported anywhere:
```bash
grep -r "ResearchWorkspace" crates/desktop/ui/src/ --include="*.svelte" --include="*.ts" | grep -v "ResearchWorkspaceView" | grep -v "ResearchWorkspace.svelte:"
```
If no imports found, delete the file.

2. Verify `ModeAnswer.svelte` is not imported anywhere:
```bash
grep -r "ModeAnswer" crates/desktop/ui/src/ --include="*.svelte" --include="*.ts"
```
If no imports found, delete the file.

3. In `EvidencePanel.svelte`, find the "Claims (coming soon)" tab text. Either:
   - Remove the claims tab entirely if it's just a stub
   - Or change the text to remove "coming soon" and show an empty state message instead

4. Search for any other components that are never imported:
```bash
for f in crates/desktop/ui/src/lib/components/*.svelte; do
  name=$(basename "$f" .svelte)
  count=$(grep -r "$name" crates/desktop/ui/src/ --include="*.svelte" --include="*.ts" -l | grep -v "$f" | wc -l)
  if [ "$count" -eq 0 ]; then echo "ORPHAN: $f"; fi
done
```

## What NOT To Do

- Do NOT delete any component that IS imported somewhere
- Do NOT modify `workspace/ResearchWorkspaceView.svelte` (that's the active one)
- Do NOT restructure the component directory

## Verification

```bash
cd crates/desktop/ui
npm run check 2>&1 | tail -20
```
