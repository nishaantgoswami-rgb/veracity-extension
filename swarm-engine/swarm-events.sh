#!/usr/bin/env bash
# ============================================================
# Swarm Events CLI Tool
# ============================================================
#
# CLI for tailing, querying, and summarizing swarm events from
# the JSONL events file.
#
# Usage: swarm-events.sh <command> [options]
#
# Commands:
#   tail          Live-follow events (like tail -f with jq coloring)
#   query         Filter events by type/bead/time
#   stats         Summarize event counts by type
#   timeline      Show chronological lifecycle of a bead
#   last          Show last N events (default 10)
#
# Options:
#   --type TYPE       Filter by event type (e.g., spawn.implement)
#   --bead BEAD_ID    Filter by bead ID
#   --mol MOL_ROOT    Filter by molecule root
#   --since TIME      Events after ISO timestamp or relative (e.g., "1h", "30m")
#   --until TIME      Events before ISO timestamp
#   -n COUNT          Number of events (for last command)
#   --json            Raw JSON output (no formatting)
#
# ============================================================

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
PROJECT_DIR="$(cd "$SCRIPT_DIR/../.." && pwd)"
EVENTS_FILE="${PROJECT_DIR}/.swarm/events.jsonl"

# Check for jq dependency
if ! command -v jq &> /dev/null; then
  echo "Error: jq is required but not installed." >&2
  exit 1
fi

# Check if events file exists
check_events_file() {
  if [[ ! -f "$EVENTS_FILE" ]]; then
    echo "Error: Events file not found: $EVENTS_FILE" >&2
    exit 0
  fi
}

# Convert relative time to ISO timestamp
# Supports: 1h, 30m, 15s, etc.
parse_relative_time() {
  local time_str="$1"
  local now
  
  now=$(date +%s)
  
  if [[ "$time_str" =~ ^([0-9]+)([hms])$ ]]; then
    local num="${BASH_REMATCH[1]}"
    local unit="${BASH_REMATCH[2]}"
    local seconds=0
    
    case "$unit" in
      h) seconds=$((num * 3600)) ;;
      m) seconds=$((num * 60)) ;;
      s) seconds="$num" ;;
    esac
    
    date -u -d "@$((now - seconds))" +"%Y-%m-%dT%H:%M:%SZ" 2>/dev/null || \
      date -u -r "$((now - seconds))" +"%Y-%m-%dT%H:%M:%SZ" 2>/dev/null || \
      echo "$time_str"
  else
    echo "$time_str"
  fi
}

# Format event as human-readable line
format_event() {
  local json="$1"
  local ts type bead_id lane cycle model provider exit_code duration_secs commit_sha branch reason verdict
  
  ts=$(echo "$json" | jq -r '.ts // empty')
  type=$(echo "$json" | jq -r '.type // empty')
  bead_id=$(echo "$json" | jq -r '.bead_id // empty')
  
  # Extract time only (HH:MM:SS)
  local time_only=""
  if [[ -n "$ts" ]]; then
    time_only=$(echo "$ts" | sed 's/.*T\([0-9:]*\)Z.*/\1/')
  fi
  
  # Build formatted output
  local output="[$time_only] $type  $bead_id"
  
  # Add payload fields based on event type
  case "$type" in
    spawn.implement|spawn.review|spawn.qa)
      lane=$(echo "$json" | jq -r '.lane // empty')
      cycle=$(echo "$json" | jq -r '.cycle // empty')
      provider=$(echo "$json" | jq -r '.payload.provider // empty')
      model=$(echo "$json" | jq -r '.payload.model // empty')
      if [[ -n "$lane" ]]; then output+=" lane=$lane"; fi
      if [[ -n "$cycle" ]]; then output+=" cycle=$cycle"; fi
      if [[ -n "$provider" ]]; then output+=" provider=$provider"; fi
      if [[ -n "$model" ]]; then output+=" model=$model"; fi
      ;;
    complete.implement|complete.review|complete.qa)
      exit_code=$(echo "$json" | jq -r '.payload.exit_code // .payload.verdict // empty')
      duration_secs=$(echo "$json" | jq -r '.payload.duration_secs // empty')
      if [[ -n "$exit_code" ]]; then output+=" exit_code=$exit_code"; fi
      if [[ -n "$duration_secs" ]]; then output+=" duration_secs=$duration_secs"; fi
      ;;
    merge.start|merge.success|merge.conflict)
      branch=$(echo "$json" | jq -r '.payload.branch // empty')
      commit_sha=$(echo "$json" | jq -r '.payload.commit_sha // empty')
      if [[ -n "$branch" ]]; then output+=" branch=$branch"; fi
      if [[ -n "$commit_sha" ]]; then output+=" commit_sha=$commit_sha"; fi
      ;;
    bead.park|bead.stall)
      reason=$(echo "$json" | jq -r '.payload.reason // empty')
      if [[ -n "$reason" ]]; then output+=" reason=$reason"; fi
      ;;
    cycle.start|cycle.complete)
      ;;
    engine.start|engine.stop)
      ;;
    error)
      local msg=$(echo "$json" | jq -r '.payload.message // empty')
      if [[ -n "$msg" ]]; then output+=" message=$msg"; fi
      ;;
  esac
  
  echo "$output"
}

