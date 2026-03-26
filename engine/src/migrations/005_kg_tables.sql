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
