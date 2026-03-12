-- Migration 002: KG Bridge Tables
-- Adds three bridge tables that connect the extraction pipeline to the CDC pipeline
-- (Block 3) and ultimately to TypeDB (Block 1).
--
-- Uses CREATE TABLE IF NOT EXISTS throughout so this migration is safe to run
-- regardless of whether Block 3's 0002_cdc_tables.sql has already run.
-- ALTER TABLE ... ADD COLUMN IF NOT EXISTS statements fill in any columns that
-- Block 3 created the tables without.

BEGIN;

-- =============================================================================
-- cdc_staging_events: reproduced here for completeness; Block 3 may have
-- created it already (use IF NOT EXISTS).
-- =============================================================================
CREATE TABLE IF NOT EXISTS cdc_staging_events (
    id              BIGSERIAL    PRIMARY KEY,
    event_type      TEXT         NOT NULL,
    source_table    TEXT         NOT NULL,
    batch_id        UUID         NOT NULL,
    user_id         UUID         NOT NULL,
    workspace_id    UUID,
    row_count       INTEGER,
    min_created_at  TIMESTAMPTZ,
    max_created_at  TIMESTAMPTZ,
    published       BOOLEAN      NOT NULL DEFAULT FALSE,
    created_at      TIMESTAMPTZ  NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS cdc_staging_events_unpublished
    ON cdc_staging_events (id)
    WHERE published = FALSE;

-- =============================================================================
-- extracted_entities
-- =============================================================================
CREATE TABLE IF NOT EXISTS extracted_entities (
    id                UUID             PRIMARY KEY DEFAULT gen_random_uuid(),
    -- TypeDB key attribute: entity-id
    user_id           UUID             NOT NULL,
    workspace_id      UUID,
    article_id        UUID             NOT NULL REFERENCES articles(id) ON DELETE CASCADE,
    batch_id          UUID             NOT NULL,
    -- Batch groups all entities extracted in one pipeline run over one document.
    name              TEXT             NOT NULL,
    aliases           JSONB            NOT NULL DEFAULT '[]',
    -- Array of strings: ["Barack Obama", "President Obama", "Obama"]
    description       TEXT,
    entity_type       TEXT             NOT NULL,
    -- Values: person | organization | location | event | concept | <anything else>
    lifecycle_state   TEXT             NOT NULL DEFAULT 'active',
    extraction_method TEXT             NOT NULL DEFAULT 'ner_regex',
    -- ner_spacy | ner_regex | llm_extraction | user_annotation
    confidence        DOUBLE PRECISION NOT NULL DEFAULT 1.0,
    source_location   JSONB,
    -- {"sentence_index": 2, "char_offset_start": 42, "char_offset_end": 55}
    extracted_at      TIMESTAMPTZ      NOT NULL DEFAULT NOW(),
    created_at        TIMESTAMPTZ      NOT NULL DEFAULT NOW()
);

-- Add columns that may be missing if Block 3 created the table first
ALTER TABLE extracted_entities ADD COLUMN IF NOT EXISTS
    article_id UUID REFERENCES articles(id) ON DELETE CASCADE;
ALTER TABLE extracted_entities ADD COLUMN IF NOT EXISTS
    extraction_method TEXT NOT NULL DEFAULT 'ner_regex';
ALTER TABLE extracted_entities ADD COLUMN IF NOT EXISTS
    confidence DOUBLE PRECISION NOT NULL DEFAULT 1.0;
ALTER TABLE extracted_entities ADD COLUMN IF NOT EXISTS
    source_location JSONB;
ALTER TABLE extracted_entities ADD COLUMN IF NOT EXISTS
    extracted_at TIMESTAMPTZ NOT NULL DEFAULT NOW();

CREATE INDEX IF NOT EXISTS idx_extracted_entities_article
    ON extracted_entities(article_id);
CREATE INDEX IF NOT EXISTS idx_extracted_entities_user
    ON extracted_entities(user_id);
CREATE INDEX IF NOT EXISTS idx_extracted_entities_batch
    ON extracted_entities(batch_id);
CREATE INDEX IF NOT EXISTS idx_extracted_entities_type
    ON extracted_entities(entity_type);
CREATE INDEX IF NOT EXISTS idx_extracted_entities_name
    ON extracted_entities(name);

-- =============================================================================
-- entity_links
-- =============================================================================
CREATE TABLE IF NOT EXISTS entity_links (
    id                  UUID             PRIMARY KEY DEFAULT gen_random_uuid(),
    -- TypeDB key attribute: link-id
    user_id             UUID             NOT NULL,
    workspace_id        UUID,
    article_id          UUID             NOT NULL REFERENCES articles(id) ON DELETE CASCADE,
    batch_id            UUID             NOT NULL,
    subject_entity_id   UUID             NOT NULL REFERENCES extracted_entities(id) ON DELETE CASCADE,
    object_entity_id    UUID             NOT NULL REFERENCES extracted_entities(id) ON DELETE CASCADE,
    link_subtype        TEXT             NOT NULL DEFAULT 'extracted-link',
    -- One of the TypeDB entity-link subtypes:
    -- affiliation | funding | participation | location-link |
    -- authorship | ownership | communication | extracted-link
    link_type           TEXT,
    -- Raw relationship label from extraction (e.g. "investigated_by").
    -- Only populated for link_subtype = 'extracted-link'.
    lifecycle_state     TEXT             NOT NULL DEFAULT 'active',
    extraction_method   TEXT             NOT NULL DEFAULT 'llm_extraction',
    confidence          DOUBLE PRECISION NOT NULL DEFAULT 0.75,
    source_location     JSONB,
    -- {"sentence_index": 3, "char_offset_start": 89, "char_offset_end": 142}
    extracted_at        TIMESTAMPTZ      NOT NULL DEFAULT NOW(),
    created_at          TIMESTAMPTZ      NOT NULL DEFAULT NOW()
);

-- Add columns that may be missing if Block 3 created the table first
ALTER TABLE entity_links ADD COLUMN IF NOT EXISTS
    link_subtype TEXT NOT NULL DEFAULT 'extracted-link';
ALTER TABLE entity_links ADD COLUMN IF NOT EXISTS
    source_location JSONB;
ALTER TABLE entity_links ADD COLUMN IF NOT EXISTS
    extracted_at TIMESTAMPTZ NOT NULL DEFAULT NOW();

CREATE INDEX IF NOT EXISTS idx_entity_links_article
    ON entity_links(article_id);
CREATE INDEX IF NOT EXISTS idx_entity_links_user
    ON entity_links(user_id);
CREATE INDEX IF NOT EXISTS idx_entity_links_batch
    ON entity_links(batch_id);
CREATE INDEX IF NOT EXISTS idx_entity_links_subject
    ON entity_links(subject_entity_id);
CREATE INDEX IF NOT EXISTS idx_entity_links_object
    ON entity_links(object_entity_id);

-- =============================================================================
-- evidence_lifecycle_events
-- =============================================================================
CREATE TABLE IF NOT EXISTS evidence_lifecycle_events (
    id                  UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id             UUID        NOT NULL,
    workspace_id        UUID,
    -- The affected evidence: one of entity_id or link_id must be non-NULL.
    entity_id           UUID        REFERENCES extracted_entities(id) ON DELETE CASCADE,
    link_id             UUID        REFERENCES entity_links(id) ON DELETE CASCADE,
    -- The TypeDB lifecycle relation type to create:
    transition_type     TEXT        NOT NULL,
    -- supersession | negation | retraction | fabrication-marker | recontextualization
    from_state          TEXT        NOT NULL,
    to_state            TEXT        NOT NULL,
    -- agent_entity_id: the evidence that drives this transition.
    agent_entity_id     UUID        REFERENCES extracted_entities(id),
    transition_reason   TEXT,
    transitioned_at     TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT chk_lifecycle_target CHECK (
        (entity_id IS NOT NULL AND link_id IS NULL)
        OR (entity_id IS NULL AND link_id IS NOT NULL)
    )
);

-- Add columns that may be missing if Block 3 created the table first
ALTER TABLE evidence_lifecycle_events ADD COLUMN IF NOT EXISTS
    workspace_id UUID;
ALTER TABLE evidence_lifecycle_events ADD COLUMN IF NOT EXISTS
    entity_id UUID REFERENCES extracted_entities(id) ON DELETE CASCADE;
ALTER TABLE evidence_lifecycle_events ADD COLUMN IF NOT EXISTS
    link_id UUID REFERENCES entity_links(id) ON DELETE CASCADE;
ALTER TABLE evidence_lifecycle_events ADD COLUMN IF NOT EXISTS
    from_state TEXT NOT NULL DEFAULT 'active';
ALTER TABLE evidence_lifecycle_events ADD COLUMN IF NOT EXISTS
    to_state TEXT NOT NULL DEFAULT 'active';
ALTER TABLE evidence_lifecycle_events ADD COLUMN IF NOT EXISTS
    agent_entity_id UUID REFERENCES extracted_entities(id);

CREATE INDEX IF NOT EXISTS idx_lifecycle_events_entity
    ON evidence_lifecycle_events(entity_id)
    WHERE entity_id IS NOT NULL;
CREATE INDEX IF NOT EXISTS idx_lifecycle_events_link
    ON evidence_lifecycle_events(link_id)
    WHERE link_id IS NOT NULL;
CREATE INDEX IF NOT EXISTS idx_lifecycle_events_user
    ON evidence_lifecycle_events(user_id);

-- =============================================================================
-- CDC Trigger Functions
-- =============================================================================

-- Generic per-row CDC staging function for extracted_entities and entity_links.
-- Block 3's cdc_notify_batch_insert (with ON CONFLICT dedup) may already be
-- attached to these tables; fn_cdc_stage_event is provided as an alternative
-- that can be used when batch deduplication is not needed.
CREATE OR REPLACE FUNCTION fn_cdc_stage_event() RETURNS TRIGGER AS $$
BEGIN
    INSERT INTO cdc_staging_events (
        event_type,
        source_table,
        batch_id,
        user_id,
        workspace_id,
        row_count,
        min_created_at,
        max_created_at
    ) VALUES (
        'extraction_batch_ready',
        TG_TABLE_NAME,
        NEW.batch_id,
        NEW.user_id,
        NEW.workspace_id,
        1,
        NEW.created_at,
        NEW.created_at
    );
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

-- Lifecycle event staging function.
-- Uses NEW.id as the batch_id so each lifecycle event generates a unique
-- staging row (lifecycle events are not batched — they are high-priority).
CREATE OR REPLACE FUNCTION fn_cdc_stage_lifecycle_event() RETURNS TRIGGER AS $$
BEGIN
    INSERT INTO cdc_staging_events (
        event_type,
        source_table,
        batch_id,
        user_id,
        workspace_id,
        row_count,
        min_created_at,
        max_created_at
    ) VALUES (
        'lifecycle_transition',
        TG_TABLE_NAME,
        NEW.id,          -- use the event's own UUID as the batch_id
        NEW.user_id,
        NEW.workspace_id,
        1,
        NEW.created_at,
        NEW.created_at
    );
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

-- Lifecycle events trigger (replaces Block 3's cdc_lifecycle_events_insert
-- with the spec-compliant version that uses NEW.id as batch_id).
DROP TRIGGER IF EXISTS cdc_lifecycle_events_insert ON evidence_lifecycle_events;
DROP TRIGGER IF EXISTS trg_cdc_lifecycle_events ON evidence_lifecycle_events;
CREATE TRIGGER trg_cdc_lifecycle_events
    AFTER INSERT ON evidence_lifecycle_events
    FOR EACH ROW EXECUTE FUNCTION fn_cdc_stage_lifecycle_event();

-- Triggers on extracted_entities and entity_links are managed by Block 3
-- (0002_cdc_tables.sql). The fn_cdc_stage_event function above is available
-- for use if Block 3 triggers are not present.
DROP TRIGGER IF EXISTS trg_cdc_extracted_entities ON extracted_entities;
CREATE TRIGGER trg_cdc_extracted_entities
    AFTER INSERT ON extracted_entities
    FOR EACH ROW EXECUTE FUNCTION fn_cdc_stage_event();

DROP TRIGGER IF EXISTS trg_cdc_entity_links ON entity_links;
CREATE TRIGGER trg_cdc_entity_links
    AFTER INSERT ON entity_links
    FOR EACH ROW EXECUTE FUNCTION fn_cdc_stage_event();

COMMIT;
