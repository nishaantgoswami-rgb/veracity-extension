"""Diagnosis layer — deterministic heuristics + LLM-based classification.

The heuristic layer runs first (no LLM cost, <100ms). If it produces a
high-confidence signal, the LLM is skipped. Otherwise, Sonnet is called
with a focused prompt to classify the failure and recommend an action.
"""

import json
import os
import re
import subprocess
from dataclasses import dataclass, field
from pathlib import Path

from context import SupervisorContext
from state import SupervisorState


# ── Diagnosis categories ──

CATEGORY_BAD_SPEC_WRONG_CONTEXT = "BAD_SPEC_WRONG_CONTEXT"
CATEGORY_BAD_SPEC_TOO_COMPLEX = "BAD_SPEC_TOO_COMPLEX"
CATEGORY_BAD_SPEC_MISSING_CONTEXT = "BAD_SPEC_MISSING_CONTEXT"
CATEGORY_MODEL_LIMITATION = "MODEL_LIMITATION"
CATEGORY_TRANSIENT_ERROR = "TRANSIENT_ERROR"
CATEGORY_SYSTEMIC_ISSUE = "SYSTEMIC_ISSUE"
CATEGORY_AGENT_LOOP = "AGENT_LOOP"
CATEGORY_NO_CHANGES = "NO_CHANGES"


# ── Heuristic signals ──

@dataclass
class HeuristicSignals:
    """Deterministic signals extracted without LLM."""
    wrong_files: bool = False               # agent changed files not in spec
    no_changes: bool = False                # zero diff
    multi_file_spec: bool = False           # spec asks agent to modify 2+ files in different dirs
    missing_file_ref: bool = False          # spec references file that doesn't exist
    missing_files: list[str] = field(default_factory=list)
    signature_mismatch: bool = False        # function name in spec not found in source
    mismatched_signatures: list[str] = field(default_factory=list)
    identical_logs: bool = False            # last 2 log hashes match (agent looping)
    compilation_errors: list[str] = field(default_factory=list)  # error patterns found in log
    review_wrote_nothing: bool = False      # review phase produced no review file

    @property
    def has_clear_signal(self) -> bool:
        """True if any deterministic signal fires — LLM may be skippable."""
        return any([
            self.wrong_files,
            self.no_changes,
            self.multi_file_spec,
            self.missing_file_ref,
            self.identical_logs,
            self.review_wrote_nothing,
        ])

    @property
    def confidence(self) -> float:
        """Rough confidence that the diagnosis is clear without LLM."""
        signals = [
            self.missing_file_ref,       # very clear
            self.multi_file_spec,        # very clear
            self.identical_logs,         # very clear
            self.no_changes,             # clear
            self.wrong_files,            # clear
            self.review_wrote_nothing,   # moderately clear
        ]
        fired = sum(1 for s in signals if s)
        if fired == 0:
            return 0.0
        # Single strong signal = 0.85, multiple = higher
        return min(0.7 + fired * 0.1, 0.98)


