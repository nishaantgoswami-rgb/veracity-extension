# Block 5: Extraction Pipeline Enhancement (`crates/core`)

## Overview

This block creates the bridge tables and Rust types that connect the existing extraction output in `crates/core` to the CDC pipeline (Block 3) and, ultimately, to TypeDB (Block 1). It does NOT implement the full extraction pipeline described in `docs/design/extraction-pipeline.md` — that is a future effort. Instead, it introduces three new PostgreSQL tables (`extracted_entities`, `entity_links`, `evidence_lifecycle_events`), the PG trigger functions that stage CDC events when those tables are written, and the Rust types (`KgEntity`, `KgRelation`, `KgClaim`) that the existing `FactExtractor` output can be mapped into. The block also adds a within-document entity deduplication pass and wires `ExtractedFact` (subject/predicate/object) into the `claim → claim-source → claim-about` chain that the CDC pipeline expects.

After this block, an `ExtractedFact` produced by `MockFactExtractor` or any future `FactExtractor` implementation can be converted into `KgClaim` rows that the CDC pipeline picks up and syncs into TypeDB as `claim` entities with `claim-source` and `claim-about` relations.

## References

- Design doc: `docs/design/extraction-pipeline.md` — NER label mapping (§2.1), entity resolution rules (§3), confidence thresholds (§7.5), provenance tracking (§8)
- CDC design: `docs/design/cdc-pipeline.md` — `cdc_staging_events` schema (§1), PG→TypeDB mapping (§2), ordering guarantees (§3)
- Schema: `schemas/typedb/veracity-schema.tql` — `evidence-entity` subtypes, `entity-link` subtypes, `claim`, `claim-source`, `claim-about`, `provenance`
- Existing extraction types: `crates/core/src/analysis/types.rs` — `ExtractedFact`, `FactConfidence`
- Existing extraction trait: `crates/core/src/analysis/traits.rs` — `FactExtractor`
- Existing mock extractor: `crates/core/src/analysis/mock_fact_extractor.rs`
- Existing PG schema: `crates/core/src/storage/postgres/schema.sql` — `articles`, `claims` tables
- Block 1: `specs/kg-implementation/block-1-typedb-client.md` — TypeDB client foundation
- Block 3: CDC pipeline implementation (not yet specced — see `docs/design/cdc-pipeline.md`)

## Files to Create

```
crates/core/src/analysis/kg_types.rs          — KgEntity, KgRelation, KgClaim structs and mapping logic
crates/core/src/analysis/entity_resolution.rs — Within-document entity deduplication
crates/core/src/storage/postgres/migrations/002_kg_bridge_tables.sql
                                               — DDL for extracted_entities, entity_links,
                                                 evidence_lifecycle_events, and CDC triggers
```

## Files to Modify

- `crates/core/src/analysis/mod.rs` — Re-export new types from `kg_types` and `entity_resolution`
- `crates/core/src/analysis/types.rs` — Add `HearsayType`-derived `ClaimType` mapping helper
- `crates/core/src/lib.rs` — Re-export `KgEntity`, `KgRelation`, `KgClaim` and add `KgExtractionError` variant to `CoreError`
- `crates/core/src/storage/postgres/schema.sql` — Add `\i migrations/002_kg_bridge_tables.sql` reference comment (the migration file is the authoritative DDL)

## Implementation Details

### 1. PostgreSQL Migration: `002_kg_bridge_tables.sql`

This migration adds the three tables the CDC pipeline (Block 3) reads from. It also adds `cdc_staging_events` if not already present (Block 3 may create it; use `CREATE TABLE IF NOT EXISTS` throughout so the migration is safe to run regardless of order).

#### 1.1 `cdc_staging_events`

Reproduced here from the CDC design for completeness. Block 3 creates this table; use `IF NOT EXISTS` so this migration is safe to run before or after Block 3.

```sql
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
```

#### 1.2 `extracted_entities`

The CDC pipeline maps rows in this table to `person`, `organization`, `geo-location`, `event`, `concept`, or `extracted-entity` in TypeDB. The `entity_type` column drives the subtype selection.

