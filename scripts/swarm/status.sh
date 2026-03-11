#!/usr/bin/env bash
# ============================================================
# KG Swarm Status — show current state of all KG blocks
# ============================================================

set -euo pipefail

PROJECT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$PROJECT_DIR"

echo "═══════════════════════════════════════════"
echo " Veracity KG Implementation Swarm Status"
echo "═══════════════════════════════════════════"
echo ""

# Show all KG-labeled beads
echo "── Beads ──"
bd list -l kg 2>/dev/null || bd list --title "mol-kg-impl" --type epic 2>/dev/null || echo "(no KG beads found — run setup.sh first)"
echo ""

# Show dependency graph
echo "── Blocked ──"
bd blocked 2>/dev/null | grep -i "kg\|block-\|typedb\|cdc\|query\|extract\|research\|frontend" || echo "(nothing blocked)"
echo ""

# Show ready work
echo "── Ready for Work ──"
bd ready 2>/dev/null | grep -i "kg\|block-\|typedb\|cdc\|query\|extract\|research\|frontend" || echo "(nothing ready)"
echo ""

# Check for review files
echo "── Reviews ──"
REVIEW_DIR="specs/reviews"
if [[ -d "$REVIEW_DIR" ]]; then
  for f in "$REVIEW_DIR"/*-review.md; do
    [[ -f "$f" ]] || continue
    bead_id=$(basename "$f" -review.md)
    status=$(grep -oP '### Status: \K\w+' "$f" 2>/dev/null || echo "?")
    echo "  $bead_id: $status"
  done
else
  echo "  (no reviews yet)"
fi
echo ""

# Check spec file coverage
echo "── Spec Files ──"
SPEC_DIR="specs/kg-implementation"
for block in 1 2 3 4 5 6 7; do
  files=$(find "$SPEC_DIR" -name "block-${block}-*" 2>/dev/null)
  if [[ -n "$files" ]]; then
    echo "  block-${block}: $(echo "$files" | head -1)"
  else
    echo "  block-${block}: MISSING"
  fi
done
echo ""

# Check worktrees
echo "── Active Worktrees ──"
git worktree list 2>/dev/null | grep -v "^$PROJECT_DIR " || echo "  (none)"
echo ""

# Check running opencode sessions
echo "── OpenCode Sessions ──"
pgrep -f "opencode run.*kg-" >/dev/null 2>&1 && \
  ps aux | grep "[o]pencode run.*kg-" | awk '{print "  PID "$2": "$0}' || \
  echo "  (no agents running)"
echo ""
