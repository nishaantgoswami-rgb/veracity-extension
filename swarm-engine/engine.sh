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
SWARM_MAX_INNER_CYCLES="${SWARM_MAX_INNER_CYCLES:-3}"
SWARM_POLL_INTERVAL="${SWARM_POLL_INTERVAL:-30}"
SWARM_MAX_RETRIES="${SWARM_MAX_RETRIES:-3}"
SWARM_MAX_QA_RETRIES="${SWARM_MAX_QA_RETRIES:-1}"
SWARM_BACKOFF_INITIAL="${SWARM_BACKOFF_INITIAL:-30}"
SWARM_BACKOFF_MAX="${SWARM_BACKOFF_MAX:-600}"
SWARM_PROBE_INTERVAL="${SWARM_PROBE_INTERVAL:-900}"  # 15 min between probes
SWARM_SPEC_VALIDATION="${SWARM_SPEC_VALIDATION:-warn}"  # "strict" | "warn" | "off"
SWARM_SHARED_TARGET_DIR="${SWARM_SHARED_TARGET_DIR:-}"  # shared CARGO_TARGET_DIR across worktrees (reduces CPU on Rust projects)
SWARM_MAX_BEAD_SPAWNS="${SWARM_MAX_BEAD_SPAWNS:-12}"  # Park bead after this many total spawns
SWARM_AGENT_TIMEOUT="${SWARM_AGENT_TIMEOUT:-600}"      # Kill agent after N seconds with 0-byte log (10 min)
SWARM_AGENT_LIVENESS_GRACE="${SWARM_AGENT_LIVENESS_GRACE:-120}" # Grace period before liveness checks kick in (2 min)

SWARM_IMPLEMENT_PROVIDER="${SWARM_IMPLEMENT_PROVIDER:-minimax}"
SWARM_IMPLEMENT_MODEL="${SWARM_IMPLEMENT_MODEL:-MiniMax-M2.7-highspeed}"
SWARM_IMPLEMENT_HARNESS="${SWARM_IMPLEMENT_HARNESS:-pi}"  # "pi" or "minimax-direct"
SWARM_REVIEW_PROVIDER="${SWARM_REVIEW_PROVIDER:-minimax}"
SWARM_REVIEW_MODEL="${SWARM_REVIEW_MODEL:-MiniMax-M2.7-highspeed}"
SWARM_REVIEW_HARNESS="${SWARM_REVIEW_HARNESS:-pi}"        # "pi" or "minimax-direct"
SWARM_QA_PROVIDER="${SWARM_QA_PROVIDER:-claude}"
SWARM_QA_MODEL="${SWARM_QA_MODEL:-sonnet}"
SWARM_ESCALATION_PROVIDER="${SWARM_ESCALATION_PROVIDER:-claude}"
SWARM_ESCALATION_MODEL="${SWARM_ESCALATION_MODEL:-opus}"
SWARM_MAX_ESCALATION_AGENTS="${SWARM_MAX_ESCALATION_AGENTS:-1}"

SWARM_SKILLS="${SWARM_SKILLS:-auto}"                # "auto" to detect, or space-separated skill names
SWARM_SKILLS_DIR="${SWARM_SKILLS_DIR:-.claude/skills}"  # Agent Skills standard directory

SWARM_MERGE_MSG="${SWARM_MERGE_MSG:-Merge: %BRANCH% — %PROJECT% block}"

# Event sinks (comma-separated: jsonl,webhook)
SWARM_EVENT_SINKS="${SWARM_EVENT_SINKS:-jsonl}"
SWARM_EVENT_WEBHOOK_URL="${SWARM_EVENT_WEBHOOK_URL:-}"  # Optional: URL to POST events to

DRY_RUN="${DRY_RUN:-false}"
RUN_ONCE="${RUN_ONCE:-false}"
MAIN_BRANCH="${MAIN_BRANCH:-main}"

# Directories (derived from PROJECT_DIR)
SWARM_DIR="${PROJECT_DIR}/.swarm"
LOG_DIR="${PROJECT_DIR}/.swarm/logs"
WORKTREE_BASE="${PROJECT_DIR}/.swarm/worktrees"
REVIEW_DIR="${PROJECT_DIR}/${SWARM_REVIEW_DIR}"
PROMPT_DIR="${PROJECT_DIR}/${SWARM_PROMPT_DIR}"
FILE_LOCKS_PATH="${PROJECT_DIR}/.swarm/file-locks.json"
MERGE_QUEUE_PATH="${PROJECT_DIR}/.swarm/merge-queue.json"
SWARM_EVENTS_FILE="${SWARM_DIR}/events.jsonl"

# Source cognee client if available (co-located with engine)
COGNEE_CLIENT="${ENGINE_DIR:-${PROJECT_DIR}/engine}/cognee.sh"
if [[ -f "$COGNEE_CLIENT" ]]; then
  source "$COGNEE_CLIENT"
fi

# Source event type constants (co-located with engine)
EVENTS_SH="${ENGINE_DIR:-${PROJECT_DIR}/engine}/events.sh"
if [[ -f "$EVENTS_SH" ]]; then
  source "$EVENTS_SH"
fi

# Source supervisor wrapper (observe → diagnose → act feedback loop)
SUPERVISOR_SH="${ENGINE_DIR:-${PROJECT_DIR}/engine}/supervisor.sh"
if [[ -f "$SUPERVISOR_SH" ]]; then
  source "$SUPERVISOR_SH"
fi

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
declare -A ESCALATION_ATTEMPTED=()      # bead_id → 1 (prevents double-escalation)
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

# Emit a structured JSON event to events.jsonl
# Usage: _emit_event <event_type> [key=value ...]
# Example: _emit_event "$EVT_SPAWN_IMPLEMENT" bead_id=Yojak-sqe2.1.1 lane=1 worktree_path=/tmp/wt
_emit_event() {
  # Guard: skip if jq not available (fail-open)
  command -v jq >/dev/null 2>&1 || return 0
  # Guard: skip if events file not configured
  [[ -z "${SWARM_EVENTS_FILE:-}" ]] && return 0

  local event_type="$1"; shift

  # Build payload from key=value pairs
  local payload="{}"
  for kv in "$@"; do
    local key="${kv%%=*}"
    local val="${kv#*=}"
    # Quote strings, leave numbers/booleans unquoted
    if [[ "$val" =~ ^[0-9]+$ ]] || [[ "$val" == "true" ]] || [[ "$val" == "false" ]]; then
      payload=$(echo "$payload" | jq --arg k "$key" --argjson v "$val" '. + {($k): $v}')
    else
      payload=$(echo "$payload" | jq --arg k "$key" --arg v "$val" '. + {($k): $v}')
    fi
  done

  # Get molecule root (use MOL_ROOT if set, otherwise fallback)
  local mol_root="${MOL_ROOT:-unknown}"

  # Build full event envelope (compact single-line JSON)
  local event
  event=$(jq -cn \
    --arg id "$(uuidgen 2>/dev/null || cat /proc/sys/kernel/random/uuid 2>/dev/null || echo "evt-$(date +%s)-$$")" \
    --arg ts "$(date -u '+%Y-%m-%dT%H:%M:%SZ')" \
    --arg type "$event_type" \
    --arg mol "$mol_root" \
    --argjson payload "$payload" \
    '{id: $id, ts: $ts, type: $type, mol_root: $mol, payload: $payload}')

  # Atomic append: write to temp file, then append
  local tmp_event="${SWARM_EVENTS_FILE}.tmp.$$"
  echo "$event" > "$tmp_event" 2>/dev/null && \
    cat "$tmp_event" >> "$SWARM_EVENTS_FILE" 2>/dev/null
  rm -f "$tmp_event" 2>/dev/null

  # Optional sinks: postgres
  if [[ "${SWARM_EVENT_SINKS:-jsonl}" == *postgres* ]]; then
    _sink_postgres "$event" &  # Non-blocking
  fi

  # Webhook sink (fire-and-forget)
  if [[ "${SWARM_EVENT_SINKS:-jsonl}" == *webhook* ]]; then
    _sink_webhook "$event" &  # Non-blocking
  fi

  return 0  # Never fail — events are best-effort
}

