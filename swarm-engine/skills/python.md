### Python Validation

Run these commands in order. If any FAIL, stop and report the failure.

```bash
cd engine && uvx ruff check --fix . && uvx ruff check .   # Must pass — lint clean
cd engine && uvx ruff format --check .                     # Must pass — formatting clean
```

Rules:
- Type hints on all function signatures
- No bare `except:` — always catch specific exceptions
- Use `pathlib.Path` over string path manipulation
- Use `logging` module, not `print()` for operational output
