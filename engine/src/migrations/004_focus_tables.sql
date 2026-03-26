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
