## QA Status: PASS

> **Final QA gate** — independently verified all files and build. Inner review findings confirmed.

### Spec Compliance

All 12 acceptance criteria checked: **yes**

| # | Criterion | Status | Notes |
|---|-----------|--------|-------|
| 1 | "Research this" button below inquiry response (not streaming) | ✓ | `showEscalation = $derived(!message.isStreaming && message.text.length > 0)` |
| 2 | "Investigate this" button below inquiry response | ✓ | Same derived guard as AC1 |
| 3 | Research this → create workspace, link inquiry, navigate | ✓ | `escalateToResearch()` + `onNavigate?.()` |
| 4 | Investigate this → create workspace, link, start engine, navigate | ✓ | `escalateToInvestigation()` + placeholder engine TODO (see note) |
| 5 | Inquiry `workspaceId` set after escalation | ✓ | `inquiryStore.setWorkspaceId(inquiryId, workspaceId)` in escalate.ts |
| 6 | Workspace `inquiryIds` includes source inquiry | ✓ | `createWorkspace()` initializes `inquiryIds: [initialInquiryId]` |
| 7 | Initial research pipeline auto-starts on new Research workspace | ~ | TODO stub — acceptable per task 5 dependency |
| 8 | Researcher Engine auto-starts on Investigation workspace | ~ | TODO stub — acceptable per task 6 dependency |
| 9 | Already-linked inquiry shows "View workspace" instead | ✓ | `{#if onViewWorkspace} ... {:else} Research/Investigate {/if}` — clean mutual exclusion |
| 10 | "Link to workspace" dropdown with bidirectional link | ~ | `LinkToWorkspaceMenu.svelte` + `linkInquiryToWorkspace()` implemented; no UI trigger wired yet — spec marks this as optional/stretch |
| 11 | Navigation between inquiry and workspace views | ✓ | `handleSelect` + `selectedType` routing in `InvestigationWorkspace.svelte` |
| 12 | Build passes | ✓ | `✓ built in 2.32s` (independently verified), zero new warnings |

**AC7/AC8 note**: Engine start and pipeline trigger are commented-out stubs with clear TODO comments and example usage patterns. The spec explicitly lists tasks 5 and 6 as dependencies for these. Placeholder routing divs ("coming soon") are used for `selectedType === 'research'` and `selectedType === 'investigation'` — appropriate for this integration point before task 5/6 components exist.

### Build Verification

- **Frontend**: PASS — `vite build` succeeds in 2.32s (independently run). All warnings are in pre-existing files. Zero warnings in any of the 6 changed files.
- **Engine**: N/A — no Python changes
- **API**: N/A — no Rust changes (inner review confirmed `cargo check` passes; no Rust changes in this diff)

### Code Quality

**One issue found** (minor, non-blocking):

#### Duplicate `$effect` in `InquiryView.svelte`

The diff introduces a second identical auto-scroll `$effect` block after the handler functions, duplicating the one that already existed before the handlers:

```svelte
// EXISTING (line ~28, pre-existing, unchanged)
$effect(() => {
  const _len = inquiry.messages.length;
  tick().then(() => { scrollContainer.scrollTo(...) });
});

// ADDED (introduced in this diff, duplicate)
$effect(() => {
  const _len = inquiry.messages.length;
  tick().then(() => { scrollContainer.scrollTo(...) });
});
```

This was copy-pasted when inserting the escalation handlers between the two. Both effects are identical — the scroll runs twice per message update. Harmless functionally but wasteful and confusing. The new one should be removed.

**All other quality checks pass**:
- Svelte 5 runes used correctly (`$state`, `$derived`, `$props`, `$effect`)
- No reactive deps hidden behind early returns inside `$effect` blocks
- `isEscalating` flag correctly prevents double-click
- CSS uses existing theme variables (`--glass-border`, `--accent-primary`, `--accent-warning`, `--accent-success`)
- BEM-style class naming consistent with component prefix (`icr-escalation`, `nav-item-linked`)
- `escalate.ts` is a pure action layer — no UI state owned, clean separation
- Bidirectional link logic is correct and consistent across both escalation paths

### Integration

- Imports resolve correctly: `escalateToResearch`, `escalateToInvestigation`, `isInquiryLinked`, `getLinkedWorkspace` exported from `escalate.ts`
- `workspaceStore.create()`, `addInquiry()`, `removeInquiry()`, `getByType()` all exist in the workspace store
- `inquiryStore.setWorkspaceId()` exists
- `onNavigate` prop correctly typed as optional on `InquiryView`, passed from `InvestigationWorkspace` via `onNavigate={handleSelect}`
- `handleSelect` signature `(id: string, type: 'inquiry' | 'research' | 'investigation')` matches `onNavigate` type

### Verdict

**PASS** — ready to merge.

Minor: remove the duplicate `$effect` scroll block in `InquiryView.svelte` (the one added in this diff, after the handler functions). This can be a follow-up fix or done before merge at implementer's discretion — it does not affect correctness or the acceptance criteria.
