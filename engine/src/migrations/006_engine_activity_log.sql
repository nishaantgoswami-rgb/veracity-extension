-- Engine activity log table
-- Migration: 006_engine_activity_log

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
