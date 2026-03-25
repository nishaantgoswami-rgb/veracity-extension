#!/usr/bin/env python3
"""
Validate a project.toml and generate project.conf.sh for the swarm engine.

Usage:
    python3 validate-project.py <project-dir>
    python3 validate-project.py projects/yojak

Validates the TOML schema, checks hook scripts exist, and writes
a generated project.conf.sh that the engine can source.
"""

import sys
import os
import tomllib
from pathlib import Path

# Schema: field → (type, required, default)
SCHEMA = {
    "project": {
        "name": (str, True, None),
        "branch_prefix": (str, False, "swarm"),
        "main_branch": (str, False, "main"),
        "review_dir": (str, False, "reviews"),
        "prompt_dir": (str, True, None),
    },
    "agents": {
        "implement": {"provider": (str, True, None), "model": (str, True, None), "harness": (str, False, "pi")},
        "review": {"provider": (str, True, None), "model": (str, True, None), "harness": (str, False, "pi")},
        "qa": {"provider": (str, True, None), "model": (str, True, None)},
    },
    "limits": {
        "max_lanes": (int, False, 5),
        "max_qa_agents": (int, False, 2),
        "max_inner_cycles": (int, False, 5),
        "max_bead_spawns": (int, False, 12),
        "poll_interval": (int, False, 30),
        "probe_interval": (int, False, 60),
        "agent_timeout": (int, False, 600),
        "agent_liveness_grace": (int, False, 120),
        "max_retries": (int, False, 3),
        "max_qa_retries": (int, False, 1),
    },
    "spec": {
        "validation": (str, False, "strict"),
    },
    "merge": {
        "message": (str, False, "Merge: %BRANCH% — %PROJECT% block"),
    },
    "beads": {
        "mol_root": (str, False, ""),
    },
    "skills": {
        "auto_detect": (bool, False, True),
        "additional": (list, False, []),
    },
}

VALID_PROVIDERS = {"minimax", "claude", "openai", "anthropic"}
VALID_SPEC_MODES = {"strict", "warn", "off"}


def validate(config: dict, project_dir: Path) -> list[str]:
    """Validate config against schema. Returns list of error messages."""
    errors = []

    # Check required sections
    for section in ["project", "agents"]:
        if section not in config:
            errors.append(f"Missing required section: [{section}]")

    if errors:
        return errors

    # Validate project section
    proj = config.get("project", {})
    for field, (typ, required, default) in SCHEMA["project"].items():
        val = proj.get(field)
        if required and val is None:
            errors.append(f"[project] missing required field: {field}")
        elif val is not None and not isinstance(val, typ):
            errors.append(f"[project].{field} must be {typ.__name__}, got {type(val).__name__}")

    # Validate prompt_dir exists
    prompt_dir = proj.get("prompt_dir", "")
    if prompt_dir:
        # Will be resolved relative to PROJECT_DIR at runtime
        pass  # Can't validate at schema time without PROJECT_DIR

    # Validate agents section
    agents = config.get("agents", {})
    for phase in ["implement", "review", "qa"]:
        if phase not in agents:
            errors.append(f"[agents] missing required agent config: {phase}")
            continue
        agent = agents[phase]
        if not isinstance(agent, dict):
            errors.append(f"[agents.{phase}] must be a table")
            continue
        for field in ["provider", "model"]:
            if field not in agent:
                errors.append(f"[agents.{phase}] missing required field: {field}")
            elif not isinstance(agent[field], str):
                errors.append(f"[agents.{phase}].{field} must be string")
        provider = agent.get("provider", "")
        if provider and provider not in VALID_PROVIDERS:
            errors.append(f"[agents.{phase}].provider '{provider}' not in {VALID_PROVIDERS}")

    # Validate limits
    limits = config.get("limits", {})
    for field, (typ, required, default) in SCHEMA["limits"].items():
        val = limits.get(field)
        if val is not None:
            if not isinstance(val, typ):
                errors.append(f"[limits].{field} must be {typ.__name__}")
            elif isinstance(val, int) and val < 0:
                errors.append(f"[limits].{field} must be non-negative")

    # Validate spec mode
    spec = config.get("spec", {})
    validation = spec.get("validation", "strict")
    if validation not in VALID_SPEC_MODES:
        errors.append(f"[spec].validation '{validation}' not in {VALID_SPEC_MODES}")

    # Validate hooks directory
    hooks_dir = project_dir / "hooks"
    required_hooks = ["get_spec_file.sh", "filter_beads.sh", "count_open_beads.sh"]
    for hook in required_hooks:
        if not (hooks_dir / hook).exists():
            errors.append(f"Missing required hook: hooks/{hook}")

    return errors


