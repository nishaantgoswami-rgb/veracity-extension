#!/usr/bin/env bash
# ============================================================
# Swarm Orchestration Engine
# ============================================================
#
# Generic, reusable orchestration engine for LLM agent swarms.
# Implements a two-stage pipeline:
#
#   Stage 1 (Inner Loop): N independent lanes, each cycling
#           implement → review → re-implement ... (up to K cycles)
#           Uses a fast/cheap model via Pi CLI.
#
#   Stage 2 (QA Gate): M agents doing single-pass final QA
#           Uses a strong model via Claude Code CLI.
#           Receives beads that PASS inner review or STALL.
#
# This file is SOURCE'd by a thin wrapper. It expects:
#   - A project config file already sourced (defines SWARM_* vars and hook functions)
#   - PROJECT_DIR set to the git repository root
#
# See config.sh.example for the contract.
# ============================================================

# ── Validate config contract ──
_swarm_validate_config() {
  local missing=()
  for var in SWARM_PROJECT_NAME SWARM_BRANCH_PREFIX SWARM_REVIEW_DIR SWARM_PROMPT_DIR; do
    [[ -z "${!var:-}" ]] && missing+=("$var")
  done

  for fn in swarm_get_spec_file swarm_filter_beads swarm_count_open_beads; do
    declare -f "$fn" >/dev/null 2>&1 || missing+=("function $fn")
  done

  if [[ ${#missing[@]} -gt 0 ]]; then
    echo "FATAL: Missing required config: ${missing[*]}" >&2
    echo "Source a project config file before loading engine.sh" >&2
    exit 1
  fi
}

# ── Defaults (project config can override before sourcing engine) ──
SWARM_MAX_LANES="${SWARM_MAX_LANES:-10}"
SWARM_MAX_QA_AGENTS="${SWARM_MAX_QA_AGENTS:-3}"
SWARM_MAX_INNER_CYCLES="${SWARM_MAX_INNER_CYCLES:-5}"
SWARM_POLL_INTERVAL="${SWARM_POLL_INTERVAL:-30}"
SWARM_MAX_RETRIES="${SWARM_MAX_RETRIES:-3}"
SWARM_MAX_QA_RETRIES="${SWARM_MAX_QA_RETRIES:-1}"
SWARM_BACKOFF_INITIAL="${SWARM_BACKOFF_INITIAL:-30}"
SWARM_BACKOFF_MAX="${SWARM_BACKOFF_MAX:-600}"
SWARM_PROBE_INTERVAL="${SWARM_PROBE_INTERVAL:-900}"  # 15 min between probes
SWARM_SPEC_VALIDATION="${SWARM_SPEC_VALIDATION:-warn}"  # "strict" | "warn" | "off"
SWARM_MAX_BEAD_SPAWNS="${SWARM_MAX_BEAD_SPAWNS:-12}"  # Park bead after this many total spawns
SWARM_AGENT_TIMEOUT="${SWARM_AGENT_TIMEOUT:-600}"      # Kill agent after N seconds with 0-byte log (10 min)
SWARM_AGENT_LIVENESS_GRACE="${SWARM_AGENT_LIVENESS_GRACE:-120}" # Grace period before liveness checks kick in (2 min)

SWARM_IMPLEMENT_PROVIDER="${SWARM_IMPLEMENT_PROVIDER:-minimax}"
SWARM_IMPLEMENT_MODEL="${SWARM_IMPLEMENT_MODEL:-MiniMax-M2.5-highspeed}"
SWARM_REVIEW_PROVIDER="${SWARM_REVIEW_PROVIDER:-minimax}"
SWARM_REVIEW_MODEL="${SWARM_REVIEW_MODEL:-MiniMax-M2.5-highspeed}"
SWARM_QA_MODEL="${SWARM_QA_MODEL:-sonnet}"

SWARM_MERGE_MSG="${SWARM_MERGE_MSG:-Merge: %BRANCH% — %PROJECT% block}"

DRY_RUN="${DRY_RUN:-false}"
RUN_ONCE="${RUN_ONCE:-false}"
MAIN_BRANCH="${MAIN_BRANCH:-main}"

# Directories (derived from PROJECT_DIR)
LOG_DIR="${PROJECT_DIR}/.swarm/logs"
WORKTREE_BASE="${PROJECT_DIR}/.swarm/worktrees"
REVIEW_DIR="${PROJECT_DIR}/${SWARM_REVIEW_DIR}"
PROMPT_DIR="${PROJECT_DIR}/${SWARM_PROMPT_DIR}"
FILE_LOCKS_PATH="${PROJECT_DIR}/.swarm/file-locks.json"
MERGE_QUEUE_PATH="${PROJECT_DIR}/.swarm/merge-queue.json"

# ── State ──
declare -A RUNNING_PIDS=()
declare -A RUNNING_PHASES=()        # "implement" | "review" | "qa"
declare -A RUNNING_BRANCHES=()
declare -A RUNNING_START_TIMES=()
declare -A INNER_CYCLE_COUNT=()     # bead_id → current inner cycle
declare -A OUTCOME_LOG=()
declare -a QA_QUEUE=()              # "bead_id|spec_file|worktree_path|reason" entries
ORCHESTRATOR_START=0
declare -A RETRY_COUNT=()
declare -A QA_ATTEMPT_COUNT=()      # bead_id → QA attempt count (prevents infinite QA loops)
BACKOFF_UNTIL=0
BACKOFF_SECONDS=30
CONSECUTIVE_RATE_LIMITS=0
LAST_PROBE_TIME=0
RATE_LIMITED_SINCE=0                # epoch when rate limit first detected
PROVIDER_STATE="HEALTHY"                # HEALTHY | DEGRADED | LIMITED
DEGRADED_MAX_LANES=2                    # Reduced concurrency in DEGRADED state
ROLLING_RESULTS=()                      # Last N agent results for health scoring
ROLLING_WINDOW=10                       # How many results to track

declare -A BEAD_SPAWN_COUNT=()          # bead_id → total spawns across all phases
declare -A PARKED_BEADS=()              # bead_id → reason (excluded from ready beads)
declare -A MERGED_BEADS=()              # bead_id → 1 (tracks beads already merged, prevents re-processing)
MERGE_IN_PROGRESS=false                 # Guard against re-entrant merge queue processing

# ── Diagnostic metrics (rolling window, logged every 5 min) ──
METRICS_INTERVAL=300                    # 5 minutes
METRICS_LAST_LOG=0                      # epoch of last metrics log
METRICS_SPAWNS=0                        # total spawns since last log
METRICS_SUCCESSES=0                     # successful results since last log
METRICS_WASTE=0                         # rate-limited + empty since last log
METRICS_BEADS_COMPLETED=0               # beads closed this run
METRICS_BEADS_PARKED=0                  # beads parked this run
declare -a METRICS_IMPL_TIMES=()        # elapsed seconds for successful implements

# ── Logging ──
log()     { echo "[$(date '+%H:%M:%S')] $*" >&2; }
log_err() { echo "[$(date '+%H:%M:%S')] ERROR: $*" >&2; }

# Record a spawn result for metrics tracking.
_record_spawn() {
  local verdict="$1" elapsed="${2:-0}"
  METRICS_SPAWNS=$((METRICS_SPAWNS + 1))
  case "$verdict" in
    SUCCESS)
      METRICS_SUCCESSES=$((METRICS_SUCCESSES + 1))
      if [[ $elapsed -gt 0 ]]; then
        METRICS_IMPL_TIMES+=("$elapsed")
      fi
      ;;
    RATE_LIMITED|EMPTY_OUTPUT) METRICS_WASTE=$((METRICS_WASTE + 1)) ;;
  esac
}

# Log rolling metrics if METRICS_INTERVAL has elapsed.
_maybe_log_metrics() {
  local now
  now=$(date +%s)
  if [[ $((now - METRICS_LAST_LOG)) -lt $METRICS_INTERVAL ]]; then
    return
  fi
  METRICS_LAST_LOG=$now

  # Compute avg implement time
  local avg_impl="n/a"
  set +u
  if [[ ${#METRICS_IMPL_TIMES[@]} -gt 0 ]]; then
    local sum=0
    for t in "${METRICS_IMPL_TIMES[@]}"; do
      sum=$((sum + t))
    done
    local avg_secs=$((sum / ${#METRICS_IMPL_TIMES[@]}))
    avg_impl="$(_fmt_elapsed $avg_secs)"
  fi
  set -u

  local pct="0"
  if [[ $METRICS_SPAWNS -gt 0 ]]; then
    pct=$(( METRICS_SUCCESSES * 100 / METRICS_SPAWNS ))
  fi

  log "METRICS: spawns=$METRICS_SPAWNS success=$METRICS_SUCCESSES (${pct}%) waste=$METRICS_WASTE completed=$METRICS_BEADS_COMPLETED parked=$METRICS_BEADS_PARKED avg_impl=$avg_impl provider=$PROVIDER_STATE"

  # Reset rolling counters
  METRICS_SPAWNS=0
  METRICS_SUCCESSES=0
  METRICS_WASTE=0
  METRICS_IMPL_TIMES=()
}

# ── Rate limit detection & probing ──
is_rate_limited() {
  local log_file="$1"
  [[ -f "$log_file" ]] || return 1
  # Match various rate limit indicators:
  # - "rate_limit" (generic)
  # - "usage.limit.exceeded" / "usage limit exceeded" (MiniMax 2056)
  # - "Traffic is currently high" (MiniMax 2062)
  # - HTTP 429 status
  # Also match Claude Code rate limit: "You've hit your limit"
  grep -qiE "rate_limit|usage.limit.exceeded|Traffic is currently high|\"429\"|\"2056\"|\"2062\"|You've hit your limit" "$log_file" 2>/dev/null
}

# Check if an agent produced meaningful output (not empty/error-only)
# Some agents (e.g. Pi in background mode) produce 0 bytes stdout but still
# modify files via tools. Check worktree for uncommitted changes as fallback.
_is_output_empty() {
  local log_file="$1" worktree_path="${2:-}"
  [[ ! -f "$log_file" ]] && { _is_worktree_clean "$worktree_path"; return; }
  local size
  size=$(stat -c '%s' "$log_file" 2>/dev/null || echo "0")
  if [[ "$size" -lt 50 ]]; then
    # Fallback: check if agent made worktree changes despite empty stdout
    _is_worktree_clean "$worktree_path"
    return
  fi
  return 1  # Not empty
}

# Returns 0 (true) if worktree has no uncommitted changes, 1 if it does
_is_worktree_clean() {
  local worktree_path="$1"
  [[ -z "$worktree_path" || ! -d "$worktree_path" ]] && return 0
  local changes
  changes=$(cd "$worktree_path" && git diff --stat 2>/dev/null | wc -l || echo "0")
  [[ "$changes" -eq 0 ]]
}

# Check if an agent process is actually alive (has working child processes).
# The tracked PID is a bash subshell; the real work is done by `pi` or `claude`
# child processes. If the subshell is alive but has no children, the CLI died
# silently (e.g., API timeout, crash).
# Returns 0 if agent appears alive, 1 if it looks dead.
_agent_is_alive() {
  local pid="$1" worktree_path="${2:-}"

  # If the PID itself is dead, definitely not alive
  kill -0 "$pid" 2>/dev/null || return 1

  # Check for child processes (pi, claude, node, etc.)
  local children
  children=$(ps --ppid "$pid" -o pid= 2>/dev/null | wc -l)
  if [[ "$children" -gt 0 ]]; then
    return 0  # Has children = alive
  fi

  # No children — check if worktree has been modified (agent may have
  # finished its work and the subshell is in cleanup)
  if [[ -n "$worktree_path" ]] && ! _is_worktree_clean "$worktree_path"; then
    return 0  # Worktree modified = did work
  fi

  # Subshell alive but no children and no worktree changes = likely dead
  return 1
}

# Classify the result of an agent run into a structured verdict.
# Usage: classify_agent_result <log_file> <exit_code> <phase> [<worktree_path>]
# Prints one of: SUCCESS | RATE_LIMITED | EMPTY_OUTPUT | TRANSIENT_FAILURE | HARD_FAILURE
# Check order matters: rate limit takes priority over exit code (MiniMax can exit 0 on rate limit)
classify_agent_result() {
  local log_file="$1" exit_code="$2" phase="$3" worktree_path="${4:-}"

  # 1. Rate limit check (highest priority — even exit=0 can be rate limited)
  if is_rate_limited "$log_file"; then
    echo "RATE_LIMITED"
    return
  fi

  # 2. Empty output check (exit=0 but no meaningful content AND no worktree changes)
  if [[ "$exit_code" -eq 0 ]] && _is_output_empty "$log_file" "$worktree_path"; then
    echo "EMPTY_OUTPUT"
    return
  fi

  # 3. Success (exit=0 with content OR worktree changes)
  if [[ "$exit_code" -eq 0 ]]; then
    echo "SUCCESS"
    return
  fi

  # 4. Signal kills (143=SIGTERM, 137=SIGKILL) — transient
  if [[ "$exit_code" -eq 143 || "$exit_code" -eq 137 ]]; then
    echo "TRANSIENT_FAILURE"
    return
  fi

  # 5. Non-zero exit — check if log has content (real failure vs crash)
  if _is_output_empty "$log_file" "$worktree_path"; then
    echo "TRANSIENT_FAILURE"
  else
    echo "HARD_FAILURE"
  fi
}

# Validate a bead's spec/description for required fields.
# Returns 0 if valid, 1 if invalid.
# In "strict" mode, invalid beads are blocked. In "warn" mode, just logs.
_validate_bead_spec() {
  local bead_id="$1"
  local warnings=()

  # Combine bead description with pre-written spec file (if exists)
  local desc
  desc=$(bd show "$bead_id" --json 2>/dev/null | \
    python3 -c "import json,sys; d=json.load(sys.stdin); print(d[0].get('description','') if d else '')" 2>/dev/null || echo "")

  local spec_path="${PROJECT_DIR}/.swarm/specs/${bead_id}.md"
  local combined="$desc"
  if [[ -f "$spec_path" ]]; then
    combined="${desc}"$'\n'"$(cat "$spec_path")"
  fi

  if [[ -z "$desc" ]] && [[ ! -f "$spec_path" ]]; then
    warnings+=("no description")
  fi

  # Check for target file references (common source extensions)
  if ! echo "$combined" | grep -qE '[A-Za-z0-9_./-]+\.(rs|yml|yaml|toml|ts|tsx|js|jsx|py|sh|json|sql|md|lock|cfg|conf|Dockerfile)' 2>/dev/null; then
    warnings+=("no target files mentioned")
  fi

  # Check for acceptance criteria markers
  if ! echo "$combined" | grep -qiE '(acceptance.criter|must|should|expect|verify|assert|when.*then)' 2>/dev/null; then
    warnings+=("no acceptance criteria detected")
  fi

  if [[ ${#warnings[@]} -eq 0 ]]; then
    return 0
  fi

  local warning_str
  warning_str=$(IFS=", "; echo "${warnings[*]}")

  case "$SWARM_SPEC_VALIDATION" in
    strict)
      log "  BLOCKED: $bead_id spec validation failed: $warning_str"
      bd update "$bead_id" --status blocked --notes "SPEC_INVALID: $warning_str" 2>/dev/null || true
      return 1
      ;;
    warn)
      log "  WARN: $bead_id spec quality: $warning_str"
      return 0
      ;;
    *)
      return 0
      ;;
  esac
}

# Extract file paths from a bead's description by looking for common source
# file extensions. Returns one path per line.
_extract_target_files() {
  local bead_id="$1"
  local desc
  desc=$(bd show "$bead_id" --json 2>/dev/null | \
    python3 -c "import json,sys; d=json.load(sys.stdin); print(d[0].get('description','') if d else '')" 2>/dev/null || echo "")

  if [[ -z "$desc" ]]; then
    return
  fi

  echo "$desc" | grep -oE '[A-Za-z0-9_./-]+\.(rs|yml|yaml|toml|ts|tsx|js|jsx|py|sh|json|sql|md|lock|cfg|conf|Dockerfile)' | sort -u || true
}

# ── File Lock Table ──
# Tracks which files are "in flight" for each bead to prevent merge conflicts.

_init_file_locks() {
  if [[ ! -f "$FILE_LOCKS_PATH" ]]; then
    echo '{}' > "$FILE_LOCKS_PATH"
  fi
}

_lock_files() {
  local bead_id="$1"
  shift
  local files=("$@")

  if [[ ${#files[@]} -eq 0 ]]; then
    return
  fi

  _init_file_locks

  local files_json
  files_json=$(printf '%s\n' "${files[@]}" | python3 -c "import json,sys; print(json.dumps([l.strip() for l in sys.stdin if l.strip()]))")

  python3 -c "
import json, sys
lock_path = sys.argv[1]
bead_id = sys.argv[2]
new_files = json.loads(sys.argv[3])
with open(lock_path) as f:
    locks = json.load(f)
locks[bead_id] = new_files
with open(lock_path, 'w') as f:
    json.dump(locks, f, indent=2)
" "$FILE_LOCKS_PATH" "$bead_id" "$files_json"

  log "  Locked ${#files[@]} file(s) for $bead_id"
}

_unlock_files() {
  local bead_id="$1"

  [[ ! -f "$FILE_LOCKS_PATH" ]] && return

  python3 -c "
import json, sys
lock_path = sys.argv[1]
bead_id = sys.argv[2]
with open(lock_path) as f:
    locks = json.load(f)
if bead_id in locks:
    del locks[bead_id]
    with open(lock_path, 'w') as f:
        json.dump(locks, f, indent=2)
" "$FILE_LOCKS_PATH" "$bead_id"
}

# Check if any of the target files are locked by another bead.
# Returns 0 (true) if there IS a conflict, 1 (false) if clear.
_check_file_conflicts() {
  local bead_id="$1"
  shift
  local files=("$@")

  if [[ ${#files[@]} -eq 0 ]]; then
    return 1  # No files detected — no conflict
  fi

  [[ ! -f "$FILE_LOCKS_PATH" ]] && return 1

  local files_json
  files_json=$(printf '%s\n' "${files[@]}" | python3 -c "import json,sys; print(json.dumps([l.strip() for l in sys.stdin if l.strip()]))")

  local result
  result=$(python3 -c "
import json, sys
lock_path = sys.argv[1]
bead_id = sys.argv[2]
check_files = json.loads(sys.argv[3])
with open(lock_path) as f:
    locks = json.load(f)
conflicts = []
for other_id, locked_files in locks.items():
    if other_id == bead_id:
        continue
    overlap = set(check_files) & set(locked_files)
    if overlap:
        conflicts.append(f'{other_id}:{list(overlap)}')
if conflicts:
    print('CONFLICT ' + '; '.join(conflicts))
else:
    print('CLEAR')
" "$FILE_LOCKS_PATH" "$bead_id" "$files_json" 2>/dev/null || echo "CLEAR")

  if [[ "$result" == CONFLICT* ]]; then
    log "  File conflict for $bead_id — ${result#CONFLICT }"
    return 0  # conflict exists
  fi
  return 1  # no conflict
}

# ── Sequential Merge Queue ──
# Instead of merging immediately after QA pass, beads are queued and
# processed one at a time to avoid concurrent merge conflicts.

_init_merge_queue() {
  if [[ ! -f "$MERGE_QUEUE_PATH" ]]; then
    echo '[]' > "$MERGE_QUEUE_PATH"
  fi
}

_enqueue_merge() {
  local bead_id="$1" spec_file="$2" worktree_path="$3"

  _init_merge_queue

  python3 -c "
import json, sys
queue_path = sys.argv[1]
entry = {'bead_id': sys.argv[2], 'spec_file': sys.argv[3], 'worktree_path': sys.argv[4]}
with open(queue_path) as f:
    queue = json.load(f)
if not any(e['bead_id'] == entry['bead_id'] for e in queue):
    queue.append(entry)
with open(queue_path, 'w') as f:
    json.dump(queue, f, indent=2)
" "$MERGE_QUEUE_PATH" "$bead_id" "$spec_file" "$worktree_path"

  log "  Queued $bead_id for sequential merge (position: $(_merge_queue_length))"
}

_merge_queue_length() {
  [[ ! -f "$MERGE_QUEUE_PATH" ]] && { echo "0"; return; }
  python3 -c "
import json, sys
with open(sys.argv[1]) as f:
    print(len(json.load(f)))
" "$MERGE_QUEUE_PATH" 2>/dev/null || echo "0"
}

_pop_merge_queue() {
  [[ ! -f "$MERGE_QUEUE_PATH" ]] && return

  python3 -c "
import json, sys
queue_path = sys.argv[1]
with open(queue_path) as f:
    queue = json.load(f)
if not queue:
    sys.exit(0)
entry = queue.pop(0)
with open(queue_path, 'w') as f:
    json.dump(queue, f, indent=2)
print(f\"{entry['bead_id']}|{entry['spec_file']}|{entry['worktree_path']}\")
" "$MERGE_QUEUE_PATH" 2>/dev/null || true
}

_rebase_active_worktrees() {
  local merged_bead_id="$1"
  set +u
  local rebased=0 failed=0

  # Rebase worktrees for running agents
  for bid in "${!RUNNING_PIDS[@]}"; do
    local wt="${WORKTREE_BASE}/${bid}"
    [[ ! -d "$wt" ]] && continue
    if (cd "$wt" && git rebase "$MAIN_BRANCH" >/dev/null 2>&1); then
      rebased=$((rebased + 1))
    else
      (cd "$wt" && git rebase --abort >/dev/null 2>&1 || true)
      failed=$((failed + 1))
      log "  Warning: rebase failed for worktree $bid (will retry at next merge)"
    fi
  done

  # Rebase worktrees for beads in the QA queue
  for entry in "${QA_QUEUE[@]}"; do
    [[ -z "$entry" ]] && continue
    local qbid="${entry%%|*}"
    [[ -n "${RUNNING_PIDS[$qbid]+x}" ]] && continue
    local wt="${WORKTREE_BASE}/${qbid}"
    [[ ! -d "$wt" ]] && continue
    if (cd "$wt" && git rebase "$MAIN_BRANCH" >/dev/null 2>&1); then
      rebased=$((rebased + 1))
    else
      (cd "$wt" && git rebase --abort >/dev/null 2>&1 || true)
      failed=$((failed + 1))
    fi
  done

  # Rebase worktrees for beads still in the merge queue
  local mq_beads
  mq_beads=$(python3 -c "
import json, sys
try:
    with open(sys.argv[1]) as f:
        for e in json.load(f):
            print(e['bead_id'])
except: pass
" "$MERGE_QUEUE_PATH" 2>/dev/null || true)
  while IFS= read -r mqbid; do
    [[ -z "$mqbid" ]] && continue
    [[ -n "${RUNNING_PIDS[$mqbid]+x}" ]] && continue
    local wt="${WORKTREE_BASE}/${mqbid}"
    [[ ! -d "$wt" ]] && continue
    if (cd "$wt" && git rebase "$MAIN_BRANCH" >/dev/null 2>&1); then
      rebased=$((rebased + 1))
    else
      (cd "$wt" && git rebase --abort >/dev/null 2>&1 || true)
      failed=$((failed + 1))
    fi
  done <<< "$mq_beads"
  set -u

  if [[ $rebased -gt 0 || $failed -gt 0 ]]; then
    log "  Rebased $rebased worktree(s) onto $MAIN_BRANCH ($failed failed)"
  fi
}

# Process merge queue: pop one entry, merge, rebase active worktrees.
# Only processes ONE merge per call to keep the main loop responsive.
_process_merge_queue() {
  local queue_len
  queue_len=$(_merge_queue_length)
  [[ "$queue_len" == "0" ]] && return

  if $MERGE_IN_PROGRESS; then
    return  # guard against re-entrance
  fi
  MERGE_IN_PROGRESS=true

  local entry
  entry=$(_pop_merge_queue)
  if [[ -z "$entry" ]]; then
    MERGE_IN_PROGRESS=false
    return
  fi

  local bead_id="${entry%%|*}"
  local rest="${entry#*|}"
  local spec_file="${rest%%|*}"
  local worktree_path="${rest#*|}"

  log "Merge queue: processing $bead_id ($queue_len in queue)"

  if merge_branch "$bead_id"; then
    bd close "$bead_id" --reason "QA passed, merged to $MAIN_BRANCH" 2>/dev/null || true
    OUTCOME_LOG[$bead_id]="QA_PASSED"
    METRICS_BEADS_COMPLETED=$((METRICS_BEADS_COMPLETED + 1))
    _unlock_files "$bead_id"

    # Flush any pending QA queue entries for this bead
    set +u
    local new_qa_queue=()
    for qentry in "${QA_QUEUE[@]}"; do
      [[ -z "$qentry" ]] && continue
      local qbid="${qentry%%|*}"
      [[ "$qbid" != "$bead_id" ]] && new_qa_queue+=("$qentry")
    done
    QA_QUEUE=("${new_qa_queue[@]}")
    set -u

    # Track merged bead to prevent re-processing
    MERGED_BEADS[$bead_id]=1

    log "  Rebasing active worktrees after merge of $bead_id..."
    _rebase_active_worktrees "$bead_id"
  else
    log "  Merge failed for $bead_id — marking for re-implementation"
    _unlock_files "$bead_id"
    bd update "$bead_id" --status open --notes "MERGE_CONFLICT: re-queued for re-implementation" 2>/dev/null || true
    BEAD_SPAWN_COUNT[$bead_id]=0
    OUTCOME_LOG[$bead_id]="MERGE_CONFLICT_REIMPL"
  fi

  MERGE_IN_PROGRESS=false
}

# Increment spawn count for a bead and check circuit breaker.
# Returns 0 if OK to proceed, 1 if bead should be parked.
_check_circuit_breaker() {
  local bead_id="$1"

  # Already parked?
  [[ -n "${PARKED_BEADS[$bead_id]+x}" ]] && return 1

  # Don't count spawns for beads that were previously merged (zombie cycles)
  if [[ -n "${MERGED_BEADS[$bead_id]:-}" ]]; then
    log "  Skipping spawn count for zombie bead $bead_id (already merged)"
    return 0
  fi

  local count="${BEAD_SPAWN_COUNT[$bead_id]:-0}"
  count=$((count + 1))
  BEAD_SPAWN_COUNT[$bead_id]=$count

  if [[ $count -ge $SWARM_MAX_BEAD_SPAWNS ]]; then
    log "  CIRCUIT BREAKER: $bead_id exceeded $SWARM_MAX_BEAD_SPAWNS total spawns — parking"
    PARKED_BEADS[$bead_id]="exceeded_max_spawns"
    METRICS_BEADS_PARKED=$((METRICS_BEADS_PARKED + 1))
    bd update "$bead_id" --status blocked --notes "PARKED: exceeded $SWARM_MAX_BEAD_SPAWNS total spawns. Needs human intervention." 2>/dev/null || true
    OUTCOME_LOG[$bead_id]="PARKED (${count} spawns)"
    return 1
  fi

  return 0
}

# Check if a bead is parked.
_is_parked() {
  local bead_id="$1"
  [[ -n "${PARKED_BEADS[$bead_id]+x}" ]]
}

# Detect if the inner model (MiniMax) can't handle this bead.
# Checks after implement: wrong files modified, tiny output, duplicate diffs.
# Returns 0 if mismatch detected (should escalate), 1 if OK.
_check_capability_mismatch() {
  local bead_id="$1" worktree_path="$2"
  local cycle="${INNER_CYCLE_COUNT[$bead_id]:-1}"

  # Only check on early cycles (1-2) — later cycles are handled by stall detection
  [[ $cycle -gt 2 ]] && return 1

  # Signal 1: Tiny output — agent doesn't understand the task
  # Use --shortstat to count actual insertions, not stat output bytes
  local diff_lines
  diff_lines=$(cd "$worktree_path" && {
    committed=$(git diff --shortstat HEAD~1 2>/dev/null | grep -oP '\d+ insertion' | grep -oP '\d+' || echo "0")
    uncommitted=$(git diff --shortstat 2>/dev/null | grep -oP '\d+ insertion' | grep -oP '\d+' || echo "0")
    echo $(( ${committed:-0} + ${uncommitted:-0} ))
  })
  # If worktree has substantial existing changes vs master, the work may already be done
  local total_diff
  total_diff=$(cd "$worktree_path" && git diff "$MAIN_BRANCH" --shortstat 2>/dev/null | grep -oP '\d+ insertion' | grep -oP '\d+' || echo '0')
  if [[ ${total_diff:-0} -ge 20 ]]; then
    # Worktree has significant changes vs master — implementation likely already exists
    log "  Implementation appears complete (total diff vs master: ${total_diff} insertions)"
    return 1  # 1 = no mismatch, proceed normally
  fi

  if [[ ${diff_lines:-0} -lt 5 ]]; then
    log "  CAPABILITY MISMATCH: $bead_id produced <5 insertions at cycle $cycle (got ${diff_lines:-0})"
    return 0
  fi

  # Signal 2: Wrong files modified — spec targets file X, agent edited file Y
  local target_files
  target_files=$(_extract_target_files "$bead_id")
  if [[ -n "$target_files" ]]; then
    local changed_files
    changed_files=$(cd "$worktree_path" && {
      git diff --name-only HEAD~1 2>/dev/null
      git diff --name-only 2>/dev/null
    } | sort -u || true)
    if [[ -n "$changed_files" ]]; then
      # Check if ANY target file appears in the changed set
      local has_overlap=false
      while IFS= read -r tf; do
        [[ -z "$tf" ]] && continue
        if echo "$changed_files" | grep -qF "$tf"; then
          has_overlap=true
          break
        fi
      done <<< "$target_files"
      if ! $has_overlap; then
        log "  CAPABILITY MISMATCH: $bead_id modified wrong files at cycle $cycle"
        log "    Expected: $(echo "$target_files" | tr '\n' ' ')"
        log "    Got:      $(echo "$changed_files" | tr '\n' ' ')"
        return 0
      fi
    fi
  fi

  # Signal 3: Duplicate diffs (looping) — compare last two implement logs
  if [[ $cycle -ge 2 ]]; then
    local logs
    logs=$(ls -t "${LOG_DIR}/${bead_id}-implement-"*.log 2>/dev/null | head -2)
    local log_count
    log_count=$(echo "$logs" | wc -l)
    if [[ $log_count -ge 2 ]]; then
      local log1 log2
      log1=$(echo "$logs" | sed -n '1p')
      log2=$(echo "$logs" | sed -n '2p')
      # Compare just the diff portions (rough heuristic: md5 of last 500 lines)
      local hash1 hash2
      hash1=$(tail -500 "$log1" 2>/dev/null | md5sum | cut -d' ' -f1)
      hash2=$(tail -500 "$log2" 2>/dev/null | md5sum | cut -d' ' -f1)
      if [[ "$hash1" == "$hash2" ]]; then
        log "  CAPABILITY MISMATCH: $bead_id produced duplicate output at cycle $cycle (looping)"
        return 0
      fi
    fi
  fi

  return 1
}

_get_latest_log() {
  local bead_id="$1" phase="$2"
  ls -t "${LOG_DIR}/${bead_id}-${phase}-"*.log 2>/dev/null | head -1
}

# Probe the provider API with a minimal request to check if limits have reset.
# Returns 0 if API is available, 1 if still rate-limited.
# Projects can override `swarm_probe_api` in their config for custom providers.
_probe_provider() {
  local provider="$1" model="$2"

  # Allow project config to override
  if declare -f swarm_probe_api >/dev/null 2>&1; then
    swarm_probe_api "$provider" "$model"
    return $?
  fi

  # Built-in provider probes
  case "$provider" in
    minimax)
      local api_key="${MINIMAX_API_KEY:-}"
      [[ -z "$api_key" ]] && return 1
      # MiniMax returns HTTP 200 even for rate limits — must check JSON body
      local response
      response=$(curl -s --max-time 10 \
        -X POST "https://api.minimax.io/v1/text/chatcompletion_v2" \
        -H "Authorization: Bearer $api_key" \
        -H "Content-Type: application/json" \
        -d "{\"model\":\"$model\",\"messages\":[{\"role\":\"user\",\"content\":\"ping\"}],\"max_tokens\":1}" \
        2>/dev/null)
      # status_code 0 = success, 2056 = usage limit exceeded
      local status_code
      status_code=$(echo "$response" | python3 -c "import json,sys; print(json.load(sys.stdin).get('base_resp',{}).get('status_code',1))" 2>/dev/null || echo "1")
      [[ "$status_code" == "0" ]]
      ;;
    *)
      # Unknown provider — assume available (let the agent try)
      return 0
      ;;
  esac
}

_activate_backoff() {
  local now
  now=$(date +%s)
  CONSECUTIVE_RATE_LIMITS=$((CONSECUTIVE_RATE_LIMITS + 1))
  if [[ $RATE_LIMITED_SINCE -eq 0 ]]; then
    RATE_LIMITED_SINCE=$now
  fi
  # First hit: short backoff. After that: probe on fixed interval.
  if [[ $CONSECUTIVE_RATE_LIMITS -eq 1 ]]; then
    BACKOFF_SECONDS=$SWARM_BACKOFF_INITIAL
  else
    BACKOFF_SECONDS=$SWARM_PROBE_INTERVAL
  fi
  BACKOFF_UNTIL=$(( now + BACKOFF_SECONDS ))
  local limited_for=$(( now - RATE_LIMITED_SINCE ))
  log "  RATE LIMITED (hit #$CONSECUTIVE_RATE_LIMITS, limited for $(_fmt_elapsed $limited_for)) — next probe in ${BACKOFF_SECONDS}s"
}

_reset_backoff() {
  if [[ $CONSECUTIVE_RATE_LIMITS -gt 0 ]]; then
    local limited_for=$(( $(date +%s) - RATE_LIMITED_SINCE ))
    log "  Rate limit cleared after $(_fmt_elapsed $limited_for) — resuming all lanes"
  fi
  CONSECUTIVE_RATE_LIMITS=0
  BACKOFF_SECONDS=$SWARM_BACKOFF_INITIAL
  BACKOFF_UNTIL=0
  LAST_PROBE_TIME=0
  RATE_LIMITED_SINCE=0
  PROVIDER_STATE="HEALTHY"
  ROLLING_RESULTS=()
}

# Track an agent result in the rolling window for health scoring.
_track_result() {
  local verdict="$1"
  ROLLING_RESULTS+=("$verdict")
  # Keep only the last ROLLING_WINDOW entries
  while [[ ${#ROLLING_RESULTS[@]} -gt $ROLLING_WINDOW ]]; do
    ROLLING_RESULTS=("${ROLLING_RESULTS[@]:1}")
  done
  _update_provider_state
}

# Calculate success rate from rolling window.
_success_rate() {
  local total=${#ROLLING_RESULTS[@]}
  [[ $total -eq 0 ]] && { echo "100"; return; }
  local successes=0
  for r in "${ROLLING_RESULTS[@]}"; do
    [[ "$r" == "SUCCESS" ]] && successes=$((successes + 1))
  done
  echo $(( successes * 100 / total ))
}

# Update provider state based on rolling results.
_update_provider_state() {
  local rate
  rate=$(_success_rate)
  local prev_state="$PROVIDER_STATE"

  case "$PROVIDER_STATE" in
    HEALTHY)
      if [[ $rate -lt 50 ]]; then
        PROVIDER_STATE="DEGRADED"
        log "  Provider state: HEALTHY → DEGRADED (success rate: ${rate}%)"
      fi
      ;;
    DEGRADED)
      if [[ $rate -ge 80 ]]; then
        PROVIDER_STATE="HEALTHY"
        log "  Provider state: DEGRADED → HEALTHY (success rate: ${rate}%)"
      elif [[ $rate -lt 20 ]]; then
        PROVIDER_STATE="LIMITED"
        _activate_backoff
        log "  Provider state: DEGRADED → LIMITED (success rate: ${rate}%)"
      fi
      ;;
    LIMITED)
      # LIMITED state is exited via _reset_backoff (called when probe succeeds)
      ;;
  esac
}

# Get effective max lanes based on provider state.
_effective_max_lanes() {
  case "$PROVIDER_STATE" in
    HEALTHY)  echo "$SWARM_MAX_LANES" ;;
    DEGRADED) echo "$DEGRADED_MAX_LANES" ;;
    LIMITED)  echo "0" ;;
  esac
}

_is_backed_off() {
  [[ $(date +%s) -lt $BACKOFF_UNTIL ]]
}

# Actively probe the API during backoff. Called from the main loop.
# Returns 0 if API is available (backoff should end), 1 if still limited.
_try_probe() {
  local now
  now=$(date +%s)

  # Don't probe more often than SWARM_PROBE_INTERVAL
  local since_last_probe=$(( now - LAST_PROBE_TIME ))
  if [[ $since_last_probe -lt $SWARM_PROBE_INTERVAL ]]; then
    return 1
  fi

  LAST_PROBE_TIME=$now
  local limited_for=$(( now - RATE_LIMITED_SINCE ))
  log "Probing ${SWARM_IMPLEMENT_PROVIDER} API... (limited for $(_fmt_elapsed $limited_for))"

  if _probe_provider "$SWARM_IMPLEMENT_PROVIDER" "$SWARM_IMPLEMENT_MODEL"; then
    _reset_backoff
    return 0
  else
    log "  Still rate-limited — next probe in ${SWARM_PROBE_INTERVAL}s"
    BACKOFF_UNTIL=$(( now + SWARM_PROBE_INTERVAL ))
    return 1
  fi
}

# ── Cleanup on exit ──
SWARM_SHUTTING_DOWN=0

_swarm_cleanup() {
  # Prevent re-entry and signal the main loop to stop
  [[ "$SWARM_SHUTTING_DOWN" -eq 1 ]] && return
  SWARM_SHUTTING_DOWN=1

  log "Shutting down — killing remaining agents..."
  set +u
  for bead_id in "${!RUNNING_PIDS[@]}"; do
    local pid="${RUNNING_PIDS[$bead_id]}"
    if kill -0 "$pid" 2>/dev/null; then
      kill "$pid" 2>/dev/null || true
      bd update "$bead_id" --notes "Agent interrupted by orchestrator shutdown" 2>/dev/null || true
    fi
    _unlock_files "$bead_id"
  done
  set -u
  wait 2>/dev/null || true
  log "Shutdown complete."
}

# ── Format elapsed time ──
_fmt_elapsed() {
  local secs="$1"
  if [[ $secs -ge 60 ]]; then
    echo "$((secs / 60))m$((secs % 60))s"
  else
    echo "${secs}s"
  fi
}

# ── Render a prompt template ──
# Reads a .md.tmpl file and substitutes %VAR% placeholders.
# Usage: render_prompt template_file VAR1=val1 VAR2=val2 ...
render_prompt() {
  local template_file="$1"; shift
  local content
  content=$(<"$template_file")

  # Built-in substitutions
  content="${content//'%PROJECT_NAME%'/$SWARM_PROJECT_NAME}"
  content="${content//'%MAIN_BRANCH%'/$MAIN_BRANCH}"

  # Caller-provided substitutions
  local pair key val
  for pair in "$@"; do
    key="${pair%%=*}"
    val="${pair#*=}"
    content="${content//%${key}%/$val}"
  done

  echo "$content"
}

# ── Worktree management ──
# Check if a worktree is in a healthy state (no unmerged files, not in detached HEAD).
# Returns 0 if healthy, 1 if unhealthy.
_worktree_is_healthy() {
  local wt_path="$1"
  [[ -d "$wt_path" ]] || return 1

  # Check for unmerged files (conflicts from rebase/merge)
  local unmerged
  unmerged=$(cd "$wt_path" && git diff --name-only --diff-filter=U 2>/dev/null)
  if [[ -n "$unmerged" ]]; then
    # If all conflicts are in .beads/backup, just remove them from the index
    local non_beads_conflicts
    non_beads_conflicts=$(echo "$unmerged" | grep -v '^\.beads/backup' || true)
    if [[ -z "$non_beads_conflicts" ]]; then
      log "  Worktree $wt_path has conflicts only in .beads/backup — dropping"
      (cd "$wt_path" && git rm -r --cached --quiet .beads/backup 2>/dev/null || true)
      (cd "$wt_path" && git add -A 2>/dev/null && git commit --no-edit -m 'chore: drop .beads/backup from worktree' 2>/dev/null || true)
    else
      log "  Worktree $wt_path has unmerged files — auto-resolving"
      (cd "$wt_path" && git checkout --theirs $unmerged 2>/dev/null && git add $unmerged && git commit --no-edit -m 'chore: auto-resolve rebase conflicts' 2>/dev/null) || return 1
    fi
  fi

  # Check for detached HEAD
  local branch
  branch=$(cd "$wt_path" && git symbolic-ref --short HEAD 2>/dev/null)
  if [[ -z "$branch" ]]; then
    log "  Worktree $wt_path has detached HEAD"
    return 1
  fi

  return 0
}

_worktree_exclude_beads_backup() {
  local wt_path="$1"
  local exclude_file="$wt_path/.git/info/exclude"
  mkdir -p "$(dirname "$exclude_file")" 2>/dev/null || true
  if ! grep -qF '.beads/backup' "$exclude_file" 2>/dev/null; then
    echo '.beads/backup/' >> "$exclude_file"
  fi
  # Remove any tracked .beads/backup files from worktree index
  (cd "$wt_path" && git rm -r --cached --quiet .beads/backup 2>/dev/null || true)
}

create_worktree() {
  local bead_id="$1"
  local branch_name="${SWARM_BRANCH_PREFIX}/${bead_id}"
  local worktree_path="${WORKTREE_BASE}/${bead_id}"

  if [[ -d "$worktree_path" ]]; then
    log "  Worktree exists, rebasing onto $MAIN_BRANCH"
    if ! (cd "$worktree_path" && git rebase "$MAIN_BRANCH" >/dev/null 2>&1); then
      log "  Rebase failed — trying merge to preserve commits"
      (cd "$worktree_path" && git rebase --abort >/dev/null 2>&1 || true)
      if (cd "$worktree_path" && git merge "$MAIN_BRANCH" --no-edit >/dev/null 2>&1); then
        log "  Merge successful — commits preserved"
      else
        log "  Rebase and merge failed — cherry-picking implementation commits onto updated master"
        (cd "$worktree_path" && git merge --abort >/dev/null 2>&1 || true)
        # Cherry-pick strategy: save current commits, save original main, reset, then cherry-pick back
        local saved_head
        saved_head=$(cd "$worktree_path" && git rev-parse HEAD 2>/dev/null || echo "")
        local original_main_head
        original_main_head=$(cd "$worktree_path" && git rev-parse "$MAIN_BRANCH" 2>/dev/null || echo "")
        (cd "$worktree_path" && git stash 2>/dev/null || true)
        (cd "$worktree_path" && git reset --hard "$MAIN_BRANCH" >/dev/null 2>&1)
        if [[ -n "$saved_head" && -n "$original_main_head" ]]; then
          (cd "$worktree_path" && git cherry-pick "$original_main_head..$saved_head" --no-commit 2>/dev/null || true)
          # If cherry-pick has conflicts, accept theirs
          (cd "$worktree_path" && git checkout --theirs . 2>/dev/null || true)
          (cd "$worktree_path" && git add -A 2>/dev/null || true)
          (cd "$worktree_path" && git stash pop 2>/dev/null || true)
        else
          log "  Worktree corrupted — recreating from scratch"
          cd "$PROJECT_DIR"
          git worktree remove "$worktree_path" --force 2>/dev/null || true
          git branch -D "$branch_name" 2>/dev/null || true
          git branch "$branch_name" "$MAIN_BRANCH" 2>/dev/null || true
          git worktree add "$worktree_path" "$branch_name" >/dev/null 2>&1
        fi
      fi
    fi

    # Verify worktree health after rebase/merge/reset
    if ! _worktree_is_healthy "$worktree_path"; then
      log "  Worktree unhealthy after rebase — recreating from scratch"
      cd "$PROJECT_DIR"
      git worktree remove "$worktree_path" --force 2>/dev/null || true
      git branch -D "$branch_name" 2>/dev/null || true
      git branch "$branch_name" "$MAIN_BRANCH" 2>/dev/null || true
      git worktree add "$worktree_path" "$branch_name" >/dev/null 2>&1
    fi

    _worktree_exclude_beads_backup "$worktree_path"
    echo "$worktree_path"
    return 0
  fi

  cd "$PROJECT_DIR"
  git branch "$branch_name" "$MAIN_BRANCH" 2>/dev/null || true
  git worktree add "$worktree_path" "$branch_name" >/dev/null 2>&1
  _worktree_exclude_beads_backup "$worktree_path"
  echo "$worktree_path"
}

remove_worktree() {
  local bead_id="$1"
  local worktree_path="${WORKTREE_BASE}/${bead_id}"
  local branch_name="${SWARM_BRANCH_PREFIX}/${bead_id}"

  cd "$PROJECT_DIR"
  git worktree remove "$worktree_path" --force 2>/dev/null || true
  git branch -d "$branch_name" 2>/dev/null || true
}

# ── Inner cycle tracking ──
count_inner_cycles() {
  local bead_id="$1"
  ls "${LOG_DIR}/${bead_id}-review-"*.log 2>/dev/null | wc -l
}

should_continue_inner() {
  local bead_id="$1"
  local cycles
  cycles=$(count_inner_cycles "$bead_id")
  if [[ "$cycles" -ge "$SWARM_MAX_INNER_CYCLES" ]]; then
    log "  STALLED: $bead_id after $cycles inner cycles — escalating to QA"
    return 1
  fi
  return 0
}

# ── Agent invocation ──

# Pi CLI for fast model (implement + inner review)
# Sets _LAST_PID (do NOT call via command substitution — breaks wait)
invoke_pi_agent() {
  local worktree_path="$1" prompt="$2" log_file="$3"
  local provider="$4" model="$5"

  (cd "$worktree_path" && echo "$prompt" | pi -p \
    --provider "$provider" \
    --model "$model" \
    --no-session \
    --tools read,bash,edit,write,grep,find,ls) \
    > "$log_file" 2>&1 &
  _LAST_PID=$!
}

# Claude CLI for strong model (QA gate)
# Sets _LAST_PID (do NOT call via command substitution — breaks wait)
invoke_claude_agent() {
  local worktree_path="$1" prompt="$2" log_file="$3"
  local model="$4"

  (cd "$worktree_path" && unset CLAUDECODE && echo "$prompt" | claude -p \
    --model "$model" \
    --output-format text \
    --permission-mode bypassPermissions \
    --allowedTools "Read Glob Grep Bash Write Edit") \
    > "$log_file" 2>&1 &
  _LAST_PID=$!
}

# ── Copy review feedback to worktree ──
_copy_review_to_worktree() {
  local bead_id="$1" worktree_path="$2"
  local review_file="${SWARM_REVIEW_DIR}/${bead_id}-review.md"
  local main_review="${PROJECT_DIR}/${review_file}"

  if [[ -f "$main_review" ]]; then
    mkdir -p "${worktree_path}/${SWARM_REVIEW_DIR}"
    cp "$main_review" "${worktree_path}/${review_file}"
    return 0
  fi
  return 1
}

# ── Spawn: implementation agent ──
spawn_implement() {
  local bead_id="$1" spec_file="$2" worktree_path="$3"
  local log_file="${LOG_DIR}/${bead_id}-implement-$(date '+%Y%m%d-%H%M%S').log"

  # Check worktree health before spawning agent
  if ! _worktree_is_healthy "$worktree_path"; then
    log "  WARNING: Worktree $worktree_path unhealthy — recreating from scratch"
    local branch_name="${SWARM_BRANCH_PREFIX}/${bead_id}"
    cd "$PROJECT_DIR"
    git worktree remove "$worktree_path" --force 2>/dev/null || true
    git branch -D "$branch_name" 2>/dev/null || true
    git branch "$branch_name" "$MAIN_BRANCH" 2>/dev/null || true
    git worktree add "$worktree_path" "$branch_name" >/dev/null 2>&1
    if ! _worktree_is_healthy "$worktree_path"; then
      log "  ERROR: Failed to create healthy worktree for $bead_id"
      return 1
    fi
  fi

  # Build review context for re-implementation cycles
  local review_context=""
  local review_file="${SWARM_REVIEW_DIR}/${bead_id}-review.md"
  if _copy_review_to_worktree "$bead_id" "$worktree_path"; then
    review_context="
IMPORTANT: This is a re-implementation cycle. Previous review feedback is at:
\`${review_file}\`
Read the review file FIRST and address ALL issues marked in 'Critical Issues' before proceeding."
  fi

  # Check for prior implementation context (lost due to worktree reset)
  local prior_context=""
  local prior_log=$(ls -t "${LOG_DIR}/${bead_id}-implement-"*.log 2>/dev/null | head -1)
  if [[ -n "$prior_log" ]] && [[ -s "$prior_log" ]]; then
    local prior_size=$(wc -c < "$prior_log")
    if [[ $prior_size -gt 100 ]]; then
      prior_context="\n\nIMPORTANT CONTEXT: A prior implementation attempt produced this work (which was lost due to a git rebase conflict). Use this as a reference for what needs to be built:\n---\n$(tail -80 "$prior_log")\n---"
    fi
  fi

  local prompt
  prompt=$(render_prompt "${PROMPT_DIR}/implement.md.tmpl" \
    "BEAD_ID=${bead_id}" \
    "BRANCH=${SWARM_BRANCH_PREFIX}/${bead_id}" \
    "SPEC_FILE=${spec_file}" \
    "REVIEW_CONTEXT=${review_context}" \
    "PRIOR_CONTEXT=${prior_context}")

  # Allow project config to inject extra context (e.g. copy files, set env)
  if declare -f swarm_pre_implement_hook >/dev/null 2>&1; then
    swarm_pre_implement_hook "$bead_id" "$spec_file" "$worktree_path"
  fi

  if $DRY_RUN; then
    log "  [DRY RUN] Would spawn implement for $bead_id"
    return 0
  fi

  if ! _check_circuit_breaker "$bead_id"; then
    return 1
  fi

  log "  Spawning implement (Pi/${SWARM_IMPLEMENT_MODEL}) → $log_file"
  bd update "$bead_id" --status in_progress 2>/dev/null || true

  invoke_pi_agent "$worktree_path" "$prompt" "$log_file" \
    "$SWARM_IMPLEMENT_PROVIDER" "$SWARM_IMPLEMENT_MODEL"

  RUNNING_PIDS[$bead_id]=$_LAST_PID
  RUNNING_PHASES[$bead_id]="implement"
  RUNNING_BRANCHES[$bead_id]="${SWARM_BRANCH_PREFIX}/${bead_id}"
  RUNNING_START_TIMES[$bead_id]=$(date +%s)

  local cycles
  cycles=$(count_inner_cycles "$bead_id")
  log "  PID: $_LAST_PID (inner cycle $cycles)"
}

# ── Spawn: inner-loop review agent ──
spawn_inner_review() {
  local bead_id="$1" spec_file="$2" worktree_path="$3"
  local log_file="${LOG_DIR}/${bead_id}-review-$(date '+%Y%m%d-%H%M%S').log"
  local review_output="${REVIEW_DIR}/${bead_id}-review.md"

  # Check worktree health before spawning agent
  if ! _worktree_is_healthy "$worktree_path"; then
    log "  WARNING: Worktree $worktree_path unhealthy — recreating from scratch"
    local branch_name="${SWARM_BRANCH_PREFIX}/${bead_id}"
    cd "$PROJECT_DIR"
    git worktree remove "$worktree_path" --force 2>/dev/null || true
    git branch -D "$branch_name" 2>/dev/null || true
    git branch "$branch_name" "$MAIN_BRANCH" 2>/dev/null || true
    git worktree add "$worktree_path" "$branch_name" >/dev/null 2>&1
    if ! _worktree_is_healthy "$worktree_path"; then
      log "  ERROR: Failed to create healthy worktree for $bead_id"
      return 1
    fi
  fi

  local prompt
  prompt=$(render_prompt "${PROMPT_DIR}/review.md.tmpl" \
    "BEAD_ID=${bead_id}" \
    "BRANCH=${SWARM_BRANCH_PREFIX}/${bead_id}" \
    "SPEC_FILE=${spec_file}" \
    "REVIEW_FILE=${SWARM_REVIEW_DIR}/${bead_id}-review.md")

  if $DRY_RUN; then
    log "  [DRY RUN] Would spawn inner review for $bead_id"
    return 0
  fi

  if ! _check_circuit_breaker "$bead_id"; then
    return 1
  fi

  log "  Spawning inner review (Pi/${SWARM_REVIEW_MODEL}) → $log_file"

  invoke_pi_agent "$worktree_path" "$prompt" "$log_file" \
    "$SWARM_REVIEW_PROVIDER" "$SWARM_REVIEW_MODEL"

  RUNNING_PIDS[$bead_id]=$_LAST_PID
  RUNNING_PHASES[$bead_id]="review"
  RUNNING_START_TIMES[$bead_id]=$(date +%s)

  log "  Review PID: $_LAST_PID"
}

# ── Spawn: QA gate agent ──
spawn_qa() {
  local bead_id="$1" spec_file="$2" worktree_path="$3" reason="$4"
  local log_file="${LOG_DIR}/${bead_id}-qa-$(date '+%Y%m%d-%H%M%S').log"

  # Check worktree health before spawning agent
  if ! _worktree_is_healthy "$worktree_path"; then
    log "  WARNING: Worktree $worktree_path unhealthy — recreating from scratch"
    local branch_name="${SWARM_BRANCH_PREFIX}/${bead_id}"
    cd "$PROJECT_DIR"
    git worktree remove "$worktree_path" --force 2>/dev/null || true
    git branch -D "$branch_name" 2>/dev/null || true
    git branch "$branch_name" "$MAIN_BRANCH" 2>/dev/null || true
    git worktree add "$worktree_path" "$branch_name" >/dev/null 2>&1
    if ! _worktree_is_healthy "$worktree_path"; then
      log "  ERROR: Failed to create healthy worktree for $bead_id"
      return 1
    fi
  fi

  local qa_context
  if [[ "$reason" == "stalled" ]]; then
    local cycles
    cycles=$(count_inner_cycles "$bead_id")
    qa_context="This bead STALLED after $cycles inner review cycles. The fast reviewer could not resolve all issues. Assess whether the implementation approach is viable, identify root-cause patterns, and report your findings."
  else
    qa_context="This bead PASSED the inner review loop. Perform a thorough final quality check before it merges to $MAIN_BRANCH."
  fi

  local prompt
  prompt=$(render_prompt "${PROMPT_DIR}/qa.md.tmpl" \
    "BEAD_ID=${bead_id}" \
    "BRANCH=${SWARM_BRANCH_PREFIX}/${bead_id}" \
    "SPEC_FILE=${spec_file}" \
    "QA_CONTEXT=${qa_context}" \
    "REVIEW_FILE=${SWARM_REVIEW_DIR}/${bead_id}-qa.md")

  if $DRY_RUN; then
    log "  [DRY RUN] Would spawn QA for $bead_id ($reason)"
    return 0
  fi

  if ! _check_circuit_breaker "$bead_id"; then
    return 1
  fi

  log "  Spawning QA (Claude/${SWARM_QA_MODEL}, reason=$reason) → $log_file"

  invoke_claude_agent "$worktree_path" "$prompt" "$log_file" "$SWARM_QA_MODEL"

  RUNNING_PIDS[$bead_id]=$_LAST_PID
  RUNNING_PHASES[$bead_id]="qa"
  RUNNING_START_TIMES[$bead_id]=$(date +%s)

  log "  QA PID: $_LAST_PID"
}

# ── Merge branch to main ──
merge_branch() {
  local bead_id="$1"
  local branch_name="${SWARM_BRANCH_PREFIX}/${bead_id}"

  cd "$PROJECT_DIR"

  # Check for unmerged files from previous failed stash pop and resolve
  local dirty_files
  dirty_files=$(git diff --name-only --diff-filter=U 2>/dev/null)
  if [[ -n "$dirty_files" ]]; then
    log "  WARNING: Master has unmerged files, resolving before merge"
    git checkout --theirs $dirty_files 2>/dev/null || true
    git add $dirty_files
    git commit --no-edit -m 'chore: auto-resolve stash pop conflicts' 2>/dev/null || true
  fi

  # Stash uncommitted changes in main repo before merge
  local had_stash=false
  if ! git diff --quiet 2>/dev/null || ! git diff --cached --quiet 2>/dev/null; then
    log "  Stashing uncommitted changes before merge"
    git stash push -m "swarm-merge-${bead_id}" >/dev/null 2>&1 && had_stash=true
  fi

  local merge_msg="${SWARM_MERGE_MSG}"
  merge_msg="${merge_msg//'%BRANCH%'/$branch_name}"
  merge_msg="${merge_msg//'%PROJECT%'/$SWARM_PROJECT_NAME}"

  log "  Merging $branch_name → $MAIN_BRANCH"

  # Move aside untracked files that might conflict
  local untracked
  untracked=$(git ls-files --others --exclude-standard -- "${SWARM_REVIEW_DIR}/" .beads/ 2>/dev/null || true)
  if [[ -n "$untracked" ]]; then
    while IFS= read -r file; do
      [[ -z "$file" || ! -f "$file" ]] && continue
      mv "$file" "${file}.swarm-bak" 2>/dev/null || rm -f "$file"
      log "  Moved aside: $file"
    done <<< "$untracked"
  fi

  local merge_output
  if merge_output=$(git merge "$branch_name" --no-ff -X theirs -m "$merge_msg" 2>&1); then
    log "  Merge successful"
    remove_worktree "$bead_id"
    find "${SWARM_REVIEW_DIR}/" .beads/ -name '*.swarm-bak' -delete 2>/dev/null || true
    if $had_stash; then
      if ! git stash pop >/dev/null 2>&1; then
        log "  Warning: stash pop had conflicts — auto-resolving"
        git checkout --theirs . 2>/dev/null || true
        git add -A
        git commit --no-edit -m 'chore: resolve stash pop conflicts after merge' 2>/dev/null || true
      fi
    fi
    return 0
  else
    log_err "  Merge conflict — aborting, manual resolution needed"
    log_err "  $merge_output"
    git merge --abort 2>/dev/null || true
    if $had_stash; then
      if ! git stash pop >/dev/null 2>&1; then
        log "  Warning: stash pop had conflicts — auto-resolving"
        git checkout --theirs . 2>/dev/null || true
        git add -A
        git commit --no-edit -m 'chore: resolve stash pop conflicts after merge' 2>/dev/null || true
      fi
    fi
    bd update "$bead_id" --notes "MERGE_CONFLICT: QA passed but merge has conflicts. Resolve manually." 2>/dev/null || true
    OUTCOME_LOG[$bead_id]="MERGE_CONFLICT"
    # Restore backups
    if [[ -n "$untracked" ]]; then
      while IFS= read -r file; do
        [[ -z "$file" || ! -f "${file}.swarm-bak" ]] && continue
        mv "${file}.swarm-bak" "$file" 2>/dev/null || true
      done <<< "$untracked"
    fi
    return 1
  fi
}

# ── Drain QA queue ──
drain_qa_queue() {
  set +u
  local new_queue=()
  for entry in "${QA_QUEUE[@]}"; do
    [[ -z "$entry" ]] && continue
    local bid="${entry%%|*}"
    local rest="${entry#*|}"
    local spec="${rest%%|*}"
    rest="${rest#*|}"
    local wt="${rest%%|*}"
    local reason="${rest#*|}"

    local running_qa
    running_qa=$(_count_phase "qa")
    if [[ $running_qa -lt $SWARM_MAX_QA_AGENTS ]]; then
      log "  Dequeuing QA for $bid ($running_qa/${SWARM_MAX_QA_AGENTS} QA slots)"
      spawn_qa "$bid" "$spec" "$wt" "$reason"
    else
      new_queue+=("$entry")
    fi
  done
  QA_QUEUE=("${new_queue[@]}")
  set -u
}

# ── Enqueue for QA ──
_enqueue_qa() {
  local bead_id="$1" spec_file="$2" worktree_path="$3" reason="$4"
  QA_QUEUE+=("${bead_id}|${spec_file}|${worktree_path}|${reason}")
}

# ── Count agents by phase ──
_count_phase() {
  local target_phase="$1"
  set +u
  local n=0
  for bid in "${!RUNNING_PHASES[@]}"; do
    [[ "${RUNNING_PHASES[$bid]}" == "$target_phase" ]] && n=$((n + 1))
  done
  set -u
  echo "$n"
}

count_running_lanes() {
  # Lanes = implement + review (inner loop agents)
  set +u
  local n=0
  for bid in "${!RUNNING_PHASES[@]}"; do
    local phase="${RUNNING_PHASES[$bid]}"
    [[ "$phase" == "implement" || "$phase" == "review" ]] && n=$((n + 1))
  done
  set -u
  echo "$n"
}

count_running_total() {
  set +u; echo "${#RUNNING_PIDS[@]}"; set -u
}

# ── Check completed agents ──
check_completions() {
  set +u
  local bead_id
  for bead_id in "${!RUNNING_PIDS[@]}"; do
    local pid="${RUNNING_PIDS[$bead_id]}"
    local phase="${RUNNING_PHASES[$bead_id]}"

    # Still running?
    if kill -0 "$pid" 2>/dev/null; then
      continue
    fi

    # Collect exit code
    local exit_code=0
    wait "$pid" 2>/dev/null || exit_code=$?

    local start_time="${RUNNING_START_TIMES[$bead_id]:-0}"
    local elapsed=$(( $(date +%s) - start_time ))
    log "Agent done: $bead_id (phase=$phase, exit=$exit_code, elapsed=$(_fmt_elapsed $elapsed))"

    local spec_file
    spec_file=$(swarm_get_spec_file "$bead_id")
    local worktree_path="${WORKTREE_BASE}/${bead_id}"

    case "$phase" in
      implement)
        # Free PID slot first so lane count is accurate
        unset "RUNNING_PIDS[$bead_id]"
        unset "RUNNING_PHASES[$bead_id]"
        unset "RUNNING_START_TIMES[$bead_id]"

        local latest_log
        latest_log=$(_get_latest_log "$bead_id" "implement")

        local impl_verdict
        impl_verdict=$(classify_agent_result "$latest_log" "$exit_code" "implement" "$worktree_path")
        _track_result "$impl_verdict"
        _record_spawn "$impl_verdict" "$elapsed"
        case "$impl_verdict" in
          RATE_LIMITED)
            _activate_backoff
            log "  Implementation rate-limited (exit=$exit_code), will retry after backoff"
            bd update "$bead_id" --status open --notes "Rate-limited, retrying after backoff" 2>/dev/null || true
            ;;
          EMPTY_OUTPUT)
            log "  Implementation produced empty output (exit=0) — treating as transient failure"
            local retry_count="${RETRY_COUNT[$bead_id]:-0}"
            if [[ $retry_count -lt $SWARM_MAX_RETRIES ]]; then
              RETRY_COUNT[$bead_id]=$((retry_count + 1))
              log "  Empty output retry ${RETRY_COUNT[$bead_id]}/$SWARM_MAX_RETRIES"
              bd update "$bead_id" --status open --notes "Empty output, retry ${RETRY_COUNT[$bead_id]}" 2>/dev/null || true
            else
              log_err "  Implementation produced empty output after $SWARM_MAX_RETRIES retries — queuing for QA triage"
              INNER_CYCLE_COUNT[$bead_id]="${SWARM_MAX_INNER_CYCLES}"
              _enqueue_qa "$bead_id" "$spec_file" "$worktree_path" "empty_output"
              OUTCOME_LOG[$bead_id]="EMPTY_OUTPUT"
            fi
            ;;
          SUCCESS)
            _reset_backoff
            RETRY_COUNT[$bead_id]=0
            # Auto-commit uncommitted changes (Pi background mode may skip commit)
            if [[ -d "$worktree_path" ]]; then
              (cd "$worktree_path" && \
                if ! git diff --quiet 2>/dev/null || ! git diff --cached --quiet 2>/dev/null; then
                  git add -A 2>/dev/null
                  local bead_title
                  bead_title=$(bd show "$bead_id" --json 2>/dev/null | \
                    python3 -c "import json,sys; d=json.load(sys.stdin); print(d[0].get('title','') if isinstance(d,list) else d.get('title',''))" 2>/dev/null || echo "$bead_id")
                  git commit -m "Implement: ${bead_title} ($bead_id)" 2>/dev/null
                  log "  Auto-committed uncommitted changes in worktree"
                fi) || true
            fi
            # Early escalation: check if inner model can't handle this bead
            if _check_capability_mismatch "$bead_id" "$worktree_path"; then
              log "  Escalating $bead_id to QA early (capability mismatch at cycle ${INNER_CYCLE_COUNT[$bead_id]:-1})"
              _enqueue_qa "$bead_id" "$spec_file" "$worktree_path" "capability_mismatch"
              OUTCOME_LOG[$bead_id]="EARLY_ESCALATION"
            else
              log "  Implementation done, spawning inner review..."
              spawn_inner_review "$bead_id" "$spec_file" "$worktree_path"
            fi
            ;;
          *)
            # Non-zero exit, not rate limited — transient failure
            local retry_count="${RETRY_COUNT[$bead_id]:-0}"
            if [[ $retry_count -lt $SWARM_MAX_RETRIES ]]; then
              RETRY_COUNT[$bead_id]=$((retry_count + 1))
              log "  Transient failure (exit=$exit_code), retry ${RETRY_COUNT[$bead_id]}/$SWARM_MAX_RETRIES"
              bd update "$bead_id" --status open --notes "Transient failure (exit $exit_code), retry ${RETRY_COUNT[$bead_id]}" 2>/dev/null || true
            else
              log_err "  Implementation failed (exit=$exit_code) after $SWARM_MAX_RETRIES retries — abandoning"
              _unlock_files "$bead_id"
              bd update "$bead_id" --notes "IMPL_FAILED: exit $exit_code after $SWARM_MAX_RETRIES retries" 2>/dev/null || true
              OUTCOME_LOG[$bead_id]="IMPL_FAILED"
            fi
            ;;
        esac
        ;;

      review)
        unset "RUNNING_PIDS[$bead_id]"
        unset "RUNNING_PHASES[$bead_id]"
        unset "RUNNING_START_TIMES[$bead_id]"

        # Rate limit check for review phase (check on ANY exit code — MiniMax can exit 0 on rate limit)
        local latest_review_log
        latest_review_log=$(_get_latest_log "$bead_id" "review")
        local review_verdict
        review_verdict=$(classify_agent_result "$latest_review_log" "$exit_code" "review" "$worktree_path")
        _record_spawn "$review_verdict" "$elapsed"
        if [[ "$review_verdict" == "RATE_LIMITED" ]]; then
          _activate_backoff
          log "  Review rate-limited (exit=$exit_code) — removing failed log, will retry"
          rm -f "$latest_review_log" 2>/dev/null  # Don't count as a cycle
          bd update "$bead_id" --status in_progress --notes "Review rate-limited, retrying" 2>/dev/null || true
          continue
        fi

        # Check worktree first (agent writes there), then main repo
        local review_file="${worktree_path}/${SWARM_REVIEW_DIR}/${bead_id}-review.md"
        [[ ! -f "$review_file" ]] && review_file="${REVIEW_DIR}/${bead_id}-review.md"
        local review_status="UNKNOWN"
        if [[ -f "$review_file" ]]; then
          review_status=$(grep -oP '### Status: \K\w+' "$review_file" 2>/dev/null || echo "UNKNOWN")
          # Copy to main repo for persistence
          cp "$review_file" "${REVIEW_DIR}/${bead_id}-review.md" 2>/dev/null || true
        fi

        local cycles
        cycles=$(count_inner_cycles "$bead_id")

        if [[ "$review_status" == "PASS" ]]; then
          _reset_backoff
          log "  Inner review PASSED (cycle $cycles) — queuing for QA"
          _enqueue_qa "$bead_id" "$spec_file" "$worktree_path" "passed"
          OUTCOME_LOG[$bead_id]="INNER_PASS (cycle $cycles)"
        elif [[ "$review_status" == "NEEDS_CHANGES" ]]; then
          if should_continue_inner "$bead_id"; then
            log "  Inner review NEEDS_CHANGES ($cycles/$SWARM_MAX_INNER_CYCLES) — re-implementing"
            bd update "$bead_id" --status open --notes "Re-queued: inner review feedback at $review_file" 2>/dev/null || true
            OUTCOME_LOG[$bead_id]="NEEDS_CHANGES (cycle $cycles)"
          else
            log "  STALLED after $cycles cycles — queuing for QA triage"
            _enqueue_qa "$bead_id" "$spec_file" "$worktree_path" "stalled"
            bd update "$bead_id" --notes "STALLED after $cycles inner cycles — escalated to QA" 2>/dev/null || true
            OUTCOME_LOG[$bead_id]="STALLED ($cycles cycles)"
          fi
        else
          log "  Inner review status unclear ($review_status) — queuing for QA triage"
          _enqueue_qa "$bead_id" "$spec_file" "$worktree_path" "stalled"
          OUTCOME_LOG[$bead_id]="UNCLEAR ($review_status)"
        fi
        ;;

      qa)
        unset "RUNNING_PIDS[$bead_id]"
        unset "RUNNING_PHASES[$bead_id]"
        unset "RUNNING_START_TIMES[$bead_id]"

        # Guard: check if bead is already closed/merged (worktree may be deleted)
        set +u
        if [[ -n "${MERGED_BEADS[$bead_id]+x}" ]]; then
          log "  Skipping QA result for already-merged bead $bead_id"
          set -u
          continue
        fi
        set -u

        # Rate limit check for QA phase (Claude Code: "You've hit your limit")
        local latest_qa_log
        latest_qa_log=$(_get_latest_log "$bead_id" "qa")
        local qa_verdict
        qa_verdict=$(classify_agent_result "$latest_qa_log" "$exit_code" "qa" "$worktree_path")
        _record_spawn "$qa_verdict" "$elapsed"
        if [[ "$qa_verdict" == "RATE_LIMITED" ]]; then
          _activate_backoff
          log "  QA rate-limited (exit=$exit_code) — will retry after backoff"
          rm -f "$latest_qa_log" 2>/dev/null  # Don't count as a QA attempt
          bd update "$bead_id" --status in_progress --notes "QA rate-limited, retrying after backoff" 2>/dev/null || true
          continue
        fi

        # Track QA attempts to prevent infinite loops
        local qa_attempts="${QA_ATTEMPT_COUNT[$bead_id]:-0}"
        qa_attempts=$((qa_attempts + 1))
        QA_ATTEMPT_COUNT[$bead_id]=$qa_attempts
        local max_qa_attempts="${SWARM_MAX_QA_RETRIES:-3}"

        # Check worktree first (agent writes there), then main repo
        local qa_file="${worktree_path}/${SWARM_REVIEW_DIR}/${bead_id}-qa.md"
        [[ ! -f "$qa_file" ]] && qa_file="${REVIEW_DIR}/${bead_id}-qa.md"
        local qa_status="UNKNOWN"
        if [[ -f "$qa_file" ]]; then
          qa_status=$(grep -oP '### Status: \K\w+' "$qa_file" 2>/dev/null || echo "UNKNOWN")
          # Copy to main repo for persistence
          cp "$qa_file" "${REVIEW_DIR}/${bead_id}-qa.md" 2>/dev/null || true
        fi

        if [[ "$qa_status" == "PASS" ]]; then
          _reset_backoff
          log "  QA PASSED — queuing for sequential merge"
          _enqueue_merge "$bead_id" "$spec_file" "$worktree_path"
        elif [[ $qa_attempts -ge $max_qa_attempts ]]; then
          log_err "  QA failed $qa_attempts times (status=$qa_status) — abandoning bead"
          _unlock_files "$bead_id"
          bd update "$bead_id" --notes "QA_ABANDONED: failed $qa_attempts times, last status=$qa_status" 2>/dev/null || true
          OUTCOME_LOG[$bead_id]="QA_ABANDONED"
        else
          log "  QA result: $qa_status (attempt $qa_attempts/$max_qa_attempts) — needs rework"
          bd update "$bead_id" --notes "QA result: $qa_status (attempt $qa_attempts) — see ${SWARM_REVIEW_DIR}/${bead_id}-qa.md" 2>/dev/null || true
          OUTCOME_LOG[$bead_id]="QA_${qa_status}"
        fi
        ;;
    esac
  done
  set -u
}

# ── Molecule root discovery ──
discover_mol_root() {
  MOL_ROOT="${SWARM_MOL_ROOT:-}"
  if [[ -z "$MOL_ROOT" ]]; then
    local title="${SWARM_MOL_ROOT_TITLE:-}"
    local type="${SWARM_MOL_ROOT_TYPE:-epic}"
    if [[ -n "$title" ]]; then
      MOL_ROOT=$(bd list --title "$title" --type "$type" --json --flat 2>/dev/null | \
        python3 -c "import json,sys; data=json.load(sys.stdin); print(data[0]['id'] if data else '')" 2>/dev/null || echo "")
    fi
  fi
  if [[ -z "$MOL_ROOT" ]]; then
    log_err "Cannot find molecule root. Set SWARM_MOL_ROOT or SWARM_MOL_ROOT_TITLE."
    exit 1
  fi
  log "Molecule root:  $MOL_ROOT"
  export MOL_ROOT
}

# ── Get ready beads (calls project hook) ──
get_ready_beads() {
  local ready
  ready=$(bd ready --json 2>/dev/null | swarm_filter_beads)

  local in_progress
  in_progress=$(bd list -s in_progress --json --flat 2>/dev/null | swarm_filter_beads)

  { echo "$ready"; echo "$in_progress"; } | sort -u | grep -v '^$' || true
}

# ── Parse CLI args ──
_swarm_parse_args() {
  while [[ $# -gt 0 ]]; do
    case "$1" in
      --max-lanes)        SWARM_MAX_LANES="$2"; shift 2 ;;
      --max-qa-agents)    SWARM_MAX_QA_AGENTS="$2"; shift 2 ;;
      --max-cycles)       SWARM_MAX_INNER_CYCLES="$2"; shift 2 ;;
      --dry-run)          DRY_RUN=true; shift ;;
      --once)             RUN_ONCE=true; shift ;;
      --implement-model)  SWARM_IMPLEMENT_MODEL="$2"; shift 2 ;;
      --review-model)     SWARM_REVIEW_MODEL="$2"; shift 2 ;;
      --qa-model)         SWARM_QA_MODEL="$2"; shift 2 ;;
      --poll-interval)    SWARM_POLL_INTERVAL="$2"; shift 2 ;;
      --config)           shift 2 ;;  # already handled by wrapper
      -*)                 echo "Unknown option: $1" >&2; exit 1 ;;
      *)                  shift ;;
    esac
  done
}

# ── Main loop ──
swarm_main() {
  _swarm_parse_args "$@"
  _swarm_validate_config

  # Setup
  mkdir -p "$LOG_DIR" "$REVIEW_DIR" "$WORKTREE_BASE"
  _init_file_locks
  _init_merge_queue
  trap _swarm_cleanup EXIT INT TERM HUP
  ORCHESTRATOR_START=$(date +%s)
  METRICS_LAST_LOG=$(date +%s)

  # Prerequisite check
  command -v bd >/dev/null 2>&1 || { log_err "bd (beads) not found"; exit 1; }
  command -v pi >/dev/null 2>&1 || { log_err "pi (Pi Coding Agent) not found"; exit 1; }
  command -v claude >/dev/null 2>&1 || { log_err "claude (Claude Code CLI) not found"; exit 1; }

  # Banner
  log "=========================================="
  log "Swarm Orchestrator — ${SWARM_PROJECT_NAME}"
  log "=========================================="
  log "Inner loop:     ${SWARM_IMPLEMENT_PROVIDER}/${SWARM_IMPLEMENT_MODEL}"
  log "  Implement:    max ${SWARM_MAX_LANES} lanes"
  log "  Review:       ${SWARM_REVIEW_PROVIDER}/${SWARM_REVIEW_MODEL}"
  log "  Max cycles:   ${SWARM_MAX_INNER_CYCLES}"
  log "QA gate:        claude/${SWARM_QA_MODEL} (max ${SWARM_MAX_QA_AGENTS})"
  log "Poll interval:  ${SWARM_POLL_INTERVAL}s"
  log "Probe interval: ${SWARM_PROBE_INTERVAL}s (rate limit recovery)"
  log "Provider state:  $PROVIDER_STATE"
  log "File locks:     $FILE_LOCKS_PATH"
  log "Merge queue:    $MERGE_QUEUE_PATH"
  log "Dry run:        $DRY_RUN"
  log "=========================================="

  discover_mol_root

  while [[ "$SWARM_SHUTTING_DOWN" -eq 0 ]]; do
    check_completions
    drain_qa_queue
    _process_merge_queue

    # Rate limit handling — probe API periodically to detect reset
    if _is_backed_off; then
      # Try probing if enough time has passed
      if _try_probe; then
        log "API available again — resuming swarm"
      else
        local wait_remaining=$(( BACKOFF_UNTIL - $(date +%s) ))
        log "Rate-limited — next probe in $(_fmt_elapsed $wait_remaining)"
        sleep "$SWARM_POLL_INTERVAL"
        continue
      fi
    fi

    # Count available lane slots (inner loop: implement + review)
    local running_lanes
    running_lanes=$(count_running_lanes)
    local effective_lanes
    effective_lanes=$(_effective_max_lanes)
    local lane_slots=$(( effective_lanes - running_lanes ))

    if [[ $lane_slots -le 0 ]]; then
      local running_qa
      running_qa=$(_count_phase "qa")
      set +u; local queued_qa=${#QA_QUEUE[@]}; set -u
      log "All lanes full ($running_lanes lanes + $running_qa QA + $queued_qa queued), waiting..."
      sleep "$SWARM_POLL_INTERVAL"
      continue
    fi

    # Get ready beads
    local ready_beads
    ready_beads=$(get_ready_beads)

    if [[ -z "$ready_beads" ]]; then
      local running_total
      running_total=$(count_running_total)
      set +u; local queued=${#QA_QUEUE[@]}; set -u
      local mq_len
      mq_len=$(_merge_queue_length)
      if [[ $running_total -eq 0 && $queued -eq 0 && "$mq_len" == "0" ]]; then
        log "No ready beads, no running agents."
        if $RUN_ONCE; then
          log "Run-once mode — exiting."
          break
        fi
        local remaining
        remaining=$(swarm_count_open_beads)
        if [[ "$remaining" == "0" ]]; then
          log "All beads closed — swarm complete!"
          # Write sentinel so external monitors (cron) can detect completion
          mkdir -p "${PROJECT_DIR}/.swarm/done"
          date -Iseconds > "${PROJECT_DIR}/.swarm/done/${MOL_ROOT}"
          log "Wrote completion sentinel: .swarm/done/${MOL_ROOT}"
          break
        else
          log "  $remaining beads still open, waiting..."
        fi
      fi
      sleep "$SWARM_POLL_INTERVAL"
      continue
    fi

    # Spawn agents for ready beads
    local spawned=0
    while IFS= read -r bead_id; do
      [[ -z "$bead_id" ]] && continue
      [[ $spawned -ge $lane_slots ]] && break

      # Skip if already running
      set +u; [[ -n "${RUNNING_PIDS[$bead_id]+x}" ]] && { set -u; continue; }; set -u

      # Skip if already merged (may have pending QA result from deleted worktree)
      set +u; [[ -n "${MERGED_BEADS[$bead_id]+x}" ]] && { set -u; continue; }; set -u

      # Skip if parked by circuit breaker
      if _is_parked "$bead_id"; then
        continue
      fi

      log "Processing: $bead_id"

      local spec_file
      spec_file=$(swarm_get_spec_file "$bead_id")
      if [[ -z "$spec_file" || ! -f "${PROJECT_DIR}/${spec_file}" ]]; then
        log_err "  No spec file for $bead_id (expected: $spec_file) — skipping"
        bd update "$bead_id" --notes "BLOCKED: No spec file found" 2>/dev/null || true
        continue
      fi

      # Validate spec quality
      if [[ "$SWARM_SPEC_VALIDATION" != "off" ]]; then
        if ! _validate_bead_spec "$bead_id"; then
          continue  # strict mode: skip this bead
        fi
      fi

      local worktree_path="${WORKTREE_BASE}/${bead_id}"
      if ! $DRY_RUN; then
        worktree_path=$(create_worktree "$bead_id")
        if [[ -z "$worktree_path" ]]; then
          log_err "  Failed to create worktree for $bead_id"
          continue
        fi
      fi

      # Warn if too many logs for this bead (sign of a stuck loop)
      local log_count
      log_count=$(find "$LOG_DIR" -name "${bead_id}-*" 2>/dev/null | wc -l)
      if [[ $log_count -gt 50 ]]; then
        log "  WARNING: $bead_id has $log_count log files — possible stuck loop"
      fi

      # Circuit breaker — if already stalled, send directly to QA
      if ! should_continue_inner "$bead_id"; then
        _enqueue_qa "$bead_id" "$spec_file" "$worktree_path" "stalled"
        continue
      fi

      # File conflict check — skip if another lane already locks overlapping files
      local target_files
      target_files=$(_extract_target_files "$bead_id")
      if [[ -n "$target_files" ]]; then
        local target_arr=()
        while IFS= read -r tf; do
          [[ -n "$tf" ]] && target_arr+=("$tf")
        done <<< "$target_files"
        if _check_file_conflicts "$bead_id" "${target_arr[@]}"; then
          log "  Skipping $bead_id — file conflict with active lane"
          continue
        fi
      fi

      if spawn_implement "$bead_id" "$spec_file" "$worktree_path"; then
        spawned=$((spawned + 1))
        # Lock target files for this bead
        if [[ -n "$target_files" ]]; then
          local lock_arr=()
          while IFS= read -r tf; do
            [[ -n "$tf" ]] && lock_arr+=("$tf")
          done <<< "$target_files"
          _lock_files "$bead_id" "${lock_arr[@]}"
        fi
      fi
    done <<< "$ready_beads"

    if [[ $spawned -gt 0 ]]; then
      local running_qa
      running_qa=$(_count_phase "qa")
      log "Spawned $spawned lanes ($((running_lanes + spawned)) lanes + $running_qa QA active)"
    fi

    # Run-once: wait for everything to finish
    if $RUN_ONCE; then
      if [[ $spawned -gt 0 ]]; then
        log "Run-once — waiting for agents to complete..."
        local poll_count=0
        while [[ "$SWARM_SHUTTING_DOWN" -eq 0 ]]; do
          check_completions
          drain_qa_queue
          _process_merge_queue
          local still_running
          still_running=$(count_running_total)
          set +u; local queued=${#QA_QUEUE[@]}; set -u
          local mq_run_len
          mq_run_len=$(_merge_queue_length)
          [[ $still_running -eq 0 && $queued -eq 0 && "$mq_run_len" == "0" ]] && break

          poll_count=$((poll_count + 1))
          if (( poll_count % 2 == 0 )); then
            log "  Running: $still_running agent(s)..."
            set +u
            for bid in "${!RUNNING_PIDS[@]}"; do
              local rphase="${RUNNING_PHASES[$bid]}"
              local rstart="${RUNNING_START_TIMES[$bid]:-0}"
              local relapsed=$(( $(date +%s) - rstart ))
              local log_size rpid rlog_file
              rlog_file=$(ls -t "${LOG_DIR}/${bid}-${rphase}-"*.log 2>/dev/null | head -1)
              log_size=$(wc -c < "$rlog_file" 2>/dev/null || echo 0)
              log "    $bid ($rphase, $(_fmt_elapsed $relapsed), ${log_size} bytes)"

              rpid="${RUNNING_PIDS[$bid]}"

              # Agent liveness check: detect dead agents early (no child processes + 0-byte log)
              if [[ "$log_size" -eq 0 && "$relapsed" -ge "$SWARM_AGENT_LIVENESS_GRACE" ]]; then
                local wt_path="${WORKTREE_BASE}/${bid}"
                if ! _agent_is_alive "$rpid" "$wt_path"; then
                  log "  LIVENESS: $bid appears dead (no children, no worktree changes, 0 bytes) after $(_fmt_elapsed $relapsed) — killing PID $rpid"
                  kill "$rpid" 2>/dev/null || true
                  sleep 2
                  kill -9 "$rpid" 2>/dev/null || true
                  echo "LIVENESS: killed after ${relapsed}s — agent had no child processes and 0-byte log" > "$rlog_file"
                  continue
                fi
              fi

              # Deadman timeout: hard kill agents stuck with 0-byte logs past absolute timeout
              if [[ "$log_size" -eq 0 && "$relapsed" -ge "$SWARM_AGENT_TIMEOUT" ]]; then
                log "  DEADMAN: $bid produced 0 bytes after $(_fmt_elapsed $relapsed) — killing PID $rpid"
                kill "$rpid" 2>/dev/null || true
                sleep 2
                kill -9 "$rpid" 2>/dev/null || true
                # Write a marker so classify_agent_result sees it as EMPTY_OUTPUT
                echo "DEADMAN: killed after ${relapsed}s with 0-byte log" > "$rlog_file"
              fi
            done
            set -u
          fi
          sleep "$SWARM_POLL_INTERVAL"
        done
      fi
      log "Run-once — done."
      break
    fi

    _maybe_log_metrics
    sleep "$SWARM_POLL_INTERVAL"
  done

  # Final metrics dump before exit
  METRICS_LAST_LOG=0
  _maybe_log_metrics

  # Summary
  local total_elapsed=$(( $(date +%s) - ORCHESTRATOR_START ))
  log "=========================================="
  log "Summary (elapsed: $(_fmt_elapsed $total_elapsed))"
  log "=========================================="
  set +u
  if [[ ${#OUTCOME_LOG[@]} -gt 0 ]]; then
    for bid in "${!OUTCOME_LOG[@]}"; do
      local title
      title=$(bd show "$bid" --json 2>/dev/null | \
        python3 -c "import json,sys; d=json.load(sys.stdin); print(d[0].get('title','?') if d else '?')" 2>/dev/null || echo "?")
      log "  $bid  ${OUTCOME_LOG[$bid]}  $title"
    done
  else
    log "  No beads processed this run."
  fi
  local parked_count=0
  for bid in "${!PARKED_BEADS[@]}"; do
    parked_count=$((parked_count + 1))
    log "  PARKED: $bid — ${PARKED_BEADS[$bid]}"
  done
  if [[ $parked_count -gt 0 ]]; then
    log "  Total parked: $parked_count bead(s) need human intervention"
  fi
  set -u
  log "=========================================="
  log "Orchestrator finished."
}
