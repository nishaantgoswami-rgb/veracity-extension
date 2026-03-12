-- Veracity PostgreSQL Schema
-- Mirror of the SQLite schema with PostgreSQL-native types.
-- UUIDs, TIMESTAMPTZ, JSONB, and native BOOLEAN replace TEXT/INTEGER equivalents.

-- Articles table: stores fetched and processed news articles
CREATE TABLE IF NOT EXISTS articles (
    id                UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id           UUID,                           -- NULL = desktop single-user; set = multi-tenant web
    url               TEXT        NOT NULL,
    title             TEXT        NOT NULL,
    text              TEXT        NOT NULL,
    raw_text          TEXT,
    author            TEXT,
    published_at      TIMESTAMPTZ,
    fetched_at        TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    emotional_score   REAL        NOT NULL DEFAULT 0.0,
    provenance_score  SMALLINT    NOT NULL DEFAULT 0,
    source_feed       TEXT,
    created_at        TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (user_id, url)                             -- per-user URL uniqueness
);

CREATE INDEX IF NOT EXISTS idx_articles_url            ON articles(url);
CREATE INDEX IF NOT EXISTS idx_articles_user_id        ON articles(user_id);
CREATE INDEX IF NOT EXISTS idx_articles_source_feed    ON articles(source_feed);
CREATE INDEX IF NOT EXISTS idx_articles_fetched_at     ON articles(fetched_at);

