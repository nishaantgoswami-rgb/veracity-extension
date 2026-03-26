# 8zj3.3 — Postgres migration: engine_activity_log + hypotheses

## Target File

Create `engine/src/migrations/006_investigation_tables.sql`

## Reference

Read `engine/src/migrations/003_inquiry_tables.sql` and `engine/src/migrations/004_focus_tables.sql` to match the exact style.

## What To Do

### Exact SQL to Write

```sql
-- Investigation-specific tables: engine activity log and hypotheses
-- Migration: 006_investigation_tables

CREATE TABLE IF NOT EXISTS engine_activity_log (
    id              TEXT        PRIMARY KEY,
    focus_id        TEXT        NOT NULL REFERENCES focuses(id) ON DELETE CASCADE,
    activity_kind   TEXT        NOT NULL,
    message         TEXT,
    detail          JSONB       DEFAULT NULL,
    node_ids        TEXT[]      NOT NULL DEFAULT '{}',
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_engine_activity_focus ON engine_activity_log(focus_id);
CREATE INDEX IF NOT EXISTS idx_engine_activity_created ON engine_activity_log(created_at DESC);

CREATE TABLE IF NOT EXISTS hypotheses (
    id                      TEXT        PRIMARY KEY,
    focus_id                TEXT        NOT NULL REFERENCES focuses(id) ON DELETE CASCADE,
    statement               TEXT        NOT NULL,
    status                  TEXT        NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'confirmed', 'refuted', 'abandoned')),
    confidence_score        REAL        NOT NULL DEFAULT 0.5,
    reasoning               TEXT,
    supporting_node_ids     TEXT[]      NOT NULL DEFAULT '{}',
    contradicting_node_ids  TEXT[]      NOT NULL DEFAULT '{}',
    created_at              TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at              TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_hypotheses_focus ON hypotheses(focus_id);
CREATE INDEX IF NOT EXISTS idx_hypotheses_status ON hypotheses(status);
```

Copy the above SQL **exactly** into the file.

## What NOT to Do

- Do NOT create the `focuses` table here — it is in `004_focus_tables.sql`
- Do NOT use `ARRAY` type — use `TEXT[]` syntax (matches Postgres convention)
- Do NOT add `updated_at` to `engine_activity_log` — activity entries are append-only, never updated
- Do NOT add any `DROP TABLE` statements
- Do NOT add foreign key from `node_ids` array elements to `kg_nodes` — Postgres does not support FK on array elements
- Do NOT add foreign key from `supporting_node_ids` or `contradicting_node_ids` to `kg_nodes` — same reason

## Verification

```bash
cd /home/nishantg/Projects/MCPL/Veracity
cat engine/src/migrations/006_investigation_tables.sql
grep -c "CREATE TABLE IF NOT EXISTS" engine/src/migrations/006_investigation_tables.sql
# Expected: 2
grep -c "CREATE INDEX IF NOT EXISTS" engine/src/migrations/006_investigation_tables.sql
# Expected: 4
grep "REFERENCES focuses" engine/src/migrations/006_investigation_tables.sql
# Expected: 2 lines
grep "TEXT\[\]" engine/src/migrations/006_investigation_tables.sql
# Expected: 3 lines (node_ids, supporting_node_ids, contradicting_node_ids)
```
