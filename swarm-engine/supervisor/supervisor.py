#!/usr/bin/env python3
"""Swarm Supervisor — observe, diagnose, act.

Called synchronously from engine.sh at failure/completion points.
Reads bead context, runs heuristics, optionally calls Sonnet for
diagnosis, executes corrective actions, and returns a JSON result
on stdout for the bash wrapper to dispatch.

Usage:
    python3 supervisor.py --context /tmp/svctx-bead.json \
        --state .swarm/supervisor-state.json \
        --project-dir /path/to/project \
        --events-file .swarm/events.jsonl \
        [--report-interval 300] \
        [--max-llm-calls 50] \
        [--dry-run]

Exit code is always 0 — supervisor failures must not crash the engine.
"""

import argparse
import json
import sys
import time
import traceback
from pathlib import Path

# Allow imports from this package
sys.path.insert(0, str(Path(__file__).parent))

from context import SupervisorContext, build_context  # noqa: E402
from diagnose import (  # noqa: E402
    HeuristicSignals,
    diagnose_from_heuristics,
    call_sonnet,
    needs_llm_diagnosis,
    run_heuristics,
)
from actions import ActionResult, execute_action, ACTION_NOOP  # noqa: E402
from state import SupervisorState, load_state, save_state  # noqa: E402
from report import generate_report  # noqa: E402


def supervise(
    context_file: str | None = None,
    context_dict: dict | None = None,
    state_file: str = ".swarm/supervisor-state.json",
    project_dir: str = ".",
    events_file: str = ".swarm/events.jsonl",
    report_interval: int = 300,
    max_llm_calls: int = 50,
    dry_run: bool = False,
) -> str:
    """Main supervisor logic. Returns JSON action string."""
    state_path = Path(state_file)
    project = Path(project_dir)

    # Load context
    if context_dict:
        ctx = SupervisorContext.from_dict(context_dict)
    elif context_file:
        ctx = SupervisorContext.from_dict(json.loads(Path(context_file).read_text()))
    else:
        return ActionResult(
            action=ACTION_NOOP,
            bead_id="unknown",
            reason="No context provided",
            success=False,
        ).to_json()

    # Load state
    state = load_state(state_path)

    # Run heuristics
    signals = run_heuristics(ctx, project_dir)

    _log(f"[supervisor] bead={ctx.bead_id} phase={ctx.phase} verdict={ctx.verdict} "
         f"spawns={ctx.spawn_count} signals={_signal_summary(signals)}")

    # Decide: heuristics enough, or need LLM?
    if signals.has_clear_signal and signals.confidence >= 0.85:
        diagnosis = diagnose_from_heuristics(signals, ctx)
        _log(f"[supervisor] heuristic diagnosis: {diagnosis.category} "
             f"(confidence={diagnosis.confidence:.0%}) → {diagnosis.recommended_action}")
    elif needs_llm_diagnosis(signals, state, ctx.bead_id, ctx.spawn_count, max_llm_calls=max_llm_calls):
        _log(f"[supervisor] calling Sonnet for deeper diagnosis...")
        diagnosis = call_sonnet(ctx, signals)
        _log(f"[supervisor] LLM diagnosis: {diagnosis.category} "
             f"(confidence={diagnosis.confidence:.0%}) → {diagnosis.recommended_action}")
    else:
        # Heuristics inconclusive but LLM gated out — use best heuristic guess
        diagnosis = diagnose_from_heuristics(signals, ctx)
        if diagnosis.confidence < 0.5:
            _log(f"[supervisor] low confidence ({diagnosis.confidence:.0%}), no LLM budget → NOOP")
            diagnosis.recommended_action = ACTION_NOOP

    # Track systemic patterns from compilation errors
    for err_pattern in signals.compilation_errors:
        # Normalize to a shorter key
        key = err_pattern[:60]
        state.record_systemic(key, ctx.bead_id)
        if state.is_systemic(key):
            _log(f"[supervisor] SYSTEMIC: '{key}' seen in {len(state.systemic_patterns[key])} beads")

    # Execute action
    if dry_run:
        result = ActionResult(
            action=diagnosis.recommended_action,
            bead_id=ctx.bead_id,
            reason=f"[DRY RUN] Would execute: {diagnosis.findings[:200]}",
            details=diagnosis.action_params,
        )
    else:
        result = execute_action(diagnosis, ctx, project_dir)

    # Record diagnosis in state
    state.record_diagnosis(
        bead_id=ctx.bead_id,
        category=diagnosis.category,
        action=result.action,
        spawn_count=ctx.spawn_count,
        used_llm=diagnosis.used_llm,
    )

    # Generate report if interval elapsed
    now = time.time()
    if now - state.last_report_ts >= report_interval:
        try:
            ef = Path(events_file)
            report_file = project / ".swarm" / "supervisor-report.md"
            generate_report(state, ef, report_file, project_name=project.name)
            state.last_report_ts = now
            _log(f"[supervisor] updated report: {report_file}")
        except Exception:
            pass  # report generation is best-effort

    # Save state
    if not dry_run:
        save_state(state, state_path)

    return result.to_json()


