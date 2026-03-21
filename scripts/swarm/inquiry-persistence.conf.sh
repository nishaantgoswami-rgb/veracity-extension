#!/usr/bin/env bash
# ============================================================
# Inquiry Persistence — Swarm Project Config
# ============================================================
#
# Persist all inquiries and investigations to Postgres.
# Inquiries survive page refresh, browser close, engine restart.
# Processing completes server-side even if client disconnects.
#
# Parent epic: Veracity-tmgh
# Molecule root: Veracity-tmgh
# ============================================================

# ── Identity ──
SWARM_PROJECT_NAME="Inquiry Persistence"
SWARM_BRANCH_PREFIX="inquiry-persistence"

# ── Directories (relative to PROJECT_DIR) ──
SWARM_REVIEW_DIR="docs/review"
SWARM_PROMPT_DIR="scripts/swarm/prompts/inquiry-persistence"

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
SWARM_MERGE_MSG="Merge: %BRANCH% — %PROJECT% (Veracity-tmgh)"

# ── Main branch ──
MAIN_BRANCH="main"

# ── Beads Discovery ──
SWARM_MOL_ROOT="Veracity-tmgh"

# ============================================================
# Hook Functions (required by engine.sh)
# ============================================================

swarm_get_spec_file() {
  local bead_id="$1"
  local spec_dir="${PROJECT_DIR}/.swarm/specs"
  local spec_file=".swarm/specs/${bead_id}.md"
  local abs_spec="${PROJECT_DIR}/${spec_file}"

  mkdir -p "$spec_dir"

  if [[ -f "$abs_spec" ]]; then
    echo "$spec_file"
    return
  fi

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
        f.write('## Reference\n\n')
        f.write('See `engine/src/orchestrator/inquiry.py` for the inquiry fast path.\n')
        f.write('See `engine/src/investigation_store.py` for the in-memory investigation store.\n')
        f.write('See `engine/src/api/inquiry.py` and `engine/src/api/__init__.py` for API endpoints.\n')
        f.write('See `engine/src/config.py` for settings (postgres_url already defined).\n')
        f.write('See `crates/api/src/routes/api/investigate.rs` for Rust proxy routes.\n')
        f.write('See `crates/desktop/ui/src/lib/stores/inquiries.svelte.ts` for frontend store.\n')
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

swarm_filter_beads() {
  local input_file
  input_file=$(mktemp)
  cat > "$input_file"

  python3 - "$input_file" "${SWARM_MOL_ROOT}" << 'PYEOF'
import json, sys

try:
    input_path = sys.argv[1]
    mol_root = sys.argv[2]

    with open(input_path) as f:
        data = json.load(f)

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

    all_desc = descendants(mol_root)

    for bid in all_desc:
        item = by_id.get(bid)
        if not item:
            continue
        if bid in children_of and children_of[bid]:
            continue
        if item.get('issue_type') == 'epic':
            continue
        print(bid)
except:
    pass
PYEOF

  rm -f "$input_file"
}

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

    all_desc = descendants('${SWARM_MOL_ROOT}')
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

swarm_pre_implement_hook() {
  local bead_id="$1" spec_file="$2" worktree_path="$3"

  if [[ -f "${PROJECT_DIR}/CLAUDE.md" ]]; then
    cp "${PROJECT_DIR}/CLAUDE.md" "${worktree_path}/CLAUDE.md" 2>/dev/null || true
  fi

  if [[ -n "$spec_file" && -f "${PROJECT_DIR}/${spec_file}" ]]; then
    local wt_spec="${worktree_path}/${spec_file}"
    mkdir -p "$(dirname "$wt_spec")"
    cp "${PROJECT_DIR}/${spec_file}" "$wt_spec" 2>/dev/null || true
  fi
}
