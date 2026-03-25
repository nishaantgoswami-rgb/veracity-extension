# Fix empty state starter cards

## Target File

`crates/desktop/ui/src/lib/components/investigation/InquiryView.svelte`

## What To Do

1. Find the `starters` array at lines 74-78:
```javascript
const starters = [
  { icon: '...', text: 'What are the key claims about this topic and where do they come from?', tag: 'Claims' },
  { icon: '...', text: 'How do different sources frame this story differently?', tag: 'Framing' },
  { icon: '...', text: 'Trace the timeline of events and identify any contradictions', tag: 'Timeline' },
];
```

2. Replace with standalone prompts that make sense without prior context:
```javascript
const starters = [
  { icon: '...', text: 'What is the latest evidence on the safety of ultra-processed foods?', tag: 'Health' },
  { icon: '...', text: 'What are the competing claims about AI regulation in the EU vs US?', tag: 'Policy' },
  { icon: '...', text: 'What happened with the Boeing whistleblower cases and what evidence exists?', tag: 'Investigation' },
];
```

3. Keep the same icon SVG paths — only change `text` and `tag` values.

4. Find the onclick handler at line 137:
```svelte
onclick={() => onFollowUp(s.text, 'investigation')}
```

5. Change the depth from `'investigation'` to `'quick_check'` so starter cards use the fast inquiry path (not a full investigation):
```svelte
onclick={() => onFollowUp(s.text, 'quick_check')}
```

A new user clicking a starter should get a fast sourced answer, not wait minutes for a full investigation.

## What NOT To Do

- Do NOT change the card layout, styling, or animation
- Do NOT remove the starters section
- Do NOT change the onFollowUp function signature
- Do NOT modify the empty state visual (orbits, emblem, scanline)

## Verification

```bash
cd crates/desktop/ui
npm run check 2>&1 | tail -20
```
