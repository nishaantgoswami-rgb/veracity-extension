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
