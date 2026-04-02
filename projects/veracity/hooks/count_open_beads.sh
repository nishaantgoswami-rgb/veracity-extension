#!/usr/bin/env bash
# Counts non-closed beads in this molecule. Stdout: integer.

bd list --all --json --flat 2>/dev/null | \
  python3 -c "
import json, subprocess, sys
try:
    data = json.load(sys.stdin)
    mol_root = '${MOL_ROOT}'
    by_id = {item['id']: item for item in data}

    # Resolve molecule -> root issue
    root_id = None
    mol = by_id.get(mol_root, {})
    mol_show = subprocess.run(['bd', 'show', mol_root, '--json'], capture_output=True, text=True, timeout=5)
    mol_data = json.loads(mol_show.stdout)
    m = mol_data[0] if isinstance(mol_data, list) else mol_data
    for dep in m.get('dependencies', []):
        if dep.get('issue_type') in ('epic', 'feature', 'task'):
            root_id = dep.get('id')
            break
    if not root_id and mol.get('issue_type') in ('epic', 'feature', 'task'):
        root_id = mol_root

    if not root_id:
        print(0)
        sys.exit(0)

    root = by_id.get(root_id, {})

    def count_open(parent_id):
        n = 0
        for item in data:
            if item.get('parent') == parent_id:
                ctype = item.get('issue_type', '')
                if ctype not in ('epic', 'molecule') and item.get('status') not in ('closed',):
                    n += 1
                n += count_open(item['id'])
        return n

    total = count_open(root_id)
    if total == 0 and root.get('issue_type') not in ('epic', 'molecule') and root.get('status') not in ('closed',):
        total = 1

    print(total)
except:
    print(0)
" 2>/dev/null || echo "0"
