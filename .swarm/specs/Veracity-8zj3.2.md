# 8zj3.2 — Postgres migration: kg_nodes + kg_edges

## Target File

Create `engine/src/migrations/005_kg_tables.sql`

## Reference

Read `engine/src/migrations/003_inquiry_tables.sql` and `engine/src/migrations/004_focus_tables.sql` to match the exact style.

## What To Do

### Exact SQL to Write

```sql
-- Knowledge graph node and edge tables
-- Migration: 005_kg_tables

CREATE TABLE IF NOT EXISTS kg_nodes (
    id                  TEXT        PRIMARY KEY,
    focus_id            TEXT        NOT NULL REFERENCES focuses(id) ON DELETE CASCADE,
    label               TEXT        NOT NULL,
    node_type           TEXT        NOT NULL CHECK (node_type IN ('entity', 'concept', 'claim', 'source', 'event')),
    display_name        TEXT,
    confidence_score    REAL        NOT NULL DEFAULT 0.5,
    confidence_level    TEXT        NOT NULL DEFAULT 'low' CHECK (confidence_level IN ('low', 'medium', 'high', 'very_high')),
    provenance_type     TEXT        NOT NULL CHECK (provenance_type IN ('inquiry', 'engine', 'user')),
    provenance_id       TEXT,
    metadata            JSONB       NOT NULL DEFAULT '{}'::jsonb,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_kg_nodes_focus_id ON kg_nodes(focus_id);
CREATE INDEX IF NOT EXISTS idx_kg_nodes_node_type ON kg_nodes(node_type);
CREATE INDEX IF NOT EXISTS idx_kg_nodes_created_at ON kg_nodes(created_at DESC);

CREATE TABLE IF NOT EXISTS kg_edges (
    id                  TEXT        PRIMARY KEY,
    focus_id            TEXT        NOT NULL REFERENCES focuses(id) ON DELETE CASCADE,
    from_node_id        TEXT        NOT NULL REFERENCES kg_nodes(id) ON DELETE CASCADE,
    to_node_id          TEXT        NOT NULL REFERENCES kg_nodes(id) ON DELETE CASCADE,
    relationship_type   TEXT        NOT NULL,
    label               TEXT,
    confidence_score    REAL        NOT NULL DEFAULT 0.5,
    provenance_type     TEXT        NOT NULL CHECK (provenance_type IN ('inquiry', 'engine', 'user')),
    provenance_id       TEXT,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_kg_edges_focus_id ON kg_edges(focus_id);
CREATE INDEX IF NOT EXISTS idx_kg_edges_from_node ON kg_edges(from_node_id);
CREATE INDEX IF NOT EXISTS idx_kg_edges_to_node ON kg_edges(to_node_id);
```

Copy the above SQL **exactly** into the file.

## What NOT to Do

- Do NOT create the `focuses` table here — that is in `004_focus_tables.sql` (this migration depends on it existing)
- Do NOT use UUID type — use TEXT for all id columns
- Do NOT add `updated_at` to `kg_edges` — edges are immutable once created (delete and recreate)
- Do NOT add any `DROP TABLE` statements
- Do NOT change `JSONB` default from `'{}'::jsonb` to `'{}'` (the cast is required)
- Do NOT add a unique constraint on `(from_node_id, to_node_id)` — multiple edges between same nodes are allowed (different relationship types)

## Verification

```bash
cd /home/nishantg/Projects/MCPL/Veracity
cat engine/src/migrations/005_kg_tables.sql
grep -c "CREATE TABLE IF NOT EXISTS" engine/src/migrations/005_kg_tables.sql
# Expected: 2
grep -c "CREATE INDEX IF NOT EXISTS" engine/src/migrations/005_kg_tables.sql
# Expected: 6
grep "REFERENCES focuses" engine/src/migrations/005_kg_tables.sql
# Expected: 2 lines (kg_nodes.focus_id, kg_edges.focus_id)
grep "REFERENCES kg_nodes" engine/src/migrations/005_kg_tables.sql
# Expected: 2 lines (from_node_id, to_node_id)
```
