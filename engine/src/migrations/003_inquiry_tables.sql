-- Inquiry persistence tables
-- Bead: Veracity-tmgh.1

-- Inquiries: top-level query/response records
CREATE TABLE IF NOT EXISTS inquiries (
    id              TEXT        PRIMARY KEY,
    user_id         TEXT        NOT NULL,
    title           TEXT        NOT NULL DEFAULT 'New Inquiry',
    status          TEXT        NOT NULL DEFAULT 'pending',
    query           TEXT        NOT NULL,
    language        TEXT        NOT NULL DEFAULT 'en',
    response_text   TEXT,
    sources         JSONB       NOT NULL DEFAULT '[]'::jsonb,
    error_message   TEXT,
    workspace_id    UUID        REFERENCES workspaces(id) ON DELETE SET NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_inquiries_user_id ON inquiries(user_id);
CREATE INDEX IF NOT EXISTS idx_inquiries_created_at ON inquiries(created_at DESC);

-- Inquiry messages: streaming messages and events for an inquiry
CREATE TABLE IF NOT EXISTS inquiry_messages (
    id              TEXT        PRIMARY KEY,
    inquiry_id      TEXT        NOT NULL REFERENCES inquiries(id) ON DELETE CASCADE,
    kind            TEXT        NOT NULL,
    payload         JSONB       NOT NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_inquiry_messages_inquiry ON inquiry_messages(inquiry_id);

-- Investigations: nested research tasks spawned by inquiries
CREATE TABLE IF NOT EXISTS investigations (
    id              TEXT        PRIMARY KEY,
    user_id         TEXT        NOT NULL,
    query           TEXT        NOT NULL,
    depth           TEXT        NOT NULL DEFAULT 'investigation',
    status          TEXT        NOT NULL DEFAULT 'pending',
    result          JSONB,
    error_message   TEXT,
    inquiry_id      TEXT        REFERENCES inquiries(id) ON DELETE SET NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_investigations_user_id ON investigations(user_id);
CREATE INDEX IF NOT EXISTS idx_investigations_inquiry ON investigations(inquiry_id);
