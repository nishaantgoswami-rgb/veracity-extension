"""Action types and execution — what the supervisor tells the engine to do.

Actions are returned as JSON dicts to the bash wrapper. Some actions
(spec rewrite, hint file creation) are executed in Python before returning.
Others (bd create for splits, status updates) are returned as instructions
for the bash layer to execute.
"""

import json
import shutil
import subprocess
import time
from dataclasses import dataclass
from pathlib import Path

from context import SupervisorContext
from diagnose import Diagnosis


# ── Action types ──

ACTION_NOOP = "NOOP"
ACTION_REWRITE_SPEC = "REWRITE_SPEC"
ACTION_INJECT_CONTEXT = "INJECT_CONTEXT"
ACTION_SPLIT_BEAD = "SPLIT_BEAD"
ACTION_ESCALATE_HUMAN = "ESCALATE_HUMAN"
ACTION_PARK_WITH_DIAGNOSIS = "PARK_WITH_DIAGNOSIS"
ACTION_ADJUST_CONFIG = "ADJUST_CONFIG"
ACTION_RETRY_CLEAN = "RETRY_CLEAN"


@dataclass
class ActionResult:
    """What we return to the bash wrapper via stdout JSON."""
    action: str
    bead_id: str
    reason: str
    success: bool = True
    details: dict | None = None

    def to_json(self) -> str:
        d = {
            "action": self.action,
            "bead_id": self.bead_id,
            "reason": self.reason,
            "success": self.success,
        }
        if self.details:
            d["details"] = self.details
        return json.dumps(d)


def execute_action(
    diagnosis: Diagnosis,
    ctx: SupervisorContext,
    project_dir: str,
) -> ActionResult:
    """Execute the prescribed action. Returns an ActionResult for the bash layer."""
    action = diagnosis.recommended_action
    bead_id = ctx.bead_id
    project = Path(project_dir)

    if action == ACTION_NOOP:
        return ActionResult(action=ACTION_NOOP, bead_id=bead_id, reason=diagnosis.findings)

    if action == ACTION_REWRITE_SPEC:
        return _rewrite_spec(diagnosis, ctx, project)

    if action == ACTION_INJECT_CONTEXT:
        return _inject_context(diagnosis, ctx, project)

    if action == ACTION_SPLIT_BEAD:
        return _split_bead(diagnosis, ctx, project)

    if action == ACTION_ESCALATE_HUMAN:
        return _escalate_human(diagnosis, ctx)

    if action == ACTION_PARK_WITH_DIAGNOSIS:
        return _park_with_diagnosis(diagnosis, ctx)

    if action == ACTION_RETRY_CLEAN:
        return _retry_clean(diagnosis, ctx, project)

    if action == ACTION_ADJUST_CONFIG:
        return _adjust_config(diagnosis, ctx, project)

    return ActionResult(
        action=ACTION_NOOP,
        bead_id=bead_id,
        reason=f"Unknown action: {action}",
        success=False,
    )


# ── Action implementations ──

def _rewrite_spec(diagnosis: Diagnosis, ctx: SupervisorContext, project: Path) -> ActionResult:
    """Rewrite the spec file with corrections."""
    spec_dir = project / ".swarm" / "specs"
    spec_file = spec_dir / f"{ctx.bead_id}.md"

    if not spec_file.is_file():
        return ActionResult(
            action=ACTION_REWRITE_SPEC,
            bead_id=ctx.bead_id,
            reason="Spec file not found — cannot rewrite",
            success=False,
        )

    # Only rewrite at high confidence
    if diagnosis.confidence < 0.85:
        # Downgrade to context injection instead
        return _inject_context(diagnosis, ctx, project)

    # Backup original
    orig = spec_dir / f"{ctx.bead_id}.md.orig"
    if not orig.exists():
        shutil.copy2(spec_file, orig)

    # Audit trail
    ts = time.strftime("%Y%m%d-%H%M%S")
    audit = spec_dir / f"{ctx.bead_id}.md.supervisor-{ts}"
    shutil.copy2(spec_file, audit)

    params = diagnosis.action_params
    fix_type = params.get("fix_type", "")

    if fix_type == "missing_files" and params.get("missing"):
        # For missing files, we can't auto-fix — inject context instead
        return _inject_context(diagnosis, ctx, project)

    if fix_type == "signature_mismatch" and params.get("missing_fns"):
        # Add a note to the spec about correct signatures
        note = f"\n\n## Supervisor Note\n\nThe following function names were not found in the target file and may need correction: {params['missing_fns']}\nRead the target file first and use the actual function/method names present in the code.\n"
        current = spec_file.read_text(errors="replace")
        spec_file.write_text(current + note)
        return ActionResult(
            action=ACTION_REWRITE_SPEC,
            bead_id=ctx.bead_id,
            reason=f"Appended signature correction note to spec: {params['missing_fns']}",
            details={"fix_type": fix_type, "backup": str(audit)},
        )

    # If LLM provided full new spec content
    new_content = params.get("new_spec_content")
    if new_content:
        spec_file.write_text(new_content)
        return ActionResult(
            action=ACTION_REWRITE_SPEC,
            bead_id=ctx.bead_id,
            reason=f"Rewrote spec based on diagnosis: {diagnosis.findings[:200]}",
            details={"backup": str(audit)},
        )

    # Fallback: inject context
    return _inject_context(diagnosis, ctx, project)


