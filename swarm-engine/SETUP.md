# Swarm Engine — Project Setup Guide

Set up a new project to use the swarm engine for parallel AI-driven development.

## Prerequisites

- Git repository with code you want to modify
- [Beads](https://github.com/steveyegge/beads) installed (`bd` CLI)
- Beads initialized in your repo (`bd init`)
- Python 3.12+ (for MiniMax harness)
- `MINIMAX_API_KEY` in your `.env` file
- Claude Code CLI installed (for QA/escalation agents)

## Step 1: Install the Engine

The engine lives in a shared directory. Either copy it or reference it:

```bash
# Option A: Copy engine into your repo
cp -r /path/to/Yojak/engine /path/to/your-repo/engine

# Option B: Symlink (if both repos are on the same machine)
ln -s /path/to/Yojak/engine /path/to/your-repo/engine

# Option C: Set ENGINE_DIR env var (no copy needed)
export ENGINE_DIR=/path/to/Yojak/engine
```

## Step 2: Install Python Dependencies

```bash
cd engine/agents
uv venv .venv
source .venv/bin/activate
uv pip install anthropic
```

## Step 3: Create Project Config

```bash
mkdir -p projects/your-project/hooks
mkdir -p projects/your-project/prompts/templates
```

Create `projects/your-project/project.toml`:

```toml
[project]
name = "YourProject"
branch_prefix = "swarm"          # branches created as swarm/bead-id
main_branch = "main"             # or "master"
review_dir = "reviews"           # where review files are written
prompt_dir = "projects/your-project/prompts/templates"

[agents.implement]
provider = "minimax"
model = "MiniMax-M2.7-highspeed"
harness = "minimax-direct"       # "minimax-direct" (recommended) or "pi"

[agents.review]
provider = "minimax"
model = "MiniMax-M2.7-highspeed"
harness = "minimax-direct"

[agents.qa]
provider = "claude"
model = "sonnet"                 # QA gate uses stronger model

[limits]
max_lanes = 5                    # parallel implement agents
max_qa_agents = 2                # parallel QA agents
max_inner_cycles = 3             # implement→review cycles before escalation
max_bead_spawns = 12             # total spawns before parking a bead
poll_interval = 30               # seconds between orchestration cycles
probe_interval = 60              # seconds between rate-limit probes
agent_timeout = 600              # kill agent after N seconds with 0 output
agent_liveness_grace = 120       # grace period before liveness checks
max_retries = 3                  # retries on transient failures
max_qa_retries = 1               # QA failures before escalation

[spec]
validation = "strict"            # "strict" (block bad specs), "warn", or "off"

[merge]
message = "Merge: %BRANCH% — %PROJECT% swarm block"

[beads]
mol_root = ""                    # set via SWARM_MOL_ROOT env var at runtime

[skills]
auto_detect = true               # auto-detect project language for validation commands
additional = []                  # extra skills: ["rust", "frontend-solid", "docker"]
```

## Step 4: Create Hook Files

Hooks tell the engine how to discover beads in your project. Create these files:

### `projects/your-project/hooks/filter_beads.sh`

This hook filters `bd ready` output to only include beads belonging to the current swarm molecule.

```bash
#!/usr/bin/env bash
# Reads JSON array from stdin, prints matching bead IDs (one per line).

local input_file
input_file=$(mktemp)
cat > "$input_file"

python3 - "$input_file" "${MOL_ROOT}" << 'PYEOF'
import json, subprocess, sys

try:
    input_path = sys.argv[1]
    mol_root = sys.argv[2]

    with open(input_path) as f:
        data = json.load(f)

    # Resolve molecule → epic via bd show
    epic_id = None
    try:
        mol_json = subprocess.run(
            ["bd", "show", mol_root, "--json"],
            capture_output=True, text=True, timeout=5
        )
        mol_data = json.loads(mol_json.stdout)
        mol = mol_data[0] if isinstance(mol_data, list) else mol_data
        for dep in mol.get('dependencies', []):
            if dep.get('issue_type') == 'epic':
                epic_id = dep.get('id')
                break
    except:
        pass

    if not epic_id:
        for item in data:
            if item.get('id') == mol_root and item.get('issue_type') == 'epic':
                epic_id = mol_root
                break

    if not epic_id:
        sys.exit(0)

    # Find children of the epic in the input data
    input_ids = {item.get('id') for item in data}
    epic_children = set()
    for item in data:
        if item.get('parent') == epic_id and item.get('issue_type') not in ('epic', 'molecule'):
            epic_children.add(item['id'])

    # Fallback: query bd children directly
    if not epic_children:
        try:
            children_json = subprocess.run(
                ["bd", "children", epic_id, "--json"],
                capture_output=True, text=True, timeout=5
            )
            all_children = json.loads(children_json.stdout)
            epic_children = {c.get('id') for c in all_children if c.get('issue_type') not in ('epic', 'molecule')}
        except:
            pass

    for cid in epic_children:
        if cid in input_ids:
            print(cid)
except:
    pass
PYEOF

rm -f "$input_file"
```

### `projects/your-project/hooks/count_open_beads.sh`

```bash
#!/usr/bin/env bash
# Counts non-closed beads in this molecule. Stdout: integer.

bd list --all --json --flat 2>/dev/null | \
  python3 -c "
import json, subprocess, sys
try:
    data = json.load(sys.stdin)
    mol_root = '${MOL_ROOT}'
    by_id = {item['id']: item for item in data}

    # Resolve molecule -> epic
    epic_id = None
    mol = by_id.get(mol_root, {})
    mol_show = subprocess.run(['bd', 'show', mol_root, '--json'], capture_output=True, text=True, timeout=5)
    mol_data = json.loads(mol_show.stdout)
    m = mol_data[0] if isinstance(mol_data, list) else mol_data
    for dep in m.get('dependencies', []):
        if dep.get('issue_type') == 'epic':
            epic_id = dep.get('id')
            break
    if not epic_id and mol.get('issue_type') == 'epic':
        epic_id = mol_root

    if not epic_id:
        print(0)
        sys.exit(0)

    def count_open(parent_id):
        n = 0
        for item in data:
            if item.get('parent') == parent_id:
                ctype = item.get('issue_type', '')
                if ctype not in ('epic', 'molecule') and item.get('status') not in ('closed',):
                    n += 1
                n += count_open(item['id'])
        return n

    print(count_open(epic_id))
except:
    print(0)
" 2>/dev/null
```

### `projects/your-project/hooks/get_spec_file.sh`

```bash
#!/usr/bin/env bash
# Returns path to spec file for a bead. Stdout: relative path or empty.

local bead_id="$1"
local spec_dir="${PROJECT_DIR}/.swarm/specs"
local spec_file=".swarm/specs/${bead_id}.md"
local abs_spec="${PROJECT_DIR}/${spec_file}"

mkdir -p "$spec_dir"

if [[ -f "$abs_spec" ]]; then
  echo "$spec_file"
  return
fi

# In strict mode, require hand-crafted spec
if [[ "${SWARM_SPEC_VALIDATION}" == "strict" ]]; then
  echo ""
  return
fi

# Auto-generate from bead description + design fields
bd show "$bead_id" --json 2>/dev/null | python3 - "$abs_spec" << 'PYEOF'
import json, sys
try:
    data = json.load(sys.stdin)
    bead = data[0] if isinstance(data, list) else data
    title = bead.get('title', 'Unknown')
    desc = bead.get('description', '')
    design = bead.get('design', '')
    with open(sys.argv[1], 'w') as f:
        f.write(f'# {title}\n\n')
        if desc:
            f.write(f'## Description\n\n{desc}\n\n')
        if design:
            f.write(f'## Design\n\n{design}\n\n')
except:
    sys.exit(1)
PYEOF

if [[ -f "$abs_spec" ]]; then
  echo "$spec_file"
else
  echo ""
fi
```

### `projects/your-project/hooks/pre_implement.sh`

```bash
#!/usr/bin/env bash
# Runs before each implement agent. Copies project context to worktree.

local bead_id="$1" spec_file="$2" worktree_path="$3"

# Copy CLAUDE.md to worktree if it exists
if [[ -f "${PROJECT_DIR}/CLAUDE.md" ]]; then
  cp "${PROJECT_DIR}/CLAUDE.md" "${worktree_path}/CLAUDE.md" 2>/dev/null || true
fi

# Copy spec file to worktree
if [[ -n "$spec_file" && -f "${PROJECT_DIR}/${spec_file}" ]]; then
  local wt_spec="${worktree_path}/${spec_file}"
  mkdir -p "$(dirname "$wt_spec")"
  cp "${PROJECT_DIR}/${spec_file}" "$wt_spec" 2>/dev/null || true
fi
```

## Step 5: Create Prompt Templates

### `projects/your-project/prompts/templates/implement.md.tmpl`

```markdown
You are implementing a task for the %PROJECT_NAME% project.

# Your Task

- **Bead**: %BEAD_ID%
- **Branch**: %BRANCH%
- **Spec**: %SPEC_FILE%

## Instructions

1. Read `%SPEC_FILE%` — this is your only goal definition
2. Read the target files before modifying them
3. Make changes ONE AT A TIME, verify each compiles
4. Commit when done

%REVIEW_CONTEXT%

## Validation

%VALIDATION_SKILLS%

## Rules

- Only touch files mentioned in the spec
- Do NOT add comments, docstrings, or refactoring beyond what's specified
- Keep changes minimal and focused
```

### `projects/your-project/prompts/templates/review.md.tmpl`

```markdown
You are reviewing an implementation for the %PROJECT_NAME% project.

# Review Task

- **Bead**: %BEAD_ID%
- **Spec**: %SPEC_FILE%

## Steps

1. Read `%SPEC_FILE%`
2. Run `git diff %MAIN_BRANCH%...HEAD --name-only` to see changes
3. Read each changed file
4. Run validation: %VALIDATION_SKILLS%
5. Write review to `%REVIEW_FILE%`:

```
### Status: PASS | NEEDS_CHANGES
### Issue 1 (highest priority)
File: path/to/file:LINE
Problem: ...
Fix: ...
### Summary
```

Number issues by priority. Keep each to 2-3 sentences max.
```

## Step 6: Create Your Work Items

```bash
# Create an epic
bd create --title="Your Feature Epic" --type=epic --priority=1

# Create beads under it
bd create --title="Implement X" --type=task --priority=1 --parent=YOUR-EPIC-ID
bd create --title="Implement Y" --type=task --priority=1 --parent=YOUR-EPIC-ID

# Set dependencies (Y depends on X)
bd dep add YOUR-Y-ID YOUR-X-ID

# Create the swarm molecule
bd swarm create YOUR-EPIC-ID
```

## Step 7: Write Spec Files

Create `.swarm/specs/BEAD-ID.md` for each bead. Follow this schema:

```markdown
# Title of the task

## Target File

`path/to/the/file.ext`

## What To Do

1. Step-by-step instructions
2. With exact code changes
3. And verification commands

## New Files

`path/to/new_file.ext` (files listed here skip existence validation)

## What NOT To Do

- Guard rails for the agent
- Files to avoid
- Patterns to not introduce
```

### Spec Quality Rules

The engine validates specs before spawning agents. In `strict` mode, specs MUST:

- Have a `## Target File` section
- Have a `## What To Do` section
- Reference files that exist in the repo (backtick-wrapped paths are checked)
- NOT target files in more than one `services/` subdirectory (split into separate beads)

Files that don't exist yet (e.g., new models, API files) should be listed under a `## New Files` or `## Creates` section — these paths are exempt from existence checks. Migration files (`*/migrations/*`) are always exempt.

### Writing Good Specs for MiniMax

MiniMax M2.7 works best with:
- **One target file per bead** — never ask it to modify 2+ files
- **Exact before/after code** — show what to change, not just describe it
- **Correct function signatures** — if you reference a function, match the real signature
- **Explicit verification command** — `cargo check -p crate-name`, `bun run build`, etc.

Bad spec (will stall):
```
Modify auth.rs and routes.rs to add middleware and remove old validation calls.
```

Good spec (will land):
```
## Target File
`services/api-gateway/src/handlers/auth.rs`

## What To Do
1. Find line 42: `serde_json::to_value(x).unwrap()`
2. Replace with: `serde_json::to_value(x).unwrap_or_else(|_| json!({"error": "fail"}))`
3. Run: `cargo check -p api-gateway`
```

## Step 8: Validate and Run

```bash
# Validate project config
python3 engine/tools/validate-project.py projects/your-project

# Validate swarm structure
bd swarm validate YOUR-EPIC-ID

# Run (set molecule root)
SWARM_MOL_ROOT=YOUR-MOLECULE-ID engine/run.sh --project projects/your-project

# Run in background
SWARM_MOL_ROOT=YOUR-MOLECULE-ID nohup engine/run.sh --project projects/your-project \
  > .swarm/logs/swarm.log 2>&1 &

# Monitor
bd swarm status YOUR-MOLECULE-ID
```

## Configuration Reference

### Environment Variables

| Variable | Required | Description |
|----------|----------|-------------|
| `MINIMAX_API_KEY` | Yes | MiniMax API key (from `.env`) |
| `MINIMAX_BASE_URL` | No | API endpoint (default: `https://api.minimax.io/anthropic`) |
| `SWARM_MOL_ROOT` | Yes | Molecule ID to orchestrate |
| `ENGINE_DIR` | No | Override engine directory location |
| `PROJECT_DIR` | No | Override project root (default: repo root) |

### Harness Options

| Harness | Set in project.toml | Description |
|---------|-------------------|-------------|
| `pi` | `harness = "pi"` | Pi Coding Agent CLI (legacy) |
| `minimax-direct` | `harness = "minimax-direct"` | Direct MiniMax API via Anthropic SDK (recommended) |

Claude Code CLI is always used for QA and escalation agents regardless of harness setting.

### Agent Pipeline

```
Implement (MiniMax) → Inner Review (MiniMax) → QA (Sonnet) → Merge
     ↑                        |                    |
     └── NEEDS_CHANGES ───────┘                    |
                                                   ↓
     Escalation (Opus) ←── NEEDS_REWORK ───────────┘
```

- **Implement + Review**: cycle up to `max_inner_cycles` times
- **QA**: up to `max_qa_retries` attempts, then escalate
- **Escalation**: Opus gets one shot — if it fails, bead is abandoned

### Directory Structure

```
your-repo/
├── .swarm/
│   ├── specs/           # Spec files (BEAD-ID.md)
│   ├── logs/            # Agent logs + API JSONL logs
│   ├── worktrees/       # Git worktrees (auto-managed)
│   ├── file-locks.json  # Prevents merge conflicts
│   └── merge-queue.json # Sequential merge queue
├── engine/              # Swarm engine (shared)
│   ├── engine.sh        # Core orchestrator
│   ├── events.sh        # Event constants
│   ├── run.sh           # Entry point
│   ├── agents/          # MiniMax harness
│   │   ├── client.py
│   │   ├── tools.py
│   │   ├── minimax.py
│   │   └── .venv/
│   └── tools/
│       └── validate-project.py
├── projects/
│   └── your-project/
│       ├── project.toml
│       ├── project.conf.sh  # Auto-generated
│       ├── hooks/
│       └── prompts/templates/
└── reviews/             # Review + QA reports
```
