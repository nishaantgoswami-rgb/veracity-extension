# Simplify settings modal

## Target File

`crates/desktop/ui/src/lib/components/SettingsModal.svelte`

## What To Do

1. Find the LLM provider list (around lines 40-61). There are 18+ providers listed.

2. Reorder the providers so the most commonly used ones appear first. Move these to the top:
   - MiniMax (current default for Veracity)
   - OpenAI
   - Claude/Anthropic
   - Groq
   - Gemini

3. Add a visual separator after the top 5, with a label "More providers" before the rest. This can be a simple divider in the select dropdown or a collapsible section.

4. Find the API key input field. Add inline validation feedback — after the user types or blurs the field, show a small status indicator:
```svelte
<div class="api-key-status">
  {#if apiKeyStatus === 'valid'}
    <span class="status-ok">Connected</span>
  {:else if apiKeyStatus === 'invalid'}
    <span class="status-error">Invalid key</span>
  {:else if apiKeyStatus === 'testing'}
    <span class="status-testing">Testing...</span>
  {/if}
</div>
```

5. Add an `onblur` handler to the API key input that auto-tests the connection (calls the existing test connection logic):
```svelte
onblur={() => { if (apiKey.length > 10) testConnection(); }}
```

6. Find the "Test Connection" button and verify it shows results clearly — success or failure with the model name it connected to.

## What NOT To Do

- Do NOT remove any providers — just reorder
- Do NOT change the settings save/load logic
- Do NOT modify the tabs structure (account/general/llm/data/about)
- Do NOT change how settings are persisted

## Verification

```bash
cd crates/desktop/ui
npm run check 2>&1 | tail -20
```