def _inject_context(diagnosis: Diagnosis, ctx: SupervisorContext, project: Path) -> ActionResult:
    """Write a hint file that the next agent spawn will consume."""
    hints_dir = project / ".swarm" / "supervisor-hints"
    hints_dir.mkdir(parents=True, exist_ok=True)

    hint_file = hints_dir / f"{ctx.bead_id}.txt"
    hint = diagnosis.action_params.get("hint", diagnosis.findings)

    content = f"""## Supervisor Diagnosis

Category: {diagnosis.category}
Confidence: {diagnosis.confidence:.0%}

{hint}

Previous attempt details:
- Phase: {ctx.phase}
- Verdict: {ctx.verdict}
- Spawn count: {ctx.spawn_count}
"""

    if diagnosis.action_params.get("compilation_errors"):
        content += f"\nCompilation errors from previous run:\n"
        for err in diagnosis.action_params["compilation_errors"][:5]:
            content += f"  - {err}\n"

    hint_file.write_text(content)

    return ActionResult(
        action=ACTION_INJECT_CONTEXT,
        bead_id=ctx.bead_id,
        reason=f"Wrote hint for next spawn: {hint[:200]}",
        details={"hint_file": str(hint_file)},
    )


def _split_bead(diagnosis: Diagnosis, ctx: SupervisorContext, project: Path) -> ActionResult:
    """Decompose a bead into smaller sub-beads."""
    params = diagnosis.action_params
    sub_tasks = params.get("sub_tasks", [])

    if not sub_tasks and ctx.spec_target_files and len(ctx.spec_target_files) > 1:
        # Auto-generate sub-tasks from target files
        sub_tasks = []
        for fpath in ctx.spec_target_files:
            sub_tasks.append({
                "title": f"Modify {Path(fpath).name}",
                "target_file": fpath,
                "what_to_do": f"Apply changes to {fpath} as described in parent spec",
            })

    if not sub_tasks:
        return ActionResult(
            action=ACTION_SPLIT_BEAD,
            bead_id=ctx.bead_id,
            reason="Cannot determine how to split — no sub-tasks provided",
            success=False,
        )

    created_ids = []
    spec_dir = project / ".swarm" / "specs"
    spec_dir.mkdir(parents=True, exist_ok=True)

    for i, task in enumerate(sub_tasks, 1):
        title = task.get("title", f"Part {i} of {ctx.bead_id}")
        target_file = task.get("target_file", "")
        what_to_do = task.get("what_to_do", "See parent spec")

        # Create bead via bd
        try:
            result = subprocess.run(
                ["bd", "create",
                 f"--title={title}",
                 f"--description=Split from {ctx.bead_id} by supervisor. Target: {target_file}",
                 "--type=task",
                 "--priority=1"],
                capture_output=True, text=True, timeout=10,
            )
            # Parse bead ID from output (format: "Created: Yojak-xxxx")
            output = result.stdout.strip()
            new_id = ""
            for word in output.split():
                if word.startswith("Yojak-") or word.startswith("beads-"):
                    new_id = word.rstrip(".")
                    break

            if new_id:
                created_ids.append(new_id)

                # Write spec for new bead
                spec_content = f"""# {title}

## Target File

`{target_file}`

## What To Do

{what_to_do}

## Context

Split from parent bead {ctx.bead_id} by supervisor.
Reason: {diagnosis.findings[:200]}
"""
                (spec_dir / f"{new_id}.md").write_text(spec_content)
        except (subprocess.TimeoutExpired, OSError):
            continue

    if created_ids:
        # Update parent bead
        try:
            subprocess.run(
                ["bd", "update", ctx.bead_id,
                 f"--notes=Decomposed by supervisor into: {', '.join(created_ids)}. Reason: {diagnosis.findings[:200]}"],
                capture_output=True, text=True, timeout=10,
            )
        except (subprocess.TimeoutExpired, OSError):
            pass

    return ActionResult(
        action=ACTION_SPLIT_BEAD,
        bead_id=ctx.bead_id,
        reason=f"Split into {len(created_ids)} sub-beads: {created_ids}",
        success=len(created_ids) > 0,
        details={"new_bead_ids": created_ids},
    )


