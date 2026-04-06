-- Engine activity log and hypotheses tables
-- Migration: 006_engine_activity_log
-- (Merged from duplicate 006_investigation_tables.sql)

CREATE TABLE IF NOT EXISTS engine_activity_log (
    id              TEXT        PRIMARY KEY,
    focus_id        TEXT        NOT NULL REFERENCES focuses(id) ON DELETE CASCADE,
    kind            TEXT        NOT NULL,
    message         TEXT        NOT NULL,
    detail          JSONB       NOT NULL DEFAULT '{}'::jsonb,
    cycle_id        INTEGER,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_engine_activity_log_focus_id ON engine_activity_log(focus_id);
CREATE INDEX IF NOT EXISTS idx_engine_activity_log_created_at ON engine_activity_log(created_at DESC);
CREATE INDEX IF NOT EXISTS idx_engine_activity_log_kind ON engine_activity_log(kind);

CREATE TABLE IF NOT EXISTS hypotheses (
    id                      TEXT        PRIMARY KEY,
    focus_id                TEXT        NOT NULL REFERENCES focuses(id) ON DELETE CASCADE,
    statement               TEXT        NOT NULL,
    status                  TEXT        NOT NULL DEFAULT 'active'
                            CHECK (status IN ('active', 'confirmed', 'refuted', 'abandoned')),
    confidence_score        REAL        NOT NULL DEFAULT 0.5,
    reasoning               TEXT,
    supporting_node_ids     TEXT[]      NOT NULL DEFAULT '{}',
    contradicting_node_ids  TEXT[]      NOT NULL DEFAULT '{}',
    created_at              TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at              TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_hypotheses_focus ON hypotheses(focus_id);
CREATE INDEX IF NOT EXISTS idx_hypotheses_status ON hypotheses(status);
