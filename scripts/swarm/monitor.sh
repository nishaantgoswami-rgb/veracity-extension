#!/usr/bin/env bash
# Swarm monitor — intended for use by /loop cron jobs.
# Checks for completion sentinel before running full status check.
# Usage: monitor.sh <epic_id>
#
# If the swarm is complete, prints a SWARM_COMPLETE marker and exits 0.
# The monitoring AI agent should recognize this and cancel the cron.

set -euo pipefail

EPIC_ID="${1:?Usage: monitor.sh <epic_id>}"
PROJECT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
SENTINEL="${PROJECT_DIR}/.swarm/done/${EPIC_ID}"

if [[ -f "$SENTINEL" ]]; then
  completed_at=$(cat "$SENTINEL")
  echo "=========================================="
  echo "SWARM_COMPLETE: ${EPIC_ID}"
  echo "Completed at: ${completed_at}"
  echo "=========================================="
  echo ""
  echo "All beads are closed. This monitoring cron should be cancelled."
  bd swarm status "$EPIC_ID" 2>&1
  exit 0
fi

# Swarm still running — show full status
bd swarm status "$EPIC_ID" 2>&1
echo "==="
ls -lt "${PROJECT_DIR}/.swarm/logs/${EPIC_ID}."*-*.log 2>/dev/null | head -5
echo "==="
for f in $(ls -t "${PROJECT_DIR}/.swarm/logs/swarm-"*.log 2>/dev/null | head -1); do
  tail -10 "$f"
done