-- Claims table: extracted factual assertions from articles
CREATE TABLE IF NOT EXISTS claims (
    id                  UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    subject             TEXT        NOT NULL,
    predicate           TEXT        NOT NULL,
    object              TEXT        NOT NULL,
    claim_date          TIMESTAMPTZ,
    primary_source_url  TEXT,
    is_hearsay          BOOLEAN     NOT NULL DEFAULT FALSE,
    confidence_score    SMALLINT    NOT NULL DEFAULT 50,
    article_id          UUID        NOT NULL REFERENCES articles(id) ON DELETE CASCADE,
    community_note_id   TEXT,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_claims_article_id   ON claims(article_id);
CREATE INDEX IF NOT EXISTS idx_claims_subject      ON claims(subject);
CREATE INDEX IF NOT EXISTS idx_claims_is_hearsay   ON claims(is_hearsay);

-- Evidence chain table: tracks provenance of claims
CREATE TABLE IF NOT EXISTS evidence_chain (
    id                 UUID     PRIMARY KEY DEFAULT gen_random_uuid(),
    claim_id           UUID     NOT NULL REFERENCES claims(id) ON DELETE CASCADE,
    chain_data         TEXT     NOT NULL,
    credibility_score  SMALLINT NOT NULL,
    has_primary_source BOOLEAN  NOT NULL DEFAULT FALSE,
    max_depth          SMALLINT NOT NULL DEFAULT 0,
    created_at         TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_evidence_chain_claim_id           ON evidence_chain(claim_id);
CREATE INDEX IF NOT EXISTS idx_evidence_chain_has_primary_source ON evidence_chain(has_primary_source);

-- Subscriptions table: RSS/Atom feed subscriptions or web scraping targets
CREATE TABLE IF NOT EXISTS subscriptions (
    id                UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id           UUID,
    feed_url          TEXT        NOT NULL,
    name              TEXT        NOT NULL,
    subscription_type TEXT        NOT NULL DEFAULT 'rss',
    source_type       TEXT        NOT NULL,
    journalist_name   TEXT,
    tags              JSONB       NOT NULL DEFAULT '[]',
    is_active         BOOLEAN     NOT NULL DEFAULT TRUE,
    last_fetched      TIMESTAMPTZ,
    created_at        TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (user_id, feed_url)
);

CREATE INDEX IF NOT EXISTS idx_subscriptions_feed_url    ON subscriptions(feed_url);
CREATE INDEX IF NOT EXISTS idx_subscriptions_user_id     ON subscriptions(user_id);
CREATE INDEX IF NOT EXISTS idx_subscriptions_source_type ON subscriptions(source_type);
CREATE INDEX IF NOT EXISTS idx_subscriptions_is_active   ON subscriptions(is_active);

-- Topics table: user-followed topics for aggregated news
CREATE TABLE IF NOT EXISTS topics (
    id             UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id        UUID,
    name           TEXT        NOT NULL,
    query          TEXT        NOT NULL,
    description    TEXT,
    icon           TEXT,
    is_active      BOOLEAN     NOT NULL DEFAULT TRUE,
    last_refreshed TIMESTAMPTZ,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_topics_name      ON topics(name);
CREATE INDEX IF NOT EXISTS idx_topics_user_id   ON topics(user_id);
CREATE INDEX IF NOT EXISTS idx_topics_is_active ON topics(is_active);

-- Media artifacts table: extracted video/image metadata
CREATE TABLE IF NOT EXISTS media_artifacts (
    id            UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id       UUID,
    url           TEXT        NOT NULL,
    platform      TEXT        NOT NULL,
    media_type    TEXT        NOT NULL DEFAULT 'video',
    upload_date   TIMESTAMPTZ,
    title         TEXT,
    description   TEXT,
    duration_secs DOUBLE PRECISION,
    uploader      TEXT,
    uploader_url  TEXT,
    view_count    BIGINT,
    like_count    BIGINT,
    thumbnail_url TEXT,
    resolution    TEXT,
    video_codec   TEXT,
    audio_codec   TEXT,
    format        TEXT,
    tags          JSONB       NOT NULL DEFAULT '[]',
    article_id    UUID        REFERENCES articles(id) ON DELETE SET NULL,
    detected_at   TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    raw_metadata  TEXT
);

CREATE INDEX IF NOT EXISTS idx_media_artifacts_url         ON media_artifacts(url);
CREATE INDEX IF NOT EXISTS idx_media_artifacts_user_id     ON media_artifacts(user_id);
CREATE INDEX IF NOT EXISTS idx_media_artifacts_article_id  ON media_artifacts(article_id);
CREATE INDEX IF NOT EXISTS idx_media_artifacts_platform    ON media_artifacts(platform);
CREATE INDEX IF NOT EXISTS idx_media_artifacts_upload_date ON media_artifacts(upload_date);

-- Timeline mismatches table: flagged old-footage issues
CREATE TABLE IF NOT EXISTS timeline_mismatches (
    id                   UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    media_id             UUID        NOT NULL REFERENCES media_artifacts(id) ON DELETE CASCADE,
    article_id           UUID        NOT NULL REFERENCES articles(id) ON DELETE CASCADE,
    media_upload_date    TIMESTAMPTZ NOT NULL,
    article_publish_date TIMESTAMPTZ NOT NULL,
    age_difference_days  BIGINT      NOT NULL,
    severity             TEXT        NOT NULL,
    explanation          TEXT        NOT NULL,
    created_at           TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_timeline_mismatches_media_id   ON timeline_mismatches(media_id);
CREATE INDEX IF NOT EXISTS idx_timeline_mismatches_article_id ON timeline_mismatches(article_id);
CREATE INDEX IF NOT EXISTS idx_timeline_mismatches_severity   ON timeline_mismatches(severity);

-- Read articles table: tracks which articles have been read.
-- user_id uses a nil UUID sentinel (all-zeros) when in single-user desktop mode
-- so the composite primary key remains non-nullable.
CREATE TABLE IF NOT EXISTS read_articles (
    article_id UUID        NOT NULL,
    user_id    UUID        NOT NULL DEFAULT '00000000-0000-0000-0000-000000000000',
    read_at    TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (article_id, user_id)
);

CREATE INDEX IF NOT EXISTS idx_read_articles_user_id ON read_articles(user_id);
CREATE INDEX IF NOT EXISTS idx_read_articles_read_at ON read_articles(read_at);

-- Workspaces table: durable investigation containers
CREATE TABLE IF NOT EXISTS workspaces (
    id                 UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id            UUID,
    name               TEXT        NOT NULL,
    description        TEXT,
    topics             JSONB       NOT NULL DEFAULT '[]',
    session_count      INTEGER     NOT NULL DEFAULT 0,
    template           TEXT,
    status             TEXT        NOT NULL DEFAULT 'active',
    monitoring_enabled BOOLEAN     NOT NULL DEFAULT FALSE,
    created_at         TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at         TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_workspaces_user_id    ON workspaces(user_id);
CREATE INDEX IF NOT EXISTS idx_workspaces_updated_at ON workspaces(updated_at);

-- Workspace sources table: sources attached to workspaces
CREATE TABLE IF NOT EXISTS workspace_sources (
    id            UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    workspace_id  UUID        NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    url           TEXT        NOT NULL,
    title         TEXT,
    source_type   TEXT,
    added_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE(workspace_id, url)
);
CREATE INDEX IF NOT EXISTS idx_workspace_sources_workspace_id ON workspace_sources(workspace_id);

-- Workspace notes table: notes/annotations on workspaces
CREATE TABLE IF NOT EXISTS workspace_notes (
    id            UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    workspace_id  UUID        NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    content       TEXT        NOT NULL,
    note_type     TEXT,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX IF NOT EXISTS idx_workspace_notes_workspace_id ON workspace_notes(workspace_id);

-- Community notes table (for future use)
CREATE TABLE IF NOT EXISTS community_notes (
    id            UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    article_url   TEXT        NOT NULL,
    note_text     TEXT        NOT NULL,
    helpful_score INTEGER     NOT NULL DEFAULT 0,
    harmful_score INTEGER     NOT NULL DEFAULT 0,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_community_notes_article_url ON community_notes(article_url);

-- Workspace updates table: changes detected in monitored workspace sources
CREATE TABLE IF NOT EXISTS workspace_updates (
    id            UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    workspace_id  UUID        NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    source_url    TEXT        NOT NULL,
    title         TEXT,
    summary       TEXT,
    detected_at   TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    acknowledged  BOOLEAN     NOT NULL DEFAULT FALSE
);

CREATE INDEX IF NOT EXISTS idx_workspace_updates_workspace_id  ON workspace_updates(workspace_id);
CREATE INDEX IF NOT EXISTS idx_workspace_updates_acknowledged  ON workspace_updates(acknowledged);
CREATE INDEX IF NOT EXISTS idx_workspace_updates_detected_at   ON workspace_updates(detected_at);

-- KG bridge tables (extracted_entities, entity_links, evidence_lifecycle_events)
-- and CDC trigger functions are defined in:
--   migrations/002_kg_bridge_tables.sql
-- Run after the base schema and 0002_cdc_tables.sql.
-- \i migrations/002_kg_bridge_tables.sql

-- Schema migrations tracking table
CREATE TABLE IF NOT EXISTS schema_migrations (
    version    INTEGER     PRIMARY KEY,
    name       TEXT        NOT NULL,
    applied_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