# Sink events to PostgreSQL via psql
# Requires DATABASE_URL to be set
# Fails silently if DATABASE_URL unset or psql unavailable
_sink_postgres() {
  local event_json="$1"
  [[ -z "${DATABASE_URL:-}" ]] && return 0

  # Guard: skip if psql not available
  command -v psql >/dev/null 2>&1 || return 0

  # Extract fields from JSON
  local event_type ts mol_root bead_id lane cycle phase payload
  event_type=$(echo "$event_json" | jq -r '.type // ""')
  ts=$(echo "$event_json" | jq -r '.ts // ""')
  mol_root=$(echo "$event_json" | jq -r '.mol_root // ""')
  bead_id=$(echo "$event_json" | jq -r '.payload.bead_id // ""')
  lane=$(echo "$event_json" | jq -r '.payload.lane // 0')
  cycle=$(echo "$event_json" | jq -r '.payload.cycle // 0')
  phase=$(echo "$event_json" | jq -r '.payload.phase // ""')
  payload=$(echo "$event_json" | jq -c '.payload // {}')

  psql "$DATABASE_URL" -q \
    -v "evt_type=$event_type" \
    -v "evt_ts=$ts" \
    -v "evt_mol=$mol_root" \
    -v "evt_bead=$bead_id" \
    -v "evt_lane=$lane" \
    -v "evt_cycle=$cycle" \
    -v "evt_phase=$phase" \
    -v "evt_payload=$payload" \
    -c "INSERT INTO swarm_events (event_type, ts, mol_root, bead_id, lane, cycle, phase, payload)
        VALUES (:'evt_type', :'evt_ts'::timestamptz, :'evt_mol', NULLIF(:'evt_bead',''), NULLIF(:'evt_lane'::int,0), NULLIF(:'evt_cycle'::int,0), NULLIF(:'evt_phase',''), :'evt_payload'::jsonb)" \
    >/dev/null 2>&1 || true
}

