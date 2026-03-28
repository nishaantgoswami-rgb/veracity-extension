# Evidence Views: Claims Panel, Source Board, Narrative Map, Timeline

## Bead: Veracity-7f7.3

## Goal
Build four evidence view components that display investigation results in the InvestigationWorkspace. Each view provides a different analytical lens on the same evidence. Users navigate between views via tabs. Each view supports zoom-in (drill to detail) and zoom-out (return to overview) semantics.

## Files to Create
- `crates/desktop/ui/src/lib/components/investigation/ClaimsPanel.svelte` — claims with verification status + evidence chains
- `crates/desktop/ui/src/lib/components/investigation/EvidenceBoard.svelte` — sources grouped by type with provenance
- `crates/desktop/ui/src/lib/components/investigation/NarrativeMap.svelte` — framing comparison across sources
- `crates/desktop/ui/src/lib/components/investigation/TimelineView.svelte` — chronological events with conflicts

## Files to Modify
- `crates/desktop/ui/src/lib/components/InvestigationWorkspace.svelte` — import and render view components in tab content

## Requirements

### 1. ClaimsPanel Component (`investigation/ClaimsPanel.svelte`)

Displays all claims tagged by verification status with expandable evidence chains.

```svelte
<script lang="ts">
  import type { InvestigationClaim, ClaimStatus } from '../../types/investigation';

  interface Props {
    claims: InvestigationClaim[];
  }

  let { claims }: Props = $props();
  let expandedClaim: string | null = $state(null);  // claim text as key
  let filterStatus: ClaimStatus | 'all' = $state('all');

  let filteredClaims = $derived(
    filterStatus === 'all' ? claims : claims.filter(c => c.status === filterStatus)
  );

  // Count by status
  let statusCounts = $derived({
    verified: claims.filter(c => c.status === 'verified').length,
    disputed: claims.filter(c => c.status === 'disputed').length,
    unverified: claims.filter(c => c.status === 'unverified').length,
    opinion: claims.filter(c => c.status === 'opinion').length,
  });

  function toggleExpand(claimText: string) {
    expandedClaim = expandedClaim === claimText ? null : claimText;
  }
</script>
```

UI structure:
- **Filter bar**: pills for All | Verified | Disputed | Unverified | Opinion with counts
- **Claim cards**: each card shows:
  - Status badge (color-coded: green=verified, red=disputed, yellow=unverified, gray=opinion)
  - Claim text
  - Confidence bar (0-100%)
  - Expand arrow to show evidence chain
- **Evidence chain** (expanded): list of evidence links showing:
  - Source title + URL (clickable)
  - Excerpt from source
  - Relationship badge (supports / contradicts / qualifies)
  - Confidence indicator

Status colors:
- Verified: `#34d399` (green)
- Disputed: `#f87171` (red)
- Unverified: `#fbbf24` (yellow)
- Opinion: `#94a3b8` (gray)

### 2. EvidenceBoard Component (`investigation/EvidenceBoard.svelte`)

Sources grouped by type with provenance labels and credibility indicators.

```svelte
<script lang="ts">
  import type { InvestigationSource, SourceType } from '../../types/investigation';

  interface Props {
    sources: InvestigationSource[];
  }

  let { sources }: Props = $props();

  // Group sources by type
  let groupedSources = $derived(() => {
    const groups: Record<string, InvestigationSource[]> = {};
    for (const source of sources) {
      const type = source.source_type;
      if (!groups[type]) groups[type] = [];
      groups[type].push(source);
    }
    return groups;
  });

  // Display order for source type groups
  const typeOrder: SourceType[] = [
    'government', 'academic', 'legal', 'primary_document',
    'data_repository', 'news', 'press_release', 'blog',
    'social_media', 'other',
  ];

  const typeLabels: Record<SourceType, string> = {
    government: 'Government',
    academic: 'Academic / Research',
    news: 'News',
    blog: 'Blog / Commentary',
    social_media: 'Social Media',
    press_release: 'Press Release',
    legal: 'Legal',
    data_repository: 'Data Repository',
    primary_document: 'Primary Document',
    other: 'Other',
  };
</script>
```

UI structure:
- **Source groups**: each group has a header (type label + count)
- **Source cards** within each group:
  - Favicon + title (clickable link)
  - URL (truncated)
  - Primary source badge (if `is_primary`)
  - Published date
  - Author (if available)
  - Credibility indicators as small tags (e.g., "HTTPS", "PDF", "Government domain")

Primary sources should have a visual distinction (left border accent, badge).

### 3. NarrativeMap Component (`investigation/NarrativeMap.svelte`)

Framing comparison showing how different sources present the same story.

