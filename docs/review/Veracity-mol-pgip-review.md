## Review: Investigation Engine v2 - Critic Agent
### Status: NEEDS_CHANGES

### Issue 1 (highest priority)
File: engine/src/agents/critic.py:59-67
Problem: Critic accepts optional parameters but passes them directly to BaseAgent which requires non-optional values. When called with defaults (all None), will fail at runtime with TypeError.
Fix: Either make parameters required or follow the pattern used by other agents (ClaimVerifier, TimelineBuilder) that don't extend BaseAgent and set `self.model = settings.llm_model` in their __init__.

### Issue 2 (next priority)
File: engine/src/agents/critic.py:1-11
Problem: Missing `settings` import - the docstring mentions "Defaults to settings.llm_model" but the import is not present.
Fix: Add `from ..config import settings` to the imports.

### Issue 3 (next priority)
File: engine/src/agents/critic.py:116-120
Problem: If event_bus is None (allowed by constructor), calling `await self.event_bus.emit()` will raise AttributeError.
Fix: Add None check before emitting: `if self.event_bus: await self.event_bus.emit(...)` or ensure event_bus is always passed.
