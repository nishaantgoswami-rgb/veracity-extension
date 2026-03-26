"""Context builder — assembles all information the supervisor needs to diagnose a bead.

Reads spec files, agent logs, review files, events, and diff stats,
then packages them into a SupervisorContext for the diagnosis layer.
"""

import hashlib
import json
import re
import subprocess
from dataclasses import dataclass, field
from pathlib import Path


@dataclass
class SupervisorContext:
    """Everything the supervisor needs to diagnose a bead."""
    bead_id: str
    phase: str                          # last phase: implement, review, qa, escalation
    verdict: str                        # engine verdict: SUCCESS, HARD_FAILURE, etc.
    spawn_count: int = 0
    inner_cycle: int = 0

    # Content
    spec_content: str = ""
    spec_target_files: list[str] = field(default_factory=list)
    latest_log_tail: str = ""           # last 200 lines of most recent agent log
    previous_log_tail: str = ""         # last 200 lines of second-most-recent log (for loop detection)
    review_content: str = ""            # most recent review file content
    qa_content: str = ""                # most recent QA file content

    # Signals
    changed_files: list[str] = field(default_factory=list)    # files actually changed vs main
    diff_stats: str = ""                # diffstat output
    recent_events: list[dict] = field(default_factory=list)   # last 20 events for this bead

    # Hashes for loop detection
    latest_log_hash: str = ""
    previous_log_hash: str = ""

    def to_dict(self) -> dict:
        """Serialize for JSON transport to supervisor CLI."""
        return {
            "bead_id": self.bead_id,
            "phase": self.phase,
            "verdict": self.verdict,
            "spawn_count": self.spawn_count,
            "inner_cycle": self.inner_cycle,
            "spec_content": self.spec_content,
            "spec_target_files": self.spec_target_files,
            "latest_log_tail": self.latest_log_tail,
            "previous_log_tail": self.previous_log_tail,
            "review_content": self.review_content,
            "qa_content": self.qa_content,
            "changed_files": self.changed_files,
            "diff_stats": self.diff_stats,
            "recent_events": self.recent_events,
            "latest_log_hash": self.latest_log_hash,
            "previous_log_hash": self.previous_log_hash,
        }

    @classmethod
    def from_dict(cls, d: dict) -> "SupervisorContext":
        """Deserialize from JSON."""
        return cls(**{k: v for k, v in d.items() if k in cls.__dataclass_fields__})


def _tail(path: Path, lines: int = 200) -> str:
    """Read last N lines from a file."""
    if not path.is_file():
        return ""
    try:
        all_lines = path.read_text(errors="replace").splitlines()
        return "\n".join(all_lines[-lines:])
    except OSError:
        return ""


def _hash_content(text: str) -> str:
    """SHA256 of content, for loop detection."""
    if not text:
        return ""
    return hashlib.sha256(text.encode()).hexdigest()[:16]


def _find_logs(log_dir: Path, bead_id: str, phase: str | None = None) -> list[Path]:
    """Find log files for a bead, sorted newest first."""
    if not log_dir.is_dir():
        return []
    pattern = f"{bead_id}-{phase}-*.log" if phase else f"{bead_id}-*.log"
    logs = sorted(log_dir.glob(pattern), key=lambda p: p.stat().st_mtime, reverse=True)
    return logs


def _extract_target_files(spec_content: str) -> list[str]:
    """Extract file paths from ## Target File section of spec."""
    files = []
    in_target = False
    for line in spec_content.split("\n"):
        if re.match(r"^##\s+Target\s+File", line, re.IGNORECASE):
            in_target = True
            continue
        if in_target:
            if line.startswith("##"):
                break
            for m in re.finditer(r"`([^`]+)`", line):
                path = m.group(1)
                if "/" in path or "." in path:
                    files.append(path)
    return files


def _get_changed_files(worktree: str, main_branch: str = "master") -> list[str]:
    """Get files changed vs main branch in a worktree."""
    try:
        result = subprocess.run(
            ["git", "diff", "--name-only", f"{main_branch}...HEAD"],
            cwd=worktree, capture_output=True, text=True, timeout=10,
        )
        return [f for f in result.stdout.strip().split("\n") if f]
    except (subprocess.TimeoutExpired, OSError):
        return []


def _get_diff_stats(worktree: str, main_branch: str = "master") -> str:
    """Get diffstat vs main branch."""
    try:
        result = subprocess.run(
            ["git", "diff", "--stat", f"{main_branch}...HEAD"],
            cwd=worktree, capture_output=True, text=True, timeout=10,
        )
        return result.stdout.strip()
    except (subprocess.TimeoutExpired, OSError):
        return ""


def _get_recent_events(events_file: Path, bead_id: str, limit: int = 20) -> list[dict]:
    """Read last N events for a bead from events.jsonl."""
    if not events_file.is_file():
        return []
    events = []
    try:
        for line in events_file.read_text(errors="replace").splitlines():
            line = line.strip()
            if not line:
                continue
            try:
                evt = json.loads(line)
                if evt.get("bead_id") == bead_id or bead_id in line:
                    events.append(evt)
            except json.JSONDecodeError:
                continue
    except OSError:
        return []
    return events[-limit:]


def build_context(
    bead_id: str,
    phase: str,
    verdict: str,
    project_dir: str,
    log_dir: str | None = None,
    events_file: str | None = None,
    spec_file: str | None = None,
    worktree_path: str | None = None,
    spawn_count: int = 0,
    inner_cycle: int = 0,
    main_branch: str = "master",
) -> SupervisorContext:
    """Build a full context bundle for the supervisor."""
    project = Path(project_dir)
    ctx = SupervisorContext(
        bead_id=bead_id,
        phase=phase,
        verdict=verdict,
        spawn_count=spawn_count,
        inner_cycle=inner_cycle,
    )

    # Spec
    if spec_file:
        spec_path = Path(spec_file) if Path(spec_file).is_absolute() else project / spec_file
        if spec_path.is_file():
            ctx.spec_content = spec_path.read_text(errors="replace")
            ctx.spec_target_files = _extract_target_files(ctx.spec_content)

    # Logs
    ldir = Path(log_dir) if log_dir else project / ".swarm" / "logs"
    logs = _find_logs(ldir, bead_id)
    if logs:
        ctx.latest_log_tail = _tail(logs[0])
        ctx.latest_log_hash = _hash_content(ctx.latest_log_tail)
    if len(logs) >= 2:
        ctx.previous_log_tail = _tail(logs[1])
        ctx.previous_log_hash = _hash_content(ctx.previous_log_tail)

    # Reviews
    review_dir = project / "reviews"
    review_file = review_dir / f"{bead_id}-review.md"
    if review_file.is_file():
        ctx.review_content = review_file.read_text(errors="replace")
    qa_file = review_dir / f"{bead_id}-qa.md"
    if qa_file.is_file():
        ctx.qa_content = qa_file.read_text(errors="replace")

    # Diff stats
    wt = worktree_path or str(project)
    if Path(wt).is_dir():
        ctx.changed_files = _get_changed_files(wt, main_branch)
        ctx.diff_stats = _get_diff_stats(wt, main_branch)

    # Events
    ef = Path(events_file) if events_file else project / ".swarm" / "events.jsonl"
    ctx.recent_events = _get_recent_events(ef, bead_id)

    return ctx