```svelte
<script lang="ts">
  import type { NarrativeFrame } from '../../types/investigation';

  interface Props {
    narratives: NarrativeFrame[];
  }

  let { narratives }: Props = $props();
  let selectedFrame: string | null = $state(null);  // frame label
</script>
```

UI structure:
- **Frame cards** in a grid layout (2 columns on desktop, 1 on mobile):
  - Frame label as header
  - "Emphasizes" section: bulleted list of emphasis points
  - "Omits" section: bulleted list of omissions
  - Source count badge
  - Language patterns (if any) in a collapsible section
- **Clicking a frame** highlights which sources belong to it
- **Convergence/divergence section** at the bottom:
  - "All sources agree on:" list
  - "Sources differ on:" list

Each frame card should have a unique accent color (cycle through a palette).

### 4. TimelineView Component (`investigation/TimelineView.svelte`)

Chronological event timeline with conflict markers.

```svelte
<script lang="ts">
  import type { TimelineEvent, TimelineConflict } from '../../types/investigation';

  interface Props {
    events: TimelineEvent[];
    conflicts: TimelineConflict[];
  }

  let { events, conflicts }: Props = $props();
</script>
```

UI structure:
- **Vertical timeline** with a center line and events alternating left/right (or all left on mobile)
- **Event nodes** on the timeline:
  - Date label (formatted based on precision: full date, month+year, or year)
  - Description text
  - Source count badge
  - Confidence indicator (dot opacity or size)
  - Conflict warning icon if this event has conflicting dates
- **Conflict cards** (highlighted in red/orange):
  - Event description
  - Table of conflicting dates with source attribution
- **Date precision indicators**: approximate dates shown with dashed borders/lines

### 5. Integration with InvestigationWorkspace

Update `InvestigationWorkspace.svelte` to render the appropriate view based on `activeTab`:

```svelte
{#if result}
  <div class="inv-tabs">
    <button class:active={activeTab === 'summary'} onclick={() => activeTab = 'summary'}>Summary</button>
    <button class:active={activeTab === 'claims'} onclick={() => activeTab = 'claims'}>Claims ({result.claims.length})</button>
    <button class:active={activeTab === 'sources'} onclick={() => activeTab = 'sources'}>Sources ({result.sources.length})</button>
    <button class:active={activeTab === 'narratives'} onclick={() => activeTab = 'narratives'}>Narratives</button>
    <button class:active={activeTab === 'timeline'} onclick={() => activeTab = 'timeline'}>Timeline</button>
  </div>

  {#if activeTab === 'summary'}
    <div class="inv-summary">
      {@html renderMarkdown(result.summary)}
      {#if result.gaps.length > 0}
        <h4>Gaps & Open Questions</h4>
        <ul>{#each result.gaps as gap}<li>{gap}</li>{/each}</ul>
      {/if}
      {#if result.follow_up_questions.length > 0}
        <h4>Suggested Follow-ups</h4>
        <ul>{#each result.follow_up_questions as q}<li><button onclick={() => { query = q; }}>{q}</button></li>{/each}</ul>
      {/if}
    </div>
  {:else if activeTab === 'claims'}
    <ClaimsPanel claims={result.claims} />
  {:else if activeTab === 'sources'}
    <EvidenceBoard sources={result.sources} />
  {:else if activeTab === 'narratives'}
    <NarrativeMap narratives={result.narratives} />
  {:else if activeTab === 'timeline'}
    <TimelineView events={result.timeline} conflicts={[]} />
  {/if}
{/if}
```

## Acceptance Criteria
- [ ] `ClaimsPanel` renders claims with status badges, confidence bars, and expandable evidence chains
- [ ] `EvidenceBoard` groups sources by type with primary source visual distinction
- [ ] `NarrativeMap` shows frames with emphasis/omission lists and source groupings
- [ ] `TimelineView` renders vertical timeline with date precision and conflict markers
- [ ] Tab bar in InvestigationWorkspace switches between all 5 views
- [ ] All components are responsive (work on desktop and mobile)
- [ ] Follow existing design system (CSS variables, glass borders, accent colors)
- [ ] Follow-up questions are clickable and populate the query input
- [ ] Gaps section displayed in summary view
- [ ] Components handle empty data gracefully (no crashes on empty arrays)

## Reference
See `docs/0014-investigation-engine-cognee.md` section 5 for the user-facing design.
See `crates/desktop/ui/src/lib/components/ResearchWorkspace.svelte` for CSS patterns.
See `crates/desktop/ui/src/lib/components/EvidencePanel.svelte` and `EvidenceTimeline.svelte` for existing evidence display patterns.
