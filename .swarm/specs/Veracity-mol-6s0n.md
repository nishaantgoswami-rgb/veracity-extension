# Frontend — InlineProgress LOI cards + working model display

## Bead: Veracity-mol-6s0n

## What to Build

Extend `InlineProgress.svelte` to show lines of inquiry as living cards and display working model state.

## Changes to `crates/desktop/ui/src/lib/components/investigation/InlineProgress.svelte`

### 1. Add LOI state tracking

```typescript
interface LiveLOI {
    id: string;
    question: string;
    status: 'planned' | 'active' | 'complete' | 'dead_end';
    priority: number;
    evidenceCount: number;
    claimCount: number;
    keyFindings: string[];
}

let lois: LiveLOI[] = [];
let workingModel = { confidence: 0, stability: 'shifting', iteration: 0, keyClaimsCount: 0 };
let critiqueResult: { passed: boolean; quality: number; issues: string[] } | null = null;
let queryType = '';
```

### 2. Add event handlers (call these from parent via props or events)

```typescript
function handleInquiryPlanned(data: { id: string; question: string; priority: number }) {
    lois = [...lois, { id: data.id, question: data.question, status: 'planned',
        priority: data.priority, evidenceCount: 0, claimCount: 0, keyFindings: [] }];
}

function handleInquiryStarted(data: { id: string }) {
    lois = lois.map(l => l.id === data.id ? { ...l, status: 'active' } : l);
}

function handleInquiryComplete(data: { id: string; evidence_count: number; claim_count: number; key_findings: string[] }) {
    lois = lois.map(l => l.id === data.id ? { ...l, status: 'complete',
        evidenceCount: data.evidence_count, claimCount: data.claim_count,
        keyFindings: data.key_findings } : l);
}

function handleWorkingModelUpdated(data: typeof workingModel) {
    workingModel = data;
}

function handleCritiqueResult(data: typeof critiqueResult) {
    critiqueResult = data;
}
```

### 3. Add LOI cards section to template

After the existing activity feed section, add:

```svelte
{#if lois.length > 0}
    <div class="loi-section">
        <div class="loi-header">Lines of Inquiry</div>
        <div class="loi-cards">
            {#each lois as loi}
                <div class="loi-card" class:active={loi.status === 'active'}
                     class:complete={loi.status === 'complete'}
                     class:dead-end={loi.status === 'dead_end'}>
                    <span class="loi-dot"
                        style="background: {loi.status === 'planned' ? '#60a5fa' :
                            loi.status === 'active' ? '#fbbf24' :
                            loi.status === 'complete' ? '#34d399' : '#f87171'}">
                    </span>
                    <span class="loi-question">{loi.question}</span>
                    {#if loi.status === 'complete'}
                        <span class="loi-stats">{loi.evidenceCount}e {loi.claimCount}c</span>
                    {/if}
                </div>
            {/each}
        </div>
    </div>
{/if}

{#if workingModel.confidence > 0}
    <div class="working-model">
        <div class="confidence-bar">
            <div class="confidence-fill"
                 style="width: {workingModel.confidence * 100}%"></div>
        </div>
        <span class="stability-badge">{workingModel.stability}</span>
        <span class="iteration">cycle {workingModel.iteration}</span>
    </div>
{/if}

{#if critiqueResult}
    <div class="critique" class:passed={critiqueResult.passed} class:failed={!critiqueResult.passed}>
        {critiqueResult.passed ? 'Quality check passed' : 'Quality issues found'}
        ({Math.round(critiqueResult.quality * 100)}%)
    </div>
{/if}
```

### 4. Add styles

```css
.loi-section { margin-top: 8px; }
.loi-header { font-size: 11px; color: #888; margin-bottom: 4px; }
.loi-cards { display: flex; flex-direction: column; gap: 3px; }
.loi-card { display: flex; align-items: center; gap: 6px; font-size: 12px; padding: 3px 6px; border-radius: 4px; background: rgba(255,255,255,0.03); }
.loi-card.active { background: rgba(251,191,36,0.08); }
.loi-card.complete { opacity: 0.7; }
.loi-card.dead-end { opacity: 0.4; text-decoration: line-through; }
.loi-dot { width: 6px; height: 6px; border-radius: 50%; flex-shrink: 0; }
.loi-question { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; flex: 1; }
.loi-stats { font-size: 10px; color: #888; flex-shrink: 0; }
.working-model { display: flex; align-items: center; gap: 8px; margin-top: 6px; font-size: 11px; }
.confidence-bar { flex: 1; height: 4px; background: rgba(255,255,255,0.1); border-radius: 2px; overflow: hidden; }
.confidence-fill { height: 100%; background: #60a5fa; transition: width 0.5s ease; }
.stability-badge { color: #888; }
.iteration { color: #666; }
.critique { font-size: 11px; padding: 4px 8px; border-radius: 4px; margin-top: 6px; }
.critique.passed { background: rgba(52,211,153,0.1); color: #34d399; }
.critique.failed { background: rgba(248,113,113,0.1); color: #f87171; }
```

## Also update `crates/desktop/ui/src/lib/components/InvestigationWorkspace.svelte`

Map new event types to activities:
```typescript
case 'query_classified': return { kind: 'classify' as ActivityKind, ... };
case 'inquiry_planned': return { kind: 'plan' as ActivityKind, ... };
case 'evidence_found': return { kind: 'evidence' as ActivityKind, ... };
case 'critique_result': return { kind: 'critique' as ActivityKind, ... };
```