def run_heuristics(ctx: SupervisorContext, project_dir: str) -> HeuristicSignals:
    """Run all deterministic heuristic checks."""
    signals = HeuristicSignals()
    project = Path(project_dir)

    # 1. Wrong files: agent changed files not mentioned in spec target
    if ctx.spec_target_files and ctx.changed_files:
        spec_set = set(ctx.spec_target_files)
        changed_set = set(ctx.changed_files)
        if changed_set and not changed_set.intersection(spec_set):
            signals.wrong_files = True

    # 2. No changes
    if not ctx.changed_files and ctx.phase == "implement":
        signals.no_changes = True

    # 3. Multi-file spec: target files span different directories
    if len(ctx.spec_target_files) > 1:
        dirs = set()
        for f in ctx.spec_target_files:
            parts = Path(f).parts
            # Check top-level service directory
            if len(parts) >= 2:
                dirs.add(parts[0] + "/" + parts[1])
            else:
                dirs.add(parts[0] if parts else "")
        if len(dirs) > 1:
            signals.multi_file_spec = True

    # 4. Missing file references
    if ctx.spec_target_files:
        for fpath in ctx.spec_target_files:
            full = project / fpath
            if not full.is_file():
                signals.missing_file_ref = True
                signals.missing_files.append(fpath)

    # 5. Signature mismatch: look for function names in spec, check if they exist in source
    if ctx.spec_content and ctx.spec_target_files:
        # Extract function-like references from spec (fn name, method name)
        fn_refs = set()
        for m in re.finditer(r'`(\w+)\s*\(', ctx.spec_content):
            fn_refs.add(m.group(1))
        # Also match fn/pub fn/def/function patterns
        for m in re.finditer(r'(?:fn|pub fn|def|function)\s+(\w+)', ctx.spec_content):
            fn_refs.add(m.group(1))

        if fn_refs:
            for fpath in ctx.spec_target_files:
                full = project / fpath
                if full.is_file():
                    try:
                        source = full.read_text(errors="replace")
                        for fn_name in fn_refs:
                            if fn_name not in source:
                                signals.signature_mismatch = True
                                signals.mismatched_signatures.append(fn_name)
                    except OSError:
                        pass

    # 6. Identical logs (agent looping)
    if ctx.latest_log_hash and ctx.previous_log_hash:
        if ctx.latest_log_hash == ctx.previous_log_hash:
            signals.identical_logs = True

    # 7. Compilation errors in log
    error_patterns = [
        r"error\[E\d+\]",           # Rust compiler errors
        r"error: cannot find",       # Rust module errors
        r"error: no matching",       # Rust type errors
        r"Cannot find module",       # TypeScript
        r"SyntaxError:",             # Python/JS
        r"ModuleNotFoundError:",     # Python
        r"cargo check.*FAIL",        # Cargo check failure
        r"bun.*build.*error",        # Bun build failure
    ]
    if ctx.latest_log_tail:
        for pattern in error_patterns:
            matches = re.findall(pattern, ctx.latest_log_tail, re.IGNORECASE)
            if matches:
                signals.compilation_errors.extend(matches[:3])  # cap per pattern

    # 8. Review wrote nothing
    if ctx.phase == "review" and not ctx.review_content:
        signals.review_wrote_nothing = True

    return signals


# ── LLM gating ──

def needs_llm_diagnosis(
    signals: HeuristicSignals,
    state: SupervisorState,
    bead_id: str,
    spawn_count: int,
    max_llm_calls: int = 50,
) -> bool:
    """Decide whether to call Sonnet for a deeper diagnosis."""
    # If heuristics are very confident, skip LLM
    if signals.confidence >= 0.85:
        return False

    # Delegate to state gating (budget, cooldown, max diagnosis count)
    return state.should_diagnose(bead_id, spawn_count, max_llm_calls=max_llm_calls)


# ── Diagnosis result ──

@dataclass
class Diagnosis:
    """Output of the diagnosis process."""
    category: str
    confidence: float
    findings: str
    recommended_action: str
    action_params: dict = field(default_factory=dict)
    used_llm: bool = False