```sql
CREATE TABLE IF NOT EXISTS extracted_entities (
    id               UUID         PRIMARY KEY DEFAULT gen_random_uuid(),
    -- TypeDB key attribute: entity-id
    user_id          UUID         NOT NULL,
    workspace_id     UUID,
    article_id       UUID         NOT NULL REFERENCES articles(id) ON DELETE CASCADE,
    batch_id         UUID         NOT NULL,
    -- Batch groups all entities extracted in one pipeline run over one document.
    -- The CDC trigger fires once per batch (on the last insert of the batch),
    -- not once per row.
    name             TEXT         NOT NULL,
    aliases          JSONB        NOT NULL DEFAULT '[]',
    -- Array of strings: ["Barack Obama", "President Obama", "Obama"]
    description      TEXT,
    entity_type      TEXT         NOT NULL,
    -- Values: person | organization | location | event | concept | <anything else>
    -- The CDC pipeline maps these to TypeDB subtypes (see Section 4).
    lifecycle_state  TEXT         NOT NULL DEFAULT 'active',
    -- Mirrors TypeDB lifecycle-state: active | negated | superseded | retracted | fabricated | recontextualized
    extraction_method TEXT        NOT NULL DEFAULT 'ner_regex',
    -- ner_spacy | ner_regex | llm_extraction | user_annotation
    confidence       DOUBLE PRECISION NOT NULL DEFAULT 1.0,
    source_location  JSONB,
    -- {"sentence_index": 2, "char_offset_start": 42, "char_offset_end": 55}
    extracted_at     TIMESTAMPTZ  NOT NULL DEFAULT NOW(),
    created_at       TIMESTAMPTZ  NOT NULL DEFAULT NOW()
);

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
```

#### 1.3 `entity_links`

Maps to `entity-link` and its typed subtypes in TypeDB (`affiliation`, `funding`, `participation`, `location-link`, `authorship`, `ownership`, `communication`, `extracted-link`). The `link_subtype` column drives TypeDB subtype selection. A companion `provenance` hyper-relation is constructed by the CDC pipeline from the `article_id`, `source_location`, `extraction_method`, and `confidence` columns.

```sql
CREATE TABLE IF NOT EXISTS entity_links (
    id                  UUID         PRIMARY KEY DEFAULT gen_random_uuid(),
    -- TypeDB key attribute: link-id
    user_id             UUID         NOT NULL,
    workspace_id        UUID,
    article_id          UUID         NOT NULL REFERENCES articles(id) ON DELETE CASCADE,
    batch_id            UUID         NOT NULL,
    subject_entity_id   UUID         NOT NULL REFERENCES extracted_entities(id) ON DELETE CASCADE,
    object_entity_id    UUID         NOT NULL REFERENCES extracted_entities(id) ON DELETE CASCADE,
    link_subtype        TEXT         NOT NULL DEFAULT 'extracted-link',
    -- One of the TypeDB entity-link subtypes:
    -- affiliation | funding | participation | location-link |
    -- authorship | ownership | communication | extracted-link
    link_type           TEXT,
    -- Raw relationship label from extraction (e.g. "investigated_by").
    -- Only populated for link_subtype = 'extracted-link'.
    -- For typed subtypes this is NULL — the subtype encodes the semantics.
    lifecycle_state     TEXT         NOT NULL DEFAULT 'active',
    extraction_method   TEXT         NOT NULL DEFAULT 'llm_extraction',
    confidence          DOUBLE PRECISION NOT NULL DEFAULT 0.75,
    source_location     JSONB,
    -- {"sentence_index": 3, "char_offset_start": 89, "char_offset_end": 142}
    extracted_at        TIMESTAMPTZ  NOT NULL DEFAULT NOW(),
    created_at          TIMESTAMPTZ  NOT NULL DEFAULT NOW()
);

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
```

#### 1.4 `evidence_lifecycle_events`