# Command: tail - live-follow events
cmd_tail() {
  local json_flag=""
  
  while [[ $# -gt 0 ]]; do
    case "$1" in
      --json) json_flag="1"; shift ;;
      *) shift ;;
    esac
  done
  
  if [[ ! -f "$EVENTS_FILE" ]]; then
    echo "Events file not found: $EVENTS_FILE"
    echo "Waiting for events file to appear..."
    while [[ ! -f "$EVENTS_FILE" ]]; do
      sleep 1
    done
    echo "Events file detected, tailing..."
  fi
  
  if [[ -n "$json_flag" ]]; then
    tail -f "$EVENTS_FILE"
  else
    tail -f "$EVENTS_FILE" | while IFS= read -r line; do
      format_event "$line"
    done
  fi
}

# Command: query - filter events
cmd_query() {
  local type="" bead="" mol="" since="" until="" json_flag=""
  
  while [[ $# -gt 0 ]]; do
    case "$1" in
      --type) type="$2"; shift 2 ;;
      --bead) bead="$2"; shift 2 ;;
      --mol) mol="$2"; shift 2 ;;
      --since) since="$2"; shift 2 ;;
      --until) until="$2"; shift 2 ;;
      --json) json_flag="1"; shift ;;
      *) shift ;;
    esac
  done
  
  check_events_file
  
  # Parse relative times
  if [[ -n "$since" ]] && [[ ! "$since" =~ ^20[0-9]{2}- ]]; then
    since=$(parse_relative_time "$since")
  fi
  if [[ -n "$until" ]] && [[ ! "$until" =~ ^20[0-9]{2}- ]]; then
    until=$(parse_relative_time "$until")
  fi
  
  # Build jq args and filter safely (no string interpolation of user values)
  local -a jq_args=()
  local jq_filter="."

  if [[ -n "$type" ]]; then
    jq_args+=(--arg filter_type "$type")
    jq_filter="$jq_filter | select(.type == \$filter_type)"
  fi

  if [[ -n "$bead" ]]; then
    jq_args+=(--arg filter_bead "$bead")
    jq_filter="$jq_filter | select(.bead_id == \$filter_bead)"
  fi

  if [[ -n "$mol" ]]; then
    jq_args+=(--arg filter_mol "$mol")
    jq_filter="$jq_filter | select(.mol_root == \$filter_mol)"
  fi

  if [[ -n "$since" ]]; then
    jq_args+=(--arg filter_since "$since")
    jq_filter="$jq_filter | select(.ts >= \$filter_since)"
  fi

  if [[ -n "$until" ]]; then
    jq_args+=(--arg filter_until "$until")
    jq_filter="$jq_filter | select(.ts <= \$filter_until)"
  fi

  if [[ -n "$json_flag" ]]; then
    jq -c "${jq_args[@]}" "$jq_filter" "$EVENTS_FILE"
  else
    jq -c "${jq_args[@]}" "$jq_filter" "$EVENTS_FILE" | while IFS= read -r line; do
      format_event "$line"
    done
  fi
}

