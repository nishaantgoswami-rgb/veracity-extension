-- Veracity SQLite Schema
-- Based on BRD Section 4.7

-- Articles table: stores fetched and processed news articles
CREATE TABLE IF NOT EXISTS articles (
    id TEXT PRIMARY KEY NOT NULL,
    url TEXT NOT NULL UNIQUE,
    title TEXT NOT NULL,
    text TEXT NOT NULL,
    raw_text TEXT,
    author TEXT,
    published_at TEXT,
    fetched_at TEXT NOT NULL,
    emotional_score REAL NOT NULL DEFAULT 0.0,
    provenance_score INTEGER NOT NULL DEFAULT 0,
    source_feed TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX IF NOT EXISTS idx_articles_url ON articles(url);
CREATE INDEX IF NOT EXISTS idx_articles_source_feed ON articles(source_feed);
CREATE INDEX IF NOT EXISTS idx_articles_fetched_at ON articles(fetched_at);

-- Claims table: extracted factual assertions from articles
CREATE TABLE IF NOT EXISTS claims (
    id TEXT PRIMARY KEY NOT NULL,
    subject TEXT NOT NULL,
    predicate TEXT NOT NULL,
    object TEXT NOT NULL,
    claim_date TEXT,
    primary_source_url TEXT,
    is_hearsay INTEGER NOT NULL DEFAULT 0,
    confidence_score INTEGER NOT NULL DEFAULT 50,
    article_id TEXT NOT NULL,
    community_note_id TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    FOREIGN KEY (article_id) REFERENCES articles(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_claims_article_id ON claims(article_id);
CREATE INDEX IF NOT EXISTS idx_claims_subject ON claims(subject);
CREATE INDEX IF NOT EXISTS idx_claims_is_hearsay ON claims(is_hearsay);

-- Evidence chain table: tracks provenance of claims
CREATE TABLE IF NOT EXISTS evidence_chain (
    id TEXT PRIMARY KEY NOT NULL,
    claim_id TEXT NOT NULL,
    chain_data TEXT NOT NULL,
    credibility_score INTEGER NOT NULL,
    has_primary_source INTEGER NOT NULL DEFAULT 0,
    max_depth INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    FOREIGN KEY (claim_id) REFERENCES claims(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_evidence_chain_claim_id ON evidence_chain(claim_id);
CREATE INDEX IF NOT EXISTS idx_evidence_chain_has_primary_source ON evidence_chain(has_primary_source);

-- Subscriptions table: RSS/Atom feed subscriptions or web scraping
CREATE TABLE IF NOT EXISTS subscriptions (
    id TEXT PRIMARY KEY NOT NULL,
    feed_url TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    subscription_type TEXT NOT NULL DEFAULT 'rss',
    source_type TEXT NOT NULL,
    journalist_name TEXT,
    tags TEXT NOT NULL DEFAULT '[]',
    is_active INTEGER NOT NULL DEFAULT 1,
    last_fetched TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX IF NOT EXISTS idx_subscriptions_feed_url ON subscriptions(feed_url);
CREATE INDEX IF NOT EXISTS idx_subscriptions_source_type ON subscriptions(source_type);
CREATE INDEX IF NOT EXISTS idx_subscriptions_is_active ON subscriptions(is_active);

-- Community Notes table (for future use)
CREATE TABLE IF NOT EXISTS community_notes (
    id TEXT PRIMARY KEY NOT NULL,
    article_url TEXT NOT NULL,
    note_text TEXT NOT NULL,
    helpful_score INTEGER NOT NULL DEFAULT 0,
    harmful_score INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX IF NOT EXISTS idx_community_notes_article_url ON community_notes(article_url);

-- Narratives table (for future clustering)
CREATE TABLE IF NOT EXISTS narratives (
    id TEXT PRIMARY KEY NOT NULL,
    narrative_name TEXT NOT NULL,
    primary_claim TEXT NOT NULL,
    dominant_framing TEXT,
    claim_ids TEXT NOT NULL DEFAULT '[]',
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

-- Topics table: user-followed topics for aggregated news
CREATE TABLE IF NOT EXISTS topics (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    query TEXT NOT NULL,
    description TEXT,
    icon TEXT,
    is_active INTEGER NOT NULL DEFAULT 1,
    last_refreshed TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX IF NOT EXISTS idx_topics_name ON topics(name);
CREATE INDEX IF NOT EXISTS idx_topics_is_active ON topics(is_active);

-- Media artifacts table: extracted video/image metadata
CREATE TABLE IF NOT EXISTS media_artifacts (
    id TEXT PRIMARY KEY NOT NULL,
    url TEXT NOT NULL,
    platform TEXT NOT NULL,
    media_type TEXT NOT NULL DEFAULT 'video',
    upload_date TEXT,
    title TEXT,
    description TEXT,
    duration_secs REAL,
    uploader TEXT,
    uploader_url TEXT,
    view_count INTEGER,
    like_count INTEGER,
    thumbnail_url TEXT,
    resolution TEXT,
    video_codec TEXT,
    audio_codec TEXT,
    format TEXT,
    tags TEXT NOT NULL DEFAULT '[]',
    article_id TEXT,
    detected_at TEXT NOT NULL DEFAULT (datetime('now')),
    raw_metadata TEXT,
    FOREIGN KEY (article_id) REFERENCES articles(id) ON DELETE SET NULL
);

CREATE INDEX IF NOT EXISTS idx_media_artifacts_url ON media_artifacts(url);
CREATE INDEX IF NOT EXISTS idx_media_artifacts_article_id ON media_artifacts(article_id);
CREATE INDEX IF NOT EXISTS idx_media_artifacts_platform ON media_artifacts(platform);
CREATE INDEX IF NOT EXISTS idx_media_artifacts_upload_date ON media_artifacts(upload_date);

-- Timeline mismatches table: flagged old footage issues
CREATE TABLE IF NOT EXISTS timeline_mismatches (
    id TEXT PRIMARY KEY NOT NULL,
    media_id TEXT NOT NULL,
    article_id TEXT NOT NULL,
    media_upload_date TEXT NOT NULL,
    article_publish_date TEXT NOT NULL,
    age_difference_days INTEGER NOT NULL,
    severity TEXT NOT NULL,
    explanation TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    FOREIGN KEY (media_id) REFERENCES media_artifacts(id) ON DELETE CASCADE,
    FOREIGN KEY (article_id) REFERENCES articles(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_timeline_mismatches_media_id ON timeline_mismatches(media_id);
CREATE INDEX IF NOT EXISTS idx_timeline_mismatches_article_id ON timeline_mismatches(article_id);
CREATE INDEX IF NOT EXISTS idx_timeline_mismatches_severity ON timeline_mismatches(severity);

-- Read articles table: tracks which articles have been read by the user
CREATE TABLE IF NOT EXISTS read_articles (
    article_id TEXT PRIMARY KEY NOT NULL,
    read_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX IF NOT EXISTS idx_read_articles_read_at ON read_articles(read_at);

-- Workspaces table: durable investigation containers
CREATE TABLE IF NOT EXISTS workspaces (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    description TEXT,
    topics TEXT NOT NULL DEFAULT '[]',
    session_count INTEGER NOT NULL DEFAULT 0,
    template TEXT,
    status TEXT NOT NULL DEFAULT 'active',
    monitoring_enabled INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX IF NOT EXISTS idx_workspaces_updated_at ON workspaces(updated_at);

-- Workspace sources table: sources attached to workspaces
CREATE TABLE IF NOT EXISTS workspace_sources (
    id TEXT PRIMARY KEY NOT NULL,
    workspace_id TEXT NOT NULL,
    url TEXT NOT NULL,
    title TEXT,
    source_type TEXT,
    added_at TEXT NOT NULL DEFAULT (datetime('now')),
    FOREIGN KEY (workspace_id) REFERENCES workspaces(id) ON DELETE CASCADE,
    UNIQUE(workspace_id, url)
);

CREATE INDEX IF NOT EXISTS idx_workspace_sources_workspace_id ON workspace_sources(workspace_id);

-- Workspace notes table: notes/annotations on workspaces
CREATE TABLE IF NOT EXISTS workspace_notes (
    id TEXT PRIMARY KEY NOT NULL,
    workspace_id TEXT NOT NULL,
    content TEXT NOT NULL,
    note_type TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now')),
    FOREIGN KEY (workspace_id) REFERENCES workspaces(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_workspace_notes_workspace_id ON workspace_notes(workspace_id);

-- Workspace updates table: changes detected in monitored workspace sources
CREATE TABLE IF NOT EXISTS workspace_updates (
    id TEXT PRIMARY KEY NOT NULL,
    workspace_id TEXT NOT NULL,
    source_url TEXT NOT NULL,
    title TEXT,
    summary TEXT,
    detected_at TEXT NOT NULL DEFAULT (datetime('now')),
    acknowledged INTEGER NOT NULL DEFAULT 0,
    FOREIGN KEY (workspace_id) REFERENCES workspaces(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_workspace_updates_workspace_id ON workspace_updates(workspace_id);
CREATE INDEX IF NOT EXISTS idx_workspace_updates_acknowledged ON workspace_updates(acknowledged);
CREATE INDEX IF NOT EXISTS idx_workspace_updates_detected_at ON workspace_updates(detected_at);

-- Schema migrations tracking table
CREATE TABLE IF NOT EXISTS schema_migrations (
    version INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    applied_at TEXT NOT NULL DEFAULT (datetime('now'))
);