def _escalate_human(diagnosis: Diagnosis, ctx: SupervisorContext) -> ActionResult:
    """Mark bead as blocked with a clear diagnosis for human attention."""
    notes = f"SUPERVISOR ESCALATION: {diagnosis.category}\n\n{diagnosis.findings}"
    try:
        subprocess.run(
            ["bd", "update", ctx.bead_id,
             "--status=blocked",
             f"--notes={notes}"],
            capture_output=True, text=True, timeout=10,
        )
    except (subprocess.TimeoutExpired, OSError):
        pass

    return ActionResult(
        action=ACTION_ESCALATE_HUMAN,
        bead_id=ctx.bead_id,
        reason=f"Escalated to human: {diagnosis.findings[:200]}",
        details={"diagnosis": diagnosis.category},
    )


def _park_with_diagnosis(diagnosis: Diagnosis, ctx: SupervisorContext) -> ActionResult:
    """Park the bead but with a clear explanation."""
    notes = f"PARKED by supervisor: {diagnosis.category}\n\n{diagnosis.findings}"
    try:
        subprocess.run(
            ["bd", "update", ctx.bead_id,
             "--status=blocked",
             f"--notes={notes}"],
            capture_output=True, text=True, timeout=10,
        )
    except (subprocess.TimeoutExpired, OSError):
        pass

    return ActionResult(
        action=ACTION_PARK_WITH_DIAGNOSIS,
        bead_id=ctx.bead_id,
        reason=f"Parked with diagnosis: {diagnosis.category} — {diagnosis.findings[:200]}",
    )


def _retry_clean(diagnosis: Diagnosis, ctx: SupervisorContext, project: Path) -> ActionResult:
    """Clear stale state so the next retry gets a clean slate."""
    # Remove old hints
    hint_file = project / ".swarm" / "supervisor-hints" / f"{ctx.bead_id}.txt"
    if hint_file.exists():
        hint_file.unlink()

    return ActionResult(
        action=ACTION_RETRY_CLEAN,
        bead_id=ctx.bead_id,
        reason=f"Cleared stale state for clean retry: {diagnosis.findings[:200]}",
    )


def _adjust_config(diagnosis: Diagnosis, ctx: SupervisorContext, project: Path) -> ActionResult:
    """Write a config override for the engine to source."""
    overrides_file = project / ".swarm" / "supervisor-overrides.sh"
    params = diagnosis.action_params
    key = params.get("config_key", "")
    value = params.get("config_value", "")

    if not key or not value:
        return ActionResult(
            action=ACTION_ADJUST_CONFIG,
            bead_id=ctx.bead_id,
            reason="No config key/value provided",
            success=False,
        )

    # Append override (engine sources this file)
    with open(overrides_file, "a") as f:
        f.write(f'{key}="{value}"  # supervisor override for {ctx.bead_id}\n')

    return ActionResult(
        action=ACTION_ADJUST_CONFIG,
        bead_id=ctx.bead_id,
        reason=f"Set {key}={value}",
        details={"key": key, "value": value},
    )
