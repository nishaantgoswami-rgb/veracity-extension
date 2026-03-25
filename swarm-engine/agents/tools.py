"""Tool definitions and executor for file operations in the MiniMax agent harness."""

import os
import subprocess
from pathlib import Path

_ALLOWED_COMMANDS = {
    "cargo", "bun", "npm", "git", "ls", "cat", "head",
    "grep", "find", "wc", "chmod", "rm", "mkdir", "test",
}

TOOL_DEFINITIONS = [
    {
        "name": "read_file",
        "description": "Read a file's contents from the worktree.",
        "input_schema": {
            "type": "object",
            "properties": {
                "path": {"type": "string", "description": "File path relative to the worktree root."},
            },
            "required": ["path"],
        },
    },
    {
        "name": "edit_file",
        "description": (
            "Replace an exact string in a file. Fails if old_string is not found "
            "or matches more than once."
        ),
        "input_schema": {
            "type": "object",
            "properties": {
                "path": {"type": "string", "description": "File path relative to the worktree root."},
                "old_string": {"type": "string", "description": "Exact text to replace."},
                "new_string": {"type": "string", "description": "Text to substitute in."},
            },
            "required": ["path", "old_string", "new_string"],
        },
    },
    {
        "name": "write_file",
        "description": "Create or overwrite a file with the given content.",
        "input_schema": {
            "type": "object",
            "properties": {
                "path": {"type": "string", "description": "File path relative to the worktree root."},
                "content": {"type": "string", "description": "Full content to write."},
            },
            "required": ["path", "content"],
        },
    },
    {
        "name": "run_command",
        "description": (
            "Execute a shell command in the worktree directory. "
            f"Allowed prefixes: {', '.join(sorted(_ALLOWED_COMMANDS))}. "
            "Returns combined stdout+stderr, truncated to 4000 chars."
        ),
        "input_schema": {
            "type": "object",
            "properties": {
                "command": {"type": "string", "description": "Shell command to run."},
            },
            "required": ["command"],
        },
    },
    {
        "name": "list_directory",
        "description": "List files in a directory within the worktree.",
        "input_schema": {
            "type": "object",
            "properties": {
                "path": {
                    "type": "string",
                    "description": "Directory path relative to the worktree root. Defaults to '.'.",
                    "default": ".",
                },
            },
            "required": [],
        },
    },
]


class ToolExecutor:
    def __init__(self, worktree_path: str):
        self.worktree_path = Path(worktree_path).resolve()

    def get_tool_definitions(self) -> list[dict]:
        return TOOL_DEFINITIONS

    def execute(self, tool_name: str, tool_input: dict) -> str:
        try:
            if tool_name == "read_file":
                return self._read_file(tool_input["path"])
            elif tool_name == "edit_file":
                return self._edit_file(
                    tool_input["path"], tool_input["old_string"], tool_input["new_string"]
                )
            elif tool_name == "write_file":
                return self._write_file(tool_input["path"], tool_input["content"])
            elif tool_name == "run_command":
                return self._run_command(tool_input["command"])
            elif tool_name == "list_directory":
                return self._list_directory(tool_input.get("path", "."))
            else:
                return f"Error: unknown tool '{tool_name}'"
        except Exception as exc:  # noqa: BLE001
            return f"Error: {exc}"

    # ------------------------------------------------------------------
    # Helpers
    # ------------------------------------------------------------------

    def _resolve(self, rel: str) -> Path:
        """Resolve a relative path inside the worktree; raise on traversal."""
        resolved = (self.worktree_path / rel).resolve()
        if not str(resolved).startswith(str(self.worktree_path)):
            raise ValueError(f"Path traversal rejected: {rel!r}")
        return resolved

    def _read_file(self, path: str) -> str:
        target = self._resolve(path)
        if not target.is_file():
            return f"Error: file not found: {path}"
        return target.read_text(errors="replace")

    def _edit_file(self, path: str, old_string: str, new_string: str) -> str:
        target = self._resolve(path)
        if not target.is_file():
            return f"Error: file not found: {path}"
        content = target.read_text(errors="replace")
        count = content.count(old_string)
        if count == 0:
            return "Error: old_string not found in file"
        if count > 1:
            return f"Error: old_string matches {count} locations; provide more context to make it unique"
        target.write_text(content.replace(old_string, new_string, 1))
        return "OK"

    def _write_file(self, path: str, content: str) -> str:
        target = self._resolve(path)
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(content)
        return "OK"

    def _run_command(self, command: str) -> str:
        first_token = command.strip().split()[0] if command.strip() else ""
        if first_token not in _ALLOWED_COMMANDS:
            return f"Error: command '{first_token}' is not allowed"
        result = subprocess.run(
            command,
            shell=True,
            cwd=str(self.worktree_path),
            capture_output=True,
            text=True,
            timeout=120,
        )
        output = result.stdout + result.stderr
        if len(output) > 4000:
            output = output[:4000] + "\n[truncated]"
        return output or "(no output)"

    def _list_directory(self, path: str) -> str:
        target = self._resolve(path)
        if not target.is_dir():
            return f"Error: directory not found: {path}"
        entries = sorted(target.iterdir(), key=lambda p: (p.is_file(), p.name))
        lines = []
        for entry in entries:
            suffix = "/" if entry.is_dir() else ""
            lines.append(f"{entry.name}{suffix}")
        return "\n".join(lines) if lines else "(empty directory)"
