#!/usr/bin/env bash
# ============================================================
# Investigation Engine — Swarm Project Config
# ============================================================
#
# Builds the Python investigation engine backed by Cognee,
# replacing TypeDB + Rust research modes per ADR-0014.
#
# Parent epic: Veracity-d7g
# ============================================================

# ── Identity ──
SWARM_PROJECT_NAME="Investigation Engine"
SWARM_BRANCH_PREFIX="investigation"

# ── Directories (relative to PROJECT_DIR) ──
SWARM_REVIEW_DIR="docs/review"
SWARM_PROMPT_DIR="scripts/swarm/prompts/investigation-engine"

# ── Agent Config ──
SWARM_IMPLEMENT_PROVIDER="minimax"
SWARM_IMPLEMENT_MODEL="MiniMax-M2.5-highspeed"
SWARM_REVIEW_PROVIDER="minimax"
SWARM_REVIEW_MODEL="MiniMax-M2.5-highspeed"
SWARM_QA_MODEL="sonnet"

SWARM_MAX_LANES=5
SWARM_MAX_QA_AGENTS=2
SWARM_MAX_INNER_CYCLES=5
SWARM_POLL_INTERVAL=30
SWARM_PROBE_INTERVAL=60

# ── Merge message ──
SWARM_MERGE_MSG="Merge: %BRANCH% — %PROJECT% (ADR-0014)"

# ── Main branch ──
MAIN_BRANCH="main"

# ── Beads Discovery ──
SWARM_MOL_ROOT="Veracity-d7g"

# ============================================================
# Hook Functions (required by engine.sh)
# ============================================================

# Return the spec file path for a bead (relative to PROJECT_DIR).
# Generates spec from bead description if no pre-written spec exists.
swarm_get_spec_file() {
  local bead_id="$1"
  local spec_dir="${PROJECT_DIR}/.swarm/specs"
  local spec_file=".swarm/specs/${bead_id}.md"
  local abs_spec="${PROJECT_DIR}/${spec_file}"

  mkdir -p "$spec_dir"

  # Prefer pre-written spec files
  if [[ -f "$abs_spec" ]]; then
    echo "$spec_file"
    return
  fi

  # Fall back: extract bead title/description/notes/design into a spec file
  bd show "$bead_id" --json 2>/dev/null | python3 - "$abs_spec" << 'PYEOF'
import json, sys
try:
    data = json.load(sys.stdin)
    if not data:
        sys.exit(1)
    bead = data[0] if isinstance(data, list) else data
    title = bead.get('title', 'Unknown')
    desc = bead.get('description', '')
    notes = bead.get('notes', '')
    design = bead.get('design', '')
    out_path = sys.argv[1]

    with open(out_path, 'w') as f:
        f.write(f'# {title}\n\n')
        f.write(f'## Bead: {bead.get("id", "unknown")}\n\n')
        if desc:
            f.write(f'## Description\n\n{desc}\n\n')
        if notes:
            f.write(f'## Notes\n\n{notes}\n\n')
        if design:
            f.write(f'## Design\n\n{design}\n\n')
        # Always point agents to the ADR for context
        f.write('## Reference\n\n')
        f.write('See `docs/0014-investigation-engine-cognee.md` for the full architecture.\n')
except Exception as e:
    print(f'Error generating spec: {e}', file=sys.stderr)
    sys.exit(1)
PYEOF

  if [[ -f "$abs_spec" ]]; then
    echo "$spec_file"
  else
    echo ""
  fi
}

# Filter bead IDs from bd JSON output.
# Direct children of MOL_ROOT that are not epics.
swarm_filter_beads() {
  local input_file
  input_file=$(mktemp)
  cat > "$input_file"

  python3 - "$input_file" "${MOL_ROOT}" << 'PYEOF'
import json, sys

try:
    input_path = sys.argv[1]
    mol_root = sys.argv[2]

    with open(input_path) as f:
        data = json.load(f)

    for item in data:
        bid = item.get('id', '')
        parent = item.get('parent', '')
        issue_type = item.get('issue_type', '')
        if bid and parent == mol_root and issue_type != 'epic':
            print(bid)
except:
    pass
PYEOF

  rm -f "$input_file"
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

# Optional: pre-implement hook — copy ADR and CLAUDE.md to worktree
swarm_pre_implement_hook() {
  local bead_id="$1" spec_file="$2" worktree_path="$3"

  # Copy CLAUDE.md to worktree if it exists
  if [[ -f "${PROJECT_DIR}/CLAUDE.md" ]]; then
    cp "${PROJECT_DIR}/CLAUDE.md" "${worktree_path}/CLAUDE.md" 2>/dev/null || true
  fi

  # Ensure ADR-0014 is in worktree (critical context for all agents)
  local adr_src="${PROJECT_DIR}/docs/0014-investigation-engine-cognee.md"
  if [[ -f "$adr_src" ]]; then
    mkdir -p "${worktree_path}/docs"
    cp "$adr_src" "${worktree_path}/docs/0014-investigation-engine-cognee.md" 2>/dev/null || true
  fi

  # Ensure spec file exists in worktree
  if [[ -n "$spec_file" && -f "${PROJECT_DIR}/${spec_file}" ]]; then
    local wt_spec="${worktree_path}/${spec_file}"
    mkdir -p "$(dirname "$wt_spec")"
    cp "${PROJECT_DIR}/${spec_file}" "$wt_spec" 2>/dev/null || true
  fi
}