Lifecycle transitions are high-value CDC events — they trigger cascading inference in TypeDB. This table records each transition. The CDC pipeline maps rows to `supersession`, `negation`, `retraction`, `fabrication-marker`, or `recontextualization` relations in TypeDB and updates the `lifecycle-state` attribute on the affected entity or link.

```sql
CREATE TABLE IF NOT EXISTS evidence_lifecycle_events (
    id                  UUID         PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id             UUID         NOT NULL,
    workspace_id        UUID,
    -- The affected evidence: one of entity_id or link_id must be non-NULL.
    entity_id           UUID         REFERENCES extracted_entities(id) ON DELETE CASCADE,
    link_id             UUID         REFERENCES entity_links(id) ON DELETE CASCADE,
    -- The TypeDB lifecycle relation type to create:
    transition_type     TEXT         NOT NULL,
    -- supersession | negation | retraction | fabrication-marker | recontextualization
    from_state          TEXT         NOT NULL,
    to_state            TEXT         NOT NULL,
    -- agent_entity_id: the evidence that drives this transition.
    -- Maps to the "new-context-evidence", "marker-evidence", etc. role in TypeDB.
    agent_entity_id     UUID         REFERENCES extracted_entities(id),
    transition_reason   TEXT,
    transitioned_at     TIMESTAMPTZ  NOT NULL DEFAULT NOW(),
    created_at          TIMESTAMPTZ  NOT NULL DEFAULT NOW(),
    CONSTRAINT chk_lifecycle_target CHECK (
        (entity_id IS NOT NULL AND link_id IS NULL)
        OR (entity_id IS NULL AND link_id IS NOT NULL)
    )
);

CREATE INDEX IF NOT EXISTS idx_lifecycle_events_entity
    ON evidence_lifecycle_events(entity_id)
    WHERE entity_id IS NOT NULL;
CREATE INDEX IF NOT EXISTS idx_lifecycle_events_link
    ON evidence_lifecycle_events(link_id)
    WHERE link_id IS NOT NULL;
CREATE INDEX IF NOT EXISTS idx_lifecycle_events_user
    ON evidence_lifecycle_events(user_id);
```

#### 1.5 CDC Trigger Functions

One trigger fires on INSERT to each of the three tables and writes a staging row to `cdc_staging_events`. The trigger fires once per INSERT (row-level, `FOR EACH ROW`). The CDC publisher (Block 3) batches coalesced events; the trigger itself is intentionally simple.

```sql
-- Generic CDC staging function reused by all three triggers.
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

-- NOTE: evidence_lifecycle_events has no batch_id (lifecycle events are
-- not batched — they are individual, high-priority events). Use a
-- dedicated function that synthesizes a batch_id from the row id.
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

CREATE TRIGGER trg_cdc_extracted_entities
    AFTER INSERT ON extracted_entities
    FOR EACH ROW EXECUTE FUNCTION fn_cdc_stage_event();

CREATE TRIGGER trg_cdc_entity_links
    AFTER INSERT ON entity_links
    FOR EACH ROW EXECUTE FUNCTION fn_cdc_stage_event();

CREATE TRIGGER trg_cdc_lifecycle_events
    AFTER INSERT ON evidence_lifecycle_events
    FOR EACH ROW EXECUTE FUNCTION fn_cdc_stage_lifecycle_event();
```

---

### 2. Rust Types: `crates/core/src/analysis/kg_types.rs`

These types are the Rust representations of the rows the extraction pipeline writes to PG. They exist in `crates/core` because the extraction pipeline (which produces them) lives in `crates/core`. The CDC pipeline (Block 3) reads from PG directly; these types are used by the write side.

#### 2.1 `KgEntityType` — NER label to TypeDB subtype mapping

The entity type mapping follows the table in `docs/design/extraction-pipeline.md` §2.1 and the CDC design §2:

