#!/usr/bin/env bash
# ============================================================
# Swarm Engine Runner
# ============================================================
#
# Loads a project config and runs the swarm engine.
#
# Usage:
#   ./engine/run.sh --project projects/yojak [engine-options]
#   ./engine/run.sh --project projects/yojak --dry-run
#   ./engine/run.sh --project projects/yojak --once
#   ./engine/run.sh --project projects/yojak --max-lanes 2 --once
#
# Environment:
#   PROJECT_DIR   Override the working directory (default: repo root)
#   ENGINE_DIR    Override engine location (default: directory of this script)
#
# ============================================================

set -euo pipefail

ENGINE_DIR="${ENGINE_DIR:-$(cd "$(dirname "$0")" && pwd)}"
export ENGINE_DIR

# ── Parse --project flag (must come first) ──
PROJECT_CONF_DIR=""
ENGINE_ARGS=()

while [[ $# -gt 0 ]]; do
  case "$1" in
    --project)
      shift
      PROJECT_CONF_DIR="$1"
      shift
      ;;
    *)
      ENGINE_ARGS+=("$1")
      shift
      ;;
  esac
done

if [[ -z "$PROJECT_CONF_DIR" ]]; then
  echo "ERROR: --project <dir> is required" >&2
  echo "Usage: $0 --project projects/yojak [engine-options]" >&2
  exit 1
fi

# ── Resolve paths ──
# PROJECT_DIR is the repo root (where .env, .swarm/, etc. live)
# For now, derive from ENGINE_DIR location. Override via env if needed.
PROJECT_DIR="${PROJECT_DIR:-$(cd "$ENGINE_DIR/.." && pwd)}"
export PROJECT_DIR

# Resolve project config dir (relative to PROJECT_DIR if not absolute)
if [[ "$PROJECT_CONF_DIR" != /* ]]; then
  PROJECT_CONF_DIR="${PROJECT_DIR}/${PROJECT_CONF_DIR}"
fi

export PROJECT_CONF_DIR

# ── Source .env for API keys ──
if [[ -f "${PROJECT_DIR}/.env" ]]; then
  set -a
  source "${PROJECT_DIR}/.env"
  set +a
fi

# ── Validate and generate project.conf.sh from project.toml ──
if [[ -f "${PROJECT_CONF_DIR}/project.toml" ]]; then
  if ! python3 "${ENGINE_DIR}/tools/validate-project.py" "${PROJECT_CONF_DIR}"; then
    echo "ERROR: Project config validation failed" >&2
    exit 1
  fi
elif [[ ! -f "${PROJECT_CONF_DIR}/project.conf.sh" ]]; then
  echo "ERROR: Neither project.toml nor project.conf.sh found in ${PROJECT_CONF_DIR}" >&2
  exit 1
fi

# ── Set engine defaults ──
# Skills directory: engine ships common skills, project can override
export SWARM_SKILLS_DIR="${SWARM_SKILLS_DIR:-${ENGINE_DIR}/skills}"

# ── Load project config, then the engine ──
source "${PROJECT_CONF_DIR}/project.conf.sh"
source "${ENGINE_DIR}/engine.sh"

# ── Run ──
swarm_main "${ENGINE_ARGS[@]}"
