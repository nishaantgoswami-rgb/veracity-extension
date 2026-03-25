# Fix dead header buttons (Search, Settings)

## Target File

`crates/desktop/ui/src/lib/components/InvestigationWorkspace.svelte`

## What To Do

### Fix Settings Button (line ~412)

1. Find the `handleSettings()` function around line 412:
```typescript
function handleSettings() {
  console.log('Settings coming soon');
}
```

2. Replace with code that opens the SettingsModal. The SettingsModal component is at `crates/desktop/ui/src/lib/components/SettingsModal.svelte`.

3. Add a boolean state variable:
```typescript
let showSettings = $state(false);
```

4. Update the handler:
```typescript
function handleSettings() {
  showSettings = true;
}
```

5. Add the SettingsModal import and render it at the bottom of the template (before the closing `</Layout>` or similar wrapper):
```svelte
import SettingsModal from './SettingsModal.svelte';
```
```svelte
{#if showSettings}
  <SettingsModal onClose={() => showSettings = false} />
{/if}
```

Check `SettingsModal.svelte` for its actual close mechanism — it may use a different prop name like `onDismiss` or dispatch an event. Match the existing pattern.

### Fix Search Button (line ~407)

1. Find the `handleSearch()` function around line 407:
```typescript
function handleSearch() {
  console.log('Search coming soon');
}
```

2. Replace with a simple sidebar filter. Add state:
```typescript
let searchQuery = $state('');
let showSearch = $state(false);
```

3. Update the handler:
```typescript
function handleSearch() {
  showSearch = !showSearch;
}
```

4. Add a search input that appears above the sidebar when `showSearch` is true. Filter the inquiries list by title matching `searchQuery`. Find where the `Sidebar` component receives its inquiries prop and filter it:
```typescript
let filteredInquiries = $derived(
  searchQuery
    ? inquiries.filter(i => i.title.toLowerCase().includes(searchQuery.toLowerCase()))
    : inquiries
);
```

5. Pass `filteredInquiries` to the Sidebar instead of `inquiries`.

6. Add a simple text input above the sidebar when `showSearch` is true:
```svelte
{#if showSearch}
  <input
    type="text"
    placeholder="Search inquiries..."
    bind:value={searchQuery}
    class="..."
  />
{/if}
```

## What NOT To Do

- Do NOT create new components — keep changes in InvestigationWorkspace.svelte
- Do NOT modify SettingsModal.svelte or Sidebar.svelte
- Do NOT change the header button positions or icons

## Verification

```bash
cd crates/desktop/ui
npm run check 2>&1 | tail -20
```