# ── Webhook sink: POST event JSON to a webhook URL (fire-and-forget)
_sink_webhook() {
  local event_json="$1"
  local url="${SWARM_EVENT_WEBHOOK_URL:-}"
  [[ -z "$url" ]] && return 0

  # Fire-and-forget POST with short timeout
  curl -s -X POST \
    -H "Content-Type: application/json" \
    -d "$event_json" \
    --max-time 5 \
    --connect-timeout 2 \
    "$url" >/dev/null 2>&1 || true
}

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

  # Use the project's spec hook to resolve spec path (supports non-ID naming)
  local spec_rel=""
  if declare -f swarm_get_spec_file >/dev/null 2>&1; then
    spec_rel=$(swarm_get_spec_file "$bead_id" 2>/dev/null || true)
  fi
  local spec_path=""
  if [[ -n "$spec_rel" ]]; then
    spec_path="${PROJECT_DIR}/${spec_rel}"
  else
    # Fallback: direct ID-based path
    spec_path="${PROJECT_DIR}/.swarm/specs/${bead_id}.md"
  fi
  local combined="$desc"
  if [[ -f "$spec_path" ]]; then
    combined="${desc}"$'\n'"$(cat "$spec_path")"
  fi

  if [[ -z "$desc" ]] && [[ ! -f "$spec_path" ]]; then
    warnings+=("no description")
  fi

  # ── Schema: require "Target File" and "What To Do" sections ──
  if [[ -f "$spec_path" ]]; then
    if ! grep -qiE '## Target File|## Target' "$spec_path" 2>/dev/null; then
      warnings+=("missing '## Target File' section")
    fi
    if ! grep -qiE '## What To Do|## Steps|## What to do' "$spec_path" 2>/dev/null; then
      warnings+=("missing '## What To Do' section")
    fi
  fi

  # ── Extract file paths from spec ──
  # Match paths with at least one directory separator (full paths), OR backtick-wrapped paths
  local target_files
  target_files=$(echo "$combined" | grep -oE '[A-Za-z0-9_./-]+/[A-Za-z0-9_./-]+\.(rs|yml|yaml|toml|ts|tsx|js|jsx|py|sh|json|sql|lock|cfg|conf|Dockerfile)' 2>/dev/null | \
    grep -vE '^(cargo|Cargo|package|https?://)' | sort -u || true)
  # Also capture backtick-wrapped paths and well-known config files
  local backtick_paths
  backtick_paths=$(echo "$combined" | grep -oE '`[A-Za-z0-9_./-]+`' 2>/dev/null | tr -d '`' | \
    grep -E '\.(rs|yml|yaml|toml|ts|tsx|js|jsx|py|sh|json|sql|conf|Dockerfile)$|Caddyfile|k8s/' | sort -u || true)
  if [[ -n "$backtick_paths" ]]; then
    target_files=$(printf '%s\n%s' "$target_files" "$backtick_paths" | sort -u | grep -v '^$' || true)
  fi

  if [[ -z "$target_files" ]]; then
    warnings+=("no target files mentioned")
  else
    # ── Multi-service check: block if spec targets files in >1 service directory ──
    local service_dirs
    service_dirs=$(echo "$target_files" | grep -oE '^services/[^/]+' 2>/dev/null | sort -u || true)
    local service_count
    service_count=$(echo "$service_dirs" | grep -c '^' 2>/dev/null || echo "0")
    if [[ $service_count -gt 1 ]]; then
      warnings+=("multi-service spec ($service_count services: $(echo "$service_dirs" | tr '\n' ' ')) — split into separate beads")
    fi

    # ── File existence check: only verify backtick-wrapped paths (intentional references) ──
    # Inline paths in prose may be fragments like "middleware/auth.rs" which aren't full paths.
    if [[ -n "$backtick_paths" ]]; then
      # Extract paths listed under "## New Files" or "## Creates" sections — these don't exist yet
      local new_file_paths=""
      if [[ -f "$spec_path" ]]; then
        new_file_paths=$(awk '/^## (New Files|Creates)/{found=1; next} /^## /{found=0} found{print}' "$spec_path" | \
          grep -oE '`[A-Za-z0-9_./-]+`' | tr -d '`' || true)
      fi
      local missing_files=()
      while IFS= read -r fpath; do
        [[ -z "$fpath" ]] && continue
        [[ "$fpath" == *"..."* ]] && continue
        [[ "$fpath" == *"*"* ]] && continue
        # Skip paths that are clearly URLs or URL-like paths
        [[ "$fpath" == http* ]] && continue
        [[ "$fpath" == /* ]] && continue
        # Only check paths that start from a known root dir or look like full paths
        if [[ "$fpath" == services/* || "$fpath" == frontend/* || "$fpath" == crates/* || "$fpath" == engine/* || \
              "$fpath" == docker-compose* || "$fpath" == k8s/* || "$fpath" == infra/* || "$fpath" == scripts/* || \
              "$fpath" == projects/* ]]; then
          if [[ ! -f "${PROJECT_DIR}/${fpath}" ]] && [[ ! -d "${PROJECT_DIR}/${fpath}" ]]; then
            # Allow migration files that don't exist yet (they are created by the bead)
            [[ "$fpath" == */migrations/* ]] && continue
            # Allow files listed under "## New Files" or "## Creates" sections
            if [[ -n "$new_file_paths" ]] && echo "$new_file_paths" | grep -qxF "$fpath"; then
              continue
            fi
            missing_files+=("$fpath")
          fi
        fi
      done <<< "$backtick_paths"
      if [[ ${#missing_files[@]} -gt 0 ]]; then
        local missing_str
        missing_str=$(IFS=", "; echo "${missing_files[*]}")
        warnings+=("referenced files not found: $missing_str")
      fi
    fi

    # ── Signature check: if spec contains function signatures, verify they match source ──
    # Look for patterns like "fn function_name(" or "pub fn function_name(" in spec
    local spec_sigs
    spec_sigs=$(echo "$combined" | grep -oE '(pub )?(async )?fn [a-z_]+\(' 2>/dev/null | sort -u || true)
    if [[ -n "$spec_sigs" ]]; then
      while IFS= read -r sig; do
        [[ -z "$sig" ]] && continue
        local fn_name
        fn_name=$(echo "$sig" | grep -oE 'fn [a-z_]+' | sed 's/fn //')
        [[ -z "$fn_name" ]] && continue
        # Check if this function exists in the target files
        local found=false
        while IFS= read -r fpath; do
          [[ -z "$fpath" ]] && continue
          [[ ! -f "${PROJECT_DIR}/${fpath}" ]] && continue
          if grep -q "fn ${fn_name}" "${PROJECT_DIR}/${fpath}" 2>/dev/null; then
            # Verify the full signature matches (pub/async qualifiers)
            local actual_sig
            actual_sig=$(grep -oE "(pub )?(async )?fn ${fn_name}\([^)]*\)" "${PROJECT_DIR}/${fpath}" 2>/dev/null | head -1 || true)
            local spec_sig_pattern
            spec_sig_pattern=$(echo "$combined" | grep -oE "(pub )?(async )?fn ${fn_name}\([^)]*\)" 2>/dev/null | head -1 || true)
            if [[ -n "$actual_sig" && -n "$spec_sig_pattern" ]]; then
              # Normalize whitespace for comparison
              local norm_actual norm_spec
              norm_actual=$(echo "$actual_sig" | tr -s ' ')
              norm_spec=$(echo "$spec_sig_pattern" | tr -s ' ')
              if [[ "$norm_actual" != "$norm_spec" ]]; then
                warnings+=("signature mismatch for '${fn_name}': spec says '${norm_spec}' but code has '${norm_actual}'")
              fi
            fi
            found=true
            break
          fi
        done <<< "$target_files"
      done <<< "$spec_sigs"
    fi
  fi

  # Check for acceptance criteria markers
  if ! echo "$combined" | grep -qiE '(acceptance.criter|must|should|expect|verify|assert|when.*then|What NOT|NOT to do|cargo check|commit)' 2>/dev/null; then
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

# _rebase_active_worktrees() — REMOVED
# Was: stash/rebase worktrees of running agents after merge.
# Bug: stash-pop conflict resolution destroyed committed implementation code.
# Fix: Fresh worktree per cycle (create_worktree always starts clean).
# See: RCA-swarm-dolt-crash.md RC1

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

    # No rebase — worktrees start fresh each cycle (see RC1 fix)
    # Flush batched Dolt commits at merge checkpoint
    bd dolt commit -m "swarm: merged $bead_id" 2>/dev/null || true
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

    # Emit bead park event
    _emit_event "$EVT_BEAD_PARK" bead_id="$bead_id" reason="exceeded_max_spawns" || true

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
      if [[ -z "$api_key" ]]; then
        log_err "  MINIMAX_API_KEY not set"
        return 1
      fi
      # MiniMax returns HTTP 200 even for rate limits — must check JSON body
      local response
      response=$(curl -s --max-time 10 \
        -X POST "https://api.minimax.io/v1/text/chatcompletion_v2" \
        -H "Authorization: Bearer $api_key" \
        -H "Content-Type: application/json" \
        -d "{\"model\":\"$model\",\"messages\":[{\"role\":\"user\",\"content\":\"ping\"}],\"max_tokens\":1}" \
        2>/dev/null)
      # status_code 0 = success, 2056 = usage limit exceeded
      local status_code status_msg
      status_code=$(echo "$response" | python3 -c "import json,sys; print(json.load(sys.stdin).get('base_resp',{}).get('status_code',1))" 2>/dev/null || echo "1")
      status_msg=$(echo "$response" | python3 -c "import json,sys; print(json.load(sys.stdin).get('base_resp',{}).get('status_msg','unknown error'))" 2>/dev/null || echo "unknown")
      if [[ "$status_code" != "0" ]]; then
        log_err "  Model probe failed: $provider/$model — status_code=$status_code msg=$status_msg"
      fi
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

  log "Shutting down — killing remaining agents and their children..."
  set +u
  for bead_id in "${!RUNNING_PIDS[@]}"; do
    local pid="${RUNNING_PIDS[$bead_id]}"
    if kill -0 "$pid" 2>/dev/null; then
      # Kill entire process group (negative PID) to catch child processes
      # (cargo, rustc, pi, claude) that outlive the tracked agent PID.
      local pgid
      pgid=$(ps -o pgid= -p "$pid" 2>/dev/null | tr -d ' ')
      if [[ -n "$pgid" && "$pgid" != "0" ]]; then
        kill -TERM -"$pgid" 2>/dev/null || true
        sleep 1
        kill -KILL -"$pgid" 2>/dev/null || true
      else
        kill -TERM "$pid" 2>/dev/null || true
        sleep 1
        kill -KILL "$pid" 2>/dev/null || true
      fi
      # Also kill any remaining children by parent PID (belt-and-suspenders)
      pkill -KILL -P "$pid" 2>/dev/null || true
      bd update "$bead_id" --notes "Agent interrupted by orchestrator shutdown" 2>/dev/null || true
    fi
    _unlock_files "$bead_id"
  done
  set -u
  wait 2>/dev/null || true

  # Flush batched Dolt commits before shutdown
  log "Flushing batched Dolt commits..."
  bd dolt commit -m "swarm: engine shutdown flush" 2>/dev/null || true

  # Release instance lock
  if [[ -n "${SWARM_LOCK_FILE:-}" ]] && [[ -f "$SWARM_LOCK_FILE" ]]; then
    rm -f "$SWARM_LOCK_FILE"
  fi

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
# Auto-detect project skills by scanning for language indicators.
# Sets SWARM_SKILLS to a space-separated list of detected skill names.
_detect_skills() {
  local detected=()

  # Rust: Cargo.toml at project root or in services/crates dirs
  if [[ -f "${PROJECT_DIR}/Cargo.toml" ]] || ls "${PROJECT_DIR}"/services/*/Cargo.toml &>/dev/null || ls "${PROJECT_DIR}"/crates/*/Cargo.toml &>/dev/null; then
    detected+=(rust-validation)
  fi

  # Frontend: detect framework from package.json
  if [[ -f "${PROJECT_DIR}/frontend/package.json" ]]; then
    local pkg="${PROJECT_DIR}/frontend/package.json"
    if grep -q '"solid-js"\|"@solidjs/' "$pkg" 2>/dev/null; then
      detected+=(frontend-solid-validation)
    elif grep -q '"svelte"\|"@sveltejs/' "$pkg" 2>/dev/null; then
      detected+=(frontend-svelte-validation)
    elif grep -q '"react"\|"react-dom"' "$pkg" 2>/dev/null; then
      detected+=(frontend-react-validation)
    fi
  fi

  # Python: pyproject.toml or setup.py or engine/ with .py files
  if [[ -f "${PROJECT_DIR}/pyproject.toml" ]] || [[ -f "${PROJECT_DIR}/setup.py" ]] || ls "${PROJECT_DIR}"/engine/*.py &>/dev/null; then
    detected+=(python-validation)
  fi

  # SQL migrations: any migrations directory
  if ls "${PROJECT_DIR}"/services/*/migrations/*.sql &>/dev/null || ls "${PROJECT_DIR}"/crates/*/migrations/*.sql &>/dev/null || [[ -d "${PROJECT_DIR}/migrations" ]]; then
    detected+=(sql-migration-safety)
  fi

  # Docker
  if [[ -f "${PROJECT_DIR}/docker-compose.yml" ]] || [[ -f "${PROJECT_DIR}/docker-compose.yaml" ]] || [[ -f "${PROJECT_DIR}/compose.yml" ]]; then
    detected+=(docker-validation)
  fi

  SWARM_SKILLS="${detected[*]}"
}

# Load and concatenate skill files into a single block.
# Reads SKILL.md from each skill subdirectory (Agent Skills standard).
# Strips YAML frontmatter before concatenation.
# Returns empty string if no skills configured.
_load_skills() {
  [[ -z "$SWARM_SKILLS" ]] && return
  local skills_arr skill_name skill_file skill_dir result=""
  IFS=' ' read -ra skills_arr <<< "$SWARM_SKILLS"
  for skill_name in "${skills_arr[@]}"; do
    # Resolve skills directory
    if [[ "$SWARM_SKILLS_DIR" == /* ]]; then
      skill_dir="${SWARM_SKILLS_DIR}/${skill_name}"
    else
      skill_dir="${PROJECT_DIR}/${SWARM_SKILLS_DIR}/${skill_name}"
    fi
    skill_file="${skill_dir}/SKILL.md"
    if [[ -f "$skill_file" ]]; then
      # Strip YAML frontmatter (everything between first --- and second ---)
      local body
      body=$(awk 'BEGIN{f=0} /^---$/{f++;next} f>=2{print}' "$skill_file")
      result+=$'\n'"$body"$'\n'
    else
      log "  WARNING: Skill not found: $skill_file"
    fi
  done
  echo "$result"
}

# Usage: render_prompt template_file VAR1=val1 VAR2=val2 ...
render_prompt() {
  local template_file="$1"; shift
  local content
  content=$(<"$template_file")

  # Built-in substitutions
  content="${content//'%PROJECT_NAME%'/$SWARM_PROJECT_NAME}"
  content="${content//'%MAIN_BRANCH%'/$MAIN_BRANCH}"
  local skills
  skills=$(_load_skills)
  content="${content//'%VALIDATION_SKILLS%'/$skills}"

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
  # In worktrees, .git is a file pointing to the real git dir; use git rev-parse
  local git_dir
  git_dir="$(cd "$wt_path" && git rev-parse --git-dir 2>/dev/null)" || return 0
  # Make absolute if relative
  [[ "$git_dir" != /* ]] && git_dir="$wt_path/$git_dir"
  local exclude_file="$git_dir/info/exclude"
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

  cd "$PROJECT_DIR"

  # Always start fresh from current master.
  # This eliminates stash/rebase/cherry-pick destruction (RC1).
  # The spec + review feedback (in REVIEW_DIR) tell the agent everything
  # it needs — no prior worktree state required.
  if [[ -d "$worktree_path" ]]; then
    log "  Removing existing worktree for fresh cycle"
    git worktree remove "$worktree_path" --force >/dev/null 2>&1 || true
    git branch -D "$branch_name" >/dev/null 2>&1 || true
  fi

  # Clean up stale git state that can prevent worktree creation:
  # - Prune worktree records for directories that no longer exist
  # - Remove lock files left by failed rebase/merge operations
  # - Force-delete local branch
  # - Delete stale remote tracking branch (prevents git from tracking old commit)
  # NOTE: All git commands suppress both stdout and stderr (>/dev/null 2>&1)
  # because create_worktree() returns its result via echo — any stdout leaks
  # corrupt the return value and break _worktree_is_healthy.
  git worktree prune >/dev/null 2>&1 || true
  rm -f ".git/worktrees/${bead_id}/index.lock" 2>/dev/null || true
  rm -f ".git/worktrees/${bead_id}/locked" 2>/dev/null || true
  git branch -D "$branch_name" >/dev/null 2>&1 || true
  # Delete stale remote branch — but skip fetch --prune here (done once per cycle)
  git push origin --delete "$branch_name" >/dev/null 2>&1 || true
  # Clear the remote tracking ref locally without a full fetch
  git update-ref -d "refs/remotes/origin/${branch_name}" >/dev/null 2>&1 || true

  if ! git worktree add -B "$branch_name" "$worktree_path" "$MAIN_BRANCH" >/dev/null 2>&1; then
    log_err "  Failed to create worktree for $bead_id (attempt 1) — retrying after cleanup"
    # Aggressive cleanup: remove directory manually, prune again, delete remote
    rm -rf "$worktree_path" >/dev/null 2>&1 || true
    git worktree prune >/dev/null 2>&1 || true
    git branch -D "$branch_name" >/dev/null 2>&1 || true
    git push origin --delete "$branch_name" >/dev/null 2>&1 || true
    git update-ref -d "refs/remotes/origin/${branch_name}" >/dev/null 2>&1 || true
    if ! git worktree add -B "$branch_name" "$worktree_path" "$MAIN_BRANCH" >/dev/null 2>&1; then
      log_err "  Failed to create worktree for $bead_id (attempt 2) — skipping"
      rm -rf "$worktree_path" >/dev/null 2>&1 || true
      git worktree prune >/dev/null 2>&1 || true
      git branch -D "$branch_name" >/dev/null 2>&1 || true
      return 1
    fi
  fi

  _worktree_exclude_beads_backup "$worktree_path"
  echo "$worktree_path"
}

remove_worktree() {
  local bead_id="$1"
  local worktree_path="${WORKTREE_BASE}/${bead_id}"
  local branch_name="${SWARM_BRANCH_PREFIX}/${bead_id}"

  cd "$PROJECT_DIR"
  git worktree remove "$worktree_path" --force 2>/dev/null || true
  rm -rf "$worktree_path" 2>/dev/null || true  # fallback if git remove fails
  git worktree prune 2>/dev/null || true
  git branch -D "$branch_name" 2>/dev/null || true  # -D: force delete even if unmerged
  git push origin --delete "$branch_name" 2>/dev/null || true  # clean up remote tracking branch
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

    # Emit stall event
    _emit_event "$EVT_BEAD_STALL" bead_id="$bead_id" reason="max_inner_cycles_exceeded" stall_count="$cycles" || true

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

  (cd "$worktree_path" \
    && ${SWARM_SHARED_TARGET_DIR:+export CARGO_TARGET_DIR="$SWARM_SHARED_TARGET_DIR"} \
    && echo "$prompt" | pi -p \
    --provider "$provider" \
    --model "$model" \
    --no-session \
    --tools read,bash,edit,write,grep,find,ls) \
    > "$log_file" 2>&1 &
  _LAST_PID=$!
}

# Direct MiniMax API harness (replaces Pi for minimax provider)
# Sets _LAST_PID
invoke_minimax_agent() {
  local worktree_path="$1" prompt="$2" log_file="$3"
  local model="$4" phase="$5" bead_id="$6" spec_file="$7"
  local venv_python="${ENGINE_DIR}/agents/.venv/bin/python3"
  local harness="${ENGINE_DIR}/agents/minimax.py"

  # Write rendered prompt to temp file for --prompt flag
  local prompt_file="${worktree_path}/.swarm-prompt.txt"
  echo "$prompt" > "$prompt_file"

  (cd "$worktree_path" \
    && ${SWARM_SHARED_TARGET_DIR:+export CARGO_TARGET_DIR="$SWARM_SHARED_TARGET_DIR"} \
    && MINIMAX_API_KEY="${MINIMAX_API_KEY:-}" \
    "$venv_python" "$harness" \
    --worktree "$worktree_path" \
    --spec "${PROJECT_DIR}/${spec_file}" \
    --bead "$bead_id" \
    --phase "$phase" \
    --model "$model" \
    --prompt "$prompt_file" \
    --log-dir "${LOG_DIR}") \
    > "$log_file" 2>&1 &
  _LAST_PID=$!
}

# Claude CLI for strong model (QA gate)
# Sets _LAST_PID (do NOT call via command substitution — breaks wait)
invoke_claude_agent() {
  local worktree_path="$1" prompt="$2" log_file="$3"
  local model="$4"

  (cd "$worktree_path" \
    && unset CLAUDECODE \
    && ${SWARM_SHARED_TARGET_DIR:+export CARGO_TARGET_DIR="$SWARM_SHARED_TARGET_DIR"} \
    && echo "$prompt" | claude -p \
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
  local copied=1

  mkdir -p "${worktree_path}/${SWARM_REVIEW_DIR}"

  # Copy inner review feedback
  local review_file="${SWARM_REVIEW_DIR}/${bead_id}-review.md"
  local main_review="${PROJECT_DIR}/${review_file}"
  if [[ -f "$main_review" ]]; then
    cp "$main_review" "${worktree_path}/${review_file}"
    copied=0
  fi

  # Copy QA feedback (takes priority over inner review when both exist)
  local qa_file="${SWARM_REVIEW_DIR}/${bead_id}-qa.md"
  local main_qa="${PROJECT_DIR}/${qa_file}"
  if [[ -f "$main_qa" ]]; then
    cp "$main_qa" "${worktree_path}/${qa_file}"
    copied=0
  fi

  return $copied
}

# ── Spawn: implementation agent ──
spawn_implement() {
  local bead_id="$1" spec_file="$2" worktree_path="$3"
  local log_file="${LOG_DIR}/${bead_id}-implement-$(date '+%Y%m%d-%H%M%S').log"

  # Defense-in-depth: verify worktree is healthy (create_worktree guarantees fresh)
  if ! _worktree_is_healthy "$worktree_path"; then
    log "  ERROR: Worktree $worktree_path unhealthy after fresh creation — skipping $bead_id"
    return 1
  fi

  # Build review context for re-implementation cycles
  local review_context=""
  local review_file="${SWARM_REVIEW_DIR}/${bead_id}-review.md"
  local qa_file="${SWARM_REVIEW_DIR}/${bead_id}-qa.md"
  if _copy_review_to_worktree "$bead_id" "$worktree_path"; then
    # QA feedback takes priority — it's from a stronger model and is the most recent gate
    if [[ -f "${worktree_path}/${qa_file}" ]]; then
      review_context="
CRITICAL: This is a re-implementation cycle after QA REJECTION. The QA report is at:
\`${qa_file}\`
Read the QA report FIRST. It contains the EXACT fixes needed. Address EVERY issue in the QA report before doing anything else.
Previous inner review feedback (lower priority) is at: \`${review_file}\`"
    else
      review_context="
IMPORTANT: This is a re-implementation cycle. Previous review feedback is at:
\`${review_file}\`
Read the review file FIRST and address ALL issues marked in 'Critical Issues' before proceeding."
    fi
  fi

  # Supervisor hint injection: if a previous diagnosis left a hint, prepend it to review context
  if declare -f _supervisor_read_hints >/dev/null 2>&1; then
    local sv_hint
    sv_hint=$(_supervisor_read_hints "$bead_id")
    if [[ -n "$sv_hint" ]]; then
      review_context="
SUPERVISOR NOTE (from automated diagnosis of previous failure):
${sv_hint}
${review_context}"
      log "  Supervisor hint injected for $bead_id"
    fi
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

  if ! _check_circuit_breaker "$bead_id"; then
    return 1
  fi

  local harness_label="${SWARM_IMPLEMENT_HARNESS}/${SWARM_IMPLEMENT_MODEL}"
  log "  Spawning implement (${harness_label}) → $log_file"
  bd update "$bead_id" --status in_progress 2>/dev/null || true

  # Emit spawn event
  local impl_cycles
  impl_cycles=$(count_inner_cycles "$bead_id")
  _emit_event "$EVT_SPAWN_IMPLEMENT" \
    bead_id="$bead_id" lane="0" cycle="${impl_cycles:-1}" phase="implement" \
    worktree_path="$worktree_path" spec_file="$spec_file" \
    provider="$SWARM_IMPLEMENT_PROVIDER" model="$SWARM_IMPLEMENT_MODEL" \
    harness="$SWARM_IMPLEMENT_HARNESS" || true

  if [[ "$SWARM_IMPLEMENT_HARNESS" == "minimax-direct" ]]; then
    invoke_minimax_agent "$worktree_path" "$prompt" "$log_file" \
      "$SWARM_IMPLEMENT_MODEL" "implement" "$bead_id" "$spec_file"
  else
    invoke_pi_agent "$worktree_path" "$prompt" "$log_file" \
      "$SWARM_IMPLEMENT_PROVIDER" "$SWARM_IMPLEMENT_MODEL"
  fi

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

  # Defense-in-depth: verify worktree is healthy (create_worktree guarantees fresh)
  if ! _worktree_is_healthy "$worktree_path"; then
    log "  ERROR: Worktree $worktree_path unhealthy after fresh creation — skipping $bead_id"
    return 1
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

  local review_harness_label="${SWARM_REVIEW_HARNESS}/${SWARM_REVIEW_MODEL}"
  log "  Spawning inner review (${review_harness_label}) → $log_file"

  # Emit spawn event
  _emit_event "$EVT_SPAWN_REVIEW" \
    bead_id="$bead_id" lane="0" cycle="${INNER_CYCLE_COUNT[$bead_id]:-1}" phase="review" \
    worktree_path="$worktree_path" provider="$SWARM_REVIEW_PROVIDER" model="$SWARM_REVIEW_MODEL" \
    harness="$SWARM_REVIEW_HARNESS" || true

  if [[ "$SWARM_REVIEW_HARNESS" == "minimax-direct" ]]; then
    invoke_minimax_agent "$worktree_path" "$prompt" "$log_file" \
      "$SWARM_REVIEW_MODEL" "review" "$bead_id" "$spec_file"
  else
    invoke_pi_agent "$worktree_path" "$prompt" "$log_file" \
      "$SWARM_REVIEW_PROVIDER" "$SWARM_REVIEW_MODEL"
  fi

  RUNNING_PIDS[$bead_id]=$_LAST_PID
  RUNNING_PHASES[$bead_id]="review"
  RUNNING_START_TIMES[$bead_id]=$(date +%s)

  log "  Review PID: $_LAST_PID"
}

# ── Spawn: QA gate agent ──
spawn_qa() {
  local bead_id="$1" spec_file="$2" worktree_path="$3" reason="$4"
  local log_file="${LOG_DIR}/${bead_id}-qa-$(date '+%Y%m%d-%H%M%S').log"

  # Capture implementation commit BEFORE recreating worktree.
  # create_worktree resets to MAIN_BRANCH which discards implementation commits.
  local branch_name="${SWARM_BRANCH_PREFIX}/${bead_id}"
  local impl_ref=""
  impl_ref=$(git log -1 --format=%H "origin/${branch_name}" 2>/dev/null || \
             git log -1 --format=%H "${branch_name}" 2>/dev/null || true)

  worktree_path=$(create_worktree "$bead_id") || {
    log "  ERROR: Failed to create fresh worktree for QA — skipping $bead_id"
    return 1
  }

  # Restore implementation commits so QA sees actual changes vs main
  if [[ -n "$impl_ref" ]]; then
    (cd "$worktree_path" && git reset --hard "$impl_ref" >/dev/null 2>&1) || true
  fi

  if ! _worktree_is_healthy "$worktree_path"; then
    log "  ERROR: Worktree $worktree_path unhealthy after fresh creation — skipping $bead_id"
    return 1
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

  log "  Spawning QA (${SWARM_QA_PROVIDER}/${SWARM_QA_MODEL}, reason=$reason) → $log_file"

  # Emit spawn event
  _emit_event "$EVT_SPAWN_QA" \
    bead_id="$bead_id" lane="0" cycle="${INNER_CYCLE_COUNT[$bead_id]:-1}" phase="qa" \
    worktree_path="$worktree_path" provider="$SWARM_QA_PROVIDER" model="$SWARM_QA_MODEL" \
    reason="$reason" || true

  if [[ "$SWARM_QA_PROVIDER" == "claude" ]]; then
    invoke_claude_agent "$worktree_path" "$prompt" "$log_file" "$SWARM_QA_MODEL"
  else
    invoke_pi_agent "$worktree_path" "$prompt" "$log_file" "$SWARM_QA_PROVIDER" "$SWARM_QA_MODEL"
  fi

  RUNNING_PIDS[$bead_id]=$_LAST_PID
  RUNNING_PHASES[$bead_id]="qa"
  RUNNING_START_TIMES[$bead_id]=$(date +%s)

  log "  QA PID: $_LAST_PID"
}

# ── Spawn: escalation agent (Opus — last automated gate) ──
spawn_escalation() {
  local bead_id="$1" spec_file="$2" worktree_path="$3"
  local log_file="${LOG_DIR}/${bead_id}-escalation-$(date '+%Y%m%d-%H%M%S').log"

  # Recreate worktree fresh from master
  worktree_path=$(create_worktree "$bead_id") || {
    log "  ERROR: Failed to create fresh worktree for escalation — skipping $bead_id"
    return 1
  }

  if ! _worktree_is_healthy "$worktree_path"; then
    log "  ERROR: Worktree $worktree_path unhealthy for escalation — skipping $bead_id"
    return 1
  fi

  # Copy all review/QA feedback into worktree so Opus can read it
  _copy_review_to_worktree "$bead_id" "$worktree_path" || true

  local inner_cycles="${INNER_CYCLE_COUNT[$bead_id]:-0}"
  local qa_attempts="${QA_ATTEMPT_COUNT[$bead_id]:-0}"

  local prompt
  prompt=$(render_prompt "${PROMPT_DIR}/escalation.md.tmpl" \
    "BEAD_ID=${bead_id}" \
    "BRANCH=${SWARM_BRANCH_PREFIX}/${bead_id}" \
    "SPEC_FILE=${spec_file}" \
    "INNER_CYCLES=${inner_cycles}" \
    "QA_ATTEMPTS=${qa_attempts}" \
    "REVIEW_FILE=${SWARM_REVIEW_DIR}/${bead_id}-escalation.md")

  if $DRY_RUN; then
    log "  [DRY RUN] Would spawn escalation for $bead_id"
    return 0
  fi

  if ! _check_circuit_breaker "$bead_id"; then
    return 1
  fi

  log "  Spawning ESCALATION (${SWARM_ESCALATION_PROVIDER}/${SWARM_ESCALATION_MODEL}) → $log_file"

  # Emit spawn event
  _emit_event "$EVT_SPAWN_ESCALATION" \
    bead_id="$bead_id" lane="0" cycle="${inner_cycles}" phase="escalation" \
    worktree_path="$worktree_path" provider="$SWARM_ESCALATION_PROVIDER" model="$SWARM_ESCALATION_MODEL" \
    qa_attempts="$qa_attempts" || true

  if [[ "$SWARM_ESCALATION_PROVIDER" == "claude" ]]; then
    invoke_claude_agent "$worktree_path" "$prompt" "$log_file" "$SWARM_ESCALATION_MODEL"
  else
    invoke_pi_agent "$worktree_path" "$prompt" "$log_file" "$SWARM_ESCALATION_PROVIDER" "$SWARM_ESCALATION_MODEL"
  fi

  RUNNING_PIDS[$bead_id]=$_LAST_PID
  RUNNING_PHASES[$bead_id]="escalation"
  RUNNING_START_TIMES[$bead_id]=$(date +%s)
  ESCALATION_ATTEMPTED[$bead_id]=1

  log "  Escalation PID: $_LAST_PID"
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

  # Emit merge start event
  _emit_event "$EVT_MERGE_START" bead_id="$bead_id" branch="$branch_name" || true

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

    # Emit merge success event
    local commit_sha
    commit_sha=$(git rev-parse HEAD 2>/dev/null || echo "unknown")
    _emit_event "$EVT_MERGE_SUCCESS" bead_id="$bead_id" branch="$branch_name" commit_sha="$commit_sha" || true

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

    # Emit merge conflict event
    _emit_event "$EVT_MERGE_CONFLICT" bead_id="$bead_id" branch="$branch_name" error="$merge_output" || true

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

    # Still running? kill -0 returns true for zombies, so also check /proc status.
    if kill -0 "$pid" 2>/dev/null; then
      # Check if it's a zombie (exited but not yet waited on)
      local proc_state
      proc_state=$(awk '{print $3}' "/proc/$pid/stat" 2>/dev/null || echo "Z")
      if [[ "$proc_state" != "Z" ]]; then
        continue
      fi
      # Zombie — fall through to reap it
    fi

    # Collect exit code
    local exit_code=0
    wait "$pid" 2>/dev/null || exit_code=$?

    local start_time="${RUNNING_START_TIMES[$bead_id]:-0}"
    local elapsed=$(( $(date +%s) - start_time ))
    log "Agent done: $bead_id (phase=$phase, exit=$exit_code, elapsed=$(_fmt_elapsed $elapsed))"

    # Common variables needed for event emission
    local spec_file
    spec_file=$(swarm_get_spec_file "$bead_id")
    local worktree_path="${WORKTREE_BASE}/${bead_id}"

    # Emit complete event for implement/review/qa phases
    case "$phase" in
      implement)
        # Free PID slot first so lane count is accurate
        unset "RUNNING_PIDS[$bead_id]"
        unset "RUNNING_PHASES[$bead_id]"
        unset "RUNNING_START_TIMES[$bead_id]"

        local latest_log
        latest_log=$(_get_latest_log "$bead_id" "implement")

        # Emit complete event
        _emit_event "$EVT_COMPLETE_IMPLEMENT" \
          bead_id="$bead_id" lane="0" cycle="${INNER_CYCLE_COUNT[$bead_id]:-1}" phase="implement" \
          exit_code="$exit_code" duration_secs="$elapsed" log_file="$latest_log" || true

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

            # COMMIT GATE: Verify implementation produced actual changes (RC2 fix).
            # Empty branches waste review + QA cycles (~$10-15 per empty bead).
            local diff_count=0
            if [[ -d "$worktree_path" ]]; then
              diff_count=$(cd "$worktree_path" && git diff "$MAIN_BRANCH"..HEAD --name-only 2>/dev/null | wc -l)
            fi
            if [[ "$diff_count" -eq 0 ]]; then
              local empty_retry="${RETRY_COUNT[$bead_id]:-0}"
              if [[ $empty_retry -lt $SWARM_MAX_RETRIES ]]; then
                RETRY_COUNT[$bead_id]=$((empty_retry + 1))
                log "  COMMIT GATE: No changes vs $MAIN_BRANCH — retrying implement (${RETRY_COUNT[$bead_id]}/$SWARM_MAX_RETRIES)"
                _emit_event "$EVT_ERROR" message="Commit gate: empty implementation" context="commit_gate" bead_id="$bead_id" || true
                bd update "$bead_id" --status open --notes "Commit gate: no changes produced, retry ${RETRY_COUNT[$bead_id]}" 2>/dev/null || true
              else
                log_err "  COMMIT GATE: $bead_id produced no changes after $SWARM_MAX_RETRIES retries — parking"
                _emit_event "$EVT_ERROR" message="Commit gate: empty after max retries" context="commit_gate" bead_id="$bead_id" || true
                PARKED_BEADS[$bead_id]="empty_implementation"
                _unlock_files "$bead_id"
                bd update "$bead_id" --notes "PARKED: implement produced no code after $SWARM_MAX_RETRIES attempts" 2>/dev/null || true
                OUTCOME_LOG[$bead_id]="EMPTY_IMPL_PARKED"
                # Supervisor: diagnose why implementation produced no changes
                if declare -f _supervisor_advise >/dev/null 2>&1; then
                  _supervisor_advise "$bead_id" "implement" "EMPTY_IMPL" "$latest_log" "${spec_file:-}" "$worktree_path"
                fi
              fi
            else
              # TARGET FILE GATE: Verify the agent actually modified the target file(s)
              # from the spec, not just metadata/config files.
              local target_file_touched=true
              if [[ -f "${PROJECT_DIR}/.swarm/specs/${bead_id}.md" ]]; then
                local spec_targets
                spec_targets=$(grep -A1 -i '## Target File' "${PROJECT_DIR}/.swarm/specs/${bead_id}.md" 2>/dev/null | \
                  grep -oE '`[^`]+`' | tr -d '`' | head -3 || true)
                if [[ -n "$spec_targets" ]]; then
                  local changed_files
                  changed_files=$(cd "$worktree_path" && git diff "$MAIN_BRANCH"..HEAD --name-only 2>/dev/null || true)
                  target_file_touched=false
                  while IFS= read -r target; do
                    [[ -z "$target" ]] && continue
                    # Check if any changed file matches or is under the target path
                    if echo "$changed_files" | grep -qF "$target" 2>/dev/null; then
                      target_file_touched=true
                      break
                    fi
                  done <<< "$spec_targets"
                fi
              fi

              if [[ "$target_file_touched" == "false" ]]; then
                local tgt_retry="${RETRY_COUNT[$bead_id]:-0}"
                if [[ $tgt_retry -lt $SWARM_MAX_RETRIES ]]; then
                  RETRY_COUNT[$bead_id]=$((tgt_retry + 1))
                  log "  TARGET GATE: $bead_id changed $diff_count files but NONE are the spec target — retrying (${RETRY_COUNT[$bead_id]}/$SWARM_MAX_RETRIES)"
                  bd update "$bead_id" --status open --notes "Target gate: agent modified files but not the spec target, retry ${RETRY_COUNT[$bead_id]}" 2>/dev/null || true
                else
                  log_err "  TARGET GATE: $bead_id never modified spec target after $SWARM_MAX_RETRIES retries — parking"
                  PARKED_BEADS[$bead_id]="target_not_modified"
                  _unlock_files "$bead_id"
                  bd update "$bead_id" --notes "PARKED: agent never modified the spec target file after $SWARM_MAX_RETRIES attempts" 2>/dev/null || true
                  OUTCOME_LOG[$bead_id]="TARGET_GATE_PARKED"
                  # Supervisor: diagnose why agent missed the target file
                  if declare -f _supervisor_advise >/dev/null 2>&1; then
                    _supervisor_advise "$bead_id" "implement" "TARGET_MISSED" "$latest_log" "${spec_file:-}" "$worktree_path"
                  fi
                fi
              # Early escalation: check if inner model can't handle this bead
              elif _check_capability_mismatch "$bead_id" "$worktree_path"; then
                log "  Escalating $bead_id to QA early (capability mismatch at cycle ${INNER_CYCLE_COUNT[$bead_id]:-1})"
                _enqueue_qa "$bead_id" "$spec_file" "$worktree_path" "capability_mismatch"
                OUTCOME_LOG[$bead_id]="EARLY_ESCALATION"
              else
                log "  Implementation done ($diff_count files changed), spawning inner review..."
                spawn_inner_review "$bead_id" "$spec_file" "$worktree_path"
              fi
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

              # Emit error event
              _emit_event "$EVT_ERROR" message="Implementation failed after $SWARM_MAX_RETRIES retries" context="spawn_implement" bead_id="$bead_id" || true

              _unlock_files "$bead_id"
              bd update "$bead_id" --status closed --notes "IMPL_FAILED: exit $exit_code after $SWARM_MAX_RETRIES retries" 2>/dev/null || true
              bd close "$bead_id" --reason "Implementation failed after $SWARM_MAX_RETRIES retries (exit $exit_code)" 2>/dev/null || true
              OUTCOME_LOG[$bead_id]="IMPL_FAILED"
              # Supervisor: diagnose hard failure
              if declare -f _supervisor_advise >/dev/null 2>&1; then
                _supervisor_advise "$bead_id" "implement" "HARD_FAILURE" "$latest_log" "${spec_file:-}" "$worktree_path"
              fi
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

        # Emit complete event
        _emit_event "$EVT_COMPLETE_REVIEW" \
          bead_id="$bead_id" lane="0" cycle="${INNER_CYCLE_COUNT[$bead_id]:-1}" phase="review" \
          verdict="$review_status" review_file="$review_file" duration_secs="$elapsed" || true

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
            # Supervisor: diagnose why inner loop stalled
            if declare -f _supervisor_advise >/dev/null 2>&1; then
              _supervisor_advise "$bead_id" "review" "STALLED" "$latest_review_log" "${spec_file:-}" "$worktree_path"
            fi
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
        set +eu
        if [[ -n "${MERGED_BEADS[$bead_id]+x}" ]]; then
          log "  Skipping QA result for already-merged bead $bead_id"
          set -eu
          continue
        fi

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

        # Emit complete event
        _emit_event "$EVT_COMPLETE_QA" \
          bead_id="$bead_id" lane="0" cycle="${INNER_CYCLE_COUNT[$bead_id]:-1}" phase="qa" \
          verdict="$qa_status" review_file="$qa_file" duration_secs="$elapsed" || true

        if [[ "$qa_status" == "PASS" ]]; then
          _reset_backoff
          log "  QA PASSED — queuing for sequential merge"
          _enqueue_merge "$bead_id" "$spec_file" "$worktree_path"
        elif [[ $qa_attempts -ge $max_qa_attempts ]]; then
          # Check if escalation is available and hasn't been attempted
          if [[ -z "${ESCALATION_ATTEMPTED[$bead_id]:-}" && "$SWARM_ESCALATION_MODEL" != "none" ]]; then
            # Count active escalation agents
            local active_escalations=0
            for _bid in "${!RUNNING_PHASES[@]}"; do
              [[ "${RUNNING_PHASES[$_bid]}" == "escalation" ]] && ((active_escalations++))
            done

            if [[ $active_escalations -lt $SWARM_MAX_ESCALATION_AGENTS ]]; then
              log "  QA failed $qa_attempts times (status=$qa_status) — ESCALATING to ${SWARM_ESCALATION_PROVIDER}/${SWARM_ESCALATION_MODEL}"
              _emit_event "$EVT_ESCALATION" message="QA exhausted, escalating" context="spawn_qa" bead_id="$bead_id" || true
              bd update "$bead_id" --notes "ESCALATING: QA failed $qa_attempts times, escalating to ${SWARM_ESCALATION_MODEL}" 2>/dev/null || true
              spawn_escalation "$bead_id" "$spec_file" "$worktree_path"
            else
              log "  QA failed $qa_attempts times — escalation slots full, queuing"
              bd update "$bead_id" --status open --notes "Awaiting escalation slot (QA failed $qa_attempts times)" 2>/dev/null || true
              OUTCOME_LOG[$bead_id]="AWAITING_ESCALATION"
            fi
          else
            log_err "  QA failed $qa_attempts times (status=$qa_status) — escalation already attempted or disabled, abandoning"

            _emit_event "$EVT_ERROR" message="QA failed $qa_attempts times, escalation exhausted" context="spawn_qa" bead_id="$bead_id" || true

            _unlock_files "$bead_id"
            bd update "$bead_id" --status closed --notes "ABANDONED: QA+escalation exhausted, last status=$qa_status" 2>/dev/null || true
            bd close "$bead_id" --reason "QA and escalation both failed, last status=$qa_status" 2>/dev/null || true
            OUTCOME_LOG[$bead_id]="ABANDONED"
          fi
        else
          log "  QA result: $qa_status (attempt $qa_attempts/$max_qa_attempts) — re-queuing for implementation with QA feedback"
          bd update "$bead_id" --status open --notes "QA result: $qa_status (attempt $qa_attempts) — see ${SWARM_REVIEW_DIR}/${bead_id}-qa.md" 2>/dev/null || true
          # Reset inner cycle count so the bead gets a fresh implement→review pass
          INNER_CYCLE_COUNT[$bead_id]=0
          OUTCOME_LOG[$bead_id]="QA_${qa_status}_REWORK"
        fi
        set -eu
        ;;

      escalation)
        # Free PID slot first to prevent double-detection on next poll cycle
        unset "RUNNING_PIDS[$bead_id]"
        unset "RUNNING_PHASES[$bead_id]"
        unset "RUNNING_START_TIMES[$bead_id]"

        local latest_esc_log
        latest_esc_log=$(_get_latest_log "$bead_id" "escalation")
        _record_spawn "SUCCESS" "$elapsed"

        # Read the escalation report
        local esc_file="${worktree_path}/${SWARM_REVIEW_DIR}/${bead_id}-escalation.md"
        [[ ! -f "$esc_file" ]] && esc_file="${REVIEW_DIR}/${bead_id}-escalation.md"
        local esc_action="UNKNOWN"
        if [[ -f "$esc_file" ]]; then
          esc_action=$(grep -oP '### Action: \K\w+' "$esc_file" 2>/dev/null || echo "UNKNOWN")
          cp "$esc_file" "${REVIEW_DIR}/${bead_id}-escalation.md" 2>/dev/null || true
        fi

        # Bug fix: If escalation exited 0 and produced a non-empty diff vs main,
        # treat as FIX regardless of what the report says. Opus often writes detailed
        # resolution reports without the exact "### Action: FIX" format.
        if [[ "$esc_action" == "UNKNOWN" && "$exit_code" -eq 0 ]]; then
          local esc_diff_count=0
          if [[ -d "$worktree_path" ]]; then
            esc_diff_count=$(cd "$worktree_path" && git diff "$MAIN_BRANCH"..HEAD --name-only 2>/dev/null | \
              grep -cvE '\.swarm/|reviews/|\.beads/' || echo "0")
            # Sanitize: pipeline may output multiple lines
            esc_diff_count=${esc_diff_count##*$'\n'}
            esc_diff_count=${esc_diff_count//[^0-9]/}
            esc_diff_count=${esc_diff_count:-0}
          fi
          if [[ "$esc_diff_count" -gt 0 ]]; then
            log "  Escalation: exit=0 with $esc_diff_count source file(s) changed — treating as FIX"
            esc_action="FIX"
          fi
        fi

        _emit_event "$EVT_COMPLETE_ESCALATION" \
          bead_id="$bead_id" lane="0" phase="escalation" \
          action="$esc_action" duration_secs="$elapsed" || true

        case "$esc_action" in
          FIX)
            log "  Escalation: FIX applied — queuing for merge"
            _enqueue_merge "$bead_id" "$spec_file" "$worktree_path"
            OUTCOME_LOG[$bead_id]="ESCALATION_FIX"
            ;;
          DECOMPOSE)
            log "  Escalation: DECOMPOSED into sub-beads — closing parent"
            _unlock_files "$bead_id"
            bd close "$bead_id" --reason "Decomposed by escalation — see reviews/${bead_id}-escalation.md" 2>/dev/null || true
            OUTCOME_LOG[$bead_id]="ESCALATION_DECOMPOSE"
            ;;
          BLOCKED)
            log "  Escalation: BLOCKED — requires human intervention"
            _unlock_files "$bead_id"
            bd update "$bead_id" --status blocked --notes "ESCALATION_BLOCKED: see reviews/${bead_id}-escalation.md" 2>/dev/null || true
            OUTCOME_LOG[$bead_id]="ESCALATION_BLOCKED"
            # Supervisor: final diagnosis for human handoff
            if declare -f _supervisor_advise >/dev/null 2>&1; then
              _supervisor_advise "$bead_id" "escalation" "BLOCKED" "$latest_esc_log" "${spec_file:-}" "$worktree_path"
            fi
            ;;
          *)
            log_err "  Escalation: unknown action '$esc_action' — abandoning"
            _unlock_files "$bead_id"
            bd update "$bead_id" --status closed --notes "ESCALATION_UNKNOWN: action=$esc_action" 2>/dev/null || true
            bd close "$bead_id" --reason "Escalation returned unknown action: $esc_action" 2>/dev/null || true
            OUTCOME_LOG[$bead_id]="ESCALATION_UNKNOWN"
            # Supervisor: diagnose escalation failure
            if declare -f _supervisor_advise >/dev/null 2>&1; then
              _supervisor_advise "$bead_id" "escalation" "UNKNOWN" "$latest_esc_log" "${spec_file:-}" "$worktree_path"
            fi
            ;;
        esac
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
  ready=$(bd ready -n 100 --json 2>/dev/null | swarm_filter_beads)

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
      --qa-provider)      SWARM_QA_PROVIDER="$2"; shift 2 ;;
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

  # Acquire instance lock — prevent multiple engines for same molecule
  SWARM_LOCK_FILE="${PROJECT_DIR}/.swarm/engine-${MOL_ROOT:-default}.lock"
  if [[ -f "$SWARM_LOCK_FILE" ]]; then
    local existing_pid
    existing_pid=$(cat "$SWARM_LOCK_FILE" 2>/dev/null || echo "")
    if [[ -n "$existing_pid" ]] && kill -0 "$existing_pid" 2>/dev/null; then
      log_err "Engine already running for molecule '${MOL_ROOT:-default}' (PID $existing_pid)"
      log_err "Lock file: $SWARM_LOCK_FILE"
      log_err "If this is stale, remove it: rm $SWARM_LOCK_FILE"
      exit 1
    else
      log "Removing stale lock file (PID $existing_pid no longer running)"
      rm -f "$SWARM_LOCK_FILE"
    fi
  fi
  echo $$ > "$SWARM_LOCK_FILE"

  trap _swarm_cleanup EXIT INT TERM HUP
  ORCHESTRATOR_START=$(date +%s)
  METRICS_LAST_LOG=$(date +%s)

  # Prerequisite check
  command -v bd >/dev/null 2>&1 || { log_err "bd (beads) not found"; exit 1; }
  command -v pi >/dev/null 2>&1 || { log_err "pi (Pi Coding Agent) not found"; exit 1; }
  command -v claude >/dev/null 2>&1 || { log_err "claude (Claude Code CLI) not found"; exit 1; }

  # Reduce Dolt connection overhead (RC3 fix):
  # - Batch auto-commit: defers Dolt commits, flushed at shutdown
  # - Sandbox mode: agents in worktrees don't trigger auto-sync
  # This eliminates the 75+ connections/cycle storm that crashed Dolt.
  bd config set dolt.auto-commit batch 2>/dev/null || true
  log "Dolt auto-commit set to batch mode (flush at shutdown)"

  # Pre-flight model validation (RC2 fix: catch "model not found" before spawning)
  if ! $DRY_RUN; then
    log "Validating model availability..."
    if _probe_provider "$SWARM_IMPLEMENT_PROVIDER" "$SWARM_IMPLEMENT_MODEL"; then
      log "  Implement model OK: ${SWARM_IMPLEMENT_PROVIDER}/${SWARM_IMPLEMENT_MODEL}"
    else
      log_err "FATAL: Implement model unavailable: ${SWARM_IMPLEMENT_PROVIDER}/${SWARM_IMPLEMENT_MODEL}"
      log_err "Check API key and model ID. The engine will not spawn agents that cannot reach their model."
      exit 1
    fi
  fi

  # Auto-detect skills if not explicitly configured
  if [[ "$SWARM_SKILLS" == "auto" ]]; then
    _detect_skills
    log "Skills (auto):  ${SWARM_SKILLS:-none}"
  else
    log "Skills:         ${SWARM_SKILLS:-none}"
  fi

  # Banner
  log "=========================================="
  log "Swarm Orchestrator — ${SWARM_PROJECT_NAME}"
  log "=========================================="
  log "Inner loop:     ${SWARM_IMPLEMENT_PROVIDER}/${SWARM_IMPLEMENT_MODEL}"
  log "  Implement:    max ${SWARM_MAX_LANES} lanes"
  log "  Review:       ${SWARM_REVIEW_PROVIDER}/${SWARM_REVIEW_MODEL}"
  log "  Max cycles:   ${SWARM_MAX_INNER_CYCLES}"
  log "QA gate:        ${SWARM_QA_PROVIDER}/${SWARM_QA_MODEL} (max ${SWARM_MAX_QA_AGENTS})"
  log "Escalation:     ${SWARM_ESCALATION_PROVIDER}/${SWARM_ESCALATION_MODEL} (max ${SWARM_MAX_ESCALATION_AGENTS})"
  log "Poll interval:  ${SWARM_POLL_INTERVAL}s"
  log "Probe interval: ${SWARM_PROBE_INTERVAL}s (rate limit recovery)"
  log "Provider state:  $PROVIDER_STATE"
  log "File locks:     $FILE_LOCKS_PATH"
  [[ -n "$SWARM_SHARED_TARGET_DIR" ]] && log "Shared target:  $SWARM_SHARED_TARGET_DIR (CARGO_TARGET_DIR)"
  log "Merge queue:    $MERGE_QUEUE_PATH"
  log "Dry run:        $DRY_RUN"
  if type cognee_health &>/dev/null; then
    if cognee_health 2>/dev/null; then
      log "Cognee:         ${COGNEE_URL:-unknown} (healthy)"
    else
      log "Cognee:         ${COGNEE_URL:-unknown} (unavailable — running without knowledge graph)"
    fi
  fi
  log "=========================================="

  discover_mol_root

  # Emit engine start event
  _emit_event "$EVT_ENGINE_START" mol_root="$MOL_ROOT" max_lanes="$SWARM_MAX_LANES" \
    config="implement=$SWARM_IMPLEMENT_PROVIDER/$SWARM_IMPLEMENT_MODEL,qa=$SWARM_QA_PROVIDER/$SWARM_QA_MODEL" || true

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

    # Count ready beads for cycle event
    local ready_count=0
    if [[ -n "$ready_beads" ]]; then
      ready_count=$(echo "$ready_beads" | grep -c '^' || echo 0)
    fi
    local active_lanes
    active_lanes=$(count_running_lanes)

    # Emit cycle start event
    _emit_event "$EVT_CYCLE_START" ready_beads="$ready_count" active_lanes="$active_lanes" || true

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
        # Sanitize: hooks may output multiple lines (e.g., Python except + shell fallback)
        remaining=${remaining##*$'\n'}  # take only the last line
        remaining=${remaining//[^0-9]/}  # strip non-digits
        remaining=${remaining:-0}
        # Count parked beads — these will never be picked up again
        set +u
        local parked_count=0
        for _pbid in "${!PARKED_BEADS[@]}"; do
          parked_count=$((parked_count + 1))
        done
        set -u
        local actionable=$((remaining - parked_count))
        if [[ "$remaining" == "0" ]]; then
          log "All beads closed — swarm complete!"
          mkdir -p "${PROJECT_DIR}/.swarm/done"
          date -Iseconds > "${PROJECT_DIR}/.swarm/done/${MOL_ROOT}"
          log "Wrote completion sentinel: .swarm/done/${MOL_ROOT}"
          break
        elif [[ $actionable -le 0 && $parked_count -gt 0 ]]; then
          log "All remaining beads are parked ($parked_count) — no actionable work left."
          log "Parked beads need human intervention. Exiting."
          mkdir -p "${PROJECT_DIR}/.swarm/done"
          date -Iseconds > "${PROJECT_DIR}/.swarm/done/${MOL_ROOT}"
          break
        else
          log "  $remaining beads still open ($parked_count parked), waiting..."
        fi
      fi
      sleep "$SWARM_POLL_INTERVAL"
      continue
    fi

    # Prune stale remote tracking refs once per cycle (not per-bead)
    git fetch --prune 2>/dev/null || true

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

    # Emit cycle complete event
    local cycle_merged=0
    local cycle_failed=0
    for bid in "${!OUTCOME_LOG[@]}"; do
      local outcome="${OUTCOME_LOG[$bid]}"
      if [[ "$outcome" == MERGE* ]]; then
        cycle_merged=$((cycle_merged + 1))
      elif [[ "$outcome" == *FAILED* || "$outcome" == *ABANDONED* || "$outcome" == PARKING* ]]; then
        cycle_failed=$((cycle_failed + 1))
      fi
    done
    _emit_event "$EVT_CYCLE_COMPLETE" merged_count="$cycle_merged" failed_count="$cycle_failed" duration_secs="$SWARM_POLL_INTERVAL" || true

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

  # Emit engine stop event
  local merged_count=0
  for bid in "${!MERGED_BEADS[@]}"; do
    merged_count=$((merged_count + 1))
  done
  local total_cycles=0
  for bid in "${!INNER_CYCLE_COUNT[@]}"; do
    local cycle_count="${INNER_CYCLE_COUNT[$bid]:-0}"
    total_cycles=$((total_cycles + cycle_count))
  done
  _emit_event "$EVT_ENGINE_STOP" reason="completed" total_merged="$merged_count" total_cycles="$total_cycles" || true
}
