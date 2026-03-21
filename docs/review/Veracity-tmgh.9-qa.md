# QA: Veracity-tmgh.9

### Status: PASS

## Summary

Frontend API client for inquiries + inquiry.py refactor. All checks passed.

## Changes Reviewed

- `crates/desktop/ui/src/lib/api/inquiry.ts` — 3 new CRUD functions (fetchInquiryHistory, fetchInquiry, deleteInquiryRemote)
- `engine/src/orchestrator/inquiry.py` — reformatting for line-length compliance + extracted system prompt constant + `search_results` SSE event payload refactor

## Checks

| Check | Result |
|-------|--------|
| Multi-tenancy (user_id in all repo calls) | PASS — user_id passed to all update_status/save_message calls |
| SQL injection (no f-string SQL) | PASS — no SQL in changed files |
| Repo None-guard (graceful degradation) | PASS — all repo usages wrapped in `if repo:` |
| Auth headers (TS API client) | PASS — Bearer token included; encodeURIComponent on IDs |
| Python ruff lint | PASS — no errors |
| Python syntax parse | PASS — no errors |
| cargo check (veracity-core) | PASS — compiles clean |
| cargo check (full) | N/A — pre-existing env issue (NSFProjects path + icu_properties cache); unrelated to this bead |
| svelte-check | PASS — no errors |

## Notes

Rust build failures are pre-existing environment issues:
1. Desktop build script references stale `/NSFProjects/` path (env config, not code)
2. `icu_properties-2.1.2` errors in cargo registry cache (external dep, not project code)

Neither is introduced by this bead.
