# Add depth selector tooltips/help

## Target File

`crates/desktop/ui/src/lib/components/investigation/InquiryInput.svelte`

## What To Do

1. Find where depth options are defined in InquiryInput.svelte. The depth selector is inline (not a separate component).

2. Find the depth option labels — they should be "Quick Check", "Investigation", "Deep" or similar.

3. Add a `title` attribute (native tooltip) to each depth option element with clear explanations:
   - Quick Check: `title="Fast sourced answer in ~5 seconds. Best for quick questions and fact-checking."`
   - Investigation: `title="Claim decomposition and evidence mapping. Takes a few minutes. Best for policy analysis and due diligence."`
   - Deep: `title="Autonomous forensic research. Can take hours. Best for complex investigations and ongoing stories."`

4. If the depth options are rendered as buttons or radio-like elements, also add a small description line below each label. For example:
```svelte
<span class="depth-label">Quick Check</span>
<span class="depth-desc">~5 seconds</span>
```

Style the description with smaller, muted text:
```css
.depth-desc {
  font-size: 11px;
  color: var(--text-tertiary, #666);
  display: block;
}
```

## What NOT To Do

- Do NOT create a separate DepthSelector component
- Do NOT change the depth values or how they're passed to the API
- Do NOT modify the submit handler

## Verification

```bash
cd crates/desktop/ui
npm run check 2>&1 | tail -20
```
