---
name: python-validation
description: Validates Python code by running ruff linting and format checks, enforces type hints on all functions, specific exception handling, and logging module for output. Use when implementing or reviewing Python code in engine/.
---

# Python Validation

Run these commands in order. If any FAIL, stop and report the failure.

```bash
cd engine && python3 -m py_compile src/models/focus.py 2>&1    # Syntax check target file
cd engine && python3 -c "import ast; ast.parse(open('src/models/focus.py').read())" 2>&1  # Parse check
```

## Rules

- Type hints on all function signatures
- No bare `except:` — always catch specific exceptions (except in fire-and-forget persistence guards)
- Use `logging` module, not `print()` for operational output
- Pydantic models use `BaseModel`, not dataclasses
- asyncpg queries use parameterized SQL ($1, $2), never f-strings with user input
- Repository methods return `dict[str, Any]` or `list[dict]`, not Pydantic models (keep layers clean)
