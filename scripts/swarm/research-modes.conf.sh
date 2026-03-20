#!/usr/bin/env bash
# ============================================================
# Research Modes — Swarm Project Config
# ============================================================
#
# Differentiates the 6 research modes with mode-specific LLM
# system prompts, search strategies, and output structures.
#
# Parent epic: Veracity-t8v
# ============================================================

# ── Identity ──
SWARM_PROJECT_NAME="Research Modes"
SWARM_BRANCH_PREFIX="research"

# ── Directories (relative to PROJECT_DIR) ──
SWARM_REVIEW_DIR="specs/reviews"
SWARM_PROMPT_DIR="scripts/swarm/prompts/research-modes"

# ── Agent Config ──
SWARM_IMPLEMENT_PROVIDER="minimax"
SWARM_IMPLEMENT_MODEL="MiniMax-M2.7-highspeed"
SWARM_REVIEW_PROVIDER="minimax"
SWARM_REVIEW_MODEL="MiniMax-M2.7-highspeed"
SWARM_QA_MODEL="sonnet"

SWARM_MAX_LANES=6
SWARM_MAX_QA_AGENTS=3
SWARM_MAX_INNER_CYCLES=5
SWARM_POLL_INTERVAL=30

# ── Merge message ──
SWARM_MERGE_MSG="Merge: %BRANCH% — %PROJECT% research mode"

# ── Beads Discovery ──
# The parent epic that all research mode beads depend on
SWARM_MOL_ROOT="Veracity-t8v"

# ============================================================
# Hook Functions (required by engine.sh)
# ============================================================

# Return the spec file path for a bead (relative to PROJECT_DIR).
swarm_get_spec_file() {
  local bead_id="$1"
  local spec_file=""
  local rel_spec_dir="specs/research-modes"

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
    *"Refactor research"*)   spec_file="${rel_spec_dir}/block-0-module-refactor.md" ;;
    *"De-Fluff"*)            spec_file="${rel_spec_dir}/block-1-defluff.md" ;;
    *"Compare Narratives"*)  spec_file="${rel_spec_dir}/block-2-compare.md" ;;
    *"Deep Research"*)       spec_file="${rel_spec_dir}/block-3-deep.md" ;;
    *"Primary Source"*)      spec_file="${rel_spec_dir}/block-4-primary.md" ;;
    *"Corpus"*)              spec_file="${rel_spec_dir}/block-5-corpus.md" ;;
  esac

  echo "$spec_file"
}

# Filter bead IDs from bd JSON output.
# Reads JSON array from stdin, prints matching bead IDs (one per line).
# Includes direct children of the epic + the refactor bead.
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

    # Find all beads that the epic depends on (its blockers = our work items)
    # Also find beads whose description references our spec dir
    epic_deps = set()
    for item in all_beads:
        deps = item.get('depends_on', [])
        if isinstance(deps, list):
            for dep in deps:
                dep_id = dep if isinstance(dep, str) else dep.get('id', '')
                if dep_id:
                    epic_deps.add(dep_id)

    # Include beads that are in the epic's dependency tree
    # or that have our spec dir in their description
    for item in data:
        bid = item.get('id', '')
        if not bid or bid == mol_root:
            continue
        desc = item.get('description', '')
        title = item.get('title', '')
        if item.get('issue_type') == 'epic':
            continue
        # Match if: epic depends on this bead, or bead references our specs
        if bid in epic_deps or 'specs/research-modes' in desc:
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
    # Count beads that reference our spec dir and aren't closed
    count = sum(1 for item in data
                if 'specs/research-modes' in item.get('description', '')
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
  # No-op for now.
  :
}