def generate_conf_sh(config: dict, project_dir: Path) -> str:
    """Generate project.conf.sh content from validated TOML config."""
    proj = config.get("project", {})
    agents = config.get("agents", {})
    limits = config.get("limits", {})
    spec = config.get("spec", {})
    merge = config.get("merge", {})
    beads = config.get("beads", {})
    skills = config.get("skills", {})

    hooks_dir = project_dir / "hooks"

    lines = [
        '#!/usr/bin/env bash',
        '# AUTO-GENERATED from project.toml — do not edit directly',
        f'# Generated by: engine/tools/validate-project.py',
        '',
        '# ── Identity ──',
        f'SWARM_PROJECT_NAME="{proj.get("name", "")}"',
        f'SWARM_BRANCH_PREFIX="{proj.get("branch_prefix", "swarm")}"',
        '',
        '# ── Directories ──',
        f'SWARM_REVIEW_DIR="{proj.get("review_dir", "reviews")}"',
        f'SWARM_PROMPT_DIR="{proj.get("prompt_dir", "")}"',
        '',
        '# ── Agent Config ──',
        f'SWARM_IMPLEMENT_PROVIDER="{agents.get("implement", {}).get("provider", "minimax")}"',
        f'SWARM_IMPLEMENT_MODEL="{agents.get("implement", {}).get("model", "")}"',
        f'SWARM_IMPLEMENT_HARNESS="{agents.get("implement", {}).get("harness", "pi")}"',
        f'SWARM_REVIEW_PROVIDER="{agents.get("review", {}).get("provider", "minimax")}"',
        f'SWARM_REVIEW_MODEL="{agents.get("review", {}).get("model", "")}"',
        f'SWARM_REVIEW_HARNESS="{agents.get("review", {}).get("harness", "pi")}"',
        f'SWARM_QA_PROVIDER="{agents.get("qa", {}).get("provider", "claude")}"',
        f'SWARM_QA_MODEL="{agents.get("qa", {}).get("model", "sonnet")}"',
        '',
        '# ── Limits ──',
        f'SWARM_MAX_LANES={limits.get("max_lanes", 5)}',
        f'SWARM_MAX_QA_AGENTS={limits.get("max_qa_agents", 2)}',
        f'SWARM_MAX_INNER_CYCLES={limits.get("max_inner_cycles", 5)}',
        f'SWARM_MAX_BEAD_SPAWNS={limits.get("max_bead_spawns", 12)}',
        f'SWARM_POLL_INTERVAL={limits.get("poll_interval", 30)}',
        f'SWARM_PROBE_INTERVAL={limits.get("probe_interval", 60)}',
        f'SWARM_AGENT_TIMEOUT={limits.get("agent_timeout", 600)}',
        f'SWARM_AGENT_LIVENESS_GRACE={limits.get("agent_liveness_grace", 120)}',
        f'SWARM_MAX_RETRIES={limits.get("max_retries", 3)}',
        f'SWARM_MAX_QA_RETRIES={limits.get("max_qa_retries", 1)}',
        '',
        '# ── Spec Validation ──',
        f'SWARM_SPEC_VALIDATION="{spec.get("validation", "strict")}"',
        '',
        '# ── Merge ──',
        f'SWARM_MERGE_MSG="{merge.get("message", "Merge: %BRANCH% — %PROJECT% block")}"',
        '',
        '# ── Main branch ──',
        f'MAIN_BRANCH="{proj.get("main_branch", "main")}"',
        '',
        '# ── Beads Discovery ──',
        f'SWARM_MOL_ROOT="${{SWARM_MOL_ROOT:-{beads.get("mol_root", "")}}}"',
        '',
        '# ── Skills ──',
    ]

    if skills.get("auto_detect", True):
        lines.append('SWARM_SKILLS="auto"')
    else:
        additional = skills.get("additional", [])
        lines.append(f'SWARM_SKILLS="{" ".join(additional)}"')

    lines.extend([
        '',
        '# ============================================================',
        '# Hook Functions (generated from hooks/ directory)',
        '# ============================================================',
        '',
    ])

    # Generate hook functions that source the hook scripts
    hook_mappings = {
        "swarm_get_spec_file": "get_spec_file.sh",
        "swarm_filter_beads": "filter_beads.sh",
        "swarm_count_open_beads": "count_open_beads.sh",
        "swarm_pre_implement_hook": "pre_implement.sh",
    }

    for func_name, hook_file in hook_mappings.items():
        hook_path = hooks_dir / hook_file
        if hook_path.exists():
            # Inline the hook script as a function body
            lines.append(f'{func_name}() {{')
            with open(hook_path) as f:
                for line in f:
                    # Skip shebang and comment-only header lines
                    stripped = line.rstrip()
                    if stripped.startswith('#!') or (stripped.startswith('# Hook:') or stripped.startswith('# Args:') or stripped.startswith('# Returns') or stripped.startswith('# Reads') or stripped.startswith('# Counts') or stripped.startswith('# Runs') or stripped.startswith('# Stdout:')):
                        continue
                    lines.append(line.rstrip())
            lines.append('}')
            lines.append('')

    return '\n'.join(lines) + '\n'


def main():
    if len(sys.argv) < 2:
        print("Usage: validate-project.py <project-dir>", file=sys.stderr)
        sys.exit(1)

    project_dir = Path(sys.argv[1])
    toml_path = project_dir / "project.toml"

    if not toml_path.exists():
        print(f"ERROR: {toml_path} not found", file=sys.stderr)
        sys.exit(1)

    # Parse TOML
    try:
        with open(toml_path, "rb") as f:
            config = tomllib.load(f)
    except tomllib.TOMLDecodeError as e:
        print(f"ERROR: Invalid TOML in {toml_path}: {e}", file=sys.stderr)
        sys.exit(1)

    # Validate
    errors = validate(config, project_dir)
    if errors:
        print(f"ERROR: {toml_path} has {len(errors)} validation error(s):", file=sys.stderr)
        for err in errors:
            print(f"  - {err}", file=sys.stderr)
        sys.exit(1)

    # Generate conf.sh
    conf_sh = generate_conf_sh(config, project_dir)
    conf_path = project_dir / "project.conf.sh"
    with open(conf_path, "w") as f:
        f.write(conf_sh)

    print(f"OK: {toml_path} valid, generated {conf_path}")


if __name__ == "__main__":
    main()
