# RCA: Swarm Engine Crash — 2026-03-26

## Summary

Two bugs caused the swarm engine to crash during Phase 1 execution on the Veracity project. Both are engine-level issues, not project-specific.

---

## Bug 1: Arithmetic syntax error from multiline `swarm_count_open_beads` output

### Severity: P0 — crashes the engine

### Symptom
```
/home/nishantg/Projects/MCPL/Veracity/swarm-engine/engine.sh: line 2561: 0
0: arithmetic syntax error in expression (error token is "0")
```

### Root Cause

`engine.sh` line 2553 calls `swarm_count_open_beads` (sourced from `hooks/count_open_beads.sh`) and assigns the output to a variable:

```bash
remaining=$(swarm_count_open_beads)
```

Line 2561 then uses this in arithmetic:

```bash
local actionable=$((remaining - parked_count))
```

The hook outputs **two lines** (`"0\n0"`) when the molecule root doesn't resolve to a valid epic. This happens because:

1. The Python `except` clause at the bottom catches any error and does `print(0)`
2. The shell-level fallback `|| echo "0"` ALSO fires

**Reproduction:**
```bash
# With a nonexistent or malformed mol root:
MOL_ROOT=NONEXISTENT bash -c '
bd list --all --json --flat 2>/dev/null | python3 -c "
import json, subprocess, sys
try:
    data = json.load(sys.stdin)
    mol_root = \"NONEXISTENT\"
    # ... (hook body) ...
    mol_show = subprocess.run([\"bd\", \"show\", mol_root, \"--json\"], capture_output=True, text=True, timeout=5)
    mol_data = json.loads(mol_show.stdout)  # <-- json.loads fails on bd error output
    # ... never reaches print ...
except:
    print(0)  # <-- line 1: Python except fires
" 2>/dev/null || echo "0"  # <-- line 2: || fallback also fires (Python exits 0, but stdout was already printed before the pipe breaks? Actually no -- the fallback fires because Python is in a pipeline and the exit code of the pipeline is 0 but the || is on the whole pipeline)
'
```

**Actual output:** `0\n0` (two lines)

When this gets assigned to `remaining`, bash arithmetic `$((0\n0 - 0))` fails.

### Trigger Conditions

This crash occurs when:
- `MOL_ROOT` points to something that isn't a molecule (e.g., an epic ID passed directly, or a feature)
- `bd show $MOL_ROOT --json` returns an error or unexpected format
- The Python script catches the error and prints 0, then the `|| echo "0"` also prints 0

In our case, the first launch used `SWARM_MOL_ROOT=Veracity-8zj3` which was a `feature` type (not yet converted to `epic`), had no dependencies with `issue_type=epic`, and no children.

### Fix (for Yojak engine team)

**Option A (recommended):** Sanitize the output in `engine.sh` before arithmetic:

```bash
# engine.sh line 2553
remaining=$(swarm_count_open_beads)
remaining=${remaining##*$'\n'}  # take only the last line
remaining=${remaining//[^0-9]/}  # strip non-digits
remaining=${remaining:-0}        # default to 0 if empty
```

**Option B:** Fix the hook template to not double-print:

```bash
# In count_open_beads.sh — change the pipeline ending from:
" 2>/dev/null || echo "0"

# To:
" 2>&1 | tail -1
```

The `|| echo "0"` is redundant because the Python `except` already prints 0. But the defensive fix should be in the engine (Option A) since hooks are user-written.

### Evidence Files

- Engine source: `swarm-engine/engine.sh:2553-2561`
- Hook: `projects/veracity/hooks/count_open_beads.sh`

---

## Bug 2: Duplicate escalation completion causes "unknown action" crash

### Severity: P1 — abandons successfully-merged bead, triggers premature shutdown

### Symptom

```
[22:04:30] Agent done: Veracity-8zj3.1 (phase=escalation, exit=0, elapsed=1m35s)
[22:04:30]   Escalation: exit=0 with 2 source file(s) changed — treating as FIX
[22:04:30]   Escalation: FIX applied — queuing for merge
[22:04:30]   Queued Veracity-8zj3.1 for sequential merge (position: 1)
[22:04:30] Merge queue: processing Veracity-8zj3.1 (1 in queue)
[22:04:30]   Merging swarm/Veracity-8zj3.1 → main
[22:04:30]   Merge successful
...
[22:05:06] Agent done: Veracity-8zj3.1 (phase=escalation, exit=0, elapsed=2m11s)
[22:05:06] ERROR:   Escalation: unknown action 'UNKNOWN' — abandoning
```

