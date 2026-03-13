## Review: Investigation Engine Tool Interface
### Status: PASS

### Issue 1 (highest priority)
File: engine/src/orchestrator/tools/knowledge.py:10-11
Problem: The knowledge tools add user_id field which was not in the spec, but this is an enhancement that aligns with ADR-0014's multi-tenancy requirements
Fix: This is actually correct behavior - no fix needed

### Summary
The implementation satisfies all acceptance criteria:

- ✅ `BaseTool` abstract class defined with `execute()`, `to_openai_function()`, `input_schema()`
- ✅ 5 tool classes implemented: SearchWeb, ScrapeUrl, AddToKnowledge, SearchKnowledge, ExtractClaims  
- ✅ Each tool has typed Pydantic Input and Output models
- ✅ `ToolRegistry` can register, look up, and list tools
- ✅ `create_default_registry()` returns a registry with all 5 tools
- ✅ `to_openai_functions()` returns valid function-calling schemas
- ✅ All imports resolve (no circular dependencies)
- ✅ Python compilation passes
- ✅ Multi-tenancy: Added user_id to knowledge tools (bonus, aligns with ADR-0014)
- ✅ All async operations use httpx (no blocking calls)

### Notes
The knowledge tools (AddToKnowledgeTool, SearchKnowledgeTool) include a `user_id` field in their input models that was not explicitly in the spec. This is a beneficial enhancement that aligns with ADR-0014's multi-tenancy requirement: "Every investigation, every DataPoint, every evidence chain is scoped to the user's identity."