| NER label / source string | `KgEntityType` variant | TypeDB subtype |
|---|---|---|
| `"PERSON"`, `"person"` | `Person` | `person` |
| `"ORG"`, `"organization"` | `Organization` | `organization` |
| `"GPE"`, `"LOC"`, `"FAC"`, `"location"`, `"geo_location"` | `GeoLocation` | `geo-location` |
| `"EVENT"`, `"event"` | `Event` | `event` |
| `"LAW"`, `"WORK_OF_ART"`, `"PRODUCT"`, `"concept"`, `"idea"` | `Concept` | `concept` |
| anything else | `Other(String)` | `extracted-entity` (with `entity-type` attribute set to the raw string) |

```rust
/// Canonical entity type used throughout the KG pipeline.
/// Maps NER labels and user-supplied strings to TypeDB entity subtypes.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum KgEntityType {
    Person,
    Organization,
    GeoLocation,
    Event,
    Concept,
    /// Catch-all for entity types not modeled as first-class TypeDB subtypes.
    /// The inner string is the raw label (e.g. "DATE", "MONEY", "weapon").
    /// Maps to the `extracted-entity` TypeDB subtype with `entity-type = inner`.
    Other(String),
}

impl KgEntityType {
    /// Parse a NER label or free-form entity type string into a `KgEntityType`.
    pub fn from_label(label: &str) -> Self { ... }

    /// The TypeDB entity subtype name for TypeQL insert statements.
    pub fn typedb_subtype(&self) -> &str { ... }

    /// The `entity_type` column value to write to `extracted_entities`.
    pub fn as_pg_str(&self) -> &str { ... }
}
```

#### 2.2 `KgLinkSubtype` — Relation label to TypeDB entity-link subtype mapping

The link subtype determines which TypeDB relation subtype the CDC pipeline creates. The CDC pipeline uses `link_subtype` for typed subtypes and falls back to `extracted-link` with the raw `link_type` for anything unrecognized.

| Normalized link labels (from extraction vocabulary) | `KgLinkSubtype` variant | TypeDB subtype |
|---|---|---|
| `"employs"`, `"appointed_by"`, `"affiliated_with"`, `"member_of"`, `"employed_by"`, `"works_for"` | `Affiliation` | `affiliation` |
| `"funded_by"`, `"funds"`, `"financed_by"` | `Funding` | `funding` |
| `"participated_in"`, `"attended"`, `"involved_in"` | `Participation` | `participation` |
| `"located_in"`, `"occurred_at"`, `"based_in"`, `"headquartered_in"` | `LocationLink` | `location-link` |
| `"authored_by"`, `"written_by"`, `"published_by"` | `Authorship` | `authorship` |
| `"owns"`, `"owned_by"`, `"controls"`, `"controlled_by"` | `Ownership` | `ownership` |
| `"communicated_with"`, `"contacted"`, `"met_with"`, `"testified_against"`, `"married_to"` | `Communication` | `communication` |
| anything else | `ExtractedLink` | `extracted-link` (with raw `link_type`) |

```rust
/// TypeDB entity-link subtype for a relationship.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum KgLinkSubtype {
    Affiliation,
    Funding,
    Participation,
    LocationLink,
    Authorship,
    Ownership,
    Communication,
    /// Catch-all for unrecognized relationship labels.
    /// The inner string is the raw link type (stored in `entity_links.link_type`).
    ExtractedLink(String),
}

impl KgLinkSubtype {
    /// Normalize a raw relationship label string into a `KgLinkSubtype`.
    pub fn from_label(label: &str) -> Self { ... }

    /// The TypeDB entity-link subtype name for TypeQL insert statements.
    pub fn typedb_subtype(&self) -> &str { ... }

    /// The `link_subtype` column value for `entity_links`.
    pub fn as_pg_str(&self) -> &str { ... }

    /// The raw `link_type` column value (only non-None for `ExtractedLink`).
    pub fn raw_link_type(&self) -> Option<&str> { ... }
}
```

#### 2.3 `KgEntity` — Row type for `extracted_entities`

