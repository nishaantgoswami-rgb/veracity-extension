#!/usr/bin/env python3
"""MiniMax coding agent — main loop and CLI entry point.

Usage:
    engine/agents/.venv/bin/python3 engine/agents/minimax.py \
        --worktree /path/to/worktree \
        --spec /path/to/spec.md \
        --bead BEAD-ID \
        --phase implement|review \
        [--prompt /path/to/prompt.txt] \
        [--model MiniMax-M2.7-highspeed] \
        [--max-turns 30] \
        [--thinking] \
        [--log-dir /path/to/logs]
"""

import argparse
import json
import os
import re
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))

from client import MiniMaxClient, RateLimitError  # noqa: E402
from tools import ToolExecutor  # noqa: E402

# ── Default system prompts (used when engine doesn't pass --prompt) ──

_IMPLEMENT_SYSTEM = """\
You are a coding agent implementing changes for a software project.

Rules:
- Read the target file FIRST before making changes
- Make the EXACT changes specified in the spec — nothing more
- Verify your changes compile: run the appropriate check command
- Do NOT modify files not mentioned in the spec
- Do NOT add comments, docstrings, or refactoring beyond what's specified
- When done, output a brief summary of changes made"""

_REVIEW_SYSTEM = """\
You are a code review agent. Review the implementation against the spec.
1. Read the spec file to understand what was required
2. Run: git log --oneline -5 (see recent commits)
3. Run: git diff HEAD~1 -- (see what changed in the last commit)
4. Read each modified file to verify correctness
5. Run validation commands if applicable (cargo check, bun build, etc.)
6. Write your review to reviews/{bead_id}-review.md with:
   ### Status: PASS or NEEDS_CHANGES
   ### Issues (numbered by priority, if any)
   ### Summary
IMPORTANT: If git diff shows NO changes, status is NEEDS_CHANGES with issue "No code changes made".
IMPORTANT: You MUST write the review file before finishing. Do not just describe findings — write them to the file."""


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
            # Match backtick-wrapped paths
            for m in re.finditer(r"`([^`]+)`", line):
                path = m.group(1)
                if "/" in path or "." in path:
                    files.append(path)
    return files


def _preload_target_files(spec_content: str, worktree: str) -> str:
    """Read target files upfront and append their contents to reduce tool calls."""
    targets = _extract_target_files(spec_content)
    if not targets:
        return ""
    parts = ["\n\n--- Pre-loaded target file contents ---\n"]
    for fpath in targets:
        full = Path(worktree) / fpath
        if full.is_file():
            try:
                content = full.read_text(errors="replace")
                if len(content) > 20000:
                    content = content[:20000] + "\n[truncated — read the rest with read_file tool]"
                parts.append(f"\n### `{fpath}`\n```\n{content}\n```\n")
            except Exception:
                parts.append(f"\n### `{fpath}` — could not read\n")
    return "".join(parts) if len(parts) > 1 else ""


# ── Request/response logging ──

class AgentLogger:
    """Logs full API interactions to a JSONL file for post-run analysis."""

    def __init__(self, log_dir: str | None, bead_id: str, phase: str):
        self._fh = None
        if log_dir:
            os.makedirs(log_dir, exist_ok=True)
            ts = time.strftime("%Y%m%d-%H%M%S")
            path = Path(log_dir) / f"{bead_id}-{phase}-api-{ts}.jsonl"
            self._fh = open(path, "w")

    def log_request(self, turn: int, messages: list, system: str | None):
        if not self._fh:
            return
        # Serialize — content blocks may not be JSON-serializable directly
        def _ser(obj):
            if hasattr(obj, "model_dump"):
                return obj.model_dump()
            if hasattr(obj, "__dict__"):
                return obj.__dict__
            return str(obj)
        record = {"event": "request", "turn": turn, "system_len": len(system or ""),
                   "message_count": len(messages), "timestamp": time.time()}
        self._fh.write(json.dumps(record, default=_ser) + "\n")
        self._fh.flush()

    def log_response(self, turn: int, response, tool_results: list | None = None):
        if not self._fh:
            return
        blocks = []
        for b in response.content:
            if b.type == "text":
                blocks.append({"type": "text", "len": len(b.text)})
            elif b.type == "thinking":
                blocks.append({"type": "thinking", "len": len(b.thinking)})
            elif b.type == "tool_use":
                blocks.append({"type": "tool_use", "name": b.name, "input_keys": list(b.input.keys())})
        record = {"event": "response", "turn": turn, "stop_reason": response.stop_reason,
                   "blocks": blocks, "input_tokens": response.usage.input_tokens,
                   "output_tokens": response.usage.output_tokens, "timestamp": time.time()}
        if tool_results:
            record["tool_results"] = [{"name": tr.get("name", "?"), "len": len(tr.get("content", ""))} for tr in tool_results]
        self._fh.write(json.dumps(record) + "\n")
        self._fh.flush()

    def close(self):
        if self._fh:
            self._fh.close()


# ── Agent loop ──

