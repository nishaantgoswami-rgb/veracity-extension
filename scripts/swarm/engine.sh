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

# ── State ──
declare -A RUNNING_PIDS=()
declare -A RUNNING_PHASES=()        # "implement" | "review" | "qa"
declare -A RUNNING_BRANCHES=()
declare -A RUNNING_START_TIMES=()
declare -A INNER_CYCLE_COUNT=()     # bead_id → current inner cycle
declare -A OUTCOME_LOG=()
declare -a QA_QUEUE=()              # "bead_id|spec_file|worktree_path|reason" entries
ORCHESTRATOR_START=0

# ── Logging ──
log()     { echo "[$(date '+%H:%M:%S')] $*" >&2; }
log_err() { echo "[$(date '+%H:%M:%S')] ERROR: $*" >&2; }

# ── Cleanup on exit ──
_swarm_cleanup() {
  log "Shutting down — killing remaining agents..."
  set +u
  for bead_id in "${!RUNNING_PIDS[@]}"; do
    local pid="${RUNNING_PIDS[$bead_id]}"
    if kill -0 "$pid" 2>/dev/null; then
      kill "$pid" 2>/dev/null || true
      bd update "$bead_id" --notes "Agent interrupted by orchestrator shutdown" 2>/dev/null || true
    fi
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
create_worktree() {
  local bead_id="$1"
  local branch_name="${SWARM_BRANCH_PREFIX}/${bead_id}"
  local worktree_path="${WORKTREE_BASE}/${bead_id}"

  if [[ -d "$worktree_path" ]]; then
    log "  Worktree exists, rebasing onto $MAIN_BRANCH"
    (cd "$worktree_path" && git rebase "$MAIN_BRANCH" >/dev/null 2>&1) || true
    echo "$worktree_path"
    return 0
  fi

  cd "$PROJECT_DIR"
  git branch "$branch_name" "$MAIN_BRANCH" 2>/dev/null || true
  git worktree add "$worktree_path" "$branch_name" >/dev/null 2>&1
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

  # Build review context for re-implementation cycles
  local review_context=""
  local review_file="${SWARM_REVIEW_DIR}/${bead_id}-review.md"
  if _copy_review_to_worktree "$bead_id" "$worktree_path"; then
    review_context="
IMPORTANT: This is a re-implementation cycle. Previous review feedback is at:
\`${review_file}\`
Read the review file FIRST and address ALL issues marked in 'Critical Issues' before proceeding."
  fi

  local prompt
  prompt=$(render_prompt "${PROMPT_DIR}/implement.md.tmpl" \
    "BEAD_ID=${bead_id}" \
    "BRANCH=${SWARM_BRANCH_PREFIX}/${bead_id}" \
    "SPEC_FILE=${spec_file}" \
    "REVIEW_CONTEXT=${review_context}")

  # Allow project config to inject extra context (e.g. copy files, set env)
  if declare -f swarm_pre_implement_hook >/dev/null 2>&1; then
    swarm_pre_implement_hook "$bead_id" "$spec_file" "$worktree_path"
  fi

  if $DRY_RUN; then
    log "  [DRY RUN] Would spawn implement for $bead_id"
    return 0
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
  if merge_output=$(git merge "$branch_name" --no-ff -m "$merge_msg" 2>&1); then
    log "  Merge successful"
    remove_worktree "$bead_id"
    find "${SWARM_REVIEW_DIR}/" .beads/ -name '*.swarm-bak' -delete 2>/dev/null || true
    return 0
  else
    log_err "  Merge conflict — aborting, manual resolution needed"
    log_err "  $merge_output"
    git merge --abort 2>/dev/null || true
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

        if [[ $exit_code -eq 0 ]]; then
          log "  Implementation done, spawning inner review..."
          spawn_inner_review "$bead_id" "$spec_file" "$worktree_path"
        else
          log_err "  Implementation failed (exit=$exit_code)"
          bd update "$bead_id" --notes "Implementation agent failed (exit $exit_code)" 2>/dev/null || true
          OUTCOME_LOG[$bead_id]="IMPL_FAILED"
        fi
        ;;

      review)
        unset "RUNNING_PIDS[$bead_id]"
        unset "RUNNING_PHASES[$bead_id]"
        unset "RUNNING_START_TIMES[$bead_id]"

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
          log "  QA PASSED — merging and closing"
          if merge_branch "$bead_id"; then
            bd close "$bead_id" --reason "QA passed, merged to $MAIN_BRANCH" 2>/dev/null || true
            OUTCOME_LOG[$bead_id]="QA_PASSED"
          fi
        else
          log "  QA result: $qa_status — needs human attention"
          bd update "$bead_id" --notes "QA result: $qa_status — see ${SWARM_REVIEW_DIR}/${bead_id}-qa.md" 2>/dev/null || true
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
  trap _swarm_cleanup EXIT INT TERM
  ORCHESTRATOR_START=$(date +%s)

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
  log "Dry run:        $DRY_RUN"
  log "=========================================="

  discover_mol_root

  while true; do
    check_completions
    drain_qa_queue

    # Count available lane slots (inner loop: implement + review)
    local running_lanes
    running_lanes=$(count_running_lanes)
    local lane_slots=$(( SWARM_MAX_LANES - running_lanes ))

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
      if [[ $running_total -eq 0 && $queued -eq 0 ]]; then
        log "No ready beads, no running agents."
        if $RUN_ONCE; then
          log "Run-once mode — exiting."
          break
        fi
        local remaining
        remaining=$(swarm_count_open_beads)
        if [[ "$remaining" == "0" ]]; then
          log "All beads closed — swarm complete!"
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

      log "Processing: $bead_id"

      local spec_file
      spec_file=$(swarm_get_spec_file "$bead_id")
      if [[ -z "$spec_file" || ! -f "${PROJECT_DIR}/${spec_file}" ]]; then
        log_err "  No spec file for $bead_id (expected: $spec_file) — skipping"
        bd update "$bead_id" --notes "BLOCKED: No spec file found" 2>/dev/null || true
        continue
      fi

      local worktree_path="${WORKTREE_BASE}/${bead_id}"
      if ! $DRY_RUN; then
        worktree_path=$(create_worktree "$bead_id")
        if [[ -z "$worktree_path" ]]; then
          log_err "  Failed to create worktree for $bead_id"
          continue
        fi
      fi

      # Circuit breaker — if already stalled, send directly to QA
      if ! should_continue_inner "$bead_id"; then
        _enqueue_qa "$bead_id" "$spec_file" "$worktree_path" "stalled"
        continue
      fi

      if spawn_implement "$bead_id" "$spec_file" "$worktree_path"; then
        spawned=$((spawned + 1))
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
        while true; do
          check_completions
          drain_qa_queue
          local still_running
          still_running=$(count_running_total)
          set +u; local queued=${#QA_QUEUE[@]}; set -u
          [[ $still_running -eq 0 && $queued -eq 0 ]] && break

          poll_count=$((poll_count + 1))
          if (( poll_count % 2 == 0 )); then
            log "  Running: $still_running agent(s)..."
            set +u
            for bid in "${!RUNNING_PIDS[@]}"; do
              local rphase="${RUNNING_PHASES[$bid]}"
              local rstart="${RUNNING_START_TIMES[$bid]:-0}"
              local relapsed=$(( $(date +%s) - rstart ))
              local log_size
              log_size=$(wc -c < "$(ls -t "${LOG_DIR}/${bid}-${rphase}-"*.log 2>/dev/null | head -1)" 2>/dev/null || echo 0)
              log "    $bid ($rphase, $(_fmt_elapsed $relapsed), ${log_size} bytes)"
            done
            set -u
          fi
          sleep "$SWARM_POLL_INTERVAL"
        done
      fi
      log "Run-once — done."
      break
    fi

    sleep "$SWARM_POLL_INTERVAL"
  done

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
  set -u
  log "=========================================="
  log "Orchestrator finished."
}
