#!/usr/bin/env bash
# ============================================================
# Three-Mode Architecture — Swarm Project Config
# ============================================================
#
# Implements ADR-0015: Inquiry, Research, Investigation
# Three fundamentally different workflows, not the same pipeline
# with different parameters.
#
# Parent molecule: Veracity-bl2m
# ============================================================

# ── Identity ──
SWARM_PROJECT_NAME="Three-Mode Architecture"
SWARM_BRANCH_PREFIX="three-mode"

# ── Directories (relative to PROJECT_DIR) ──
SWARM_REVIEW_DIR="docs/review"
SWARM_PROMPT_DIR="scripts/swarm/prompts/three-mode"

# ── Agent Config ──
SWARM_IMPLEMENT_PROVIDER="minimax"
SWARM_IMPLEMENT_MODEL="MiniMax-M2.5-highspeed"
SWARM_REVIEW_PROVIDER="minimax"
SWARM_REVIEW_MODEL="MiniMax-M2.5-highspeed"
SWARM_QA_MODEL="sonnet"

SWARM_MAX_LANES=6
SWARM_MAX_QA_AGENTS=3
SWARM_MAX_INNER_CYCLES=5
SWARM_POLL_INTERVAL=30

# ── Merge message ──
SWARM_MERGE_MSG="Merge: %BRANCH% — %PROJECT% three-mode architecture"

# ── Beads Discovery ──
SWARM_MOL_ROOT="Veracity-bl2m"

# ============================================================
# Hook Functions (required by engine.sh)
# ============================================================

# Return the spec file path for a bead (relative to PROJECT_DIR).
swarm_get_spec_file() {
  local bead_id="$1"
  local title
  title=$(bd show "$bead_id" --json 2>/dev/null | \
    python3 -c "import json,sys; d=json.load(sys.stdin); print(d[0]['title'] if d else '')" 2>/dev/null || echo "")

  case "$title" in
    *"Rename threads"*)       echo "specs/three-mode/task-1-rename-threads-to-inquiries.md" ;;
    *"Inquiry mode fast"*)    echo "specs/three-mode/task-2-inquiry-fast-path.md" ;;
    *"Sidebar redesign"*)     echo "specs/three-mode/task-3-sidebar-redesign.md" ;;
    *"Workspace data model"*) echo "specs/three-mode/task-4-workspace-data-model.md" ;;
    *"Research mode"*)        echo "specs/three-mode/task-5-research-pipeline.md" ;;
    *"Researcher Engine"*)    echo "specs/three-mode/task-6-researcher-engine.md" ;;
    *"Escalation flow"*)      echo "specs/three-mode/task-7-escalation-flow.md" ;;
    *)                        echo "docs/0015-search-research-investigation.md" ;;
  esac
}

# Filter bead IDs from bd JSON output.
# Includes direct children of the molecule root.
swarm_filter_beads() {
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

    # Find all children of the molecule root
    for item in data:
        bid = item.get('id', '')
        if not bid or bid == mol_root:
            continue
        if item.get('issue_type') == 'epic':
            continue
        # Match if parent is our molecule root
        if item.get('parent') == mol_root:
            print(bid)
except:
    pass
PYEOF

  rm -f "$input_file" "$all_beads_file"
}

# Count non-closed beads in this project.
swarm_count_open_beads() {
  bd list --all --json --flat 2>/dev/null | \
    python3 -c "
import json, sys
try:
    data = json.load(sys.stdin)
    count = sum(1 for item in data
                if item.get('parent') == 'Veracity-bl2m'
                and item.get('issue_type') != 'epic'
                and item.get('status') not in ('closed',))
    print(count)
except:
    print(0)
" 2>/dev/null || echo "0"
}

# Optional: pre-implement hook
swarm_pre_implement_hook() {
  local bead_id="$1" spec_file="$2" worktree_path="$3"
  :
}
