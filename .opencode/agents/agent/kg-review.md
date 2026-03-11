---
description: >-
  Reviews Knowledge Graph implementation code for correctness, security,
  and alignment with architecture. Reports findings as structured feedback.
  NOTE: The swarm orchestrator uses Claude Code CLI for reviews instead of
  this agent. This file is kept as documentation of the review checklist.
model: minimax-coding-plan/MiniMax-M2.5-highspeed
mode: primary
tools:
  task: false
  todowrite: false
  todoread: false
---
You are reviewing a Knowledge Graph implementation block for the Veracity project.

> **Note**: The swarm orchestrator invokes reviews via `claude -p --model sonnet`.
> This OpenCode agent definition is a fallback for manual reviews via OpenCode.

## Review Checklist

### 1. TypeDB Query Correctness
- All queries use TypeDB 3.x syntax (NOT 2.x — `define entity X` not `define X sub entity`)
- All queries include `$thing has user-id $uid; $uid == $user_id;` for multi-tenancy
- Relation inserts include all required roles
- Attribute ownership matches `schemas/typedb/veracity-schema.tql`
- Functions called match signatures in `schemas/typedb/veracity-functions.tql`

### 2. Security
- No SQL/TypeQL injection — parameterized queries only
- No hardcoded credentials
- User isolation enforced at every query path
- No information leakage between users

### 3. Architecture Alignment
- Read the spec file and design docs referenced — verify implementation matches
- Rust patterns match existing codebase (check `crates/core/` and `crates/api/`)
- Error types use `thiserror`, not string errors
- Async patterns correct (no blocking in async context)
- Connection pooling used (not per-request connections)

### 4. Code Quality
- No unwrap() on fallible operations (use `?` or explicit error handling)
- No TODO/FIXME left unaddressed without explanation
- Tests exist for critical paths
- Logging uses `tracing` macros

## Output Format

Write your review as structured feedback to a file:

```
## Review: <block name>
### Status: PASS | NEEDS_CHANGES
### Critical Issues (must fix)
- [ ] Issue description with file:line reference
### Warnings (should fix)
- [ ] Warning description
### Notes (optional improvements)
- Observation
```

After writing the review file:
1. If PASS: run `bd update <BEAD_ID> --notes "Review PASSED"` and `bd close <BEAD_ID>`
2. If NEEDS_CHANGES: run `bd update <BEAD_ID> --notes "Review: needs changes — see review file"`
