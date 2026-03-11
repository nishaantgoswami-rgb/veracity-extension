#!/usr/bin/env bash
# ============================================================
# Veracity KG Implementation Swarm Orchestrator
# ============================================================
#
# Spawns Minimax M2.5 agents via OpenCode to implement KG blocks,
# tracks progress through Beads (bd), and coordinates review cycles.
# Reviews use Claude Code CLI (claude -p --model sonnet).
#
# Usage:
#   ./scripts/swarm/orchestrator.sh [--max-agents N] [--dry-run] [--once]
#
# Prerequisites:
#   - opencode CLI installed and authenticated
#   - claude CLI (Claude Code) installed and authenticated
#   - bd (beads) CLI installed with .beads/ database
#   - Spec files in specs/kg-implementation/
#   - Formula poured: bd mol pour mol-kg-impl
#
# Flow:
#   1. Poll bd ready for unblocked KG issues
#   2. For each ready issue, spawn opencode agent on a worktree branch
#   3. On completion, spawn review agent (Claude Code / Sonnet)
#   4. If review passes → merge branch, close bead
#   5. If review fails → re-queue with feedback for next cycle
# ============================================================

set -euo pipefail

# ── Configuration ──
PROJECT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
SPEC_DIR="${PROJECT_DIR}/specs/kg-implementation"
REVIEW_DIR="${PROJECT_DIR}/specs/reviews"
LOG_DIR="${PROJECT_DIR}/.swarm/logs"
WORKTREE_BASE="${PROJECT_DIR}/.swarm/worktrees"
MAX_IMPLEMENT_AGENTS="${MAX_IMPLEMENT_AGENTS:-10}"
MAX_REVIEW_AGENTS="${MAX_REVIEW_AGENTS:-3}"
POLL_INTERVAL="${POLL_INTERVAL:-30}"
IMPLEMENT_MODEL="${IMPLEMENT_MODEL:-minimax-coding-plan/MiniMax-M2.5-highspeed}"
MAX_REVIEW_CYCLES="${MAX_REVIEW_CYCLES:-5}"  # stop retrying after N cycles — needs human re-evaluation
REVIEW_MODEL="${REVIEW_MODEL:-sonnet}"
DRY_RUN=false
RUN_ONCE=false
MAIN_BRANCH="main"

# ── Parse args ──
while [[ $# -gt 0 ]]; do
  case "$1" in
    --max-agents) MAX_IMPLEMENT_AGENTS="$2"; shift 2 ;;
    --max-review-agents) MAX_REVIEW_AGENTS="$2"; shift 2 ;;
    --dry-run)    DRY_RUN=true; shift ;;
    --once)       RUN_ONCE=true; shift ;;
    --model)      IMPLEMENT_MODEL="$2"; shift 2 ;;
    --review-model) REVIEW_MODEL="$2"; shift 2 ;;
    *) echo "Unknown option: $1"; exit 1 ;;
  esac
done

# ── Check prerequisites ──
command -v bd >/dev/null 2>&1 || { echo "ERROR: bd (beads) not found"; exit 1; }
command -v claude >/dev/null 2>&1 || { echo "ERROR: claude (Claude Code CLI) not found"; exit 1; }

# Check if implement model is a Claude model (sonnet/opus/haiku) or an OpenCode model
is_claude_model() {
  case "$1" in
    sonnet|opus|haiku|claude-*) return 0 ;;
    *) return 1 ;;
  esac
}

if ! is_claude_model "$IMPLEMENT_MODEL"; then
  command -v opencode >/dev/null 2>&1 || { echo "ERROR: opencode not found (needed for model: $IMPLEMENT_MODEL)"; exit 1; }
fi

# ── Setup ──
mkdir -p "$LOG_DIR" "$REVIEW_DIR" "$WORKTREE_BASE"

# Track running agents: associative array of bead_id → PID
declare -A RUNNING_PIDS
declare -A RUNNING_PHASES  # "implement" or "review"
declare -A RUNNING_BRANCHES
declare -A RUNNING_START_TIMES  # epoch seconds when agent was spawned

# Track outcomes for summary
declare -A OUTCOME_LOG  # bead_id → "PASSED" | "NEEDS_CHANGES" | "STALLED" | "FAILED"
ORCHESTRATOR_START=$(date +%s)

