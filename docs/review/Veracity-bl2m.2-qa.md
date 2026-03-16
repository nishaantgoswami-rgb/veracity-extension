## QA Status: NEEDS_CHANGES

### Spec Compliance
- All acceptance criteria checked: yes
- Issues: AC#9 "Build passes" is partially met — Rust and frontend build, but the Python engine would fail at startup due to import errors (see Code Quality below).

### Build Verification
- Frontend: PASS (204 modules transformed, dist output clean, only pre-existing Tauri dynamic-import warnings)
- Engine: FAIL — `ast.parse()` (syntax only) passes, but runtime imports are broken (see below)
- API: PASS (`cargo check -p veracity-api` → Finished dev profile)

### Code Quality

#### CRITICAL — Python import paths are wrong (3 bugs, all cause `ModuleNotFoundError` at startup)

**Bug 1: `engine/src/api.py` imports from a non-package directory**

`engine/src/api.py` contains:
```python
from .api.inquiry import router as inquiry_router
```

`engine/src/api/` exists as a directory but has **no `__init__.py`**. Without it, CPython will not treat `engine/src/api/` as a package — it will use `engine/src/api.py` as the `engine.src.api` module and the subpackage import will fail:
```
ModuleNotFoundError: No module named 'engine.src.api.inquiry'
```

**Fix:** Create `engine/src/api/__init__.py` (empty or with a pass), OR keep `engine/src/api.py` as a flat module and move the inquiry router import there directly without the `.api.` prefix (rename `api/inquiry.py` to something like `inquiry_endpoint.py` and import from `.inquiry_endpoint`). The cleanest fix is to add `engine/src/api/__init__.py`.

---

**Bug 2: `engine/src/api/inquiry.py` wrong relative import**

File: `engine/src/api/inquiry.py`
```python
from .orchestrator.inquiry import run_inquiry   # WRONG
```

`.` inside `engine/src/api/inquiry.py` refers to the `engine.src.api` package. This resolves to `engine.src.api.orchestrator.inquiry` — which does not exist.

**Fix:**
```python
from ..orchestrator.inquiry import run_inquiry  # correct: engine.src.orchestrator.inquiry
```

---

**Bug 3: `engine/src/orchestrator/inquiry.py` — two wrong imports**

File: `engine/src/orchestrator/inquiry.py`
```python
from .config import settings                            # WRONG
from .orchestrator.tools.search_web import SearchWebTool  # WRONG
```

`.` inside `engine/src/orchestrator/inquiry.py` refers to the `engine.src.orchestrator` package.
- `from .config` → `engine.src.orchestrator.config` — does not exist (config is at `engine.src.config`)
- `from .orchestrator.tools.search_web` → `engine.src.orchestrator.orchestrator.tools.search_web` — does not exist

**Fix:**
```python
from ..config import settings                        # correct: engine.src.config
from .tools.search_web import SearchWebTool          # correct: engine.src.orchestrator.tools.search_web
```

---

#### MINOR — Unused imports in `engine/src/api/inquiry.py`

`asyncio` and `HTTPException` are imported but never used.

**Fix:** Remove both from the import block.

---

#### Non-blocking observations (no changes required)

- **Rust**: Using `(axum::http::StatusCode, String)` as the error type rather than `AppError` diverges from the existing `investigate.rs` pattern. Acceptable for now since there is no `AppError` for this kind of proxy error, but note for consistency in future.
- **AC#8 routing sentinel**: `handleSubmit` routes to `runInquiry` when `depth === 'quick_check'`. Since inquiry mode never shows the depth selector and always defaults to `'quick_check'`, this works. It is a semantic overload of a depth level as a mode sentinel, but acceptable for this task's scope (task 7 escalation will need to revisit).
- **SSE event schema**: All 5 events (`inquiry_start`, `search_results`, `inquiry_chunk`, `inquiry_complete`, `inquiry_error`) match the spec exactly.
- **Frontend types**: `InquiryChatMessage` added correctly to the `InquiryMessage` union. `QueryMessage.depth` made optional. Both match spec.

### Root Cause of Inner Review Miss

The inner reviewer ran `python3 -c "import ast; ast.parse(...)"` which validates **syntax only**, not import resolution. All three import bugs pass syntax checks. Runtime verification (e.g., `python3 -c "from engine.src.api.inquiry import router"`) was not performed.

### Verdict

NEEDS_CHANGES — 3 Python import bugs will prevent the engine from starting. All fixes are small (4 lines changed across 2 files + 1 new empty `__init__.py`). No architectural issues. Rust and frontend are correct.

**Required fixes (ordered by effort):**
1. Create `engine/src/api/__init__.py` (empty file)
2. Fix `engine/src/api/inquiry.py`: `from .orchestrator.inquiry` → `from ..orchestrator.inquiry`
3. Fix `engine/src/orchestrator/inquiry.py`: two import lines (see above)
4. (Optional) Remove unused `asyncio`, `HTTPException` from `engine/src/api/inquiry.py`
