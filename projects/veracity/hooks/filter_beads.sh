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