```rust
/// Represents one row to be inserted into `extracted_entities`.
/// Produced by the entity extraction stage and the `from_extracted_fact` conversion.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct KgEntity {
    pub id: uuid::Uuid,
    pub user_id: uuid::Uuid,
    pub workspace_id: Option<uuid::Uuid>,
    pub article_id: uuid::Uuid,
    pub batch_id: uuid::Uuid,
    pub name: String,
    pub aliases: Vec<String>,
    pub description: Option<String>,
    pub entity_type: KgEntityType,
    pub lifecycle_state: String,              // default "active"
    pub extraction_method: String,            // "ner_regex" | "ner_spacy" | "llm_extraction"
    pub confidence: f64,
    pub source_location: Option<KgSourceLocation>,
    pub extracted_at: chrono::DateTime<chrono::Utc>,
}
```

#### 2.4 `KgRelation` — Row type for `entity_links`

```rust
/// Represents one row to be inserted into `entity_links`.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct KgRelation {
    pub id: uuid::Uuid,
    pub user_id: uuid::Uuid,
    pub workspace_id: Option<uuid::Uuid>,
    pub article_id: uuid::Uuid,
    pub batch_id: uuid::Uuid,
    pub subject_entity_id: uuid::Uuid,       // FK to extracted_entities.id
    pub object_entity_id: uuid::Uuid,        // FK to extracted_entities.id
    pub link_subtype: KgLinkSubtype,
    pub lifecycle_state: String,             // default "active"
    pub extraction_method: String,
    pub confidence: f64,
    pub source_location: Option<KgSourceLocation>,
    pub extracted_at: chrono::DateTime<chrono::Utc>,
}
```

#### 2.5 `KgClaim` — Row type for the existing `claims` table (KG-aware view)

The existing `claims` table is the source of truth for claim data. `KgClaim` is not a new table — it is a typed Rust struct that represents a `claims` row in a way that explicitly captures the three-part TypeDB mapping (`claim` entity + `claim-source` relation + `claim-about` relation). The CDC pipeline (Block 3) reads from the `claims` table and uses this structure to determine what TypeQL operations to generate.

```rust
/// KG-aware representation of a row in the `claims` table.
/// Maps to three TypeDB operations: claim entity + claim-source + claim-about.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct KgClaim {
    pub id: uuid::Uuid,                      // claims.id → TypeDB claim-id @key
    pub user_id: uuid::Uuid,
    pub article_id: uuid::Uuid,              // claims.article_id → claim-source relation target
    pub claim_text: String,                  // "<predicate> <object>" from ExtractedFact
    pub claim_type: KgClaimType,
    pub subject_text: String,                // claims.subject → claim-about target (resolved to entity if possible)
    pub subject_entity_id: Option<uuid::Uuid>, // Populated after entity resolution
    pub confidence: f64,
    pub lifecycle_state: String,             // default "active"
    pub extracted_at: chrono::DateTime<chrono::Utc>,
}

/// Claim classification derived from ExtractedFact hearsay flags and confidence.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum KgClaimType {
    /// Direct assertion with named attribution. Maps claim_type = "attributed_assertion".
    AttributedAssertion,
    /// Assertion attributed to anonymous source. Maps claim_type = "anonymous_assertion".
    AnonymousAssertion,
    /// Direct factual claim with no attribution hedge. Maps claim_type = "factual_assertion".
    FactualAssertion,
    /// Claim flagged as hearsay by extraction. Maps claim_type = "hearsay".
    Hearsay,
}
```

#### 2.6 `KgSourceLocation` — Provenance coordinates

```rust
/// Fine-grained provenance pointer used in `source_location` JSONB columns.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct KgSourceLocation {
    pub sentence_index: Option<u32>,
    pub char_offset_start: Option<u32>,
    pub char_offset_end: Option<u32>,
}
```

#### 2.7 Conversion: `ExtractedFact` → `(KgEntity, KgEntity, KgClaim)`

This is the core wiring between the existing extraction output and the new KG types. The conversion is a free function in `kg_types.rs`. It takes an `ExtractedFact` plus context (article ID, user ID, batch ID) and returns two `KgEntity` candidates (subject and object) and one `KgClaim`.