def run_agent(
    worktree_path: str,
    spec_path: str,
    bead_id: str,
    phase: str,
    model: str,
    max_turns: int,
    thinking: bool,
    prompt_path: str | None = None,
    log_dir: str | None = None,
) -> int:
    spec_file = Path(spec_path)
    if not spec_file.is_file():
        print(f"ERROR: spec file not found: {spec_path}", file=sys.stderr)
        return 1

    spec_content = spec_file.read_text(errors="replace")

    client = MiniMaxClient(model=model)
    tools = ToolExecutor(worktree_path)
    logger = AgentLogger(log_dir, bead_id, phase)

    # Build system prompt: use engine template if provided, else defaults
    if prompt_path and Path(prompt_path).is_file():
        system = Path(prompt_path).read_text(errors="replace")
    elif phase == "review":
        system = _REVIEW_SYSTEM.format(bead_id=bead_id)
    else:
        system = _IMPLEMENT_SYSTEM

    # Build initial message: spec + pre-loaded file contents
    preloaded = _preload_target_files(spec_content, worktree_path) if phase == "implement" else ""
    initial_message = spec_content + preloaded
    if phase == "implement":
        initial_message += "\n\nImplement the changes described above. Read the target file, make changes, verify, commit."
    else:
        initial_message += "\n\nReview the implementation against this spec. Write findings to reviews/ directory."

    messages: list = [{"role": "user", "content": initial_message}]

    print(f"[agent] starting — phase={phase} bead={bead_id} model={model}")
    if preloaded:
        print(f"[agent] pre-loaded {len(_extract_target_files(spec_content))} target file(s)")

    try:
        for turn in range(1, max_turns + 1):
            print(f"[turn {turn}/{max_turns}]", flush=True)

            logger.log_request(turn, messages, system)
            response = client.send(messages, system=system, tools=tools.get_tool_definitions())

            tool_uses = []
            assistant_content = response.content

            for block in assistant_content:
                if block.type == "text":
                    print(block.text, flush=True)
                elif block.type == "thinking":
                    print(f"[thinking {len(block.thinking)} chars]", flush=True)
                elif block.type == "tool_use":
                    tool_uses.append(block)
                    brief_input = json.dumps(block.input)[:120]
                    print(f"[tool] {block.name}({brief_input})", flush=True)

            messages.append({"role": "assistant", "content": assistant_content})

            if response.stop_reason == "end_turn":
                logger.log_response(turn, response)
                print("[agent] done — stop_reason=end_turn")
                break

            if response.stop_reason == "tool_use":
                tool_results = []
                for tu in tool_uses:
                    result_text = tools.execute(tu.name, tu.input)
                    if len(result_text) > 8000:
                        result_text = result_text[:8000] + "\n[truncated]"
                    print(f"[tool result] {tu.name}: {result_text[:200]}", flush=True)
                    tool_results.append({
                        "type": "tool_result",
                        "tool_use_id": tu.id,
                        "content": result_text,
                    })
                logger.log_response(turn, response, tool_results)
                messages.append({"role": "user", "content": tool_results})
                continue

            logger.log_response(turn, response)
            print(f"[agent] unexpected stop_reason={response.stop_reason!r}", file=sys.stderr)
            break
        else:
            print(f"[agent] reached max turns ({max_turns})", file=sys.stderr)

    except RateLimitError as exc:
        print(f"[agent] rate limit: {exc}", file=sys.stderr)
        print(json.dumps(client.usage_summary()))
        return 1
    except KeyboardInterrupt:
        print("\n[agent] interrupted", file=sys.stderr)
        print(json.dumps(client.usage_summary()))
        return 1
    except Exception as exc:  # noqa: BLE001
        print(f"[agent] error: {exc}", file=sys.stderr)
        print(json.dumps(client.usage_summary()))
        return 1
    finally:
        logger.close()

    print(json.dumps(client.usage_summary()))
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description="MiniMax coding agent harness")
    parser.add_argument("--worktree", required=True, help="Path to git worktree")
    parser.add_argument("--spec", required=True, help="Path to spec markdown file")
    parser.add_argument("--bead", required=True, help="Bead/task ID")
    parser.add_argument("--phase", required=True, choices=["implement", "review"])
    parser.add_argument("--prompt", default=None, help="Path to rendered prompt template (from engine)")
    parser.add_argument("--model", default="MiniMax-M2.7-highspeed")
    parser.add_argument("--max-turns", type=int, default=30)
    parser.add_argument("--thinking", action="store_true")
    parser.add_argument("--log-dir", default=None, help="Directory for API request/response logs")
    args = parser.parse_args()

    return run_agent(
        worktree_path=args.worktree,
        spec_path=args.spec,
        bead_id=args.bead,
        phase=args.phase,
        model=args.model,
        max_turns=args.max_turns,
        thinking=args.thinking,
        prompt_path=args.prompt,
        log_dir=args.log_dir,
    )


if __name__ == "__main__":
    sys.exit(main())
