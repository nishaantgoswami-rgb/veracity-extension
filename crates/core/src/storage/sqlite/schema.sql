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
