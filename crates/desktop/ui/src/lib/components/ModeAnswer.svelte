<script lang="ts">
  import { marked } from 'marked';

  interface Props {
    content: string;
    mode: string;
    accent: string;
    accentBg: string;
  }

  let { content, mode, accent, accentBg }: Props = $props();

  type SectionType = 'fact' | 'warning' | 'analysis' | 'gap' | 'comparison' | 'default';

  interface Section {
    heading: string;
    body: string;
    type: SectionType;
  }

  // Accent colors per section type
  const TYPE_ACCENTS: Record<SectionType, string> = {
    fact: 'var(--accent-success)',
    warning: 'var(--accent-warning)',
    analysis: 'var(--accent-primary)',
    gap: 'var(--source-independent)',
    comparison: 'var(--accent-danger)',
    default: 'transparent',
  };

  function classifySection(heading: string): SectionType {
    const h = heading.toLowerCase();
    if (/verified|primary sources found|facts/.test(h)) return 'fact';
    if (/rhetorical|unsupported|unverified/.test(h)) return 'warning';
    if (/opinion|analysis|source chain|narrative frames|synthesis|key findings|executive/.test(h)) return 'analysis';
    if (/missing|next steps|web sources add|recommended/.test(h)) return 'gap';
    if (/language differences|common ground|agreements|contradictions|your sources say/.test(h)) return 'comparison';
    return 'default';
  }

  function parseSections(text: string): { preamble: string; sections: Section[] } {
    // Split on lines starting with ## or ###
    const parts = text.split(/^(?=#{2,3}\s)/m);

    let preamble = '';
    const sections: Section[] = [];

    for (const part of parts) {
      const match = part.match(/^(#{2,3})\s+(.+)\n?([\s\S]*)$/);
      if (!match) {
        // No heading — this is preamble (or continuation of preamble)
        preamble += part;
      } else {
        const heading = match[2].trim();
        const body = (match[3] ?? '').trim();
        sections.push({ heading, body, type: classifySection(heading) });
      }
    }

    return { preamble: preamble.trim(), sections };
  }

  function renderMarkdown(text: string): string {
    if (!text) return '';
    return marked.parse(text, { async: false }) as string;
  }

  let parsed = $derived(parseSections(content));
  let preamble = $derived(parsed.preamble);
  let sections = $derived(parsed.sections);
</script>

<div class="ma" data-mode={mode} style="--mode-accent: {accent}; --mode-bg: {accentBg}">
  {#if preamble}
    <div class="ma-preamble">
      {@html renderMarkdown(preamble)}
    </div>
  {/if}

  {#if sections.length > 0}
    <div class="ma-sections">
      {#each sections as section}
        {@const typeAccent = TYPE_ACCENTS[section.type]}
        <div
          class="ma-section ma-section--{section.type}"
          style="--section-accent: {typeAccent}"
        >
          <div class="ma-section-header">
            {#if section.type !== 'default'}
              <span class="ma-section-icon" aria-hidden="true">
                {#if section.type === 'fact'}
                  <!-- Checkmark in circle (green) -->
                  <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="var(--accent-success)" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">
                    <circle cx="8" cy="8" r="6.5"/>
                    <polyline points="5,8.5 7,10.5 11,6"/>
                  </svg>
                {:else if section.type === 'warning'}
                  <!-- Warning triangle (amber) -->
                  <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="var(--accent-warning)" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">
                    <path d="M8 2L14.5 13.5H1.5L8 2z"/>
                    <line x1="8" y1="6.5" x2="8" y2="9.5"/>
                    <circle cx="8" cy="11.5" r="0.5" fill="var(--accent-warning)"/>
                  </svg>
                {:else if section.type === 'analysis'}
                  <!-- Magnifying glass (blue) -->
                  <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="var(--accent-primary)" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">
                    <circle cx="7" cy="7" r="4.5"/>
                    <line x1="10.5" y1="10.5" x2="13.5" y2="13.5"/>
                  </svg>
                {:else if section.type === 'gap'}
                  <!-- Compass arrow pointing out (purple) -->
                  <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="var(--source-independent)" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">
                    <circle cx="8" cy="8" r="6.5"/>
                    <polygon points="10.5,4 12,8 10.5,12 8,10.5 5.5,12 4,8 5.5,4 8,5.5" fill="none"/>
                    <circle cx="8" cy="8" r="1.25" fill="var(--source-independent)" stroke="none"/>
                  </svg>
                {:else if section.type === 'comparison'}
                  <!-- Two arrows facing each other (pink) -->
                  <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="var(--accent-danger)" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">
                    <line x1="2" y1="6" x2="10" y2="6"/>
                    <polyline points="7,3.5 10,6 7,8.5"/>
                    <line x1="14" y1="10" x2="6" y2="10"/>
                    <polyline points="9,7.5 6,10 9,12.5"/>
                  </svg>
                {/if}
              </span>
            {/if}
            <h3 class="ma-section-heading">{section.heading}</h3>
          </div>
          <div class="ma-section-body">
            {@html renderMarkdown(section.body)}
          </div>
        </div>
      {/each}
    </div>
  {/if}
</div>

<style>
  .ma {
    font-size: 0.875rem;
    line-height: 1.75;
    color: var(--text-secondary);
    animation: ma-fadein 0.3s ease;
  }

  @keyframes ma-fadein {
    from { opacity: 0.4; }
    to { opacity: 1; }
  }

  /* ── Preamble ── */
  .ma-preamble {
    margin-bottom: 12px;
  }

  .ma-preamble :global(p) { margin: 0 0 12px; }
  .ma-preamble :global(p:last-child) { margin-bottom: 0; }

  /* ── Sections container ── */
  .ma-sections {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  /* ── Section card ── */
  .ma-section {
    background: color-mix(in srgb, var(--section-accent, transparent) 3%, transparent);
    border-left: 2px solid var(--section-accent, transparent);
    border-radius: 8px;
    padding: 16px;
  }

  .ma-section--default {
    background: var(--glass-glow);
    border-left-color: var(--glass-border);
  }

  /* ── Section header ── */
  .ma-section-header {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 10px;
  }

  .ma-section-icon {
    display: flex;
    align-items: center;
    flex-shrink: 0;
    line-height: 0;
  }

  .ma-section-heading {
    font-size: 0.875rem;
    font-weight: 600;
    color: var(--text-primary);
    margin: 0;
    line-height: 1.3;
  }

  /* ── Section body markdown ── */
  .ma-section-body :global(p) { margin: 0 0 10px; }
  .ma-section-body :global(p:last-child) { margin-bottom: 0; }

  .ma-section-body :global(ul),
  .ma-section-body :global(ol) {
    margin: 8px 0;
    padding-left: 20px;
  }
  .ma-section-body :global(li) {
    margin-bottom: 5px;
    color: var(--text-secondary);
    line-height: 1.65;
  }

  .ma-section-body :global(strong) {
    color: var(--text-primary);
    font-weight: 600;
  }
  .ma-section-body :global(em) {
    font-style: italic;
  }
  .ma-section-body :global(code) {
    font-family: var(--font-mono, monospace);
    font-size: 0.85em;
    padding: 2px 6px;
    border-radius: 4px;
    background: var(--glass-glow);
    color: var(--accent-primary);
  }
  .ma-section-body :global(a) {
    color: var(--accent-primary);
    text-decoration: none;
    border-bottom: 1px solid var(--border-focus);
    transition: border-color 0.12s;
  }
  .ma-section-body :global(a:hover) {
    border-color: var(--accent-primary);
  }

  .ma-section-body :global(h3),
  .ma-section-body :global(h4),
  .ma-section-body :global(h5) {
    color: var(--text-primary);
    font-weight: 600;
    margin: 16px 0 6px;
    font-size: 0.875rem;
  }

  .ma-section-body :global(table) {
    width: 100%;
    border-collapse: collapse;
    margin: 12px 0;
    font-size: 0.82rem;
  }
  .ma-section-body :global(th) {
    text-align: left;
    padding: 7px 10px;
    border-bottom: 2px solid var(--section-accent, var(--glass-border));
    color: var(--text-primary);
    font-weight: 600;
    font-size: 0.75rem;
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }
  .ma-section-body :global(td) {
    padding: 7px 10px;
    border-bottom: 1px solid var(--glass-border);
    color: var(--text-secondary);
    vertical-align: top;
  }
  .ma-section-body :global(tr:last-child td) {
    border-bottom: none;
  }
  .ma-section-body :global(hr) {
    border: none;
    border-top: 1px solid var(--glass-border);
    margin: 16px 0;
  }
  .ma-section-body :global(blockquote) {
    border-left: 3px solid var(--section-accent, var(--glass-border));
    padding-left: 12px;
    margin: 10px 0;
    color: var(--text-tertiary);
    font-style: italic;
  }

  /* ── Preamble shares same markdown styles ── */
  .ma-preamble :global(ul),
  .ma-preamble :global(ol) {
    margin: 8px 0;
    padding-left: 20px;
  }
  .ma-preamble :global(li) {
    margin-bottom: 5px;
    color: var(--text-secondary);
    line-height: 1.65;
  }
  .ma-preamble :global(strong) {
    color: var(--text-primary);
    font-weight: 600;
  }
  .ma-preamble :global(a) {
    color: var(--accent-primary);
    text-decoration: none;
    border-bottom: 1px solid var(--border-focus);
  }
  .ma-preamble :global(table) {
    width: 100%;
    border-collapse: collapse;
    margin: 12px 0;
    font-size: 0.82rem;
  }
  .ma-preamble :global(th) {
    text-align: left;
    padding: 7px 10px;
    border-bottom: 2px solid var(--glass-border);
    color: var(--text-primary);
    font-weight: 600;
    font-size: 0.75rem;
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }
  .ma-preamble :global(td) {
    padding: 7px 10px;
    border-bottom: 1px solid var(--glass-border);
    color: var(--text-secondary);
    vertical-align: top;
  }
  .ma-preamble :global(blockquote) {
    border-left: 3px solid var(--glass-border);
    padding-left: 12px;
    margin: 10px 0;
    color: var(--text-tertiary);
    font-style: italic;
  }

  /* ── Responsive ── */
  @media (max-width: 640px) {
    .ma-section {
      padding: 12px;
    }
  }
</style>