The same bead's escalation completion is detected **twice** — first at 22:04:30 (correct, merged successfully), then again at 22:05:06 (incorrect, can't find review file because worktree was cleaned up after merge).

### Root Cause

In `check_completions()` (engine.sh line 1928), the function iterates over `RUNNING_PIDS` and checks `kill -0 $pid`. When the escalation agent finishes:

1. **First detection (22:04:30):** The PID is detected as finished. The escalation phase handler at line 2278-2332 runs. It finds the review file, detects the FIX action, enqueues for merge, and merge succeeds. However, looking at the escalation case handler — it does NOT `unset RUNNING_PIDS[$bead_id]` like the implement handler does (line 1963). The implement handler explicitly frees the PID slot:

```bash
# implement handler (correct):
unset "RUNNING_PIDS[$bead_id]"
unset "RUNNING_PHASES[$bead_id]"
unset "RUNNING_START_TIMES[$bead_id]"
```

But the escalation handler at line 2278+ **does not unset these tracking vars before processing**. The `_enqueue_merge` → `_process_merge_queue` path eventually cleans up, but if the next poll cycle fires before cleanup completes, the stale PID entry is still in `RUNNING_PIDS`.

2. **Second detection (22:05:06):** The next poll cycle finds the same bead ID still in `RUNNING_PIDS`. The PID is no longer running (already reaped). `kill -0` fails, so it falls through to completion handling. But the worktree has been cleaned up by the merge, so the review file at `${worktree_path}/${SWARM_REVIEW_DIR}/${bead_id}-escalation.md` doesn't exist. `esc_action` defaults to `"UNKNOWN"`. The diff check at line 2289-2298 also fails because the worktree doesn't exist. Result: `"UNKNOWN"` action → `log_err` → bead abandoned → engine shutdown.

### Fix (for Yojak engine team)

Add early PID slot cleanup to the escalation handler, matching the implement handler pattern:

```bash
# engine.sh, inside the escalation case block (around line 2275), add:
escalation)
    # Free PID slot first (same as implement handler)
    unset "RUNNING_PIDS[$bead_id]"
    unset "RUNNING_PHASES[$bead_id]"
    unset "RUNNING_START_TIMES[$bead_id]"

    local esc_file="${worktree_path}/${SWARM_REVIEW_DIR}/${bead_id}-escalation.md"
    ...
```

This prevents double-detection because the bead ID is removed from the tracking map before any merge/cleanup happens.

### Evidence Files

- Engine source: `swarm-engine/engine.sh:1928-1975` (check_completions loop)
- Engine source: `swarm-engine/engine.sh:2278-2332` (escalation handler — missing unset)
- Engine source: `swarm-engine/engine.sh:1960-1965` (implement handler — has unset, correct)
- Crash log evidence captured from terminal (original log was overwritten by relaunch)

---

## Bug 3 (Minor): Spec validation blocks beads that CREATE new files

### Severity: P2 — workaround exists (create empty placeholder files)

### Symptom
```
[22:04:36]   BLOCKED: Veracity-8zj3.4 spec validation failed: referenced files not found: engine/src/models/focus.py
```

### Root Cause

Strict spec validation (`engine.sh:484-508`) checks that backtick-wrapped file paths in specs exist on disk. Migration files are exempted (line 499: `[[ "$fpath" == */migrations/* ]] && continue`), but other files being **created** by the bead (model files, API files, type files) are not exempted.

A bead that creates `engine/src/models/focus.py` naturally references it in the spec with backticks, but the file doesn't exist yet because the bead hasn't run yet.

### Workaround

Create empty placeholder files (`touch engine/src/models/focus.py`) before running the swarm. This is what we did.

### Fix (for Yojak engine team)

Add a `## Creates` or `## New Files` section to the spec format. Files listed there are skipped during existence validation. Or: if `## Target File` says "Create" (as in `Create \`path/to/file.py\``), exempt that path from existence checks.

### Evidence Files

