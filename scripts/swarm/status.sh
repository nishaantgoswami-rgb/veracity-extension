#!/usr/bin/env bash
# ============================================================
# Swarm Status — show current state of the swarm
# ============================================================
#
# Usage: ./scripts/swarm/status.sh [--config path/to/config.sh]
# ============================================================

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
PROJECT_DIR="$(cd "$SCRIPT_DIR/../.." && pwd)"
cd "$PROJECT_DIR"

# Load config for project-specific settings
CONFIG_FILE="${SCRIPT_DIR}/veracity-kg.conf.sh"
[[ "${1:-}" == "--config" ]] && CONFIG_FILE="$2"
[[ -f "$CONFIG_FILE" ]] && source "$CONFIG_FILE"

PROJECT="${SWARM_PROJECT_NAME:-Swarm}"
REVIEW_DIR="${SWARM_REVIEW_DIR:-specs/reviews}"

echo "═══════════════════════════════════════════"
echo " ${PROJECT} — Swarm Status"
echo "═══════════════════════════════════════════"
echo ""

# Show all beads
echo "── Beads ──"
bd list -l kg 2>/dev/null || echo "(no beads found — run setup.sh first)"
echo ""

# Blocked
echo "── Blocked ──"
bd blocked 2>/dev/null || echo "(nothing blocked)"
echo ""

# Ready
echo "── Ready for Work ──"
bd ready 2>/dev/null || echo "(nothing ready)"
echo ""

# Reviews (inner + QA)
echo "── Reviews ──"
if [[ -d "$REVIEW_DIR" ]]; then
  found_any=false
  for f in "$REVIEW_DIR"/*-review.md "$REVIEW_DIR"/*-qa.md; do
    [[ -f "$f" ]] || continue
    found_any=true
    local_name=$(basename "$f")
    bead_id="${local_name%-review.md}"
    bead_id="${bead_id%-qa.md}"
    type="inner"
    [[ "$f" == *-qa.md ]] && type="QA"
    status=$(grep -oP '### Status: \K\w+' "$f" 2>/dev/null || echo "?")
    echo "  $bead_id ($type): $status"
  done
  $found_any || echo "  (no reviews yet)"
else
  echo "  (no reviews yet)"
fi
echo ""

# Active worktrees
echo "── Active Worktrees ──"
git worktree list 2>/dev/null | grep -v "^$PROJECT_DIR " || echo "  (none)"
echo ""

# Running agents (Pi + Claude)
echo "── Running Agents ──"
local_found=false
if pgrep -f "pi -p" >/dev/null 2>&1; then
  ps aux | grep "[p]i -p" | awk '{print "  [Pi]     PID "$2}'
  local_found=true
fi
if pgrep -f "claude -p" >/dev/null 2>&1; then
  ps aux | grep "[c]laude -p" | awk '{print "  [Claude] PID "$2}'
  local_found=true
fi
$local_found || echo "  (no agents running)"
echo ""

# Log file stats
echo "── Recent Logs ──"
if [[ -d ".swarm/logs" ]]; then
  ls -lt .swarm/logs/*.log 2>/dev/null | head -5 | awk '{print "  "$NF" ("$5" bytes)"}'
else
  echo "  (no logs)"
fi
echo ""