```rust
/// Convert an `ExtractedFact` into KG-ready structures.
///
/// Returns:
/// - `subject_entity`: a `KgEntity` for `fact.subject` (entity_type defaults to `Other("subject")`;
///   NER-based entity type refinement happens in the NER layer, not here)
/// - `object_entity`: a `KgEntity` for `fact.object`
/// - `claim`: a `KgClaim` whose `claim_text` = "<predicate> <object>" and
///   `subject_text` = `fact.subject`
///
/// Both entities get `extraction_method = "ner_regex"` and confidence derived from
/// `fact.confidence.score()` normalized to [0.0, 1.0].
pub fn fact_to_kg(
    fact: &ExtractedFact,
    article_id: uuid::Uuid,
    user_id: uuid::Uuid,
    batch_id: uuid::Uuid,
    workspace_id: Option<uuid::Uuid>,
) -> (KgEntity, KgEntity, KgClaim) { ... }
```

**Claim text construction**: `claim_text = format!("{} {}", fact.predicate, fact.object)`. This mirrors the CDC design (§2, claims table mapping): "predicate + object concatenated as assertion."

**Claim type derivation** from `ExtractedFact`:
- `is_hearsay = true` AND any `AnonymousSource` or `UnnamedOfficial` indicator → `AnonymousAssertion`
- `is_hearsay = true` AND only `Reportedly` or `WeaselPhrase` indicators → `Hearsay`
- `is_hearsay = false` AND `confidence >= High` → `AttributedAssertion`
- `is_hearsay = false` AND `confidence < High` → `FactualAssertion`

---

### 3. Entity Resolution: `crates/core/src/analysis/entity_resolution.rs`

This module implements within-document entity deduplication only (Rule 1–3 from `docs/design/extraction-pipeline.md` §3.3). Cross-document resolution and LLM disambiguation (Rule 4) are explicitly out of scope for this block.

The resolver takes a list of `KgEntity` candidates from a single document and returns a deduplicated list with aliases merged.

#### Resolution rules (applied in priority order)

**Rule 1: Exact match** (case-insensitive, Unicode-normalized)
Compare `name` fields after `unicode_normalization::UnicodeNormalization::nfc()`. If two entities have the same normalized name and the same `entity_type`, merge the lower-confidence one into the higher-confidence one, appending the lower's `name` to the higher's `aliases` if not already present.

**Rule 2: Substring match**
If entity A's `name` is a substring of entity B's `name`, both have the same `entity_type`, and entity B has higher confidence, treat A as an alias of B. Accept only if the shorter form appears after the longer form has been established (i.e., B has a lower `sentence_index` than A in `source_location`).

**Rule 3: Jaro-Winkler similarity ≥ 0.92**
Apply Jaro-Winkler similarity between `name` fields of entities with the same `entity_type`. Pairs above 0.92 are merged, with the entity with more mentions (larger `aliases` list) kept as canonical. Use the `strsim` crate.

No LLM disambiguation in this block. Ambiguous pairs that pass the threshold but have conflicting context remain as separate entities and are flagged with `needs_review = true` (stored as a JSONB field `resolution_flags` on the entity — not a separate table at this stage).

```rust
/// Result of within-document entity resolution.
pub struct ResolutionResult {
    /// Deduplicated entities. Aliases are merged. Lower-confidence duplicates removed.
    pub entities: Vec<KgEntity>,
    /// Merge decisions recorded for audit. Each entry describes one merge.
    pub merge_log: Vec<MergeRecord>,
}

#[derive(Debug)]
pub struct MergeRecord {
    pub kept_id: uuid::Uuid,
    pub merged_id: uuid::Uuid,
    pub rule_applied: ResolutionRule,
    pub confidence: f64,
}

#[derive(Debug)]
pub enum ResolutionRule {
    ExactMatch,
    SubstringMatch,
    FuzzyMatch { similarity: f64 },
}

/// Deduplicate a list of KgEntity candidates extracted from a single document.
/// Only applies within-document rules (Rules 1–3). Cross-document resolution
/// and LLM disambiguation (Rule 4) are out of scope.
pub fn resolve_within_document(entities: Vec<KgEntity>) -> ResolutionResult { ... }
```

