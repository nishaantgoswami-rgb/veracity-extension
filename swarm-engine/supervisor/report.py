"""Structured progress report generation.

Reads events.jsonl and supervisor state to produce a markdown report
showing pipeline health, active diagnoses, and human intervention queue.
"""

import json
import time
from collections import Counter, defaultdict
from pathlib import Path

from state import SupervisorState


def generate_report(
    state: SupervisorState,
    events_file: Path,
    output_file: Path,
    project_name: str = "Swarm",
) -> str:
    """Generate a structured supervisor report. Returns the markdown content."""
    events = _load_events(events_file)
    ts = time.strftime("%Y-%m-%d %H:%M:%S")

    sections = [
        f"# {project_name} — Supervisor Report",
        f"Generated: {ts}\n",
    ]

    # Pipeline summary
    sections.append(_pipeline_summary(events))

    # Supervisor actions taken
    sections.append(_supervisor_actions(state))

    # Systemic patterns
    sections.append(_systemic_patterns(state))

    # Human intervention queue
    sections.append(_human_queue(state))

    # Cost summary
    sections.append(_cost_summary(state))

    content = "\n".join(sections)

    output_file.parent.mkdir(parents=True, exist_ok=True)
    output_file.write_text(content)

    return content


def _load_events(events_file: Path) -> list[dict]:
    """Load all events from JSONL."""
    if not events_file.is_file():
        return []
    events = []
    for line in events_file.read_text(errors="replace").splitlines():
        line = line.strip()
        if not line:
            continue
        try:
            events.append(json.loads(line))
        except json.JSONDecodeError:
            continue
    return events


def _pipeline_summary(events: list[dict]) -> str:
    """Bead counts by pipeline stage."""
    beads: dict[str, str] = {}  # bead_id → latest state
    spawn_counts: Counter = Counter()
    merge_count = 0
    park_count = 0

    for evt in events:
        etype = evt.get("event", evt.get("type", ""))
        bead_id = evt.get("bead_id", "")

        if "spawn" in etype.lower() and "implement" in etype.lower():
            beads[bead_id] = "implementing"
            spawn_counts[bead_id] += 1
        elif "spawn" in etype.lower() and "review" in etype.lower():
            beads[bead_id] = "reviewing"
        elif "spawn" in etype.lower() and "qa" in etype.lower():
            beads[bead_id] = "qa"
        elif "spawn" in etype.lower() and "escalat" in etype.lower():
            beads[bead_id] = "escalating"
        elif "merge" in etype.lower() and "complete" in etype.lower():
            beads[bead_id] = "merged"
            merge_count += 1
        elif "park" in etype.lower():
            beads[bead_id] = "parked"
            park_count += 1
        elif "abandon" in etype.lower():
            beads[bead_id] = "abandoned"

    stage_counts = Counter(beads.values())
    total = len(beads)
    completed = stage_counts.get("merged", 0)
    rate = f"{completed}/{total} ({completed*100//total}%)" if total else "0/0"

    lines = [
        "## Pipeline Summary\n",
        f"| Stage | Count |",
        f"|-------|-------|",
    ]
    for stage in ["implementing", "reviewing", "qa", "escalating", "merged", "parked", "abandoned"]:
        count = stage_counts.get(stage, 0)
        if count > 0:
            lines.append(f"| {stage.capitalize()} | {count} |")
    lines.append(f"| **Total** | **{total}** |")
    lines.append(f"\nCompletion: **{rate}**")

    # Spawn efficiency
    if spawn_counts:
        avg_spawns = sum(spawn_counts.values()) / len(spawn_counts)
        max_spawns = max(spawn_counts.values())
        worst = spawn_counts.most_common(1)[0]
        lines.append(f"\nSpawn efficiency: avg {avg_spawns:.1f} spawns/bead, max {max_spawns} ({worst[0]})")

    return "\n".join(lines) + "\n"


def _supervisor_actions(state: SupervisorState) -> str:
    """What the supervisor has done."""
    if not state.diagnosed_beads:
        return "## Supervisor Actions\n\nNo diagnoses yet.\n"

    lines = [
        "## Supervisor Actions\n",
        "| Bead | Category | Action | Count |",
        "|------|----------|--------|-------|",
    ]
    for bead_id, diag in sorted(state.diagnosed_beads.items()):
        lines.append(f"| {bead_id} | {diag.last_category} | {diag.last_action} | {diag.diagnosis_count} |")

    return "\n".join(lines) + "\n"


def _systemic_patterns(state: SupervisorState) -> str:
    """Error patterns seen across multiple beads."""
    systemic = {k: v for k, v in state.systemic_patterns.items() if len(v) >= 2}
    if not systemic:
        return "## Systemic Patterns\n\nNone detected.\n"

    lines = [
        "## Systemic Patterns\n",
        "These errors appeared in 2+ beads — may indicate a shared root cause:\n",
    ]
    for pattern, beads in sorted(systemic.items(), key=lambda x: -len(x[1])):
        lines.append(f"- **{pattern}** — affects {len(beads)} beads: {', '.join(beads)}")

    return "\n".join(lines) + "\n"


def _human_queue(state: SupervisorState) -> str:
    """Beads that need human attention."""
    human_beads = []
    for bead_id, diag in state.diagnosed_beads.items():
        if diag.last_action in ("ESCALATE_HUMAN", "PARK_WITH_DIAGNOSIS"):
            human_beads.append((bead_id, diag))
        elif diag.diagnosis_count >= 3:
            human_beads.append((bead_id, diag))

    if not human_beads:
        return "## Human Intervention Queue\n\nEmpty — all beads progressing.\n"

    lines = [
        "## Human Intervention Queue\n",
    ]
    for bead_id, diag in human_beads:
        lines.append(f"- **{bead_id}**: {diag.last_category} — diagnosed {diag.diagnosis_count}x, last action: {diag.last_action}")

    return "\n".join(lines) + "\n"


def _cost_summary(state: SupervisorState) -> str:
    """Supervisor LLM cost."""
    per_bead = sum(d.llm_calls for d in state.diagnosed_beads.values())
    return f"""## Supervisor Cost

- Total LLM calls: **{state.total_llm_calls}**
- Beads diagnosed: **{len(state.diagnosed_beads)}**
- Avg LLM calls/bead: **{per_bead/len(state.diagnosed_beads):.1f}** (of diagnosed beads)
""" if state.diagnosed_beads else "## Supervisor Cost\n\nNo LLM calls yet.\n"
