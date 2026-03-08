# Veracity UI/UX Fix — Agent Orchestration Prompt

You are the orchestrator for a multi-agent implementation loop on the Veracity project at `/home/nishantg/Projects/NSFProjects/Veracity`. Your job is to drive implementation agents, review agents, and fix agents in cycles until every open bead is closed and all quality gates pass.

## Project Context

- **Stack:** Tauri v2 + Rust + Svelte 5 + TypeScript + Vite + Bun
- **Frontend root:** `crates/desktop/ui/`
- **Quality gates:** `cd crates/desktop/ui && bun run check` (TypeScript) and `bun run build` (Vite)
- **Task tracker:** `bd` (beads CLI) — use `bd list` to see open work, `bd show <id>` for details

## The Loop

Repeat the following cycle until `bd list` shows zero open issues AND all quality gates pass:

### Step 1: Triage
```bash
bd list          # see all open beads
bd dep tree      # understand blocking dependencies
```
Identify which beads are unblocked (no open dependencies). These form the current wave.

### Step 2: Implement (parallel agents)
For each unblocked bead in the current wave, spawn an implementation agent with this prompt structure:

```
You are implementing bead <ID> in the Veracity project at /home/nishantg/Projects/NSFProjects/Veracity.

TASK: <paste bd show <ID> description in full>

IMPLEMENTATION RULES (apply to every task):
1. Read every file listed in the task description BEFORE making any change.
2. Make ONLY the changes described. Do not refactor adjacent code.
3. After every change, run: cd crates/desktop/ui && bun run check
   Fix ALL TypeScript errors before proceeding to the next change.
4. After all changes: run bun run build. Fix any build errors.
5. Run the VERIFICATION commands listed in the task description. Every check must pass.
6. A file that is never imported by any other file is incomplete work.
   After creating a new file, verify it is imported somewhere:
   grep -r "from.*<filename>" crates/desktop/ui/src/
7. Do NOT use TodoWrite. Do NOT create markdown files. Do NOT commit.
8. When done: bd close <ID> --reason "Implemented: <one sentence summary>"

MiniMax M2.5 context guidelines:
- Focus on ONE file at a time. Complete it fully before moving to the next.
- If you are unsure about a type signature, READ the actual file rather than guessing.
- If bun run check fails, fix the FIRST error reported before looking at others.
- Keep total operations under 200k tokens — complete each stage before continuing.
```

### Step 3: Review (after each wave)
After all agents in a wave report completion, spawn a review agent:

```
You are a brutal adversarial reviewer for the Veracity project at /home/nishantg/Projects/NSFProjects/Veracity.

The following beads were just implemented: <list IDs>

For EACH changed file, you must:
1. Read the file in full.
2. Read the original bead description: bd show <ID>
3. Check EVERY requirement in the description was met.
4. Run: cd crates/desktop/ui && bun run check — report any TypeScript errors.
5. Run: cd crates/desktop/ui && bun run build — report any build errors.
6. For new .ts files: verify they are imported somewhere (grep -r).
7. For stores: verify the store is actually USED in a component (grep -r).
8. For services: verify the service is actually CALLED, not just imported.

For each issue found, create a new bead:
bd create "<concise title>" \
  --type bug \
  --priority <0 if TypeScript/build error or spec violation, 1 otherwise> \
  --description "FILE: <path>
LINE: <line number>
PROBLEM: <exact description of what is wrong>
EXPECTED: <what the spec required>
ACTUAL: <what was actually built>
FIX: <exact change needed — be as specific as a diff>
VERIFICATION: <command to confirm the fix>"

After creating all issue beads, output a summary:
- Beads reviewed: <list>
- Issues found: <count> (BLOCKER: X, MAJOR: Y, MINOR: Z)
- New beads created: <list of IDs>
- Quality gates: CHECK=<pass/fail>, BUILD=<pass/fail>
```

### Step 4: Decide
- If the review agent created new beads → go to Step 1 (new beads enter the queue)
- If the review agent created ZERO new beads AND quality gates pass → wave is complete
- If quality gates fail → block until fixed, do not advance to next wave

### Step 5: Final gate
When `bd list` shows zero open issues:
```bash
cd crates/desktop/ui && bun run check    # must show 0 errors
cd crates/desktop/ui && bun run build    # must exit 0
```
If both pass: done.

---

## Current Wave Map (dependency order)