---

### 4. Module Wiring: `crates/core/src/analysis/mod.rs`

Add the two new modules and their re-exports:

```rust
mod entity_resolution;
mod kg_types;

pub use entity_resolution::{resolve_within_document, MergeRecord, ResolutionResult, ResolutionRule};
pub use kg_types::{
    fact_to_kg, KgClaim, KgClaimType, KgEntity, KgEntityType, KgLinkSubtype, KgRelation,
    KgSourceLocation,
};
```

---

### 5. `crates/core/src/lib.rs` Changes

Add `KgExtractionError` to `CoreError`:

```rust
#[error("KG extraction error: {0}")]
KgExtraction(String),
```

Add top-level re-exports for the KG types so callers (future CDC crate) can import from `veracity-core` directly:

```rust
pub use analysis::{
    // existing ...
    KgClaim, KgClaimType, KgEntity, KgEntityType, KgLinkSubtype, KgRelation,
    KgSourceLocation, fact_to_kg, resolve_within_document,
};
```

---

### 6. Cargo.toml Changes

Add the `strsim` crate for Jaro-Winkler similarity used in entity resolution:

```toml
strsim = "0.11"
```

Add `unicode-normalization` for NFC normalization in Rule 1:

```toml
unicode-normalization = "0.1"
```

Both are pure-Rust, no build dependencies.

---

## Type Definitions

```rust
// Full summary — see Implementation Details for field-level docs

pub enum KgEntityType {
    Person,
    Organization,
    GeoLocation,
    Event,
    Concept,
    Other(String),
}

pub enum KgLinkSubtype {
    Affiliation,
    Funding,
    Participation,
    LocationLink,
    Authorship,
    Ownership,
    Communication,
    ExtractedLink(String),
}

pub enum KgClaimType {
    AttributedAssertion,
    AnonymousAssertion,
    FactualAssertion,
    Hearsay,
}

pub struct KgSourceLocation {
    pub sentence_index: Option<u32>,
    pub char_offset_start: Option<u32>,
    pub char_offset_end: Option<u32>,
}

pub struct KgEntity {
    pub id: uuid::Uuid,
    pub user_id: uuid::Uuid,
    pub workspace_id: Option<uuid::Uuid>,
    pub article_id: uuid::Uuid,
    pub batch_id: uuid::Uuid,
    pub name: String,
    pub aliases: Vec<String>,
    pub description: Option<String>,
    pub entity_type: KgEntityType,
    pub lifecycle_state: String,
    pub extraction_method: String,
    pub confidence: f64,
    pub source_location: Option<KgSourceLocation>,
    pub extracted_at: chrono::DateTime<chrono::Utc>,
}

pub struct KgRelation {
    pub id: uuid::Uuid,
    pub user_id: uuid::Uuid,
    pub workspace_id: Option<uuid::Uuid>,
    pub article_id: uuid::Uuid,
    pub batch_id: uuid::Uuid,
    pub subject_entity_id: uuid::Uuid,
    pub object_entity_id: uuid::Uuid,
    pub link_subtype: KgLinkSubtype,
    pub lifecycle_state: String,
    pub extraction_method: String,
    pub confidence: f64,
    pub source_location: Option<KgSourceLocation>,
    pub extracted_at: chrono::DateTime<chrono::Utc>,
}

pub struct KgClaim {
    pub id: uuid::Uuid,
    pub user_id: uuid::Uuid,
    pub article_id: uuid::Uuid,
    pub claim_text: String,
    pub claim_type: KgClaimType,
    pub subject_text: String,
    pub subject_entity_id: Option<uuid::Uuid>,
    pub confidence: f64,
    pub lifecycle_state: String,
    pub extracted_at: chrono::DateTime<chrono::Utc>,
}
```

---

## Example Usage