# Command: stats - event counts by type
cmd_stats() {
  check_events_file
  
  echo "Event counts by type:"
  echo "====================="
  jq -r '.type' "$EVENTS_FILE" 2>/dev/null | sort | uniq -c | sort -rn | while read -r count type; do
    printf "%5d  %s\n" "$count" "$type"
  done
}

# Command: timeline - chronological bead lifecycle
cmd_timeline() {
  local bead="" json_flag=""
  
  while [[ $# -gt 0 ]]; do
    case "$1" in
      --bead) bead="$2"; shift 2 ;;
      --json) json_flag="1"; shift ;;
      *) shift ;;
    esac
  done
  
  if [[ -z "$bead" ]]; then
    echo "Error: --bead is required for timeline command" >&2
    exit 1
  fi
  
  check_events_file
  
  if [[ -n "$json_flag" ]]; then
    jq --arg b "$bead" 'select(.bead_id == $b)' "$EVENTS_FILE"
  else
    jq -c --arg b "$bead" 'select(.bead_id == $b)' "$EVENTS_FILE" | while IFS= read -r line; do
      format_event "$line"
    done
  fi
}

# Command: last - show last N events
cmd_last() {
  local count=10 json_flag=""
  
  while [[ $# -gt 0 ]]; do
    case "$1" in
      -n) count="$2"; shift 2 ;;
      --json) json_flag="1"; shift ;;
      *) shift ;;
    esac
  done
  
  check_events_file
  
  if [[ -n "$json_flag" ]]; then
    tail -n "$count" "$EVENTS_FILE"
  else
    tail -n "$count" "$EVENTS_FILE" | while IFS= read -r line; do
      format_event "$line"
    done
  fi
}

# Usage information
usage() {
  cat <<EOF
Usage: swarm-events.sh <command> [options]

Commands:
  tail          Live-follow events (like tail -f with jq coloring)
  query         Filter events by type/bead/time
  stats         Summarize event counts by type
  timeline      Show chronological lifecycle of a bead
  last          Show last N events (default 10)

Options:
  --type TYPE       Filter by event type (e.g., spawn.implement)
  --bead BEAD_ID    Filter by bead ID
  --mol MOL_ROOT    Filter by molecule root
  --since TIME      Events after ISO timestamp or relative (e.g., "1h", "30m")
  --until TIME      Events before ISO timestamp
  -n COUNT          Number of events (for last command)
  --json            Raw JSON output (no formatting)

Examples:
  swarm-events.sh tail
  swarm-events.sh query --type spawn.implement
  swarm-events.sh query --bead Yojak-sqe2.1.1
  swarm-events.sh query --since 1h
  swarm-events.sh stats
  swarm-events.sh timeline --bead Yojak-sqe2.1.1
  swarm-events.sh last
  swarm-events.sh last -n 5
EOF
}

# Main entry point
main() {
  local command="${1:-}"
  
  case "$command" in
    tail)
      shift
      cmd_tail "$@"
      ;;
    query)
      shift
      cmd_query "$@"
      ;;
    stats)
      shift
      cmd_stats "$@"
      ;;
    timeline)
      shift
      cmd_timeline "$@"
      ;;
    last)
      shift
      cmd_last "$@"
      ;;
    help|--help|-h)
      usage
      exit 0
      ;;
    "")
      usage >&2
      exit 1
      ;;
    *)
      echo "Unknown command: $command" >&2
      usage >&2
      exit 1
      ;;
  esac
}

main "$@"
