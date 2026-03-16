## Status: NEEDS_CHANGES

### Acceptance Criteria

- [x] 1. `POST /api/v1/research` endpoint exists in Python engine — met
- [x] 2. Research pipeline decomposes query into 2-4 checkable claims — met
- [x] 3. Evidence is gathered in parallel for each claim (FOR and AGAINST) — met
- [x] 4. Cross-reference with existing workspace claims works when `existing_claims` is provided — met
- [x] 5. Each claim gets a verdict: confirmed, refuted, contested, unverifiable, or pending — met
- [x] 6. Results are structured (claims, evidence, sources, connections) -- not just text — met
- [x] 7. SSE events stream progress to the frontend — met
- [x] 8. Frontend `ResearchWorkspaceView` renders claims with verdict badges and evidence — met
- [x] 9. Workspace knowledge graph is updated with research results — met
- [x] 10. Working model updates with confidence, stability, and gaps — met
- [ ] 11. Build passes, docker-compose services work — NOT met: TypeScript errors in new component
- [x] 12. Total pipeline completes within 3 minutes for typical queries — met (parallel asyncio)

### Issues Found

#### 1. Connection type mismatch between backend and frontend (CRITICAL)

**Problem:** The backend sends connections with fields `{from_id, to_id, type, reason}` but the frontend's `Connection` type expects `{id, fromClaimId, toClaimId, type, strength}`. This causes runtime type mismatches when storing connections.

**Location:** 
- Backend: `engine/src/orchestrator/research.py` (cross_reference function)
- Frontend: `crates/desktop/ui/src/lib/api/research.ts` (lines 196, 206)

**Fix:** Add a conversion function in `research.ts` to map the backend response to the frontend Connection type:

```typescript
function _convertConnections(connections: Array<{
  from_id: string;
  to_id: string;
  type: string;
  reason?: string;
}>): Connection[] {
  return connections.map((c, i) => ({
    id: `conn_${i}`,
    fromClaimId: c.from_id,
    toClaimId: c.to_id,
    type: c.type as ConnectionType,
    strength: 0.7, // Default strength since backend doesn't provide
  }));
}
```

Then update lines 196 and 206 to use this converter.

#### 2. Unused imports in ResearchWorkspaceView.svelte (MINOR)

**Problem:** `ResearchSource` and `ResearchEvidence` are imported but never used.

**Location:** `crates/desktop/ui/src/lib/components/workspace/ResearchWorkspaceView.svelte`, line 3

**Fix:** Remove the unused imports:
```typescript
import { streamResearch, type ClaimVerdict } from '../../api/research';
```

#### 3. Unused state variables in ResearchWorkspaceView.svelte (MINOR)

**Problem:** `researchMode` and `handleResearchModeChange` are declared but never used. These appear to be leftover code from another implementation.

**Location:** `crates/desktop/ui/src/lib/components/workspace/ResearchWorkspaceView.svelte`, lines 177, 185-187

**Fix:** Remove lines 177-187:
```typescript
// Remove these lines:
let researchMode: ResearchMode = $state(
  (localStorage.getItem('veracity:research-mode') as ResearchMode) || 'research'
);

function handleResearchModeChange(mode: ResearchMode) {
  researchMode = mode;
}
```

And also remove the import of `ResearchMode` if it was added for this.

### Build Check

- Frontend: FAIL (TypeScript errors in new component - unused imports/variables)
- Engine: PASS (Python compiles)
- API: PASS (Rust compiles)

### Summary

The implementation is functionally complete and meets all acceptance criteria except for minor TypeScript issues in the new component. The critical Connection type mismatch issue must be fixed before the feature can work correctly at runtime.
