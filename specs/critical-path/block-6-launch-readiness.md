# Block 6: Launch-readiness validation and release gates

## Overview

Convert the critical path from an implementation plan into a launch decision. This block defines the end-to-end checks, artifacts, and quality gates required before Veracity can claim V1 completeness for the product spine.

## References

- `docs/ProductMVPScope.md`
- `docs/ProductUserJourney.md`
- `specs/critical-path/README.md`
- `docs/review/`

## Files to Create

- `docs/review/critical-path-launch-review.md` — consolidated launch checklist and evidence log.
- any targeted QA artifacts needed for desktop/web parity checks.

## Implementation Details

### 1. Required flow validation

Validate these flows end-to-end on desktop and web where applicable:

1. open app into Workbench,
2. perform exploratory research,
3. promote to workspace,
4. add evidence/artifacts,
5. enable monitoring,
6. receive update,
7. re-enter workspace with preserved context,
8. export or otherwise hand off durable results.

### 2. Release gates

The release gate should include:

- product walkthrough evidence,
- parity verification,
- quality gate results,
- unresolved blocker list,
- signoff on the critical path.

## Acceptance Criteria

- [ ] A launch review document exists with evidence for each critical-path flow.
- [ ] Desktop/web parity status is explicit for each launch-critical workflow.
- [ ] Remaining blockers are filed as beads before signoff.
- [ ] Quality gates for the touched surfaces are defined and run.
- [ ] Launch can be evaluated from artifacts in the repo, not tribal memory.

## Dependencies

- Depends on: Blocks 1, 2, 3, 4, and 5
- Blocks: none
