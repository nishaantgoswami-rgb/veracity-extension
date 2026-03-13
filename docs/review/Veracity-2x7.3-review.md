## Review: Investigation Engine Cognee Integration (Veracity-2x7.3)
### Status: NEEDS_CHANGES

### Issue 1 (highest priority)
File: engine/src/knowledge/engine.py:43
Problem: Default dataset_name "default" creates data isolation vulnerability - all users would share the same dataset by default, causing potential data leakage between tenants.
Fix: Either remove the default value (require explicit dataset_name) or derive dataset_name from user context. The spec states "Every investigation, every DataPoint, every evidence chain is scoped to the user's identity."

### Issue 2 (next priority)
File: engine/src/knowledge/engine.py:43-62
Problem: Functions accept dataset_name but there's no explicit user_id/tenant_id parameter to enforce multi-tenant scoping. Callers could accidentally or maliciously access other users' data.
Fix: Add explicit user_id parameter to all functions and derive dataset_name internally (e.g., f"user_{user_id}_{dataset_name}"), or validate that dataset_name follows expected naming convention.

### Issue 3 (medium priority)
File: engine/src/knowledge/engine.py:7-12
Problem: Cognee API imports may not match the actual Cognee library version. The spec explicitly warns "The exact Cognee API may differ from the above" and instructs to adapt.
Fix: Verify imports against installed Cognee version: `cognee.api.cognify`, `cognee.api.add`, `cognee.api.search`, `cognee.shared.settings.config`. Test with actual Cognee installation and update imports as needed.

### Issue 4 (low priority)
File: engine/src/knowledge/engine.py:62
Problem: Import statement inside function (`from cognee.api import delete as cognee_delete`) differs from top-level imports, inconsistent style.
Fix: Move import to top of file with other Cognee imports.
