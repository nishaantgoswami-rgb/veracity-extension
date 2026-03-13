## QA Status: NEEDS_CHANGES

### Spec Compliance

- All acceptance criteria checked: **YES** (compare.rs) / **PARTIAL** (defluff.rs has a defect)

#### compare.rs — Block 2 primary objective (11/11 criteria)

| Criterion | Status |
|-----------|--------|
| `build_answer()` no longer returns `None` unconditionally | PASS |
| Calls `super::llm::call_llm` with temperature=0.4, max_tokens=16384 | PASS |
| `COMPARE_SYSTEM_PROMPT` defined as `const &str` | PASS |
| `super::llm::build_search_context` called with max_results=10 | PASS |
| Output starts with `"## Narrative Comparison: "` | PASS |
| Output contains `"### Sources Analyzed:\n"` | PASS |
| Four section headers match spec exactly | PASS — `## Common Ground`, `## Narrative Frames`, `## What's Missing`, `## Key Language Differences` |
| No `_` prefixes on live parameters | PASS |
| No `unwrap()`/`expect()` | PASS |
| `None` propagated via `?` on LLM call failure | PASS |
| Function signature unchanged from stub | PASS |

compare.rs is a verbatim match to the spec. All 11 criteria pass.

#### defluff.rs — out of scope but present in diff

The block-2 spec states: _"This is a **single-file change** — only `compare.rs` is modified"_ and _"What Does NOT Change: Any other file in the workspace."_

`defluff.rs` was modified anyway (commit `1b27cdc`). The block-1 implementation is otherwise correct, but contains one functional defect.

**DEFECT — Raw string literal produces literal backslashes in the LLM system prompt**

The `SYSTEM_PROMPT` constant uses a raw string literal (`r#"..."#`):
```rust
const SYSTEM_PROMPT: &str = r#"You are a fact-checking analyst for Veracity, a source-analysis platform. \
Your task is to perform atomic claim extraction on a set of search results \
...
```

In a raw string literal, `\` has no special meaning — it is a literal backslash character. Eight lines within the raw string end with ` \` before the newline (verified by inspection of lines 22, 23, 26, 31, 45, 55, 73, 74). The string sent to the LLM API therefore contains stray backslash-newline sequences, e.g.:

```
...source-analysis platform. \
Your task is to perform atomic claim extraction...
```

instead of the intended:

```
...source-analysis platform. Your task is to perform atomic claim extraction...
```

The block-1 spec specifies the prompt using a regular escaped string (`"\"..."`) where `\` at end-of-line is a line-continuation escape that removes both the backslash and the newline, joining the lines with only the preceding space. The implementation diverges from this spec in a way that corrupts the prompt.

**Required fix:** Convert `r#"..."#` to a regular `"\"..."` string on lines 22–90 of `defluff.rs`. Each prose line that ends with ` \<newline>` becomes a line-continuation (the words on the next line attach directly with no inserted backslash or newline). Blank lines in the intended output must be expressed as `\n\` line-continuation sequences. Alternatively, remove all trailing `\` and let each prose sentence end with a natural `\n` — the LLM handles paragraph breaks gracefully either way.

### Build Verification

- `cargo check -p veracity-service`: **PASS** — zero warnings
- `cargo check -p veracity-api`: **PASS** — 3 pre-existing warnings, unrelated to this change
- `cargo test -p veracity-service`: **PASS** — 8/8 tests pass

### Code Quality

**compare.rs** — clean. Implementation matches Section 6 of the spec verbatim.
- Module doc comment updated (stub text removed)
- `COMPARE_SYSTEM_PROMPT` const correctly defined before `build_answer`
- `build_search_context(10)` → `call_llm(0.4, 16384)` → format with header + source list
- `.await?` correctly propagates `None` fallback to caller

**defluff.rs** — one defect (see above). No `unwrap()`/`expect()`. Imports clean. Error propagation correct.

### Verdict

NEEDS_CHANGES — one defect must be fixed before merge:

1. `crates/service/src/research/defluff.rs` lines 22–90: the `SYSTEM_PROMPT` constant uses `r#"..."#` (raw string) instead of a regular escaped string `"\"..."`. All `\` at end-of-line in the raw string are literal backslashes, not line-continuation escapes. This sends a corrupt system prompt to the LLM. Change the string delimiter to a regular `"\"..."` string, matching the block-1 spec exactly.

compare.rs (the primary objective of this bead) is correct and complete. Once the defluff.rs string literal type is corrected, the branch is ready to merge.
