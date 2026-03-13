## QA Review: Cognee Integration — Configure Stores, Verify add/cognify/search

### Status: NEEDS_CHANGES

---

### Critical Issues (must fix before merge)

- [ ] **Ruff lint fails** — `engine/src/knowledge/engine.py:4` has `F401: import cognee imported but unused`. `ruff check .` is a mandatory gate and returns 4 errors (1× F401, 3× I001). All are auto-fixable with `ruff check --fix .`. The `import cognee` bare import on line 4 is dead code — all operations go through the `from cognee.api import ...` aliases.

- [ ] **`__pycache__` directories committed to git** — 8 binary `.pyc` files from CPython 3.14 are tracked (e.g., `engine/src/__pycache__/main.cpython-314.pyc`). The root `.gitignore` only excludes `target/` (Rust). Python bytecache must be excluded. Add `__pycache__/` and `*.pyc` to `.gitignore` and remove from tracking with `git rm -r --cached engine/**/__pycache__`.

---

### Warnings (should fix)

- [ ] **`cognee_delete` imported but role unclear** — `from cognee.api import delete as cognee_delete` (engine.py:8) is only redeemed from `F401` if `reset_dataset` uses it. Confirm usage; if `reset_dataset` uses a different mechanism, remove the import.

- [ ] **Health check does not verify store connectivity** — `main.py`'s `/health` endpoint checks if `cognee.shared.settings.config` is importable, which always succeeds when cognee is installed regardless of whether Neo4j/LanceDB/PostgreSQL are reachable. The endpoint will report `"cognee": "connected"` even when all backends are down. Acceptable for this bead per spec's `# (implementation depends on Cognee API)` placeholder, but should be documented as a known limitation.

- [ ] **Docker acceptance criterion unverified** — Spec requires "Docker container builds and starts with Cognee initialized." The Dockerfile exists at `engine/Dockerfile` but was not validated in this review (requires live Docker env with Neo4j, LanceDB, PostgreSQL). Previous inner review also deferred this.

---

### Spec Compliance

- [x] **`cognee` listed in `pyproject.toml` dependencies**: MET — `cognee>=0.1.0` present in `[project].dependencies`
- [x] **`engine/src/knowledge/engine.py` exists with required functions**: MET — `init_cognee`, `add_content`, `cognify`, `search_knowledge` all present; `reset_dataset` added as bonus for test support
- [x] **Cognee configured for Neo4j (graph), LanceDB (vector), PostgreSQL (relational)**: MET — `init_cognee()` calls `set_graph_db_config`, `set_vector_db_config`, `set_relational_db_config` with correct providers
- [x] **FastAPI lifespan calls `init_cognee()` on startup**: MET — `main.py` lifespan context manager calls `await init_cognee()` (with graceful fallback on error)
- [x] **Smoke test exists with add/cognify/search flow**: MET — `engine/tests/test_cognee_smoke.py` tests the full pipeline; runtime requires live backends
- [x] **Health endpoint reports Cognee status**: MET (with caveat) — endpoint returns `cognee: connected/disconnected` but check is import-level only, not connection-level
- [ ] **Docker container builds and starts with Cognee initialized**: NOT VERIFIED — Dockerfile present but untested

---

### Architecture Notes

**Multi-tenancy improvement over spec**: The implementation correctly adds `user_id` as a required parameter to all public functions (`add_content`, `cognify`, `search_knowledge`, `reset_dataset`), enforcing namespace isolation via `user_{user_id}_{dataset_name}` prefixing. The spec's reference implementation had no `user_id` parameter — the implementation is strictly more correct per ADR-0014 §7 (Multi-tenancy). This is a positive divergence.

**Startup resilience**: `init_cognee()` is wrapped in `try/except` in the lifespan, so the service starts even without backend connectivity. This is pragmatic for dev environments but means a misconfigured deployment silently degrades. Acceptable for this bead's scope.

**Settings defaults**: `config.py` has `postgres_url: str = ""` and `neo4j_url: str = ""` as empty-string defaults. Passing an empty URL to Cognee's config will likely produce an unhelpful error at first use rather than at startup. Not a blocker for this bead.

**Import path risk**: `from cognee.api import ...` and `from cognee.shared.settings import config` are internal Cognee APIs, not guaranteed stable across versions. Pinning `cognee>=0.1.0` without an upper bound leaves the integration fragile across Cognee releases. Consider `cognee>=0.1.0,<1.0` once the stable API surface is known.

---

### Ruff Output (verbatim)
```
F401 `cognee` imported but unused — engine.py:4
I001 Import block unsorted — engine.py:2, main.py:2, tests/test_cognee_smoke.py:2
Found 4 errors. [*] 4 fixable with the --fix option.
```
