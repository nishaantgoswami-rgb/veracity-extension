### Status: FAIL

## Summary

`bun run check` introduces a new Svelte compile error in a changed file.

## Spec Compliance

| Requirement | Status |
|---|---|
| 1. WorkspaceDetail tabs: Summary, Analysis, Sources, Evidence | PASS — tabs confirmed at lines 249/255/263/270 |
| 2. Notes NOT a top-level tab | PASS — Notes is nested inside Analysis tab |
| 3. Monitor kept visible but not a canonical tab | PASS — monitor toggle in header (lines 214–223) |
| 4. template + workspace_type flow through create/promote | PASS — api.ts, WorkspaceLibrary, ResearchWorkspace all pass these |
| 5. engine_status displayed | PASS — lines 208–213 |
| 6. `bun run check` passes | FAIL |

## Validation Failure

**`bun run check`** exits with code 1 due to a NEW error in `WorkspaceDetail.svelte` (not present on main):

```
WorkspaceDetail.svelte:505:5
Error: `</div>` attempted to close an element that was not open
```

**Root cause**: The `{#if activeTab === 'summary'}` block opened at line 274 is never closed with `{/if}` before the `</div>` at line 505 that closes the `tab-content` div. The `{/if}` is missing between lines 503–505.

**Fix needed**: Insert `      {/if}` between lines 503 and 505:

```svelte
        </div>   ← evidence-tab closes (line 503)
      {/if}      ← MISSING: closes {#if activeTab === ...}
    </div>       ← closes tab-content (line 505)
```

This cascades into "Module has no default export" for WorkspaceDetail.svelte.

## Pre-existing Errors (not introduced by this branch)

- `transport/mod.ts`, `transport/http.ts`, `transport/tauri.ts`, `api.ts` — InvestigateRequest/Response errors exist on main unchanged.

## What NOT To Do — Verified Clean

- Notes is NOT a top-level tab: confirmed
- Monitor controls NOT deleted: confirmed
- No second diverging object model: confirmed
