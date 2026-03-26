---
name: frontend-svelte-validation
description: Validates Svelte 5 frontend code by running TypeScript type checking and svelte-check, enforces Svelte 5 runes patterns ($state, $derived, $effect, $props), prevents Svelte 4 patterns, and requires scoped CSS. Use when implementing or reviewing frontend code, components, or anything in crates/desktop/ui/src/.
---

# Frontend Validation (Svelte 5 + TypeScript)

Run these commands in order. If any FAIL, stop and report the failure.

```bash
cd crates/desktop/ui && npm run check 2>&1 | tail -20   # Must pass — no type errors
```

## Rules

- Svelte 5 runes: use `$state()`, `$derived()`, `$derived.by()`, `$effect()`, `$props()`
- No Svelte 4 patterns: no `export let`, no `$:` reactive declarations, no `createEventDispatcher`
- `$effect` must NEVER read AND write the same `$state` — use `$derived.by()` for pure derivations
- CSS classes must be scoped (component `<style>`, not global), use `:global()` only when necessary
- Use BEM-style prefixed class names per component (e.g., `.kg-canvas`, `.ip-panel`)
- API response types must match backend Pydantic model definitions
- Error and loading states handled in UI
- No `any` types — all props and state must be typed
