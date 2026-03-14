## Review: Investigation Engine v2 - Assistant Researcher Methods
### Status: NEEDS_CHANGES

### Issue 1 (highest priority)
File: engine/src/models/inquiry.py:24
Problem: The InquiryEvaluation model is missing the `loi_id` field, but the prompt in `evaluate_findings` expects the LLM to return it. This prevents proper association between evaluations and their corresponding lines of inquiry.
Fix: Add `loi_id: str = ""` field to the InquiryEvaluation model.

### Issue 2 (next priority)
File: engine/src/agents/assistant.py:178
Problem: The code extracts `loi_id` from the LLM response JSON but never uses it. The value is retrieved with `item.get("loi_id")` but not passed to InquiryEvaluation.
Fix: Pass the loi_id to InquiryEvaluation or store it separately for LOI association.

---

### Additional Notes

The implementation otherwise correctly follows the spec:
- All three methods (`evaluate_findings`, `update_working_model`, `decide_next_action`) are implemented with proper async/await
- Type hints are present on all public functions
- LLM error handling is handled by the base class
- Pydantic v2 syntax (.model_dump(), .model_validate()) is used correctly
- No blocking calls in async context (uses litellm.acompletion)
- No credibility judgments in the prompts (structural reasoning only, per ADR-0014)
- Multi-tenancy would be handled at the investigation level, not in these methods

The ruff check shows 49 pre-existing errors in the codebase (line length, import order), but none are introduced by this implementation.
