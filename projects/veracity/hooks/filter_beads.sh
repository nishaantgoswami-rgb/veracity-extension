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

    all_json = subprocess.run(
        ["bd", "list", "--all", "--json", "--flat"],
        capture_output=True, text=True, timeout=10
    )
    all_items = json.loads(all_json.stdout) if all_json.stdout else []

    # Resolve molecule/root → root issue via bd show
    root_id = None
    try:
        mol_json = subprocess.run(
            ["bd", "show", mol_root, "--json"],
            capture_output=True, text=True, timeout=5
        )
        mol_data = json.loads(mol_json.stdout)
        mol = mol_data[0] if isinstance(mol_data, list) else mol_data
        for dep in mol.get('dependencies', []):
            if dep.get('issue_type') in ('epic', 'feature', 'task'):
                root_id = dep.get('id')
                break
    except:
        pass

    if not root_id:
        for item in all_items:
            if item.get('id') == mol_root and item.get('issue_type') in ('epic', 'feature', 'task'):
                root_id = mol_root
                break

    if not root_id:
        sys.exit(0)

    # Find all descendant non-epic/non-molecule issues under the root.
    input_ids = {item.get('id') for item in data}
    children_by_parent = {}
    for item in all_items:
        children_by_parent.setdefault(item.get('parent'), []).append(item)

    target_ids = set()

    def collect(parent_id):
        for child in children_by_parent.get(parent_id, []):
            ctype = child.get('issue_type')
            cid = child.get('id')
            if ctype not in ('epic', 'molecule'):
                target_ids.add(cid)
            collect(cid)

    collect(root_id)

    # If the root itself is a concrete work item and there are no descendants,
    # dispatch the root bead directly.
    if not target_ids:
        root = next((item for item in all_items if item.get('id') == root_id), None)
        if root and root.get('issue_type') not in ('epic', 'molecule'):
            target_ids.add(root_id)

    # Fallback: query bd children directly if the recursive list was empty.
    if not target_ids:
        try:
            children_json = subprocess.run(
                ["bd", "children", root_id, "--json"],
                capture_output=True, text=True, timeout=5
            )
            all_children = json.loads(children_json.stdout)
            target_ids = {c.get('id') for c in all_children if c.get('issue_type') not in ('epic', 'molecule')}
        except:
            pass

    for cid in target_ids:
        if cid in input_ids:
            print(cid)
except:
    pass
PYEOF

rm -f "$input_file"
