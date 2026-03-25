### SQL Migration Safety

Rules for any migration files:
- Migrations MUST be additive: use `ADD COLUMN IF NOT EXISTS`, `CREATE INDEX IF NOT EXISTS`
- No `DROP TABLE`, `DROP COLUMN` unless the spec explicitly requires it
- Foreign keys must have appropriate `ON DELETE` behavior (usually `CASCADE` or `SET NULL`)
- Add indexes for columns used in WHERE clauses or JOINs
- `NOT NULL` columns must have a `DEFAULT` value (existing rows need a value)
- Migration filenames must follow the existing numbering sequence
- Duplicate the migration in both `services/*/migrations/` and `crates/yojak-repository/migrations/`