# Review queue: beads waiting for a review slot
declare -a REVIEW_QUEUE=()  # (bead_id spec_file worktree_path) triples stored as "bead_id|spec_file|worktree_path"

# ── Logging ──
log() { echo "[$(date '+%H:%M:%S')] $*" >&2; }
log_err() { echo "[$(date '+%H:%M:%S')] ERROR: $*" >&2; }

# ── Cleanup on exit ──
cleanup() {
  log "Shutting down — killing remaining agents..."
  set +u
  local bead_id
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
trap cleanup EXIT INT TERM

# ── Get spec file for a bead (returns relative path) ──
get_spec_file() {
  local bead_id="$1"
  local spec_file=""
  local rel_spec_dir="specs/kg-implementation"

  # First, try to extract spec path from bead description (sub-tasks store it as "Spec: path/to/file.md")
  local desc
  desc=$(bd show "$bead_id" --json 2>/dev/null | \
    python3 -c "import json,sys; d=json.load(sys.stdin); print(d[0].get('description','') if d else '')" 2>/dev/null || echo "")

  spec_file=$(echo "$desc" | grep -oP 'Spec: \K\S+\.md' || true)
  if [[ -n "$spec_file" ]]; then
    echo "$spec_file"
    return 0
  fi

  # Fallback: map by title (for parent beads / legacy)
  local title
  title=$(bd show "$bead_id" --json 2>/dev/null | \
    python3 -c "import json,sys; d=json.load(sys.stdin); print(d[0]['title'] if d else '')" 2>/dev/null || echo "")

  case "$title" in
    *"TypeDB Client"*)     spec_file="${rel_spec_dir}/block-1-typedb-client.md" ;;
    *"Schema"*"CLI"*)      spec_file="${rel_spec_dir}/block-2-schema-cli.md" ;;
    *"CDC Pipeline"*)      spec_file="${rel_spec_dir}/block-3-cdc-pipeline.md" ;;
    *"Query Router"*)      spec_file="${rel_spec_dir}/block-4-query-router.md" ;;
    *"Extraction"*)        spec_file="${rel_spec_dir}/block-5-extraction.md" ;;
    *"Research Graph"*)    spec_file="${rel_spec_dir}/block-6-research-api.md" ;;
    *"Frontend"*)          spec_file="${rel_spec_dir}/block-7-frontend.md" ;;
  esac

  echo "$spec_file"
}

# ── Create worktree branch for a block ──
create_worktree() {
  local bead_id="$1"
  local branch_name="kg/${bead_id}"
  local worktree_path="${WORKTREE_BASE}/${bead_id}"

  if [[ -d "$worktree_path" ]]; then
    log "  Worktree already exists: $worktree_path"
    # Rebase onto main to pick up new reference docs and review feedback
    (cd "$worktree_path" && git rebase "$MAIN_BRANCH" >/dev/null 2>&1) || true
    echo "$worktree_path"
    return 0
  fi

  cd "$PROJECT_DIR"
  git branch "$branch_name" "$MAIN_BRANCH" 2>/dev/null || true
  git worktree add "$worktree_path" "$branch_name" >/dev/null 2>&1

  echo "$worktree_path"
}

# ── Count review cycles for a bead (by counting log files) ──
count_review_cycles() {
  local bead_id="$1"
  local count
  count=$(ls "${LOG_DIR}/${bead_id}-review-"*.log 2>/dev/null | wc -l)
  echo "$count"
}

# ── Check if bead has exceeded max review cycles (needs re-evaluation) ──
should_retry() {
  local bead_id="$1"
  local cycles
  cycles=$(count_review_cycles "$bead_id")
  if [[ "$cycles" -ge "$MAX_REVIEW_CYCLES" ]]; then
    log "  STALLED: $bead_id has $cycles review cycles (max $MAX_REVIEW_CYCLES) — needs re-evaluation"
    bd update "$bead_id" --status open \
      --notes "STALLED after $cycles review cycles. Spec/review criteria need re-evaluation before retrying." \
      2>/dev/null || true
    OUTCOME_LOG[$bead_id]="STALLED ($cycles cycles)"
    return 1  # do NOT retry
  fi
  return 0  # ok to retry
}