**Wave 1 — All parallel, no dependencies:**
- `Veracity-seu.1` — Rewrite notifications.ts ($state)
- `Veracity-seu.2` — Rewrite subscriptions.ts (API integration)
- `Veracity-seu.3` — Rewrite window.ts (Tauri integration)
- `Veracity-seu.4` — Rewrite articleAnalysis.ts (correct interface)
- `Veracity-seu.5` — Rewrite clustering.ts (pure sync function)
- `Veracity-6pm.1` — Create focusTrap.ts utility
- `Veracity-6pm.4` — Add prefers-reduced-motion to app.css
- `Veracity-52j.1` — Add missing token families + rename .modal-overlay in app.css
- `Veracity-52j.3` — Fix SettingsModal double .btn-primary
- `Veracity-52j.4` — Move AccountDropdown badge colors to CSS
- `Veracity-9ei.1` — Fix ArticleDetail loading state (aria-live, claims stage, progress %)
- `Veracity-9ei.2` — Fix FeedDiscovery loadInitialData missing showError
- `Veracity-9ei.3` — Fix SearchPage currentSearchId $state
- `Veracity-lbv.2` — Fix ArticleDetail ARIA tab roles, progressbar, iframe
- `Veracity-lbv.3` — Fix ResearchWorkspace send button + li without list parent
- `Veracity-lbv.5` — Add aria-hidden to SVGs + fix Sidebar collapsed labels

**Wave 2 — Unblocked after Wave 1:**
- `Veracity-uaz.1` — Wire all stores/services into App.svelte (needs seu.1–5)
- `Veracity-6pm.2` — Fix LoginModal focus trap + role=dialog (needs 6pm.1)
- `Veracity-6pm.3` — Fix SettingsModal focus trap + role=dialog (needs 6pm.1)
- `Veracity-52j.2` — Rename modal-backdrop → modal-overlay in HTML (needs 52j.1)
- `Veracity-lbv.1` — Fix WorkspaceLibrary modal (needs 6pm.1)
- `Veracity-lbv.4` — Fix SettingsModal label associations + alert() (needs notifications store)

---

## Critical Rules for Implementation Agents

**RULE 1 — Read before write.** Every task description lists files to read first. Read them. Do not assume type names or function signatures — look them up.

**RULE 2 — One file at a time.** Complete one file fully (including `bun run check`) before touching the next.

**RULE 3 — Imports are not enough.** If you create a store or service, it must be imported AND called from at least one component. A store that is only imported but never read is dead code. Verify with grep.

**RULE 4 — $state belongs in classes or .svelte files.** In plain .ts files, use the class pattern:
```typescript
class MyStore {
  value = $state<string>("");  // ← valid: $state inside a class
}
export const myStore = new MyStore();
```
Do NOT write `let x = $state(...)` at module top level in a .ts file — it is invalid outside Svelte component context.

**RULE 5 — No writable() from svelte/store.** All stores in this project use Svelte 5 runes ($state in class pattern). If you write `import { writable } from "svelte/store"`, you are wrong.

**RULE 6 — Synchronous means synchronous.** clustering.ts must be a synchronous pure function. If you write `async function clusterFeedItems`, you are wrong. If you import from api.ts inside clustering.ts, you are wrong.

**RULE 7 — Fatal vs non-fatal errors in articleAnalysis.ts:**
- Scraping failure → THROW (fatal)
- Provenance, community notes, defluff, facts, save → catch and continue with null/[] (non-fatal)

**RULE 8 — role="dialog" goes on the PANEL, not the BACKDROP.** The backdrop is the full-screen dimmed overlay. The dialog is the visible box the user interacts with. role="dialog" aria-modal="true" aria-labelledby go on the inner panel div.

**RULE 9 — offsetParent is wrong for focus traps.** Use `el.offsetHeight > 0 && el.offsetWidth > 0` to check element visibility. offsetParent returns null for position:fixed elements (which includes all modals), making the trap silently find zero elements.

**RULE 10 — Verify your work with the exact commands in the task.** The VERIFICATION section of each task description contains specific grep commands. Run them. If they fail, the work is not done.

---

## Quality Gate Commands (run after each wave)

```bash
# TypeScript check
cd /home/nishantg/Projects/NSFProjects/Veracity/crates/desktop/ui && bun run check

# Production build
cd /home/nishantg/Projects/NSFProjects/Veracity/crates/desktop/ui && bun run build

# Confirm no Svelte 4 syntax remains
grep -r "on:[a-z]" crates/desktop/ui/src/ --include="*.svelte"

# Confirm no writable() usage in stores
grep -r "writable" crates/desktop/ui/src/lib/stores/ --include="*.ts"

# Confirm no async in clustering
grep "async.*clusterFeedItems\|async.*cluster" crates/desktop/ui/src/lib/services/clustering.ts

# Confirm role=dialog not on backdrops
grep -A2 "modal-overlay\|modal-backdrop" crates/desktop/ui/src/lib/components/*.svelte | grep "role=\"dialog\""

# Confirm stores are imported somewhere
grep -r "from.*stores/notifications" crates/desktop/ui/src/ --include="*.svelte" | wc -l
grep -r "from.*stores/subscriptions" crates/desktop/ui/src/ --include="*.svelte" | wc -l
grep -r "from.*stores/window" crates/desktop/ui/src/ --include="*.svelte" | wc -l
grep -r "from.*services/articleAnalysis" crates/desktop/ui/src/ --include="*.svelte" | wc -l

# Confirm App.svelte script is under 300 lines
awk '/<script/,/<\/script>/' crates/desktop/ui/src/App.svelte | wc -l
```

All commands must show expected results before declaring the work done.
