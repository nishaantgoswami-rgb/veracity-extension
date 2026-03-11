#!/usr/bin/env bash
# ============================================================
# Veracity KG — Swarm Project Config
# ============================================================
#
# Project-specific configuration for the swarm orchestrator.
# Sourced by the orchestrator before engine.sh.
#
# Contract: must define SWARM_* variables and hook functions.
# See config.sh.example for documentation.
# ============================================================

# ── Identity ──
SWARM_PROJECT_NAME="Veracity KG"
SWARM_BRANCH_PREFIX="kg"

# ── Directories (relative to PROJECT_DIR) ──
SWARM_REVIEW_DIR="specs/reviews"
SWARM_PROMPT_DIR="scripts/swarm/prompts/veracity-kg"

# ── Agent Config ──
SWARM_IMPLEMENT_PROVIDER="minimax"
SWARM_IMPLEMENT_MODEL="MiniMax-M2.5-highspeed"
SWARM_REVIEW_PROVIDER="minimax"
SWARM_REVIEW_MODEL="MiniMax-M2.5-highspeed"
SWARM_QA_MODEL="sonnet"

SWARM_MAX_LANES=10
SWARM_MAX_QA_AGENTS=3
SWARM_MAX_INNER_CYCLES=5
SWARM_POLL_INTERVAL=30

# ── Merge message ──
SWARM_MERGE_MSG="Merge: %BRANCH% — %PROJECT% implementation block"

# ── Beads Discovery ──
SWARM_MOL_ROOT_TITLE="mol-kg-impl"
SWARM_MOL_ROOT_TYPE="epic"
# Or set directly: SWARM_MOL_ROOT="Veracity-mol-hldd"

# ============================================================
# Hook Functions (required by engine.sh)
# ============================================================

# Return the spec file path for a bead (relative to PROJECT_DIR).
swarm_get_spec_file() {
  local bead_id="$1"
  local spec_file=""
  local rel_spec_dir="specs/kg-implementation"

  # Try to extract spec path from bead description ("Spec: path/to/file.md")
  local desc
  desc=$(bd show "$bead_id" --json 2>/dev/null | \
    python3 -c "import json,sys; d=json.load(sys.stdin); print(d[0].get('description','') if d else '')" 2>/dev/null || echo "")

  spec_file=$(echo "$desc" | grep -oP 'Spec: \K\S+\.md' || true)
  if [[ -n "$spec_file" ]]; then
    echo "$spec_file"
    return 0
  fi

  # Fallback: map by title keywords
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

# Filter bead IDs from bd JSON output.
# Reads JSON array from stdin, prints matching bead IDs (one per line).
# Includes direct children and grandchildren of MOL_ROOT.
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

    # Build hierarchy
    direct_children = set()
    for item in all_beads:
        if item.get('parent', '') == mol_root and item.get('id', ''):
            direct_children.add(item['id'])

    has_subtasks = set()
    for item in all_beads:
        parent = item.get('parent', '')
        if parent in direct_children and item.get('issue_type') != 'epic':
            has_subtasks.add(parent)

    # Grandchildren (sub-tasks) of direct children that have sub-tasks
    for item in data:
        bid = item.get('id', '')
        parent = item.get('parent', '')
        if bid and parent in direct_children and parent in has_subtasks and item.get('issue_type') != 'epic':
            print(bid)

    # Direct children that have NO sub-tasks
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

# Count non-closed beads in this project.
swarm_count_open_beads() {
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

# Optional: pre-implement hook (runs before spawning implement agent)
swarm_pre_implement_hook() {
  local bead_id="$1" spec_file="$2" worktree_path="$3"
  # No-op for now. Could copy extra reference files, set env vars, etc.
  :
}
