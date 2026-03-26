"""Supervisor state persistence and cost gating.

Maintains `.swarm/supervisor-state.json` across poll cycles so the
supervisor knows what it has already diagnosed and how much budget
it has spent.
"""

import json
import time
from dataclasses import dataclass, field
from pathlib import Path


@dataclass
class BeadDiagnosis:
    """Record of a diagnosis for a single bead."""
    last_category: str = ""
    last_action: str = ""
    action_ts: float = 0.0
    diagnosis_count: int = 0
    llm_calls: int = 0
    spawn_count_at_diagnosis: int = 0


@dataclass
class SupervisorState:
    """Full supervisor state, serialized to JSON between calls."""
    diagnosed_beads: dict[str, BeadDiagnosis] = field(default_factory=dict)
    systemic_patterns: dict[str, list[str]] = field(default_factory=dict)
    total_llm_calls: int = 0
    last_report_ts: float = 0.0

    # ── Gating ──

    def should_diagnose(
        self,
        bead_id: str,
        spawn_count: int,
        max_llm_calls: int = 50,
        cooldown_spawns: int = 2,
    ) -> bool:
        """Return True if this bead warrants a diagnosis attempt."""
        # Too early — let the agent have a couple of tries first
        if spawn_count < 2:
            return False

        # Global LLM budget exhausted
        if self.total_llm_calls >= max_llm_calls:
            return False

        prev = self.diagnosed_beads.get(bead_id)
        if prev:
            # Already diagnosed too many times — escalate to human instead
            if prev.diagnosis_count >= 3:
                return False
            # Cooldown: don't re-diagnose if fewer than N new spawns since last
            if spawn_count - prev.spawn_count_at_diagnosis < cooldown_spawns:
                return False

        return True

    def record_diagnosis(
        self,
        bead_id: str,
        category: str,
        action: str,
        spawn_count: int,
        used_llm: bool,
    ) -> None:
        """Record that a diagnosis was made."""
        prev = self.diagnosed_beads.get(bead_id)
        if prev:
            prev.last_category = category
            prev.last_action = action
            prev.action_ts = time.time()
            prev.diagnosis_count += 1
            prev.spawn_count_at_diagnosis = spawn_count
            if used_llm:
                prev.llm_calls += 1
                self.total_llm_calls += 1
        else:
            diag = BeadDiagnosis(
                last_category=category,
                last_action=action,
                action_ts=time.time(),
                diagnosis_count=1,
                spawn_count_at_diagnosis=spawn_count,
                llm_calls=1 if used_llm else 0,
            )
            self.diagnosed_beads[bead_id] = diag
            if used_llm:
                self.total_llm_calls += 1

    def record_systemic(self, pattern: str, bead_id: str) -> None:
        """Track an error pattern seen across beads."""
        beads = self.systemic_patterns.setdefault(pattern, [])
        if bead_id not in beads:
            beads.append(bead_id)

    def is_systemic(self, pattern: str) -> bool:
        """Return True if this pattern has been seen in 2+ beads."""
        return len(self.systemic_patterns.get(pattern, [])) >= 2


# ── Serialization ──

def load_state(path: Path) -> SupervisorState:
    """Load state from JSON file, or return fresh state."""
    if not path.is_file():
        return SupervisorState()
    try:
        raw = json.loads(path.read_text())
    except (json.JSONDecodeError, OSError):
        return SupervisorState()

    state = SupervisorState(
        total_llm_calls=raw.get("total_llm_calls", 0),
        last_report_ts=raw.get("last_report_ts", 0.0),
    )

    for bead_id, d in raw.get("diagnosed_beads", {}).items():
        state.diagnosed_beads[bead_id] = BeadDiagnosis(
            last_category=d.get("last_category", ""),
            last_action=d.get("last_action", ""),
            action_ts=d.get("action_ts", 0.0),
            diagnosis_count=d.get("diagnosis_count", 0),
            llm_calls=d.get("llm_calls", 0),
            spawn_count_at_diagnosis=d.get("spawn_count_at_diagnosis", 0),
        )

    for pattern, beads in raw.get("systemic_patterns", {}).items():
        state.systemic_patterns[pattern] = list(beads)

    return state


def save_state(state: SupervisorState, path: Path) -> None:
    """Persist state to JSON file."""
    path.parent.mkdir(parents=True, exist_ok=True)

    diagnosed = {}
    for bead_id, d in state.diagnosed_beads.items():
        diagnosed[bead_id] = {
            "last_category": d.last_category,
            "last_action": d.last_action,
            "action_ts": d.action_ts,
            "diagnosis_count": d.diagnosis_count,
            "llm_calls": d.llm_calls,
            "spawn_count_at_diagnosis": d.spawn_count_at_diagnosis,
        }

    raw = {
        "diagnosed_beads": diagnosed,
        "systemic_patterns": state.systemic_patterns,
        "total_llm_calls": state.total_llm_calls,
        "last_report_ts": state.last_report_ts,
    }
    path.write_text(json.dumps(raw, indent=2) + "\n")
