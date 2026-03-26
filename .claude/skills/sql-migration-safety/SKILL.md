---
name: sql-migration-safety
description: Enforces safe SQL migration practices including additive-only changes, IF NOT EXISTS guards, and proper foreign key behavior. Use when creating or reviewing database migration files in engine/src/migrations/.
---

# SQL Migration Safety

## Rules

- Migrations MUST be additive: use `CREATE TABLE IF NOT EXISTS`, `CREATE INDEX IF NOT EXISTS`
- No `DROP TABLE`, `DROP COLUMN` unless the spec explicitly requires it
- Foreign keys must have appropriate `ON DELETE` behavior (usually `CASCADE` or `SET NULL`)
- Add indexes for columns used in WHERE clauses or JOINs
- `NOT NULL` columns must have a `DEFAULT` value (existing rows need a value)
- Migration filenames must follow the existing numbering sequence (004_, 005_, 006_, etc.)
