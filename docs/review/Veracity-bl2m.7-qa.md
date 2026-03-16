## QA Status: PASS

> **Final QA gate** — independently verified all files and build. Inner review findings confirmed with two corrections and one additional finding.

### Spec Compliance

All 12 acceptance criteria checked: **yes**

| # | Criterion | Status | Notes |
|---|-----------|--------|-------|
| 1 | "Research this" button below inquiry response (not streaming) | ✓ | `showEscalation = $derived(!message.isStreaming && message.text.length > 0)` |
| 2 | "Investigate this" button below inquiry response | ✓ | Same derived guard as AC1 |
| 3 | Research this → create workspace, link inquiry, navigate | ✓ | `escalateToResearch()` + `onNavigate?.()` |
| 4 | Investigate this → create workspace, link, start engine, navigate | ✓ | `escalateToInvestigation()` calls `startInvestigation()` with engine status set |
| 5 | Inquiry `workspaceId` set after escalation | ✓ | `inquiryStore.setWorkspaceId(inquiryId, workspaceId)` in escalate.ts |
| 6 | Workspace `inquiryIds` includes source inquiry | ✓ | `workspaceStore.create()` initialized with `inquiryId`; store adds to `inquiryIds` |
| 7 | Initial research pipeline auto-starts on new Research workspace | ✓ | **Actually implemented** — `runInitialResearchPipeline()` fires from `escalateToResearch()` via `streamResearchQuerySSE` |
| 8 | Researcher Engine auto-starts on Investigation workspace | ✓ | **Actually implemented** — `startInvestigation(focus, 'investigation')` called; `setEngineStatus('active')` on success |
| 9 | Already-linked inquiry shows "View workspace" instead | ✓ | `onViewWorkspace={linkedWorkspace ? handleViewWorkspace : undefined}` → mutual exclusion in `InquiryChatResponse` |
| 10 | "Link to workspace" dropdown with bidirectional link | ~ | `LinkToWorkspaceMenu.svelte` created, no UI trigger wired — spec marks as optional/stretch |
| 11 | Navigation between inquiry and workspace views | ✓ | `handleSelect` + `selectedType` routing in `InvestigationWorkspace.svelte` |
| 12 | Build passes | ✓ | `✓ built in 2.20s` (independently run), zero new warnings in changed files |

**AC7/AC8 correction**: The inner review incorrectly marked these as stubs. Both are fully wired:
- AC7: `runInitialResearchPipeline(workspaceId, focus)` fires fire-and-forget from `escalateToResearch()`, calls `streamResearchQuerySSE`, and updates `workspaceStore.updateKnowledgeGraph()` on completion.
- AC8: `startInvestigation(focus, 'investigation')` called from `escalateToInvestigation()`; `workspaceStore.setEngineStatus(workspaceId, 'active')` set on success, `'paused'` on failure with retry path intact.

**AC7 spec deviation (non-blocking)**: The spec places the pipeline trigger in `ResearchWorkspaceView.$effect` (auto-start when `claims.length === 0`). The implementation instead triggers from `escalateToResearch()` directly. End result is identical — pipeline runs after escalation. The spec's approach would re-trigger on revisit with empty workspace; the actual approach triggers exactly once at creation. Acceptable.

### Build Verification

- **Frontend**: PASS — `vite build` succeeds in 2.20s. All build warnings are in pre-existing files (ArticleDetail, FeedDiscovery, WorkspaceLibrary, WorkspaceDetail, LoginModal). Zero warnings in any of the 6 modified/created files.
- **Engine**: N/A — no Python changes
- **API**: N/A — no Rust changes

### Code Quality

**Issues found:**

#### 1. Duplicate `$effect` in `InquiryView.svelte` (minor, non-blocking)

Two identical auto-scroll effects exist — one pre-existing, one copy-pasted when inserting the escalation handlers:

```svelte
// EXISTING (before the new handlers)
$effect(() => {
  const _len = inquiry.messages.length;
  tick().then(() => { scrollContainer.scrollTo({ top: scrollContainer.scrollHeight, behavior: 'smooth' }); });
});

// DUPLICATE (added after the new handlers — should be removed)
$effect(() => {
  const _len = inquiry.messages.length;
  tick().then(() => { scrollContainer.scrollTo({ top: scrollContainer.scrollHeight, behavior: 'smooth' }); });
});
```

Scroll fires twice per message update. Harmless but wasteful. Remove the second one before merge.

#### 2. `window.__researchAbort` global hack (minor, non-blocking)

In `runInitialResearchPipeline()`:

```typescript
(window as unknown as { __researchAbort?: () => void }).__researchAbort = abort;
```

Storing the abort handle as a global window property means only one pipeline's abort is accessible at a time. For the current escalation model (one-shot per workspace creation) this causes no practical harm, but it's an anti-pattern. The `done` promise from `streamResearchQuerySSE` is also destructured but unused — the pipeline resolves via callbacks instead. Both are acceptable for this integration point given task 5 owns the full pipeline architecture.

**All other quality checks pass:**
- Svelte 5 runes used correctly (`$state`, `$derived`, `$props`, `$effect`)
- No reactive deps hidden behind early returns inside `$effect` blocks
- `isEscalating` guard correctly prevents double-click on both paths
- CSS uses project theme variables exclusively (`--glass-border`, `--accent-primary`, `--accent-warning`, `--accent-success`)
- BEM-style naming consistent with component prefix (`icr-escalation-*`, `nav-item-linked`)
- `escalate.ts` is a pure action layer — no UI state owned, clean coordination pattern

### Integration

- All exports from `escalate.ts` resolve: `escalateToResearch`, `escalateToInvestigation`, `isInquiryLinked`, `getLinkedWorkspace`, `linkInquiryToWorkspace`
- `workspaceStore.create()`, `addInquiry()`, `removeInquiry()`, `getByType()`, `setEngineStatus()`, `updateKnowledgeGraph()` all present in workspace store
- `inquiryStore.setWorkspaceId()` exists and is called correctly
- `onNavigate` prop typed optional on `InquiryView`; wired from `InvestigationWorkspace` as `onNavigate={handleSelect}`
- `handleSelect(id, type)` signature matches `onNavigate` type exactly
- `api.ts` exports `streamResearchQuerySSE` and `startInvestigation` — both imported correctly in `escalate.ts`

### Verdict

**PASS** — ready to merge.

Required before merge: remove the duplicate `$effect` scroll block in `InquiryView.svelte` (the one added after the handler functions). One-line deletion.

Follow-up (non-blocking): replace `window.__researchAbort` with a module-scoped `Map<workspaceId, () => void>` when task 5 formalizes the pipeline architecture.