```rust
use veracity_core::analysis::{MockFactExtractor, FactExtractor};
use veracity_core::{fact_to_kg, resolve_within_document, KgEntityType};
use uuid::Uuid;

// 1. Extract facts using existing infrastructure
let extractor = MockFactExtractor::new();
let facts = extractor.extract_facts(article_text).await?;

let article_id = Uuid::new_v4();
let user_id    = Uuid::new_v4();
let batch_id   = Uuid::new_v4();
let workspace_id = None;

// 2. Convert each fact to KG structures
let mut entities = Vec::new();
let mut claims   = Vec::new();

for fact in &facts {
    let (subject_entity, object_entity, claim) =
        fact_to_kg(fact, article_id, user_id, batch_id, workspace_id);
    entities.push(subject_entity);
    entities.push(object_entity);
    claims.push(claim);
}

// 3. Deduplicate entities within the document
let resolution = resolve_within_document(entities);
// resolution.entities — deduplicated, aliases merged
// resolution.merge_log — audit trail

// 4. Write to extracted_entities and claims tables
// (handled by Block 3 / storage layer — not in this block)

// 5. Verify entity type mapping
let entity_type = KgEntityType::from_label("ORG");
assert_eq!(entity_type.typedb_subtype(), "organization");

let entity_type = KgEntityType::from_label("DATE");
assert_eq!(entity_type.typedb_subtype(), "extracted-entity");
```

---

## Acceptance Criteria

- [ ] `cargo check -p veracity-core` passes with no new warnings
- [ ] `cargo test -p veracity-core` passes (all existing tests continue to pass)
- [ ] `KgEntityType::from_label` correctly maps all NER labels from the extraction-pipeline.md §2.1 table
- [ ] `KgLinkSubtype::from_label` correctly maps all link vocabulary strings from the extraction-pipeline.md §2.2 table
- [ ] `fact_to_kg` produces a `claim_text` equal to `"{predicate} {object}"` for a given `ExtractedFact`
- [ ] `fact_to_kg` sets `claim_type = AnonymousAssertion` when `is_hearsay = true` with `AnonymousSource` indicator
- [ ] `fact_to_kg` sets `claim_type = FactualAssertion` when `is_hearsay = false` with `Medium` confidence
- [ ] `resolve_within_document` merges two entities with the same normalized name (Rule 1)
- [ ] `resolve_within_document` treats a substring entity as an alias of its parent (Rule 2)
- [ ] `resolve_within_document` merges entities with Jaro-Winkler similarity ≥ 0.92 (Rule 3)
- [ ] `resolve_within_document` does NOT merge entities with different `entity_type` variants
- [ ] SQL migration (`002_kg_bridge_tables.sql`) applies cleanly against the existing PG schema with no FK errors
- [ ] CDC triggers on `extracted_entities`, `entity_links`, `evidence_lifecycle_events` each produce a row in `cdc_staging_events` on INSERT
- [ ] `cdc_staging_events` trigger on `evidence_lifecycle_events` sets `event_type = 'lifecycle_transition'`
- [ ] The `CONSTRAINT chk_lifecycle_target` in `evidence_lifecycle_events` rejects rows where both `entity_id` and `link_id` are NULL
- [ ] All new public items have `///` doc comments
- [ ] No `unwrap()` in library code (only in tests)

---

## Dependencies

- **Blocks this depends on**: Block 1 (TypeDB client foundation) — this block does not call TypeDB directly, but `KgEntityType::typedb_subtype()` returns strings that are contract-coupled to the TypeDB schema defined in Block 1's domain. Block 3 (CDC pipeline) — the trigger functions produce `cdc_staging_events` rows that Block 3 consumes. Block 3 is not required to be complete for this block to compile or test; the triggers fire regardless.
- **Blocks that depend on this**: Block 3 (CDC pipeline) requires the three tables and their trigger functions to be in place. Block 6 (if any — full extraction pipeline) will use `KgEntity`, `KgRelation`, `KgClaim` as its output types.
- **New crate dependencies** (add to `crates/core/Cargo.toml`):
  - `strsim = "0.11"` — Jaro-Winkler similarity
  - `unicode-normalization = "0.1"` — NFC normalization
