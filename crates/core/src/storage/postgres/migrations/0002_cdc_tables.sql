-- Migration 0002: CDC Tables and Extraction Infrastructure
-- Creates CDC staging, DLQ, delete log tables and extraction tables

BEGIN;

-- extracted_entities table: structured entity records from NER/LLM extraction
CREATE TABLE IF NOT EXISTS extracted_entities (
    id               UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id          UUID        NOT NULL,
    workspace_id     UUID        REFERENCES workspaces(id) ON DELETE SET NULL,
    batch_id         UUID        NOT NULL,
    name             TEXT        NOT NULL,
    aliases          JSONB       NOT NULL DEFAULT '[]',
    description      TEXT,
    entity_type      TEXT        NOT NULL,
    lifecycle_state  TEXT        NOT NULL DEFAULT 'active',
    created_at       TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_extracted_entities_user_id     ON extracted_entities(user_id);
CREATE INDEX IF NOT EXISTS idx_extracted_entities_batch_id    ON extracted_entities(batch_id);
CREATE INDEX IF NOT EXISTS idx_extracted_entities_entity_type ON extracted_entities(entity_type);

-- entity_links table: structured entity relationships from extraction
CREATE TABLE IF NOT EXISTS entity_links (
    id                 UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id            UUID        NOT NULL,
    workspace_id       UUID        REFERENCES workspaces(id) ON DELETE SET NULL,
    batch_id           UUID        NOT NULL,
    subject_entity_id  UUID        NOT NULL REFERENCES extracted_entities(id) ON DELETE CASCADE,
    object_entity_id   UUID        NOT NULL REFERENCES extracted_entities(id) ON DELETE CASCADE,
    link_type          TEXT        NOT NULL,
    article_id         UUID        REFERENCES articles(id) ON DELETE SET NULL,
    source_location    TEXT,
    extraction_method  TEXT        NOT NULL DEFAULT 'llm',
    confidence         REAL        NOT NULL DEFAULT 0.5,
    extracted_at       TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    lifecycle_state    TEXT        NOT NULL DEFAULT 'active',
    created_at         TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_entity_links_user_id           ON entity_links(user_id);
CREATE INDEX IF NOT EXISTS idx_entity_links_batch_id          ON entity_links(batch_id);
CREATE INDEX IF NOT EXISTS idx_entity_links_subject_entity_id ON entity_links(subject_entity_id);
CREATE INDEX IF NOT EXISTS idx_entity_links_object_entity_id  ON entity_links(object_entity_id);

-- evidence_lifecycle_events table: explicit transition records
CREATE TABLE IF NOT EXISTS evidence_lifecycle_events (
    id               UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id          UUID        NOT NULL,
    transition_type  TEXT        NOT NULL,
    target_entity_id UUID,
    target_claim_id  UUID,
    target_link_id   UUID,
    actor_entity_id  UUID,
    transition_reason TEXT,
    transitioned_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    created_at       TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_lifecycle_events_user_id          ON evidence_lifecycle_events(user_id);
CREATE INDEX IF NOT EXISTS idx_lifecycle_events_target_entity_id ON evidence_lifecycle_events(target_entity_id);
CREATE INDEX IF NOT EXISTS idx_lifecycle_events_target_claim_id  ON evidence_lifecycle_events(target_claim_id);
CREATE INDEX IF NOT EXISTS idx_lifecycle_events_transition_type  ON evidence_lifecycle_events(transition_type);

-- cdc_staging_events table: durable trigger bridge
-- Added unique constraint on (batch_id, source_table) for batch dedup
CREATE TABLE IF NOT EXISTS cdc_staging_events (
    id             BIGSERIAL   PRIMARY KEY,
    event_type     TEXT        NOT NULL,
    source_table   TEXT        NOT NULL,
    batch_id       UUID        NOT NULL,
    user_id        UUID        NOT NULL,
    workspace_id   UUID,
    row_count      INTEGER,
    min_created_at TIMESTAMPTZ,
    max_created_at TIMESTAMPTZ,
    published      BOOLEAN     NOT NULL DEFAULT FALSE,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (batch_id, source_table)
);

CREATE INDEX IF NOT EXISTS cdc_staging_events_unpublished
    ON cdc_staging_events (id)
    WHERE published = FALSE;

-- cdc_dead_letter_queue table: PostgreSQL-backed DLQ
CREATE TABLE IF NOT EXISTS cdc_dead_letter_queue (
    id              BIGSERIAL   PRIMARY KEY,
    event_id        TEXT        NOT NULL,
    event_type      TEXT        NOT NULL,
    source_table    TEXT        NOT NULL,
    payload         JSONB       NOT NULL,
    error_message   TEXT        NOT NULL,
    error_class     TEXT        NOT NULL,
    stack_trace     TEXT,
    retry_count     INTEGER     NOT NULL DEFAULT 0,
    first_failed_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    last_failed_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    consumer_id     TEXT        NOT NULL,
    resolved        BOOLEAN     NOT NULL DEFAULT FALSE,
    resolved_at     TIMESTAMPTZ,
    resolution_note TEXT
);

CREATE INDEX IF NOT EXISTS cdc_dlq_unresolved
    ON cdc_dead_letter_queue (first_failed_at)
    WHERE resolved = FALSE;
CREATE INDEX IF NOT EXISTS cdc_dlq_event_type
    ON cdc_dead_letter_queue (event_type, resolved);

-- cdc_delete_log table: captures entity IDs before row deletion
CREATE TABLE IF NOT EXISTS cdc_delete_log (
    id           BIGSERIAL   PRIMARY KEY,
    entity_id    UUID        NOT NULL,
    entity_type  TEXT        NOT NULL,
    user_id      UUID        NOT NULL,
    deleted_at   TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    hard_delete  BOOLEAN     NOT NULL DEFAULT FALSE,
    processed    BOOLEAN     NOT NULL DEFAULT FALSE,
    processed_at TIMESTAMPTZ
);

CREATE INDEX IF NOT EXISTS idx_cdc_delete_log_unprocessed
    ON cdc_delete_log (deleted_at)
    WHERE processed = FALSE;
CREATE INDEX IF NOT EXISTS idx_cdc_delete_log_entity_id
    ON cdc_delete_log (entity_id);

-- cdc_sync_cursors table: backfill cursor state
CREATE TABLE IF NOT EXISTS cdc_sync_cursors (
    table_name   TEXT        PRIMARY KEY,
    last_cursor  TIMESTAMPTZ NOT NULL,
    updated_at   TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- =============================================================================
-- Trigger Functions
-- =============================================================================

-- Trigger function for single-row INSERT events (articles only)
-- Articles table has no workspace_id column, so we pass NULL
CREATE OR REPLACE FUNCTION cdc_notify_articles_insert() RETURNS TRIGGER AS $$
BEGIN
    INSERT INTO cdc_staging_events (
        event_type, source_table, batch_id, user_id, workspace_id,
        row_count, min_created_at, max_created_at
    ) VALUES (
        TG_TABLE_NAME || '_inserted',
        TG_TABLE_NAME,
        gen_random_uuid(),
        NEW.user_id,
        NULL::UUID,
        1,
        NEW.created_at,
        NEW.created_at
    );
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

-- Trigger function for single-row INSERT events (workspaces only)
-- Workspaces table has no workspace_id column, use NEW.id as workspace_id
CREATE OR REPLACE FUNCTION cdc_notify_workspaces_insert() RETURNS TRIGGER AS $$
BEGIN
    INSERT INTO cdc_staging_events (
        event_type, source_table, batch_id, user_id, workspace_id,
        row_count, min_created_at, max_created_at
    ) VALUES (
        TG_TABLE_NAME || '_inserted',
        TG_TABLE_NAME,
        gen_random_uuid(),
        NEW.user_id,
        NEW.id,
        1,
        NEW.created_at,
        NEW.created_at
    );
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

-- Attach to articles
DROP TRIGGER IF EXISTS cdc_articles_insert ON articles;
CREATE TRIGGER cdc_articles_insert
    AFTER INSERT ON articles
    FOR EACH ROW EXECUTE FUNCTION cdc_notify_articles_insert();

-- Attach to workspaces
DROP TRIGGER IF EXISTS cdc_workspaces_insert ON workspaces;
CREATE TRIGGER cdc_workspaces_insert
    AFTER INSERT ON workspaces
    FOR EACH ROW EXECUTE FUNCTION cdc_notify_workspaces_insert();

-- Trigger for batch INSERT events (extracted_entities, entity_links)
-- Note: Uses INSERT ... ON CONFLICT (batch_id, source_table) to avoid one staging row per entity
CREATE OR REPLACE FUNCTION cdc_notify_batch_insert() RETURNS TRIGGER AS $$
BEGIN
    INSERT INTO cdc_staging_events (
        event_type, source_table, batch_id, user_id, workspace_id,
        row_count, min_created_at, max_created_at
    )
    SELECT
        'extraction_batch_ready',
        TG_TABLE_NAME,
        NEW.batch_id,
        NEW.user_id,
        NEW.workspace_id,
        COUNT(*),
        MIN(created_at),
        MAX(created_at)
    FROM (
        SELECT user_id, workspace_id, created_at
        FROM extracted_entities WHERE batch_id = NEW.batch_id
        UNION ALL
        SELECT user_id, workspace_id, created_at
        FROM entity_links WHERE batch_id = NEW.batch_id
    ) combined
    ON CONFLICT (batch_id, source_table) DO UPDATE SET
        row_count = EXCLUDED.row_count,
        max_created_at = EXCLUDED.max_created_at;
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

-- Attach batch triggers to extraction tables
DROP TRIGGER IF EXISTS cdc_extracted_entities_batch_insert ON extracted_entities;
CREATE TRIGGER cdc_extracted_entities_batch_insert
    AFTER INSERT ON extracted_entities
    FOR EACH ROW EXECUTE FUNCTION cdc_notify_batch_insert();

DROP TRIGGER IF EXISTS cdc_entity_links_batch_insert ON entity_links;
CREATE TRIGGER cdc_entity_links_batch_insert
    AFTER INSERT ON entity_links
    FOR EACH ROW EXECUTE FUNCTION cdc_notify_batch_insert();

-- Trigger for DELETE events (extracted_entities, entity_links)
-- These tables have user_id, workspace_id, and lifecycle_state columns
CREATE OR REPLACE FUNCTION cdc_notify_delete() RETURNS TRIGGER AS $$
BEGIN
    -- Log the entity ID before the row disappears
    INSERT INTO cdc_delete_log (entity_id, entity_type, user_id, hard_delete)
    VALUES (
        OLD.id,
        TG_TABLE_NAME,
        OLD.user_id,
        COALESCE(OLD.lifecycle_state, '') != 'deleted'
    );

    -- Queue the CDC event
    INSERT INTO cdc_staging_events (
        event_type, source_table, batch_id, user_id, workspace_id,
        row_count, min_created_at, max_created_at
    ) VALUES (
        CASE
            WHEN COALESCE(OLD.lifecycle_state, '') = 'deleted' THEN 'entity_soft_deleted'
            ELSE 'entity_hard_deleted'
        END,
        TG_TABLE_NAME,
        gen_random_uuid(),
        OLD.user_id,
        OLD.workspace_id,
        1,
        OLD.created_at,
        OLD.created_at
    );
    RETURN OLD;
END;
$$ LANGUAGE plpgsql;

-- Trigger for DELETE events (claims)
-- Claims table doesn't have user_id, workspace_id, or lifecycle_state columns
-- We derive user_id from the articles table via article_id
-- Note: Desktop-mode articles have user_id IS NULL - we skip CDC for these
CREATE OR REPLACE FUNCTION cdc_notify_claims_delete() RETURNS TRIGGER AS $$
DECLARE
    v_user_id UUID;
BEGIN
    -- Get user_id from the associated article
    SELECT a.user_id INTO v_user_id
    FROM articles a
    WHERE a.id = OLD.article_id;

    -- Skip if article is desktop-mode (user_id IS NULL)
    -- This prevents NOT NULL violations in cdc_delete_log
    IF v_user_id IS NULL THEN
        RETURN OLD;
    END IF;

    -- Log the entity ID before the row disappears
    INSERT INTO cdc_delete_log (entity_id, entity_type, user_id, hard_delete)
    VALUES (
        OLD.id,
        TG_TABLE_NAME,
        v_user_id,
        FALSE
    );

    -- Queue the CDC event
    INSERT INTO cdc_staging_events (
        event_type, source_table, batch_id, user_id, workspace_id,
        row_count, min_created_at, max_created_at
    ) VALUES (
        'claim_deleted',
        TG_TABLE_NAME,
        gen_random_uuid(),
        v_user_id,
        NULL::UUID,
        1,
        OLD.created_at,
        OLD.created_at
    );
    RETURN OLD;
END;
$$ LANGUAGE plpgsql;

-- Attach to extraction tables
DROP TRIGGER IF EXISTS cdc_extracted_entities_delete ON extracted_entities;
CREATE TRIGGER cdc_extracted_entities_delete
    AFTER DELETE ON extracted_entities
    FOR EACH ROW EXECUTE FUNCTION cdc_notify_delete();

DROP TRIGGER IF EXISTS cdc_claims_delete ON claims;
CREATE TRIGGER cdc_claims_delete
    AFTER DELETE ON claims
    FOR EACH ROW EXECUTE FUNCTION cdc_notify_claims_delete();

DROP TRIGGER IF EXISTS cdc_entity_links_delete ON entity_links;
CREATE TRIGGER cdc_entity_links_delete
    AFTER DELETE ON entity_links
    FOR EACH ROW EXECUTE FUNCTION cdc_notify_delete();

-- Trigger for evidence_lifecycle_events
CREATE OR REPLACE FUNCTION cdc_notify_lifecycle() RETURNS TRIGGER AS $$
BEGIN
    INSERT INTO cdc_staging_events (
        event_type, source_table, batch_id, user_id, workspace_id,
        row_count, min_created_at, max_created_at
    ) VALUES (
        'lifecycle_transition',
        'evidence_lifecycle_events',
        gen_random_uuid(),
        NEW.user_id,
        NULL,
        1,
        NEW.created_at,
        NEW.created_at
    );
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

DROP TRIGGER IF EXISTS cdc_lifecycle_events_insert ON evidence_lifecycle_events;
CREATE TRIGGER cdc_lifecycle_events_insert
    AFTER INSERT ON evidence_lifecycle_events
    FOR EACH ROW EXECUTE FUNCTION cdc_notify_lifecycle();

COMMIT;
