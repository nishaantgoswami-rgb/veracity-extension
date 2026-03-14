## QA Review: EvidenceStore + EvidenceSnapshot (Veracity-mol-6t62)

### Status: NEEDS_CHANGES

---

### Critical Issues (must fix before merge)

- [ ] **Missing dedup guard in `link_evidence`** (`engine/src/models/evidence.py:117-122`)
  The spec explicitly guards against duplicate entries:
  ```python
  if evidence_id not in claim.supporting_evidence_ids:
      claim.supporting_evidence_ids.append(...)
  ```
  The implementation adapted to `EvidenceLink` objects but dropped the dedup check entirely. Calling `link_evidence(claim_id, evidence_id)` twice creates two identical `EvidenceLink` entries in `claim.evidence_chain`. Since multiple `JuniorResearcher`s write concurrently, this is a realistic scenario. Fix: before appending, check `any(lnk.source_id == evidence_id and lnk.supports == supporting for lnk in claim.evidence_chain)`.

---

### Warnings (should fix)

- [ ] **Mutable objects in snapshot** (`evidence.py:157-165`)
  `snapshot()` does `list(self._evidence.values())` — new list, but same object references. Since `Claim.evidence_chain` is a mutable list, a concurrent `link_evidence` call after the snapshot lock is released could mutate `Claim` objects that are now inside the snapshot. Consider deep-copying or using `model_copy(deep=True)` on each item.

- [ ] **`Claim.id` not explicitly defined** (`claim.py`)
  `EvidenceStore.add_claim` uses `claim.id` as dict key. `Claim` inherits from Cognee's `DataPoint` — if `DataPoint` provides `id`, this is fine. If not, it's a silent `AttributeError`. This should be verified or `Claim` should declare `id` explicitly (as `EvidenceItem` does).

- [ ] **Hardcoded `confidence=0.5`** in `link_evidence` (`evidence.py:117-121`)
  The caller has no way to express confidence in a link. Minor ergonomics issue now; could be a semantic gap later when the Synthesizer uses confidence values.

- [ ] **`ruff` not in environment PATH** — run via `uv run ruff check .` or activate venv. Static analysis was not run.

- [ ] **pytest cannot run** — `cognee` is not installed in the local test environment; `test_cognee_smoke.py` collection fails. This is expected for a Docker-only dependency but means no test coverage was verified locally.

---

### Spec Compliance

- [x] `EvidenceSnapshot` model added: **MET** — fields `evidence`, `claims`, `evidence_count`, `claim_count` match spec exactly
- [x] `EvidenceStore.__init__` with `asyncio.Lock`: **MET**
- [x] `add_evidence()` sets `investigation_id` and returns `item.id`: **MET**
- [x] `add_claim()` stores and returns `claim.id`: **MET**
- [ ] `link_evidence()` with dedup: **NOT MET** — dedup guard from spec is absent
- [x] `get_evidence()` / `get_claim()` with lock: **MET**
- [x] `snapshot()` returns `EvidenceSnapshot` under lock: **MET**
- [x] `EvidenceSnapshot`, `EvidenceStore` exported from `__init__.py`: **MET**
- [x] Adaptation of `supporting_evidence_ids` → `EvidenceLink` objects: **MET** (correct adaptation noted in inner review)

---

### Architecture Notes

- **No credibility judgments**: Compliant — models track structure only (supports/contradicts as booleans, confidence as float input from caller, no opinions about source reliability).
- **Multi-tenancy**: Partially addressed — `EvidenceItem.user_id` and `Claim.user_id` fields exist, but `EvidenceStore` is keyed by `investigation_id` only; no enforcement that items from different users can't be mixed in a shared store. Acceptable for now given the store is constructed per-investigation.
- **Async correctness**: `asyncio.Lock` is used correctly throughout; no blocking calls inside async contexts.
- **Integration readiness**: Clean addition to existing models; no breaking changes. The two changed files are self-contained.
