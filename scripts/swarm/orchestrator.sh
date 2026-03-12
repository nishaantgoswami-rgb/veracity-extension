#!/usr/bin/env bash
# ============================================================
# Swarm Orchestrator — Entry Point
# ============================================================
#
# Thin wrapper that loads a project config and runs the engine.
#
# Usage:
#   ./scripts/swarm/orchestrator.sh [--config path/to/config.sh] [engine-options]
#
# If --config is not specified, defaults to veracity-kg.conf.sh
# in the same directory as this script.
#
# Engine options:
#   --max-lanes N         Max concurrent inner-loop lanes (default: 10)
#   --max-qa-agents N     Max concurrent QA agents (default: 3)
#   --max-cycles N        Circuit breaker: max inner cycles (default: 5)
#   --implement-model M   Override implement model
#   --review-model M      Override review model
#   --qa-model M          Override QA model
#   --poll-interval N     Seconds between polls (default: 30)
#   --dry-run             Print what would happen, don't execute
#   --once                Run one cycle and exit
#
# Prerequisites:
#   - pi CLI (Pi Coding Agent) installed
#   - claude CLI (Claude Code) installed
#   - bd (beads) CLI installed with .beads/ database
#
# Two-Stage Pipeline:
#   Stage 1 (Inner Loop):
#     N lanes, each cycling: implement → review → re-implement...
#     Uses fast model (Minimax via Pi CLI). Up to K cycles.
#
#   Stage 2 (QA Gate):
#     M agents doing single-pass final QA.
#     Uses strong model (Sonnet via Claude Code CLI).
#     Receives beads that PASS inner review or STALL.
# ============================================================

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
PROJECT_DIR="$(cd "$SCRIPT_DIR/../.." && pwd)"
export PROJECT_DIR

# Source .env for API keys (MINIMAX_API_KEY, ANTHROPIC_API_KEY, etc.)
if [[ -f "${PROJECT_DIR}/.env" ]]; then
  set -a
  source "${PROJECT_DIR}/.env"
  set +a
fi

# Parse --config before other args (engine handles the rest)
CONFIG_FILE="${SCRIPT_DIR}/veracity-kg.conf.sh"
args=()
while [[ $# -gt 0 ]]; do
  case "$1" in
    --config) CONFIG_FILE="$2"; shift 2 ;;
    *)        args+=("$1"); shift ;;
  esac
done

# Validate config exists
if [[ ! -f "$CONFIG_FILE" ]]; then
  echo "ERROR: Config file not found: $CONFIG_FILE" >&2
  echo "Use --config path/to/config.sh or create the default config." >&2
  exit 1
fi

# Load project config, then engine
source "$CONFIG_FILE"
source "${SCRIPT_DIR}/engine.sh"

# Run
swarm_main "${args[@]}"
