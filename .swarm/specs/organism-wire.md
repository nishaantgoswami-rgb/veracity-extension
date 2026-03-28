# Wire InvestigationOrganism into InlineProgress

## What to Build

Replace `InvestigationMap` with `InvestigationOrganism` inside `InlineProgress.svelte`. Then delete the old `InvestigationMap.svelte` file.

## Files to Modify

- `crates/desktop/ui/src/lib/components/investigation/InlineProgress.svelte` (edit)

## Files to Delete

- `crates/desktop/ui/src/lib/components/investigation/InvestigationMap.svelte` (delete)

## Exact Diff

Apply this diff to `InlineProgress.svelte`:

```diff
--- a/crates/desktop/ui/src/lib/components/investigation/InlineProgress.svelte
+++ b/crates/desktop/ui/src/lib/components/investigation/InlineProgress.svelte
@@ -2,7 +2,7 @@
   import type { ProgressMessage, ActivityKind } from '../../types/thread';
-  import InvestigationMap from './InvestigationMap.svelte';
+  import InvestigationOrganism from './InvestigationOrganism.svelte';
   import EvidenceStream from './EvidenceStream.svelte';
```

And further down in the template:

```diff
     <!-- Investigation Map -->
     {#if !isComplete}
-      <InvestigationMap
+      <InvestigationOrganism
         {query}
         {lois}
         phase={message.phase}
         confidence={workingModel.confidence}
         stability={workingModel.stability}
       />
     {/if}
```

## Step-by-Step Instructions

### Step 1: Change the import

In `InlineProgress.svelte`, find this line (near the top of the `<script>` block):

```typescript
import InvestigationMap from './InvestigationMap.svelte';
```

Replace it with:

```typescript
import InvestigationOrganism from './InvestigationOrganism.svelte';
```

### Step 2: Change the component tag

Find the template block that renders the map (approximately line 95-103 of the current file):

```svelte
<InvestigationMap
  {query}
  {lois}
  phase={message.phase}
  confidence={workingModel.confidence}
  stability={workingModel.stability}
/>
```

Replace the opening and closing tag names only:

```svelte
<InvestigationOrganism
  {query}
  {lois}
  phase={message.phase}
  confidence={workingModel.confidence}
  stability={workingModel.stability}
/>
```

**Do NOT change any props.** The prop interface is identical.

### Step 3: Delete InvestigationMap.svelte

```bash
rm crates/desktop/ui/src/lib/components/investigation/InvestigationMap.svelte
```

## Verification

After applying the changes:

1. **No other file imports InvestigationMap** — verify with:
   ```bash
   rg "InvestigationMap" crates/desktop/ui/
   ```
   This should return zero results.

2. **InlineProgress.svelte compiles** — the props passed to `<InvestigationOrganism>` match its declared interface:
   - `query: string` -- yes
   - `lois: MapLOI[]` -- yes (same `MapLOI` interface)
   - `phase: string` -- yes (`message.phase` is `InvestigationPhase`)
   - `confidence: number` -- yes
   - `stability: string` -- yes

3. **No dead code** — `InvestigationMap.svelte` is deleted and not referenced anywhere.

## Dependencies

This spec MUST be applied AFTER:
- `organism-engine.md` (creates `OrganismEngine.ts`)
- `organism-render.md` (fills in render methods)
- `organism-svelte.md` (creates `InvestigationOrganism.svelte`)

## Notes for Implementer

- This is a 2-line edit + 1 file deletion. Do not modify anything else in `InlineProgress.svelte`.
- The `EvidenceStream` component is unchanged — it continues to render below the organism.
- All existing LOI tracking logic in `InlineProgress.svelte` (the `$effect` that parses activity entries to build `lois[]`) remains untouched. It feeds the same `lois` prop to the new component.
- The `{#if !isComplete}` guard around the visualization is unchanged — the organism only renders during active investigation, not after completion.
