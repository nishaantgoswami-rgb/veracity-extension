# Block C: Mode-Specific Answer Rendering

## Context

The backend now produces structurally different markdown per research mode:

| Mode | Sections in output |
|------|-------------------|
| De-Fluff | Verified Facts (numbered), Opinion & Analysis (typed bullets), Rhetorical Flags (technique + quote), Unsupported Claims |
| Compare | Common Ground (bullets), Narrative Frames (2-4 labeled), What's Missing (bullets), Key Language Differences (table) |
| Deep | Sub-questions investigated, Executive summary, Key findings by theme, Conclusion |
| Primary | Primary Sources Found, Source Chain Analysis (table), Unverified Claims, Recommended Next Steps |
| Corpus | Your Sources Say, Web Sources Add, Agreements & Contradictions, Synthesis |

Block A replaces the hand-rolled markdown renderer with `marked`, so tables/HR now render correctly. Block C adds **section-aware rendering** — parsing answers into sections and rendering each in a styled card with mode-appropriate icons and color accents.

## Architecture Decision: One Component, Not Five

Rather than 5 separate mode components (which would duplicate structure), implement ONE `ModeAnswer.svelte` component that:

1. Receives `content: string` and `mode: ResearchMode`
2. Splits content on `## ` / `### ` headings into sections
3. Renders each section in a styled card
4. Applies section-type styling based on heading keywords

This keeps the code DRY and means new modes or sections auto-render without new components.

## File: `crates/desktop/ui/src/lib/components/ModeAnswer.svelte`

### Props

```ts
interface Props {
  content: string;   // raw answer text (already passed through extractAnswer)
  mode: ResearchMode;
  accent: string;    // mode accent color from modeConfigs
  accentBg: string;  // mode accent background
}
```

### Section Parsing

Split on markdown headings (`## ` or `### `) to produce an array of `{ heading: string, body: string }` objects. Any text before the first heading is the "preamble" (rendered without a card wrapper).

```ts
interface Section {
  heading: string;
  body: string;
  type: SectionType;
}

type SectionType = 'fact' | 'warning' | 'analysis' | 'gap' | 'comparison' | 'default';
```

### Section Type Classification

Map heading text to section types using keyword matching:

| Keywords in heading | SectionType | Icon | Accent color |
|---|---|---|---|
| `verified`, `primary sources found`, `facts` | `fact` | Checkmark circle | `--accent-success` / green |
| `rhetorical`, `unsupported`, `unverified` | `warning` | Warning triangle | `--accent-warning` / amber |
| `opinion`, `analysis`, `source chain`, `narrative frames`, `synthesis`, `key findings` | `analysis` | Magnifier | `--accent-primary` / blue |
| `missing`, `next steps`, `web sources add`, `recommended` | `gap` | Search/compass | `--accent-info` / purple |
| `language differences`, `common ground`, `agreements`, `contradictions`, `your sources say` | `comparison` | Arrows/scale | mode accent |
| (default) | `default` | None | transparent |

### Section Card Rendering

Each section renders as:

```html
<div class="ma-section ma-section--{type}">
  <div class="ma-section-header">
    <span class="ma-section-icon">{icon svg}</span>
    <h3>{heading text}</h3>
  </div>
  <div class="ma-section-body">
    {@html renderMarkdown(body)}
  </div>
</div>
```

### CSS Design

- Cards: subtle background (`rgba(accent, 0.04)`), left border (2px solid accent), rounded corners
- Section headers: uppercase label with icon, slightly bolder than body
- Cards stack vertically with 12px gap
- Responsive: cards go full-width on mobile
- Preamble text (before first heading): rendered as plain markdown, no card
- Use CSS custom properties for accent colors, inheriting from the parent's `--mode-accent`

### Integration in ResearchWorkspace.svelte

Replace the generic answer rendering (line ~651):

```svelte
<!-- Before -->
<div class="rw-answer-text">
  {@html renderMarkdown(extractAnswer(message.content))}
</div>

<!-- After -->
{#if mode !== 'research'}
  <ModeAnswer
    content={extractAnswer(message.content)}
    {mode}
    accent={currentConfig.accent}
    accentBg={currentConfig.accentBg}
  />
{:else}
  <div class="rw-answer-text">
    {@html renderMarkdown(extractAnswer(message.content))}
  </div>
{/if}
```

The `research` mode (generic chat) keeps the plain markdown renderer since its output isn't section-structured.

## Acceptance Criteria

- [ ] Section parser correctly splits on `## ` and `### ` headings
- [ ] Each section renders in a styled card with type-appropriate icon and accent
- [ ] Preamble text (before first heading) renders without card wrapper
- [ ] Tables within sections render correctly (marked handles this)
- [ ] All 5 specialized modes produce visually distinct, card-based output
- [ ] Generic `research` mode still renders as plain markdown
- [ ] No regressions in streaming / progressive reveal
- [ ] Component uses Svelte 5 Runes API ($state, $derived, $props)
- [ ] `bun run check` passes with no errors

## Swarm Suitability Assessment

**Recommendation: Surgery (Sonnet agent), not swarm.**

Reasons:
- Single file (`ModeAnswer.svelte`) + one integration edit in `ResearchWorkspace.svelte`
- Requires design consistency that MiniMax may not achieve
- Svelte 5 Runes API is new — MiniMax training data may not cover it well
- Tight coupling with the `marked` renderer from Block A (needs to be done sequentially)
- No natural parallelism (it's one component, not five)

If parallelism is desired, the section icons could be extracted to a separate `SectionIcon.svelte` component, but that's marginal benefit.
