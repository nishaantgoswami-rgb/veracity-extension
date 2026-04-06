-- Research question-driven view tables
-- Migration: 007_research_question_tables

CREATE TABLE IF NOT EXISTS research_questions (
    id          TEXT        PRIMARY KEY,
    focus_id    TEXT        NOT NULL REFERENCES focuses(id) ON DELETE CASCADE,
    user_id     TEXT        NOT NULL,
    question    TEXT        NOT NULL,
    position    INTEGER     NOT NULL DEFAULT 0,
    status      TEXT        NOT NULL DEFAULT 'open'
                CHECK (status IN ('open', 'answered', 'parked')),
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_research_questions_focus_id ON research_questions(focus_id);
CREATE INDEX IF NOT EXISTS idx_research_questions_user_id ON research_questions(user_id);

CREATE TABLE IF NOT EXISTS question_evidence_links (
    question_id TEXT        NOT NULL REFERENCES research_questions(id) ON DELETE CASCADE,
    node_id     TEXT        NOT NULL REFERENCES kg_nodes(id) ON DELETE CASCADE,
    relevance   TEXT        NOT NULL DEFAULT 'relevant'
                CHECK (relevance IN ('relevant', 'key', 'tangential')),
    linked_at   TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (question_id, node_id)
);

CREATE INDEX IF NOT EXISTS idx_question_evidence_links_node_id ON question_evidence_links(node_id);
