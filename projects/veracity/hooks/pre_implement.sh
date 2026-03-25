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