- Engine source: `swarm-engine/engine.sh:482-508` (file existence check)
- Spec: `.swarm/specs/Veracity-8zj3.4.md` (references file it creates)

---

## Timeline

| Time | Event |
|------|-------|
| 21:52:48 | First launch: `SWARM_MOL_ROOT=Veracity-8zj3` (type=feature, not molecule) |
| 21:52:50 | Engine starts, finds 0 ready beads via filter_beads (feature has no epic children) |
| 21:52:51 | **BUG 1 fires**: `remaining` = `"0\n0"`, arithmetic error, engine exits |
| 21:54:03 | Second launch: `SWARM_MOL_ROOT=Veracity-cb70` (proper molecule) |
| 21:57:02 | 8zj3.1 implement spawned |
| 22:01:49 | 8zj3.1 QA: PASS with note (QA writes "PASS" but escalation triggered anyway?) |
| 22:02:55 | 8zj3.1 escalation spawned (Opus) |
| 22:04:30 | Escalation completes, FIX detected, merged to main |
| 22:04:34 | 8zj3.2 + 8zj3.3 spawned (unlocked by merge) |
| 22:04:36 | **BUG 3**: 8zj3.4 blocked by spec validation (file doesn't exist yet) |
| 22:05:06 | **BUG 2 fires**: Duplicate escalation completion for 8zj3.1, UNKNOWN action, engine abandons |
| 22:05:07 | Engine shuts down, kills in-flight agents |

---

## Post-Fix Bugs (discovered during Phases 2-4 after Yojak engine update)

### Bug 4: `esc_diff_count` multiline output — same class as Bug 1

**Severity:** P0 — crashes the engine

**When:** Phase 2, after Yojak deployed fix for Bug 1

**Symptom:**
```
engine.sh: line 2310: [[: 0
0: arithmetic syntax error in expression (error token is "0")
```

**Root cause:** Bug 1 fix sanitized `remaining` at line 2553, but the same multiline-output-from-pipeline pattern exists at line 2307-2308:

```bash
esc_diff_count=$(cd "$worktree_path" && git diff "$MAIN_BRANCH"..HEAD --name-only 2>/dev/null | \
  grep -cvE '\.swarm/|reviews/|\.beads/' || echo "0")
```

When the worktree was already cleaned up (by merge), the `git diff` fails, `grep -c` outputs nothing, `|| echo "0"` fires — but the pipeline can produce `"0\n0"` under race conditions.

**Fix applied locally:**
```bash
esc_diff_count=${esc_diff_count##*$'\n'}
esc_diff_count=${esc_diff_count//[^0-9]/}
esc_diff_count=${esc_diff_count:-0}
```

**Recommendation:** Apply the same sanitization pattern globally to ALL variables assigned from command substitution that are later used in `$((...))` or `[[ ... -gt ... ]]`. A helper function would prevent recurrence:

```bash
_safe_int() { local v="${1##*$'\n'}"; v="${v//[^0-9]/}"; echo "${v:-0}"; }
# Usage: remaining=$(_safe_int "$(swarm_count_open_beads)")
```

---

### Bug 5: `supervisor.sh` variable name mismatch — `SPAWN_COUNT` vs `BEAD_SPAWN_COUNT`

**Severity:** P1 — crashes the engine on any supervisor diagnosis

**When:** Phase 2 run, supervisor.sh line 40

**Symptom:**
```
supervisor.sh: line 40: Veracity-8zj3: value too great for base (error token is "8zj3")
```

**Root cause:** `supervisor.sh` line 40-41 references:
```bash
local spawn_count="${SPAWN_COUNT[$bead_id]:-0}"
local inner_cycle="${INNER_CYCLE[$bead_id]:-0}"
```

But `engine.sh` declares:
```bash
declare -A BEAD_SPAWN_COUNT=()      # line 132
declare -A INNER_CYCLE_COUNT=()     # line 116
```

Variable names don't match. When bash can't find `SPAWN_COUNT` as an associative array, it tries to parse `$bead_id` as arithmetic, and `Veracity-8zj3` causes a base-conversion error (the `-` is interpreted as subtraction, `8zj3` as octal).

**Fix applied locally:**
```bash
local spawn_count="${BEAD_SPAWN_COUNT[$bead_id]:-0}"
local inner_cycle="${INNER_CYCLE_COUNT[$bead_id]:-0}"
```

**Status:** This was fixed in the Yojak engine update, but Bug 6 below shows the fix was incomplete.

---

### Bug 6: `supervisor.sh` bead IDs with dots cause arithmetic errors

**Severity:** P1 — crashes the engine when supervisor diagnoses dotted bead IDs

**When:** Phase 4 run, supervisor.sh line 40

**Symptom:**
```
supervisor.sh: line 40: Veracity-due1.5: arithmetic syntax error: invalid arithmetic operator (error token is ".5")
```

**Root cause:** Even after the variable name fix (Bug 5), bead IDs containing dots (e.g., `Veracity-due1.5`) cause arithmetic parse errors. The issue is that `${BEAD_SPAWN_COUNT[$bead_id]:-0}` with `bead_id=Veracity-due1.5` — bash interprets the `.5` inside `[...]` as a floating point fragment in arithmetic context.

The root problem: bash associative array subscripts in `${array[$key]}` are evaluated in arithmetic context when `set -u` is active and the key contains characters bash interprets as operators (`.`, `-`, `+`).

**Fix:** Quote the subscript to prevent arithmetic evaluation:

```bash
local spawn_count="${BEAD_SPAWN_COUNT["$bead_id"]:-0}"
local inner_cycle="${INNER_CYCLE_COUNT["$bead_id"]:-0}"
```

Or use a lookup function that handles the quoting:

```bash
_get_count() { local -n arr=$1; printf '%s' "${arr["$2"]:-0}"; }
local spawn_count=$(_get_count BEAD_SPAWN_COUNT "$bead_id")
```

---

### Bug 7: `hwmon.sh` uses `load` as awk variable — gawk reserved word collision

**Severity:** P2 — crashes engine on startup if gawk is the system awk

**When:** Phase 4 startup, hwmon.sh line 79

**Symptom:**
```
awk: fatal: cannot use gawk builtin `load' as variable name
```

**Root cause:** `hwmon.sh` line 79:
```bash
awk -v load="$load1" -v nproc="$HWMON_NPROC" 'BEGIN{printf "%d", (load/nproc)*100}'
```

`load` is a builtin function in gawk 5.x+ (`@load` extension loading). When used as `-v load=...`, gawk rejects it.

**Fix applied locally:**
```bash
awk -v loadavg="$load1" -v nproc="$HWMON_NPROC" 'BEGIN{printf "%d", (loadavg/nproc)*100}'
```

---

## Updated Timeline

| Time | Event |
|------|-------|
| 21:52 | **BUG 1**: multiline count output → arithmetic error |
| 22:05 | **BUG 2**: duplicate escalation completion → UNKNOWN action |
| 22:04 | **BUG 3**: spec validation blocks new-file beads |
| 23:34 | Yojak engine update deployed (fixes Bug 1 + Bug 2) |
| 23:55 | **BUG 4**: same multiline pattern in `esc_diff_count` (not covered by Bug 1 fix) |
| 23:55 | **BUG 5**: supervisor.sh variable name mismatch (fixed in update but...) |
| 04:04 | **BUG 7**: hwmon.sh gawk `load` reserved word |
| 04:37 | **BUG 6**: supervisor.sh dotted bead IDs cause arithmetic errors |

## Summary of All Bugs

| Bug | Severity | Fixed by Yojak? | Fixed locally? | Root pattern |
|-----|----------|-----------------|----------------|--------------|
| 1 | P0 | Yes | N/A | Multiline cmd substitution in arithmetic |
| 2 | P1 | Yes | N/A | Missing PID cleanup in escalation handler |
| 3 | P2 | Partial (`## New Files` section) | Workaround (placeholders) | Spec validation vs new files |
| 4 | P0 | **No** | Yes | Same as Bug 1, different location |
| 5 | P1 | Yes | N/A | Variable name mismatch |
| 6 | P1 | **No** | No (manual workaround) | Dotted bead IDs in bash arithmetic |
| 7 | P2 | **No** | Yes | gawk reserved word collision |

**Recommendation:** Bugs 4, 6, 7 need Yojak fixes. Bug 4 is the most critical — the `_safe_int()` helper pattern should be applied globally.
