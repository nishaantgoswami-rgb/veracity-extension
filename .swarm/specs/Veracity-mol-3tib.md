# Frontend — v2 TypeScript types + API event dispatch

## Bead: Veracity-mol-3tib

## What to Build

Add v2 event types and dispatch handlers to the frontend TypeScript layer.

## 1. `crates/desktop/ui/src/lib/types/investigation.ts`

Add to `SSEEventType` (string literal union or enum):
```typescript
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

Add callback types (add to existing callbacks interface or create new):
```typescript
onQueryClassified?: (data: { type: string; strategy: Record<string, unknown> }) => void;
onInquiryPlanned?: (data: { id: string; question: string; priority: number; hypothesis: string }) => void;
onInquiryStarted?: (data: { id: string; question: string; agent_id: string }) => void;
onEvidenceFound?: (data: { id: string; source_url: string; title: string; excerpt: string; loi_id: string }) => void;
onInquiryComplete?: (data: { id: string; evidence_count: number; claim_count: number; key_findings: string[] }) => void;
onWorkingModelUpdated?: (data: { confidence: number; stability: string; iteration: number; key_claims_count: number }) => void;
onCritiqueResult?: (data: { passed: boolean; quality: number; issues: string[] }) => void;
```

## 2. `crates/desktop/ui/src/lib/api/investigation.ts`

Add switch cases in `streamInvestigation()` event dispatch:
```typescript
case 'query_classified':
    callbacks.onQueryClassified?.(eventData);
    break;
case 'inquiry_planned':
    callbacks.onInquiryPlanned?.(eventData);
    break;
case 'inquiry_started':
    callbacks.onInquiryStarted?.(eventData);
    break;
case 'evidence_found':
    callbacks.onEvidenceFound?.(eventData);
    break;
case 'inquiry_complete':
    callbacks.onInquiryComplete?.(eventData);
    break;
case 'working_model_updated':
    callbacks.onWorkingModelUpdated?.(eventData);
    break;
case 'critique_result':
    callbacks.onCritiqueResult?.(eventData);
    break;
```

## 3. `crates/desktop/ui/src/lib/types/thread.ts`

Add to `ActivityKind`:
```typescript
| 'classify'
| 'plan'
| 'evaluate'
| 'critique'
| 'evidence'
```

## Keep all existing types and handlers — only ADD new ones.