# ── Remove worktree ──
remove_worktree() {
  local bead_id="$1"
  local worktree_path="${WORKTREE_BASE}/${bead_id}"
  local branch_name="kg/${bead_id}"

  cd "$PROJECT_DIR"
  git worktree remove "$worktree_path" --force 2>/dev/null || true
  git branch -d "$branch_name" 2>/dev/null || true
}

# ── Spawn implementation agent ──
spawn_implement() {
  local bead_id="$1"
  local spec_file="$2"
  local worktree_path="$3"
  local log_file="${LOG_DIR}/${bead_id}-implement-$(date '+%Y%m%d-%H%M%S').log"

  # Check for review feedback (re-queue cycle)
  # Review files are written to PROJECT_DIR by the review agent — copy to worktree
  local review_file="specs/reviews/${bead_id}-review.md"
  local review_context=""
  local main_review="${PROJECT_DIR}/${review_file}"
  if [[ -f "$main_review" ]]; then
    mkdir -p "${worktree_path}/specs/reviews"
    cp "$main_review" "${worktree_path}/${review_file}"
    review_context="

IMPORTANT: This is a re-implementation cycle. Previous review feedback is at:
\`${review_file}\`
Read the review file FIRST and address ALL issues marked in 'Critical Issues' before proceeding."
  fi

  local prompt
  prompt="$(cat <<PROMPT
You are implementing a component of the Veracity Knowledge Graph system.

# Implementation Task

## Bead ID: ${bead_id}
## Branch: kg/${bead_id}
## Spec file: ${spec_file}
${review_context}

## MANDATORY: Read These First

Before writing ANY code, you MUST read these reference documents:

1. \`docs/reference/typedb-driver-3.8.1-api.md\` — **CRITICAL** Rust API: correct type names, method signatures, imports
2. \`docs/reference/typedb-3x-syntax-guide.md\` — TypeDB 3.x syntax (VERY different from 2.x)
3. \`docs/reference/typedb-skill.md\` — Complete TypeDB patterns, functions, schema definitions
4. \`schemas/typedb/veracity-schema.tql\` — The actual Veracity schema
5. \`schemas/typedb/veracity-functions.tql\` — The inference functions
6. \`${spec_file}\` — The spec for what to build

## TypeDB 3.x Critical Syntax Rules

- **INSERT with existing entities**: \`match \$user isa user, has user-id \$uid; \$uid == "abc"; insert ...;\`
- **DELETE**: \`delete \$var;\` — NOT \`delete \$var isa type;\`
- **Relations in MATCH**: \`\$rel isa rel-type, links (role: \$entity);\`
- **Schema DEFINE**: \`define entity X\` — NOT \`define X sub entity\`
- **Function calls**: \`let \$result = function-name(\$arg);\` inside match — NOT \`function: name(args)\`
- **No standalone get**: Use \`match ... select \$var;\` or just \`match ...;\`

## Security: Multi-Tenancy Boundary

- \`ScopedQuery::new()\` must be \`pub(crate)\`, NOT \`pub\`
- All query creation goes through \`QueryBuilder::for_user()\`
- User-id filter: \`\$user isa user, has user-id \$uid; \$uid == "<user_id>";\`
- \`SchemaQuery\` is the only type that doesn't need user-id

## Coding Standards

- Use \`thiserror\` for errors, \`tracing\` for logging
- All public items need doc comments
- NEVER hardcode credentials — use config/env vars
- NEVER modify \`schemas/typedb/*.tql\` or \`docker-compose.yml\`

## Steps

1. Read ALL reference docs listed above
2. Read the spec file completely
3. Read referenced design docs and existing code patterns
4. Implement the changes
5. Run \`cargo check\` to verify compilation
6. Run \`cargo test\` if you wrote tests
7. Commit: \`git add -A && git commit -m "Implement: <block title> (${bead_id})"\`
8. Push: \`git push origin kg/${bead_id}\`
9. Run: \`bd update ${bead_id} --notes "Implementation complete, ready for review"\`

If you hit blockers:
  \`bd update ${bead_id} --notes "BLOCKED: <description>"\`
PROMPT
)"

  # Circuit breaker — stop retrying after MAX_REVIEW_CYCLES
  if ! should_retry "$bead_id"; then
    return 1
  fi

  if $DRY_RUN; then
    log "  [DRY RUN] Would spawn implement agent for $bead_id"
    return 0
  fi

  log "  Spawning implement agent → $log_file"
  bd update "$bead_id" --status in_progress 2>/dev/null || true

  if is_claude_model "$IMPLEMENT_MODEL"; then
    (cd "$worktree_path" && unset CLAUDECODE && echo "$prompt" | claude -p \
      --model "$IMPLEMENT_MODEL" \
      --output-format text \
      --permission-mode bypassPermissions \
      --allowedTools "Read Glob Grep Bash Write Edit") \
      > "$log_file" 2>&1 &
  else
    (cd "$worktree_path" && opencode run \
      -m "$IMPLEMENT_MODEL" \
      --title "KG Implement: ${bead_id}" \
      "$prompt") \
      > "$log_file" 2>&1 &
  fi

  local pid=$!
  RUNNING_PIDS[$bead_id]=$pid
  RUNNING_PHASES[$bead_id]="implement"
  RUNNING_BRANCHES[$bead_id]="kg/${bead_id}"
  RUNNING_START_TIMES[$bead_id]=$(date +%s)

  local cycles
  cycles=$(count_review_cycles "$bead_id")
  log "  Agent PID: $pid (review cycle $cycles)"
}

# ── Spawn review agent (Claude Code CLI) ──
spawn_review() {
  local bead_id="$1"
  local spec_file="$2"
  local worktree_path="$3"
  local log_file="${LOG_DIR}/${bead_id}-review-$(date '+%Y%m%d-%H%M%S').log"
  local review_file="${REVIEW_DIR}/${bead_id}-review.md"

  local prompt
  prompt="$(cat <<PROMPT
You are reviewing a Knowledge Graph implementation block for the Veracity project.

# Code Review Task

## Bead ID: ${bead_id}
## Branch: kg/${bead_id}
## Spec file: ${spec_file}

## Review Checklist

### 1. TypeDB Query Correctness
- All queries use TypeDB 3.x syntax (NOT 2.x — \`define entity X\` not \`define X sub entity\`)
- All queries include \`\\\$thing has user-id \\\$uid; \\\$uid == \\\$user_id;\` for multi-tenancy
- Relation inserts include all required roles
- Attribute ownership matches \`schemas/typedb/veracity-schema.tql\`
- Functions called match signatures in \`schemas/typedb/veracity-functions.tql\`

### 2. Security
- No SQL/TypeQL injection — parameterized queries only
- No hardcoded credentials
- User isolation enforced at every query path
- No information leakage between users

### 3. Architecture Alignment
- Read the spec file and design docs referenced — verify implementation matches
- Rust patterns match existing codebase (check \`crates/core/\` and \`crates/api/\`)
- Error types use \`thiserror\`, not string errors
- Async patterns correct (no blocking in async context)
- Connection pooling used (not per-request connections)

### 4. Code Quality
- No unwrap() on fallible operations (use \`?\` or explicit error handling)
- No TODO/FIXME left unaddressed without explanation
- Tests exist for critical paths
- Logging uses \`tracing\` macros

## Steps

1. Read the spec file at \`${spec_file}\` to understand what was supposed to be built
2. Read all changed files: \`git diff ${MAIN_BRANCH}...HEAD --name-only\`
3. Review each changed file against the review checklist above
4. Write your review to: \`${review_file}\` in this format:
   \`\`\`
   ## Review: <block name>
   ### Status: PASS | NEEDS_CHANGES
   ### Critical Issues (must fix)
   - [ ] Issue description with file:line reference
   ### Warnings (should fix)
   - [ ] Warning description
   ### Notes (optional improvements)
   - Observation
   \`\`\`
5. Based on your review:
   - If PASS: run \`bd update ${bead_id} --notes "Review PASSED"\`
   - If NEEDS_CHANGES: run \`bd update ${bead_id} --notes "Review: NEEDS_CHANGES — see ${review_file}"\`
PROMPT
)"

  if $DRY_RUN; then
    log "  [DRY RUN] Would spawn review: claude -p --model $REVIEW_MODEL (dir: $worktree_path)"
    return 0
  fi

  log "  Spawning review agent (Claude Code / ${REVIEW_MODEL}) → $log_file"

  (cd "$worktree_path" && unset CLAUDECODE && echo "$prompt" | claude -p \
    --model "$REVIEW_MODEL" \
    --output-format text \
    --permission-mode bypassPermissions \
    --allowedTools "Read Glob Grep Bash(git:*) Bash(bd:*) Write Edit") \
    > "$log_file" 2>&1 &

  local pid=$!
  RUNNING_PIDS[$bead_id]=$pid
  RUNNING_PHASES[$bead_id]="review"
  RUNNING_START_TIMES[$bead_id]=$(date +%s)

  log "  Review PID: $pid"
}

# ── Merge branch back to main ──
merge_branch() {
  local bead_id="$1"
  local branch_name="kg/${bead_id}"

  cd "$PROJECT_DIR"
  log "  Merging $branch_name → $MAIN_BRANCH"

  # Pre-emptively move aside untracked files that might conflict
  # (review files copied to worktrees, lock files, etc.)
  local untracked
  untracked=$(git ls-files --others --exclude-standard -- specs/reviews/ .beads/ 2>/dev/null || true)
  if [[ -n "$untracked" ]]; then
    while IFS= read -r file; do
      [[ -z "$file" || ! -f "$file" ]] && continue
      mv "$file" "${file}.swarm-bak" 2>/dev/null || rm -f "$file"
      log "  Moved aside untracked: $file"
    done <<< "$untracked"
  fi

  # Attempt merge
  local merge_output
  if merge_output=$(git merge "$branch_name" --no-ff -m "Merge: ${branch_name} — KG implementation block" 2>&1); then
    log "  Merge successful"
    remove_worktree "$bead_id"
  else
    # Content conflicts — abort merge, mark bead, don't crash orchestrator
    log_err "  Merge conflict — aborting merge, manual resolution needed"
    log_err "  $merge_output"
    git merge --abort 2>/dev/null || true
    bd update "$bead_id" --notes "MERGE_CONFLICT: Review passed but merge to main has content conflicts. Resolve manually." 2>/dev/null || true
    OUTCOME_LOG[$bead_id]="MERGE_CONFLICT"
    # Restore backed-up files
    while IFS= read -r file; do
      [[ -z "$file" || ! -f "${file}.swarm-bak" ]] && continue
      mv "${file}.swarm-bak" "$file" 2>/dev/null || true
    done <<< "$untracked"
    return 1
  fi

  # Clean up backup files
  find specs/reviews/ .beads/ -name '*.swarm-bak' -delete 2>/dev/null || true
}

# ── Drain review queue (spawn queued reviews if slots are available) ──
drain_review_queue() {
  set +u
  local new_queue=()
  for entry in "${REVIEW_QUEUE[@]}"; do
    local bid="${entry%%|*}"
    local rest="${entry#*|}"
    local spec="${rest%%|*}"
    local wt="${rest#*|}"
    local running_reviews
    running_reviews=$(count_running_review)
    if [[ $running_reviews -lt $MAX_REVIEW_AGENTS ]]; then
      log "  Dequeuing review for $bid ($running_reviews/${MAX_REVIEW_AGENTS} review slots)"
      spawn_review "$bid" "$spec" "$wt"
    else
      new_queue+=("$entry")
    fi
  done
  REVIEW_QUEUE=("${new_queue[@]}")
  set -u
}

# ── Check completed agents ──
check_completions() {
  set +u
  local bead_id
  for bead_id in "${!RUNNING_PIDS[@]}"; do
    local pid="${RUNNING_PIDS[$bead_id]}"
    local phase="${RUNNING_PHASES[$bead_id]}"

    # Check if process is still running
    if kill -0 "$pid" 2>/dev/null; then
      continue
    fi

    # Process completed — check exit code
    if wait "$pid" 2>/dev/null; then
      local exit_code=0
    else
      local exit_code=$?
    fi

    # Calculate elapsed time
    local start_time="${RUNNING_START_TIMES[$bead_id]:-0}"
    local elapsed=$(( $(date +%s) - start_time ))
    local elapsed_str="${elapsed}s"
    if [[ $elapsed -ge 60 ]]; then
      elapsed_str="$((elapsed / 60))m$((elapsed % 60))s"
    fi

    log "Agent completed: $bead_id (phase=$phase, exit=$exit_code, elapsed=$elapsed_str)"

    if [[ "$phase" == "implement" ]]; then
      if [[ $exit_code -eq 0 ]]; then
        # Implementation done — spawn review (or queue if at capacity)
        local spec_file
        spec_file=$(get_spec_file "$bead_id")
        local worktree_path="${WORKTREE_BASE}/${bead_id}"
        local running_reviews
        running_reviews=$(count_running_review)
        if [[ $running_reviews -lt $MAX_REVIEW_AGENTS ]]; then
          log "  Implementation succeeded, spawning review..."
          spawn_review "$bead_id" "$spec_file" "$worktree_path"
        else
          log "  Implementation succeeded, queuing review (${running_reviews}/${MAX_REVIEW_AGENTS} review slots full)"
          REVIEW_QUEUE+=("${bead_id}|${spec_file}|${worktree_path}")
          # Free the PID slot so it doesn't block implement slots
          unset "RUNNING_PIDS[$bead_id]"
          unset "RUNNING_PHASES[$bead_id]"
          unset "RUNNING_START_TIMES[$bead_id]"
        fi
      else
        log_err "  Implementation failed (exit=$exit_code)"
        bd update "$bead_id" --notes "Implementation agent failed with exit code $exit_code" 2>/dev/null || true
        unset "RUNNING_PIDS[$bead_id]"
        unset "RUNNING_PHASES[$bead_id]"
      fi

    elif [[ "$phase" == "review" ]]; then
      local review_file="${REVIEW_DIR}/${bead_id}-review.md"
      local review_status="UNKNOWN"

      if [[ -f "$review_file" ]]; then
        review_status=$(grep -oP '### Status: \K\w+' "$review_file" 2>/dev/null || echo "UNKNOWN")
      fi

      local cycles
      cycles=$(count_review_cycles "$bead_id")

      if [[ "$review_status" == "PASS" ]]; then
        log "  Review PASSED — merging and closing (after $cycles cycles)"
        if merge_branch "$bead_id"; then
          bd close "$bead_id" --reason "Implementation complete, review passed" 2>/dev/null || true
          OUTCOME_LOG[$bead_id]="PASSED (cycle $cycles)"
        fi
      elif [[ "$review_status" == "NEEDS_CHANGES" ]]; then
        log "  Review NEEDS_CHANGES — re-queuing for fix cycle ($cycles/$MAX_REVIEW_CYCLES)"
        bd update "$bead_id" --status open --notes "Re-queued: review feedback at $review_file" 2>/dev/null || true
        OUTCOME_LOG[$bead_id]="NEEDS_CHANGES (cycle $cycles)"
      else
        log "  Review status unclear ($review_status) — manual intervention needed"
        bd update "$bead_id" --notes "Review completed but status unclear — check $review_file" 2>/dev/null || true
        OUTCOME_LOG[$bead_id]="UNCLEAR ($review_status)"
      fi

      unset "RUNNING_PIDS[$bead_id]"
      unset "RUNNING_PHASES[$bead_id]"
    fi
  done
  set -u
}

# ── Count running agents (total, implement, review) ──
count_running() {
  set +u; local n=${#RUNNING_PIDS[@]}; set -u
  echo "$n"
}

count_running_implement() {
  set +u
  local n=0
  for bid in "${!RUNNING_PHASES[@]}"; do
    [[ "${RUNNING_PHASES[$bid]}" == "implement" ]] && n=$((n + 1))
  done
  set -u
  echo "$n"
}

count_running_review() {
  set +u
  local n=0
  for bid in "${!RUNNING_PHASES[@]}"; do
    [[ "${RUNNING_PHASES[$bid]}" == "review" ]] && n=$((n + 1))
  done
  set -u
  echo "$n"
}

# ── Discover molecule root (called once at startup) ──
discover_mol_root() {
  MOL_ROOT="${KG_MOL_ROOT:-}"
  if [[ -z "$MOL_ROOT" ]]; then
    MOL_ROOT=$(bd list --title "mol-kg-impl" --type epic --json --flat 2>/dev/null | \
      python3 -c "import json,sys; data=json.load(sys.stdin); print(data[0]['id'] if data else '')" 2>/dev/null || echo "")
  fi
  if [[ -z "$MOL_ROOT" ]]; then
    log_err "Cannot find mol-kg-impl root bead. Run setup.sh first."
    exit 1
  fi
  log "Molecule root:  $MOL_ROOT"
}

# ── Helper: filter KG beads from JSON array on stdin ──
# Includes both direct children of MOL_ROOT and grandchildren (sub-tasks)
# Uses full bead list to discover hierarchy, then filters stdin items
_filter_kg_beads() {
  # Save piped stdin and full bead list to temp files for Python to process
  local input_file all_beads_file
  input_file=$(mktemp)
  all_beads_file=$(mktemp)
  cat > "$input_file"
  bd list --all --json --flat 2>/dev/null > "$all_beads_file" || echo "[]" > "$all_beads_file"

  python3 - "$input_file" "$all_beads_file" "${MOL_ROOT}" << 'PYEOF'
import json, sys

try:
    input_path = sys.argv[1]
    all_beads_path = sys.argv[2]
    mol_root = sys.argv[3]

    with open(input_path) as f:
        data = json.load(f)
    with open(all_beads_path) as f:
        all_beads = json.load(f)

    # Build hierarchy from full bead list
    direct_children = set()
    for item in all_beads:
        if item.get('parent', '') == mol_root and item.get('id', ''):
            direct_children.add(item['id'])

    # Identify which direct children have sub-tasks
    has_subtasks = set()
    for item in all_beads:
        parent = item.get('parent', '')
        if parent in direct_children and item.get('issue_type') != 'epic':
            has_subtasks.add(parent)

    # Output grandchildren (sub-tasks) that are in the input
    for item in data:
        bid = item.get('id', '')
        parent = item.get('parent', '')
        if bid and parent in direct_children and parent in has_subtasks and item.get('issue_type') != 'epic':
            print(bid)

    # Output direct children that have NO sub-tasks and are in the input
    for item in data:
        bid = item.get('id', '')
        if (bid and bid in direct_children
            and bid not in has_subtasks
            and item.get('issue_type') != 'epic'):
            print(bid)
except:
    pass
PYEOF

  rm -f "$input_file" "$all_beads_file"
}

# ── Get actionable KG beads (ready + orphaned in_progress) ──
get_ready_beads() {
  # Ready beads (open, no blockers)
  local ready
  ready=$(bd ready --json 2>/dev/null | _filter_kg_beads)

  # In-progress beads (orphaned from crashed runs — orchestrator will re-adopt)
  local in_progress
  in_progress=$(bd list -s in_progress --json --flat 2>/dev/null | _filter_kg_beads)

  # Combine and deduplicate
  { echo "$ready"; echo "$in_progress"; } | sort -u | grep -v '^$' || true
}

# ── Count non-closed KG beads (children of molecule root) ──
count_open_kg_beads() {
  bd list --all --json --flat 2>/dev/null | \
    python3 -c "
import json, sys
try:
    data = json.load(sys.stdin)
    count = sum(1 for item in data
                if item.get('parent') == '${MOL_ROOT}'
                and item.get('issue_type') != 'epic'
                and item.get('status') not in ('closed',))
    print(count)
except:
    print(0)
" 2>/dev/null || echo "0"
}

# ── Main loop ──
main() {
  log "=========================================="
  log "Veracity KG Swarm Orchestrator"
  log "=========================================="
  log "Project:        $PROJECT_DIR"
  log "Implement:      $IMPLEMENT_MODEL (max $MAX_IMPLEMENT_AGENTS parallel)"
  log "Review:         $REVIEW_MODEL (max $MAX_REVIEW_AGENTS parallel)"
  log "Max cycles:     $MAX_REVIEW_CYCLES (stalls after this)"
  log "Poll interval:  ${POLL_INTERVAL}s"
  log "Dry run:        $DRY_RUN"
  log "=========================================="

  discover_mol_root

  while true; do
    # Check for completed agents and drain review queue
    check_completions
    drain_review_queue

    # Count running implement agents (reviews have their own cap)
    local running_impl
    running_impl=$(count_running_implement)
    local impl_slots=$(( MAX_IMPLEMENT_AGENTS - running_impl ))

    if [[ $impl_slots -le 0 ]]; then
      local running_rev
      running_rev=$(count_running_review)
      log "All implement slots full ($running_impl impl + $running_rev review), waiting..."
      sleep "$POLL_INTERVAL"
      continue
    fi

    # Get ready beads
    local ready_beads
    ready_beads=$(get_ready_beads)

    if [[ -z "$ready_beads" ]]; then
      # Check if anything is still running or queued
      local running_total
      running_total=$(count_running)
      set +u; local queued=${#REVIEW_QUEUE[@]}; set -u
      if [[ $running_total -eq 0 && $queued -eq 0 ]]; then
        log "No ready beads and no running agents."
        if $RUN_ONCE; then
          log "Run-once mode — exiting."
          break
        fi
        # Check if all KG beads are closed (using molecule parent, not labels)
        local remaining
        remaining=$(count_open_kg_beads)
        if [[ "$remaining" == "0" ]]; then
          log "All KG beads closed — swarm complete!"
          break
        else
          log "  $remaining KG beads still open/in-progress, waiting..."
        fi
      fi
      sleep "$POLL_INTERVAL"
      continue
    fi

    # Spawn agents for ready beads (up to available slots)
    local spawned=0
    while IFS= read -r bead_id; do
      [[ -z "$bead_id" ]] && continue
      [[ $spawned -ge $impl_slots ]] && break

      # Skip if already running
      if [[ -n "${RUNNING_PIDS[$bead_id]+x}" ]]; then
        continue
      fi

      log "Processing: $bead_id"

      # Get spec file (relative path — works in both main checkout and worktrees)
      local spec_file
      spec_file=$(get_spec_file "$bead_id")
      if [[ -z "$spec_file" || ! -f "${PROJECT_DIR}/${spec_file}" ]]; then
        log_err "  No spec file found for $bead_id — skipping"
        bd update "$bead_id" --notes "BLOCKED: No spec file found. Expected: $spec_file" 2>/dev/null || true
        continue
      fi

      # Create worktree (skip in dry-run)
      local worktree_path="${WORKTREE_BASE}/${bead_id}"
      if ! $DRY_RUN; then
        worktree_path=$(create_worktree "$bead_id")
        if [[ -z "$worktree_path" ]]; then
          log_err "  Failed to create worktree for $bead_id"
          continue
        fi
      fi

      # Spawn (skip if circuit breaker tripped)
      if spawn_implement "$bead_id" "$spec_file" "$worktree_path"; then
        spawned=$((spawned + 1))
      fi

    done <<< "$ready_beads"

    if [[ $spawned -gt 0 ]]; then
      local running_rev
      running_rev=$(count_running_review)
      log "Spawned $spawned implement agents ($((running_impl + spawned)) impl + $running_rev review active)"
    fi

    if $RUN_ONCE; then
      if [[ $spawned -gt 0 ]]; then
        log "Run-once mode — waiting for spawned agents to complete..."
        local poll_count=0
        while true; do
          check_completions
          drain_review_queue
          local still_running
          still_running=$(count_running)
          set +u; local queued=${#REVIEW_QUEUE[@]}; set -u
          [[ $still_running -eq 0 && $queued -eq 0 ]] && break

          # Progress report every 2 poll intervals
          poll_count=$((poll_count + 1))
          if (( poll_count % 2 == 0 )); then
            log "  Still running: $still_running agent(s)..."
            set +u
            for bid in "${!RUNNING_PIDS[@]}"; do
              local rpid="${RUNNING_PIDS[$bid]}"
              local rphase="${RUNNING_PHASES[$bid]}"
              local rstart="${RUNNING_START_TIMES[$bid]:-0}"
              local relapsed=$(( $(date +%s) - rstart ))
              local log_file="${LOG_DIR}/${bid}-${rphase}-"*.log
              local log_size
              log_size=$(wc -c < $(ls -t ${LOG_DIR}/${bid}-${rphase}-*.log 2>/dev/null | head -1) 2>/dev/null || echo 0)
              log "    $bid ($rphase, ${relapsed}s, ${log_size} bytes written)"
            done
            set -u
          fi

          sleep "$POLL_INTERVAL"
        done
      fi
      log "Run-once mode — done."
      break
    fi

    sleep "$POLL_INTERVAL"
  done

  # Print summary
  local total_elapsed=$(( $(date +%s) - ORCHESTRATOR_START ))
  local total_str="${total_elapsed}s"
  if [[ $total_elapsed -ge 60 ]]; then
    total_str="$((total_elapsed / 60))m$((total_elapsed % 60))s"
  fi

  log "=========================================="
  log "Summary (elapsed: $total_str)"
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

main
