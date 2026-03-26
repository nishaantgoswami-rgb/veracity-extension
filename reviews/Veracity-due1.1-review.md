### Status: NEEDS_CHANGES

### Issue 1 (highest priority)
File: crates/desktop/ui/src/lib/components/focus/MatrixView.svelte:1
Problem: The file is empty (0 bytes). No implementation exists. The spec explicitly describes a full component with props, derived state, handlers, template, and CSS — all of which are absent.
Fix: Implement the complete MatrixView component as specified, including the Props interface, `themes` and `sortedThemes` derived state, cell data helpers, click handlers, sort toggle, the HTML table template with sticky row headers, and all `.mv-*` CSS classes.

### Issue 2 (highest priority)
File: crates/desktop/ui/src/lib/components/focus/MatrixView.svelte
Problem: Cannot run `cargo check --workspace` or `docker compose config` to validate — the Rust workspace does not compile at all (cargo is not available in this tool context), and the MatrixView component cannot be type-checked without a full implementation. A svelte-check against the empty file will produce no meaningful output.
Fix: After implementing the component, run the verification commands from the spec:
```bash
cd /home/nishantg/Projects/MCPL/Veracity/crates/desktop/ui
npx svelte-check --tsconfig ./tsconfig.json 2>&1 | tail -5
```

### Issue 3 (medium priority)
File: crates/desktop/ui/src/lib/components/focus/MatrixView.svelte
Problem: The spec's `What NOT to Do` section includes a requirement that the component limit to ~20 columns. This logic (grouping/collapsing concept nodes beyond 20) is not described in the `Exact Component Structure` section and is absent from the template skeleton — but it's part of `What NOT to Do`.
Fix: Add a note in the `$derived` theme derivation block: if `conceptNodes.length > 20`, cap at 20 (e.g. `conceptNodes.slice(0, 20)`) or group remaining nodes into a single "Other" column.

### Issue 4 (low priority)
File: crates/desktop/ui/src/lib/components/focus/MatrixView.svelte
Problem: The empty file will cause any consumer component (e.g. `InvestigationFocusView.svelte`) that imports `MatrixView` to fail at runtime with a missing module error, even though the spec does not require the component to be wired up yet.
Fix: No fix required for this bead — the import/exposure of MatrixView is out of scope. Just ensure the file is not empty when this bead is complete.

### Summary
The MatrixView.svelte file was created but contains zero bytes — the entire implementation is missing. The spec provides an exact component structure including the script block (Props, `$state`, `$derived.by` blocks, helper functions), template (`.mv`, `.mv-scroll`, `.mv-table`, sticky headers, gap cells), and CSS (`.mv-*` BEM classes with CSS variables, color-coded cells). All of this must be written from scratch. Once implemented, run `npx svelte-check` in `crates/desktop/ui` to validate TypeScript correctness.
