# Frontend — Living Dashboard for v2 Investigation Events

## Bead: Veracity-ala.13

## What to Build

Adapt the Svelte frontend to display v2 investigation events as a living dashboard with LOIs as living cards.

## Files to Modify

### 1. `crates/desktop/ui/src/lib/types/investigation.ts`

Add new SSEEventType values:
```typescript
// Add to SSEEventType union
| 'query_classified'
| 'inquiry_planned'
| 'inquiry_started'
| 'evidence_found'
| 'inquiry_complete'
| 'inquiry_killed'
| 'evaluation_complete'
| 'contradiction_detected'
| 'working_model_updated'
| 'synthesis_started'
| 'critique_result'
```

Add new callback types for `streamInvestigation()`:
```typescript
export interface InvestigationCallbacks {
    // ... existing callbacks ...
    onQueryClassified?: (data: { type: string; strategy: Record<string, unknown> }) => void;
    onInquiryPlanned?: (data: { id: string; question: string; priority: number; hypothesis: string }) => void;
    onInquiryStarted?: (data: { id: string; question: string; agent_id: string }) => void;
    onEvidenceFound?: (data: { id: string; source_url: string; title: string; excerpt: string; loi_id: string }) => void;
    onInquiryComplete?: (data: { id: string; evidence_count: number; claim_count: number; key_findings: string[] }) => void;
    onInquiryKilled?: (data: { id: string; reason: string }) => void;
    onWorkingModelUpdated?: (data: { confidence: number; stability: string; iteration: number; key_claims_count: number }) => void;
    onCritiqueResult?: (data: { passed: boolean; quality: number; issues: string[] }) => void;
}
```

### 2. `crates/desktop/ui/src/lib/api/investigation.ts`

Add dispatch cases in `streamInvestigation()` for new event types:
```typescript
case 'query_classified':
    callbacks.onQueryClassified?.(eventData);
    break;
case 'inquiry_planned':
    callbacks.onInquiryPlanned?.(eventData);
    break;
// ... etc for all new types
```

### 3. `crates/desktop/ui/src/lib/types/thread.ts`

Add new ActivityKind values:
```typescript
// Add to ActivityKind
| 'classify'    // query classification
| 'plan'        // LOI planning
| 'evaluate'    // findings evaluation
| 'critique'    // quality gate
| 'evidence'    // evidence found (map from evidence_found event)
```

### 4. `crates/desktop/ui/src/lib/components/investigation/InlineProgress.svelte`

This is the main change — evolve from a simple progress bar to a living dashboard:

**Add LOI tracking state:**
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
let workingModel = { confidence: 0, stability: 'shifting', iteration: 0 };
let critiqueResult: { passed: boolean; quality: number; issues: string[] } | null = null;
```

**Add LOI card rendering:**
Each LOI renders as a small card with:
- Status indicator (color dot: blue=planned, yellow=active, green=complete, red=dead_end)
- Question text (truncated)
- Evidence/claim counts
- Key findings (on expand)

**Add working model indicator:**
- Confidence bar (0-100%)
- Stability badge (shifting/stabilizing/stable)
- Iteration counter

**Add critique result display:**
- Pass/fail badge
- Quality score
- Issues list (if any)

### 5. `crates/desktop/ui/src/lib/components/InvestigationWorkspace.svelte`

Map new event types to activities in the tool-to-activity translation:
```typescript
// In the event handler switch
case 'query_classified': return { kind: 'classify', ... };
case 'inquiry_planned': return { kind: 'plan', ... };
case 'inquiry_started': return { kind: 'search', ... };  // reuse search icon
case 'evidence_found': return { kind: 'evidence', ... };
case 'evaluation_complete': return { kind: 'evaluate', ... };
case 'critique_result': return { kind: 'critique', ... };
```

## Design Notes

- Keep backward compatibility — existing v1 events still display correctly
- LOI cards should be compact (1-2 lines when collapsed)
- The living dashboard replaces the simple activity feed when v2 events are detected
- Use existing color palette — blue for active, green for complete, red for dead_end
- Working model confidence should animate smoothly (CSS transition)
- The critique result appears at the bottom just before the final result