def diagnose_from_heuristics(signals: HeuristicSignals, ctx: SupervisorContext) -> Diagnosis:
    """Produce a diagnosis from heuristic signals alone (no LLM)."""
    if signals.missing_file_ref:
        return Diagnosis(
            category=CATEGORY_BAD_SPEC_WRONG_CONTEXT,
            confidence=0.95,
            findings=f"Spec references file(s) that don't exist: {signals.missing_files}",
            recommended_action="REWRITE_SPEC",
            action_params={"fix_type": "missing_files", "missing": signals.missing_files},
        )

    if signals.multi_file_spec:
        return Diagnosis(
            category=CATEGORY_BAD_SPEC_TOO_COMPLEX,
            confidence=0.92,
            findings="Spec targets files in multiple directories — too complex for single agent",
            recommended_action="SPLIT_BEAD",
            action_params={"reason": "multi_directory_targets", "files": ctx.spec_target_files},
        )

    if signals.identical_logs:
        return Diagnosis(
            category=CATEGORY_AGENT_LOOP,
            confidence=0.90,
            findings="Agent produced identical output in consecutive runs — stuck in a loop",
            recommended_action="INJECT_CONTEXT",
            action_params={"hint": "Previous attempts produced identical results. Try a different approach."},
        )

    if signals.no_changes:
        return Diagnosis(
            category=CATEGORY_NO_CHANGES,
            confidence=0.88,
            findings="Agent made no code changes during implement phase",
            recommended_action="INJECT_CONTEXT",
            action_params={"hint": "No code changes were made in the previous attempt. Read the target file and make the specific changes described in the spec."},
        )

    if signals.wrong_files:
        return Diagnosis(
            category=CATEGORY_BAD_SPEC_WRONG_CONTEXT,
            confidence=0.85,
            findings=f"Agent modified files not in spec targets. Changed: {ctx.changed_files}, Expected: {ctx.spec_target_files}",
            recommended_action="INJECT_CONTEXT",
            action_params={"hint": f"Only modify files listed in the spec: {ctx.spec_target_files}. Do not touch other files."},
        )

    if signals.review_wrote_nothing:
        return Diagnosis(
            category=CATEGORY_TRANSIENT_ERROR,
            confidence=0.80,
            findings="Review agent completed but did not write a review file",
            recommended_action="RETRY_CLEAN",
        )

    if signals.signature_mismatch:
        return Diagnosis(
            category=CATEGORY_BAD_SPEC_WRONG_CONTEXT,
            confidence=0.82,
            findings=f"Spec references functions not found in source: {signals.mismatched_signatures}",
            recommended_action="REWRITE_SPEC",
            action_params={"fix_type": "signature_mismatch", "missing_fns": signals.mismatched_signatures},
        )

    # Fallback: compilation errors but nothing else definitive
    if signals.compilation_errors:
        return Diagnosis(
            category=CATEGORY_TRANSIENT_ERROR,
            confidence=0.60,
            findings=f"Compilation errors detected: {signals.compilation_errors[:5]}",
            recommended_action="INJECT_CONTEXT",
            action_params={"hint": f"Previous attempt had compilation errors: {signals.compilation_errors[:3]}. Fix these before proceeding."},
        )

    return Diagnosis(
        category="UNKNOWN",
        confidence=0.0,
        findings="No clear signal from heuristics",
        recommended_action="NOOP",
    )


# ── Sonnet LLM diagnosis ──

_SONNET_SYSTEM = """\
You are a swarm engine supervisor. You diagnose why an LLM coding agent failed
to complete a task. You receive the task spec, agent log tail, review feedback,
and heuristic signals. Your job is to classify the failure and recommend a
corrective action.

Respond by calling the `prescribe_action` tool with your diagnosis."""

_PRESCRIBE_TOOL = {
    "name": "prescribe_action",
    "description": "Prescribe a corrective action for a failed bead",
    "input_schema": {
        "type": "object",
        "required": ["diagnosis_category", "confidence", "findings", "action", "action_params"],
        "properties": {
            "diagnosis_category": {
                "type": "string",
                "enum": [
                    CATEGORY_BAD_SPEC_WRONG_CONTEXT,
                    CATEGORY_BAD_SPEC_TOO_COMPLEX,
                    CATEGORY_BAD_SPEC_MISSING_CONTEXT,
                    CATEGORY_MODEL_LIMITATION,
                    CATEGORY_TRANSIENT_ERROR,
                    CATEGORY_SYSTEMIC_ISSUE,
                    CATEGORY_AGENT_LOOP,
                    CATEGORY_NO_CHANGES,
                ],
                "description": "Root cause category",
            },
            "confidence": {
                "type": "number",
                "minimum": 0.0,
                "maximum": 1.0,
                "description": "Confidence in this diagnosis (0.0-1.0)",
            },
            "findings": {
                "type": "string",
                "description": "2-3 sentence explanation of what went wrong",
            },
            "action": {
                "type": "string",
                "enum": ["REWRITE_SPEC", "INJECT_CONTEXT", "SPLIT_BEAD",
                         "ESCALATE_HUMAN", "PARK_WITH_DIAGNOSIS", "RETRY_CLEAN", "NOOP"],
                "description": "Recommended corrective action",
            },
            "action_params": {
                "type": "object",
                "description": "Action-specific parameters. For REWRITE_SPEC: {new_spec_content}. For INJECT_CONTEXT: {hint}. For SPLIT_BEAD: {sub_tasks: [{title, target_file, what_to_do}]}.",
            },
        },
    },
}


