## QA Status: NEEDS_CHANGES

### Bead: Veracity-1au — Refactor research.rs into module for parallel mode development

---

### Pre-Check Findings

The spec file now exists (added in commit `87b4243` — "Add research mode differentiation specs
and swarm config"). However, the implementation itself has not been written. The branch
`research/Veracity-1au` contains zero commits beyond `main`.

---

### Spec Compliance

- Spec file present: **YES** — `specs/research-modes/block-0-module-refactor.md`
- Implementation present: **NO** — branch has no commits beyond main

**Acceptance criteria status:**

| Criterion | Status |
|---|---|
| `cargo check -p veracity-service` passes | PASS (existing code, not this bead's work) |
| `cargo check -p veracity-api` passes | PASS (existing code, not this bead's work) |
| `crates/service/src/research.rs` deleted | **FAIL** — still exists (584 lines) |
| All 7 files exist in `crates/service/src/research/` | **FAIL** — directory does not exist |
| `defluff::build_answer()` returns `None` | **FAIL** — not implemented |
| `compare::build_answer()` returns `None` | **FAIL** — not implemented |
| `primary::build_answer()` returns `None` | **FAIL** — not implemented |
| No `unwrap()`/`expect()` in production paths | N/A |

Expected files that are missing:
- `crates/service/src/research/mod.rs`
- `crates/service/src/research/llm.rs`
- `crates/service/src/research/deep.rs`
- `crates/service/src/research/primary.rs`
- `crates/service/src/research/corpus.rs`
- `crates/service/src/research/defluff.rs`
- `crates/service/src/research/compare.rs`

---

### Build Verification

- `cargo check -p veracity-service`: **PASS** (unchanged existing code)
- `cargo check -p veracity-api`: **PASS** with 3 pre-existing dead code warnings (unrelated)

---

### Code Quality

Not applicable — no code was written.

---

### Verdict

**NEEDS_CHANGES** — Implementation is entirely absent.

**Required before re-review:**

1. Create `crates/service/src/research/` directory with all 7 files per spec
2. Delete `crates/service/src/research.rs` flat file
3. `cargo check -p veracity-service` must pass after refactor
4. `cargo check -p veracity-api` must pass after refactor
5. Commit changes to the `research/Veracity-1au` branch