def _signal_summary(signals: HeuristicSignals) -> str:
    """One-line summary of fired signals."""
    fired = []
    if signals.wrong_files:
        fired.append("WRONG_FILES")
    if signals.no_changes:
        fired.append("NO_CHANGES")
    if signals.multi_file_spec:
        fired.append("MULTI_FILE")
    if signals.missing_file_ref:
        fired.append(f"MISSING_FILE({signals.missing_files})")
    if signals.signature_mismatch:
        fired.append(f"SIG_MISMATCH({signals.mismatched_signatures})")
    if signals.identical_logs:
        fired.append("IDENTICAL_LOGS")
    if signals.compilation_errors:
        fired.append(f"COMPILE_ERR({len(signals.compilation_errors)})")
    if signals.review_wrote_nothing:
        fired.append("REVIEW_EMPTY")
    return ", ".join(fired) if fired else "none"


def _log(msg: str) -> None:
    """Log to stderr (stdout reserved for JSON result)."""
    print(msg, file=sys.stderr, flush=True)


def main() -> int:
    parser = argparse.ArgumentParser(description="Swarm Supervisor")
    parser.add_argument("--context", help="Path to context JSON file")
    parser.add_argument("--state", default=".swarm/supervisor-state.json",
                        help="Path to supervisor state JSON")
    parser.add_argument("--project-dir", default=".", help="Project root directory")
    parser.add_argument("--events-file", default=".swarm/events.jsonl",
                        help="Path to events JSONL file")
    parser.add_argument("--report-interval", type=int, default=300,
                        help="Seconds between report regeneration (default: 300)")
    parser.add_argument("--max-llm-calls", type=int, default=50,
                        help="Max Sonnet calls per engine run (default: 50)")
    parser.add_argument("--dry-run", action="store_true",
                        help="Don't execute actions, just diagnose and report")

    # Inline context (for bash wrapper convenience)
    parser.add_argument("--bead-id", help="Bead ID (inline mode)")
    parser.add_argument("--phase", help="Phase (inline mode)")
    parser.add_argument("--verdict", help="Verdict (inline mode)")
    parser.add_argument("--spec-file", help="Spec file path (inline mode)")
    parser.add_argument("--log-dir", help="Log directory (inline mode)")
    parser.add_argument("--worktree", help="Worktree path (inline mode)")
    parser.add_argument("--spawn-count", type=int, default=0, help="Spawn count (inline mode)")
    parser.add_argument("--inner-cycle", type=int, default=0, help="Inner cycle count (inline mode)")
    parser.add_argument("--main-branch", default="master", help="Main branch name")

    args = parser.parse_args()

    try:
        if args.context:
            result = supervise(
                context_file=args.context,
                state_file=args.state,
                project_dir=args.project_dir,
                events_file=args.events_file,
                report_interval=args.report_interval,
                max_llm_calls=args.max_llm_calls,
                dry_run=args.dry_run,
            )
        elif args.bead_id and args.phase and args.verdict:
            # Inline mode: build context from CLI args
            ctx = build_context(
                bead_id=args.bead_id,
                phase=args.phase,
                verdict=args.verdict,
                project_dir=args.project_dir,
                log_dir=args.log_dir,
                events_file=args.events_file,
                spec_file=args.spec_file,
                worktree_path=args.worktree,
                spawn_count=args.spawn_count,
                inner_cycle=args.inner_cycle,
                main_branch=args.main_branch,
            )
            result = supervise(
                context_dict=ctx.to_dict(),
                state_file=args.state,
                project_dir=args.project_dir,
                events_file=args.events_file,
                report_interval=args.report_interval,
                max_llm_calls=args.max_llm_calls,
                dry_run=args.dry_run,
            )
        else:
            print('{"action": "NOOP", "bead_id": "unknown", "reason": "No context provided"}')
            return 0

        # Output JSON result on stdout (bash wrapper reads this)
        print(result)

    except Exception:
        # Supervisor must never crash the engine
        _log(f"[supervisor] FATAL: {traceback.format_exc()}")
        print('{"action": "NOOP", "bead_id": "unknown", "reason": "supervisor internal error", "success": false}')

    return 0


if __name__ == "__main__":
    sys.exit(main())