def call_sonnet(ctx: SupervisorContext, signals: HeuristicSignals) -> Diagnosis:
    """Call Sonnet to classify a failure. Returns a Diagnosis."""
    try:
        import anthropic
    except ImportError:
        return Diagnosis(
            category="UNKNOWN",
            confidence=0.0,
            findings="anthropic SDK not available",
            recommended_action="NOOP",
            used_llm=False,
        )

    api_key = os.environ.get("ANTHROPIC_API_KEY", "")
    if not api_key:
        return Diagnosis(
            category="UNKNOWN",
            confidence=0.0,
            findings="ANTHROPIC_API_KEY not set — cannot call Sonnet",
            recommended_action="NOOP",
            used_llm=False,
        )

    # Build focused prompt
    heuristic_summary = []
    if signals.wrong_files:
        heuristic_summary.append(f"WRONG_FILES: changed {ctx.changed_files}, expected {ctx.spec_target_files}")
    if signals.no_changes:
        heuristic_summary.append("NO_CHANGES: agent made zero diff")
    if signals.multi_file_spec:
        heuristic_summary.append(f"MULTI_FILE_SPEC: targets span directories")
    if signals.missing_file_ref:
        heuristic_summary.append(f"MISSING_FILE_REF: {signals.missing_files}")
    if signals.signature_mismatch:
        heuristic_summary.append(f"SIGNATURE_MISMATCH: {signals.mismatched_signatures}")
    if signals.identical_logs:
        heuristic_summary.append("IDENTICAL_LOGS: consecutive runs produced same output")
    if signals.compilation_errors:
        heuristic_summary.append(f"COMPILATION_ERRORS: {signals.compilation_errors[:5]}")
    if signals.review_wrote_nothing:
        heuristic_summary.append("REVIEW_WROTE_NOTHING")

    user_msg = f"""## Failed Bead: {ctx.bead_id}
Phase: {ctx.phase} | Verdict: {ctx.verdict} | Spawns: {ctx.spawn_count} | Cycle: {ctx.inner_cycle}

## Spec Content
```
{ctx.spec_content[:3000]}
```

## Agent Log (last 200 lines)
```
{ctx.latest_log_tail[:4000]}
```

## Review Feedback
```
{ctx.review_content[:2000]}
```

## Heuristic Signals
{chr(10).join(heuristic_summary) if heuristic_summary else "None fired"}

## Changed Files
{chr(10).join(ctx.changed_files) if ctx.changed_files else "None"}

Diagnose the root cause and prescribe a corrective action."""

    client = anthropic.Anthropic(api_key=api_key)
    try:
        response = client.messages.create(
            model="claude-sonnet-4-6",
            max_tokens=2000,
            system=_SONNET_SYSTEM,
            tools=[_PRESCRIBE_TOOL],
            messages=[{"role": "user", "content": user_msg}],
        )
    except Exception as exc:
        return Diagnosis(
            category="UNKNOWN",
            confidence=0.0,
            findings=f"Sonnet call failed: {exc}",
            recommended_action="NOOP",
            used_llm=True,
        )

    # Parse tool_use response
    for block in response.content:
        if block.type == "tool_use" and block.name == "prescribe_action":
            inp = block.input
            return Diagnosis(
                category=inp.get("diagnosis_category", "UNKNOWN"),
                confidence=inp.get("confidence", 0.5),
                findings=inp.get("findings", ""),
                recommended_action=inp.get("action", "NOOP"),
                action_params=inp.get("action_params", {}),
                used_llm=True,
            )

    # Fallback: text response without tool use
    text = "".join(b.text for b in response.content if b.type == "text")
    return Diagnosis(
        category="UNKNOWN",
        confidence=0.3,
        findings=f"Sonnet didn't use prescribe_action tool. Response: {text[:500]}",
        recommended_action="NOOP",
        used_llm=True,
    )
