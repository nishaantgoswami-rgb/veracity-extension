#!/usr/bin/env bash
# ============================================================
# Supervisor Bash Wrapper
# ============================================================
#
# Sourced by engine.sh. Provides:
#   _supervisor_advise()          — invoke supervisor for a bead
#   _execute_supervisor_action()  — dispatch action from supervisor JSON
#   _supervisor_read_hints()      — read hints for prompt injection
#
# The supervisor is a Python subprocess that diagnoses failures
# and prescribes corrective actions. It runs synchronously within
# check_completions, bounded at 25 seconds per call.
# ============================================================

SUPERVISOR_ENABLED="${SUPERVISOR_ENABLED:-true}"
SUPERVISOR_MAX_LLM_CALLS="${SUPERVISOR_MAX_LLM_CALLS:-50}"
SUPERVISOR_REPORT_INTERVAL="${SUPERVISOR_REPORT_INTERVAL:-300}"
SUPERVISOR_DRY_RUN="${SUPERVISOR_DRY_RUN:-false}"
SUPERVISOR_STATE_FILE="${SUPERVISOR_STATE_FILE:-${PROJECT_DIR}/.swarm/supervisor-state.json}"

# Python from the agents venv
_SUPERVISOR_PYTHON="${ENGINE_DIR:-engine}/agents/.venv/bin/python3"
_SUPERVISOR_SCRIPT="${ENGINE_DIR:-engine}/supervisor/supervisor.py"

_supervisor_advise() {
  # Usage: _supervisor_advise <bead_id> <phase> <verdict> <log_file> <spec_file> [worktree_path]
  [[ "$SUPERVISOR_ENABLED" != "true" ]] && return 0
  [[ ! -f "$_SUPERVISOR_SCRIPT" ]] && return 0
  [[ ! -x "$_SUPERVISOR_PYTHON" ]] && return 0

  local bead_id="$1"
  local phase="$2"
  local verdict="$3"
  local log_file="$4"
  local spec_file="$5"
  local worktree_path="${6:-}"

  # Get spawn count from engine tracking
  local spawn_count="${BEAD_SPAWN_COUNT[$bead_id]:-0}"
  local inner_cycle="${INNER_CYCLE_COUNT[$bead_id]:-0}"

  log "  Supervisor: diagnosing $bead_id (phase=$phase, verdict=$verdict, spawns=$spawn_count)"

  local action_json
  action_json=$(timeout 25 "$_SUPERVISOR_PYTHON" "$_SUPERVISOR_SCRIPT" \
    --bead-id "$bead_id" \
    --phase "$phase" \
    --verdict "$verdict" \
    --spec-file "$spec_file" \
    --log-dir "$LOG_DIR" \
    --worktree "$worktree_path" \
    --spawn-count "$spawn_count" \
    --inner-cycle "$inner_cycle" \
    --main-branch "$MAIN_BRANCH" \
    --state "$SUPERVISOR_STATE_FILE" \
    --project-dir "$PROJECT_DIR" \
    --events-file "$SWARM_EVENTS_FILE" \
    --max-llm-calls "$SUPERVISOR_MAX_LLM_CALLS" \
    --report-interval "$SUPERVISOR_REPORT_INTERVAL" \
    $( [[ "$SUPERVISOR_DRY_RUN" == "true" ]] && echo "--dry-run" ) \
    2>>"$LOG_DIR/supervisor.log") || {
    log "  Supervisor: failed or timed out — continuing without intervention"
    return 0
  }

  [[ -z "$action_json" ]] && return 0

  _execute_supervisor_action "$action_json"
}

_execute_supervisor_action() {
  local action_json="$1"

  # Parse action type
  local action
  action=$(echo "$action_json" | python3 -c "import json,sys; print(json.load(sys.stdin).get('action','NOOP'))" 2>/dev/null) || action="NOOP"

  local bead_id
  bead_id=$(echo "$action_json" | python3 -c "import json,sys; print(json.load(sys.stdin).get('bead_id',''))" 2>/dev/null) || bead_id=""

  local reason
  reason=$(echo "$action_json" | python3 -c "import json,sys; print(json.load(sys.stdin).get('reason','')[:200])" 2>/dev/null) || reason=""

  case "$action" in
    NOOP)
      log "  Supervisor: NOOP for $bead_id"
      ;;
    REWRITE_SPEC)
      log "  Supervisor: REWROTE SPEC for $bead_id — $reason"
      _emit_event "$EVT_SUPERVISOR_ACTION" \
        "bead_id=$bead_id" \
        "action=REWRITE_SPEC" \
        "reason=$reason"
      ;;
    INJECT_CONTEXT)
      log "  Supervisor: INJECTED CONTEXT for $bead_id — $reason"
      _emit_event "$EVT_SUPERVISOR_ACTION" \
        "bead_id=$bead_id" \
        "action=INJECT_CONTEXT" \
        "reason=$reason"
      ;;
    SPLIT_BEAD)
      log "  Supervisor: SPLIT $bead_id — $reason"
      # Mark parent as closed since children replace it
      if [[ -n "$bead_id" ]]; then
        bd close "$bead_id" --reason="Decomposed by supervisor" 2>/dev/null || true
        MERGED_BEADS["$bead_id"]=1
      fi
      _emit_event "$EVT_SUPERVISOR_ACTION" \
        "bead_id=$bead_id" \
        "action=SPLIT_BEAD" \
        "reason=$reason"
      ;;
    ESCALATE_HUMAN)
      log "  Supervisor: ESCALATED $bead_id to human — $reason"
      # Remove from active tracking so engine doesn't re-spawn
      PARKED_BEADS["$bead_id"]=1
      _emit_event "$EVT_SUPERVISOR_ACTION" \
        "bead_id=$bead_id" \
        "action=ESCALATE_HUMAN" \
        "reason=$reason"
      ;;
    PARK_WITH_DIAGNOSIS)
      log "  Supervisor: PARKED $bead_id with diagnosis — $reason"
      PARKED_BEADS["$bead_id"]=1
      _emit_event "$EVT_SUPERVISOR_ACTION" \
        "bead_id=$bead_id" \
        "action=PARK_WITH_DIAGNOSIS" \
        "reason=$reason"
      ;;
    ADJUST_CONFIG)
      log "  Supervisor: ADJUSTED CONFIG — $reason"
      # Source overrides if they exist
      local overrides="${PROJECT_DIR}/.swarm/supervisor-overrides.sh"
      [[ -f "$overrides" ]] && source "$overrides"
      _emit_event "$EVT_SUPERVISOR_ACTION" \
        "bead_id=$bead_id" \
        "action=ADJUST_CONFIG" \
        "reason=$reason"
      ;;
    RETRY_CLEAN)
      log "  Supervisor: RETRY_CLEAN for $bead_id — $reason"
      _emit_event "$EVT_SUPERVISOR_ACTION" \
        "bead_id=$bead_id" \
        "action=RETRY_CLEAN" \
        "reason=$reason"
      ;;
    *)
      log "  Supervisor: unknown action '$action' for $bead_id"
      ;;
  esac
}

_supervisor_read_hints() {
  # Usage: _supervisor_read_hints <bead_id>
  # Returns hint content on stdout, or empty. Deletes the hint file after reading.
  local bead_id="$1"
  local hint_file="${PROJECT_DIR}/.swarm/supervisor-hints/${bead_id}.txt"

  if [[ -f "$hint_file" ]]; then
    cat "$hint_file"
    rm -f "$hint_file"
  fi
}
