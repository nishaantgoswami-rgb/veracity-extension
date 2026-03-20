#!/usr/bin/env bash
# ============================================================
# Investigation Engine — Swarm Project Config
# ============================================================
#
# Investigation Engine v2 — Living Entity Architecture.
# Hierarchy of specialized agents (Assistant/Junior/Synthesizer/Critic).
#
# Parent epic: Veracity-ala (v2), supersedes Veracity-d7g (v1, closed)
# ============================================================

# ── Identity ──
SWARM_PROJECT_NAME="Investigation Engine v2"
SWARM_BRANCH_PREFIX="inv-v2"

# ── Directories (relative to PROJECT_DIR) ──
SWARM_REVIEW_DIR="docs/review"
SWARM_PROMPT_DIR="scripts/swarm/prompts/investigation-engine"

# ── Agent Config ──
SWARM_IMPLEMENT_PROVIDER="minimax"
SWARM_IMPLEMENT_MODEL="MiniMax-M2.7-highspeed"
SWARM_REVIEW_PROVIDER="minimax"
SWARM_REVIEW_MODEL="MiniMax-M2.7-highspeed"
SWARM_QA_MODEL="sonnet"

SWARM_MAX_LANES=5
SWARM_MAX_QA_AGENTS=2
SWARM_MAX_INNER_CYCLES=5
SWARM_POLL_INTERVAL=30
SWARM_PROBE_INTERVAL=60

# ── Merge message ──
SWARM_MERGE_MSG="Merge: %BRANCH% — %PROJECT% (Veracity-ala)"

# ── Main branch ──
MAIN_BRANCH="main"

# ── Beads Discovery ──
SWARM_MOL_ROOT="Veracity-mol-hmu9"

# ── Search Provider Config (passed to engine via env) ──
VERACITY_SEARCH_PROVIDERS="${VERACITY_SEARCH_PROVIDERS:-serper,brave,searxng}"
SERPER_API_KEY="${SERPER_API_KEY:-}"
BRAVE_SEARCH_API_KEY="${BRAVE_SEARCH_API_KEY:-}"
VERACITY_SEARCH_CACHE_TTL_SECONDS="${VERACITY_SEARCH_CACHE_TTL_SECONDS:-300}"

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
# Recursively finds LEAF tasks under MOL_ROOT (tasks with no children).
# Epics and features that have children are skipped — only actionable tasks returned.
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

    # Build parent→children map and id→item lookup
    by_id = {item['id']: item for item in data if 'id' in item}
    children_of = {}
    for item in data:
        pid = item.get('parent', '')
        if pid:
            children_of.setdefault(pid, []).append(item['id'])

    # Recursively collect all descendants of mol_root
    def descendants(root_id):
        result = []
        for cid in children_of.get(root_id, []):
            result.append(cid)
            result.extend(descendants(cid))
        return result

    all_desc = descendants(mol_root)

    # Leaf tasks: descendants that have NO children of their own
    for bid in all_desc:
        item = by_id.get(bid)
        if not item:
            continue
        # Skip if this bead has children (it's a grouping node)
        if bid in children_of and children_of[bid]:
            continue
        # Skip epics that somehow have no children
        if item.get('issue_type') == 'epic':
            continue
        print(bid)
except:
    pass
PYEOF

  rm -f "$input_file"
}

# Count non-closed leaf tasks in this project (recursive).
swarm_count_open_beads() {
  bd list --all --json --flat 2>/dev/null | \
    python3 -c "
import json, sys
try:
    data = json.load(sys.stdin)
    by_id = {item['id']: item for item in data if 'id' in item}
    children_of = {}
    for item in data:
        pid = item.get('parent', '')
        if pid:
            children_of.setdefault(pid, []).append(item['id'])

    def descendants(root_id):
        result = []
        for cid in children_of.get(root_id, []):
            result.append(cid)
            result.extend(descendants(cid))
        return result

    all_desc = descendants('${MOL_ROOT}')
    count = 0
    for bid in all_desc:
        item = by_id.get(bid)
        if not item:
            continue
        if bid in children_of and children_of[bid]:
            continue
        if item.get('issue_type') == 'epic':
            continue
        if item.get('status') not in ('closed',):
            count += 1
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
