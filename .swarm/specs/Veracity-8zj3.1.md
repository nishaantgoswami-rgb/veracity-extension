# 8zj3.1 — Postgres migration: focuses table + inquiry_focus_links

## Target File

Create `engine/src/migrations/004_focus_tables.sql`

## Reference

Read `engine/src/migrations/003_inquiry_tables.sql` to match the exact style: `CREATE TABLE IF NOT EXISTS`, column alignment, index naming convention `idx_{table}_{column}`.

## What To Do

### Exact SQL to Write

```sql
-- Focus persistence tables
-- Migration: 004_focus_tables

CREATE TABLE IF NOT EXISTS focuses (
    id              TEXT        PRIMARY KEY,
    user_id         TEXT        NOT NULL,
    type            TEXT        NOT NULL CHECK (type IN ('research', 'investigation')),
    title           TEXT        NOT NULL DEFAULT 'Untitled Focus',
    focus_statement TEXT,
    status          TEXT        NOT NULL DEFAULT 'active',
    engine_status   TEXT        DEFAULT NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_focuses_user_id ON focuses(user_id);
CREATE INDEX IF NOT EXISTS idx_focuses_type ON focuses(type);
CREATE INDEX IF NOT EXISTS idx_focuses_created_at ON focuses(created_at DESC);

CREATE TABLE IF NOT EXISTS inquiry_focus_links (
    focus_id    TEXT        NOT NULL REFERENCES focuses(id) ON DELETE CASCADE,
    inquiry_id  TEXT        NOT NULL REFERENCES inquiries(id) ON DELETE CASCADE,
    linked_at   TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    linked_by   TEXT        NOT NULL CHECK (linked_by IN ('user', 'engine')),
    PRIMARY KEY (focus_id, inquiry_id)
);

CREATE INDEX IF NOT EXISTS idx_inquiry_focus_links_inquiry ON inquiry_focus_links(inquiry_id);

-- Add focus_id column to inquiries table for quick reverse lookup
ALTER TABLE inquiries ADD COLUMN IF NOT EXISTS focus_id TEXT REFERENCES focuses(id) ON DELETE SET NULL;
CREATE INDEX IF NOT EXISTS idx_inquiries_focus_id ON inquiries(focus_id);
```

Copy the above SQL **exactly** into the file. Do NOT change column names, types, constraints, or defaults.

## Update db.py to Run New Migrations

Open `engine/src/db.py`. Find this block:

```python
    # Run migration
    migration_path = Path(__file__).parent / "migrations" / "003_inquiry_tables.sql"
    if migration_path.exists():
        async with _pool.acquire() as conn:
            await conn.execute(migration_path.read_text())
```

Replace it with:

```python
    # Run migrations in order
    migrations_dir = Path(__file__).parent / "migrations"
    for migration_file in sorted(migrations_dir.glob("*.sql")):
        async with _pool.acquire() as conn:
            await conn.execute(migration_file.read_text())
```

This ensures ALL `.sql` files in the migrations directory are run in alphabetical order (003, 004, 005, 006).

## What NOT to Do

- Do NOT modify `003_inquiry_tables.sql`
- Do NOT remove the `workspace_id` column from `inquiries` — it stays for backward compatibility
- Do NOT use UUID type for id columns — use TEXT (matches existing pattern)
- Do NOT add any `DROP TABLE` or `DROP INDEX` statements
- Do NOT change the `focuses` table name to `focus` (singular) — use plural `focuses`
- Do NOT add `ON UPDATE CASCADE` — only `ON DELETE CASCADE`

## Verification

```bash
cd /home/nishantg/Projects/MCPL/Veracity
# Check file exists and has correct content
cat engine/src/migrations/004_focus_tables.sql
# Check db.py was updated
grep -A 4 "Run migration" engine/src/db.py
# Verify no syntax issues by checking SQL keywords
grep -c "CREATE TABLE IF NOT EXISTS" engine/src/migrations/004_focus_tables.sql
# Expected: 2
grep -c "CREATE INDEX IF NOT EXISTS" engine/src/migrations/004_focus_tables.sql
# Expected: 4
```
