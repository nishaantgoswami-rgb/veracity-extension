# Block 3d: Per-Table Transformers (articles.rs, entities.rs, claims.rs, entity_links.rs, workspaces.rs)

## Overview

Implement the per-table transformer functions that convert PostgreSQL rows into `TypeqlOp` operations. Each function queries PG for the source data and produces one or more `TypeqlOp` entries with correct dependency annotations for the topological sort.

Depends on Block 3c (transformer core types, `escape_typeql_string()`, `format_typedb_datetime()`).

## References

- Parent spec: `specs/kg-implementation/block-3-cdc-pipeline.md` (Components 9-12, 13 partial for workspaces)
- TypeDB schema: `schemas/typedb/veracity-schema.tql`
- PostgreSQL schema: `crates/core/src/storage/postgres/schema.sql`

## Files to Create

```
crates/cdc-worker/src/transformer/
├── articles.rs
├── entities.rs
├── claims.rs
├── entity_links.rs
└── workspaces.rs
```

## Relevant PG Table Schemas

**`articles`** (existing — `crates/core/src/storage/postgres/schema.sql`): Columns used by transformer: `id` (UUID PK), `user_id` (UUID, nullable), `url` (TEXT), `title` (TEXT), `author` (TEXT, nullable), `published_at` (TIMESTAMPTZ, nullable), `fetched_at` (TIMESTAMPTZ), `source_feed` (TEXT, nullable), `created_at` (TIMESTAMPTZ).

**`claims`** (existing): `id` (UUID PK), `subject` (TEXT), `predicate` (TEXT), `object` (TEXT), `is_hearsay` (BOOLEAN), `confidence_score` (SMALLINT), `article_id` (UUID FK->articles), `created_at` (TIMESTAMPTZ).

> **CRITICAL: Claims Table Schema**
>
> The `claims` table does NOT have `user_id` or `batch_id` columns. Claims are article-scoped:
> - The `batch_id` from the CDC event is the **article_id**, not a claims batch
> - The user context is resolved by joining with the `articles` table
> - Do NOT query `c.user_id` or `c.batch_id` — these columns do not exist

**`extracted_entities`** (migration 0002): `id` (UUID PK), `user_id` (UUID), `workspace_id` (UUID, nullable), `batch_id` (UUID), `name` (TEXT), `aliases` (JSONB array), `description` (TEXT, nullable), `entity_type` (TEXT), `lifecycle_state` (TEXT), `created_at` (TIMESTAMPTZ).

**`entity_links`** (migration 0002): `id` (UUID PK), `user_id` (UUID), `batch_id` (UUID), `subject_entity_id` (UUID FK->extracted_entities), `object_entity_id` (UUID FK->extracted_entities), `link_type` (TEXT), `article_id` (UUID FK->articles, nullable), `source_location` (TEXT, nullable), `extraction_method` (TEXT), `confidence` (REAL), `extracted_at` (TIMESTAMPTZ), `lifecycle_state` (TEXT), `created_at` (TIMESTAMPTZ).

**`workspaces`** (existing): `id` (UUID PK), `user_id` (UUID, nullable), `name` (TEXT), `created_at` (TIMESTAMPTZ).

## Implementation Details

### 1. `transformer/articles.rs` — Article -> source-document

**Trigger:** `event_type = 'articles_inserted'`

**PG query:**
```sql
SELECT id, user_id, url, title, author, published_at, fetched_at, source_feed, created_at
FROM articles
WHERE id = $1
```

**TypeQL output** (idempotent insert using `not { ... }` guard):

> **CRITICAL: Guard on `entity-id` (the @key), NOT `document-id`**. The TypeDB schema declares `entity-id` as `@key` on `evidence-entity` (parent of `source-document`). The idempotency guard must match on `entity-id`.

```typeql
match
  not { $doc isa source-document, has entity-id "<article_id>"; };
insert
  $doc isa source-document,
    has entity-id "<article_id>",
    has document-id "<article_id>",
    has user-id "<user_id>",
    has url "<url>",
    has title "<title>",
    has author "<author>",            -- only if NOT NULL
    has published-at <published_at>,  -- only if NOT NULL; TypeDB datetime literal
    has ingested-at <fetched_at>,
    has publisher "<source_feed>",    -- only if NOT NULL
    has document-type "article",
    has lifecycle-state "active",
    has created-at <created_at>;
```

**Produces:** `TypedbRef { kind: SourceDocument, id: article_id }`
**Depends on:** None (layer 0)

**NULL handling:** For nullable columns (`author`, `published_at`, `source_feed`), emit the attribute line only if the value is not NULL. TypeDB rejects `has author ""` — omit the attribute entirely.

**Datetime format:** TypeDB datetime literals use ISO 8601 without timezone: `2026-03-11T09:00:00`. Use `format_typedb_datetime()` from mod.rs.

**All string values must be escaped** via `escape_typeql_string()`.

### 2. `transformer/entities.rs` — extracted_entities -> evidence-entity subtypes

**Trigger:** `event_type = 'extraction_batch_ready'` with `source_table = 'extracted_entities'`

**PG query:**
```sql
SELECT id, user_id, workspace_id, name, aliases, description, entity_type, lifecycle_state, created_at
FROM extracted_entities
WHERE batch_id = $1
ORDER BY created_at ASC
```

**Entity type mapping:**

| `entity_type` value | TypeDB type | Notes |
|---|---|---|
| `person` | `person` | |
| `organization`, `org` | `organization` | |
| `location`, `geo_location`, `place` | `geo-location` | |
| `event` | `event` | |
| `concept`, `idea`, `topic` | `concept` | |
| anything else | `extracted-entity` | Add `has entity-type "<entity_type>"` |

**TypeQL output** (person example):

```typeql
match
  not { $e isa evidence-entity, has entity-id "<entity_id>"; };
insert
  $e isa person,
    has user-id "<user_id>",
    has entity-id "<entity_id>",
    has name "<name>",
    has alias "<alias_0>",      -- one line per alias from JSON array
    has alias "<alias_1>",
    has description "<description>",  -- only if NOT NULL
    has lifecycle-state "active",
    has created-at <created_at>;
```

**Produces:** `TypedbRef { kind: EvidenceEntity, id: entity_id }`
**Depends on:** None (layer 0)

For `extracted-entity` (unknown type), add `has entity-type "<entity_type>"`.

The `aliases` column is a JSONB array of strings. Deserialize and emit one `has alias "<alias>"` line per element.

### 3. `transformer/claims.rs` — claims -> claim + claim-source + claim-about

**Trigger:** `event_type = 'extraction_batch_ready'` with `source_table = 'claims'`

**PG query:**
```sql
SELECT c.id, c.subject, c.predicate, c.object, c.claim_date,
       c.is_hearsay, c.confidence_score, c.article_id, c.created_at,
       a.user_id,
       ee.id AS resolved_entity_id
FROM claims c
JOIN articles a ON a.id = c.article_id
LEFT JOIN extracted_entities ee
    ON ee.name = c.subject AND ee.user_id = a.user_id
WHERE c.article_id = $1
```

**Produces three `TypeqlOp` entries per claim:**

**Op 1** — Insert claim entity (layer 0):
```typeql
match
  not { $c isa claim, has claim-id "<claim_id>"; };
insert
  $c isa claim,
    has user-id "<user_id>",
    has claim-id "<claim_id>",
    has claim-text "<predicate> <object>",
    has claim-type "<'hearsay' if is_hearsay else 'direct'>",
    has lifecycle-state "active",
    has extracted-at <created_at>,
    has created-at <created_at>;
```
- Produces: `TypedbRef { kind: Claim, id: claim_id }`
- Depends on: None

**Op 2** — claim-source relation (layer 1):
```typeql
match
  $c isa claim, has claim-id "<claim_id>";
  $doc isa source-document, has document-id "<article_id>";
insert
  (asserted-claim: $c, source-doc: $doc) isa claim-source,
    has source-location "extracted",
    has extraction-method "llm",
    has extracted-at <created_at>,
    has user-id "<user_id>";
```
- Depends on: Claim (layer 0) + SourceDocument (layer 0)

**Op 3** — claim-about relation (layer 2, may be deferred):
```typeql
match
  $c isa claim, has claim-id "<claim_id>";
  $e isa evidence-entity, has entity-id "<resolved_entity_id>";
  not { (asserting-claim: $c, about-entity: $e) isa claim-about; };
insert
  (asserting-claim: $c, about-entity: $e) isa claim-about,
    has user-id "<user_id>";
```
- Depends on: Claim (layer 0) + EvidenceEntity (layer 0)

**Deferred resolution:** If `resolved_entity_id` is NULL (subject didn't match a known entity), Op 3 is placed in the `PendingQueue` with key `entity_name:<subject>`. When new entities are synced, the pending queue is scanned for name matches and deferred ops are re-queued.

### 4. `transformer/entity_links.rs` — entity_links -> extracted-link + provenance

**Trigger:** `event_type = 'extraction_batch_ready'` with `source_table = 'entity_links'`

**PG query:**
```sql
SELECT id, user_id, subject_entity_id, object_entity_id, link_type,
       article_id, source_location, extraction_method, confidence, extracted_at,
       lifecycle_state, created_at
FROM entity_links
WHERE batch_id = $1
ORDER BY created_at ASC
```

**Link type mapping to TypeDB subtypes:**

| `link_type` value | TypeDB type |
|---|---|
| `affiliation`, `member_of`, `employed_by` | `affiliation` |
| `funding`, `funds`, `sponsor` | `funding` |
| `participation`, `participated_in` | `participation` |
| `location`, `located_in`, `based_in` | `location-link` |
| `authored`, `wrote`, `published` | `authorship` |
| `owns`, `ownership` | `ownership` |
| `communicated_with`, `spoke_to` | `communication` |
| anything else | `extracted-link` (with `has link-type "<link_type>"`) |

**Produces two `TypeqlOp` entries per link:**

**Op 1** — Insert entity-link (layer 1):
```typeql
match
  $subj isa evidence-entity, has entity-id "<subject_entity_id>";
  $obj isa evidence-entity, has entity-id "<object_entity_id>";
  not { $l isa entity-link, has link-id "<link_id>"; };
insert
  $l (subject: $subj, object: $obj) isa extracted-link,
    has link-id "<link_id>",
    has link-type "<link_type>",   -- only for extracted-link; omit for typed subtypes
    has user-id "<user_id>",
    has lifecycle-state "active",
    has created-at <created_at>;
```
- Produces: `TypedbRef { kind: EntityLink, id: link_id }`
- Depends on: EvidenceEntity (subject) + EvidenceEntity (object)

For typed subtypes, replace `isa extracted-link` with the subtype name and omit the `has link-type` attribute.

**Op 2** — Insert provenance hyper-relation (layer 2):
```typeql
match
  $l isa entity-link, has link-id "<link_id>";
  $doc isa source-document, has document-id "<article_id>";
insert
  (evidenced-claim: $l, source: $doc) isa provenance,
    has source-location "<source_location>",
    has extraction-method "<extraction_method>",
    has extracted-at <extracted_at>,
    has confidence <confidence>,
    has user-id "<user_id>";
```
- Depends on: EntityLink (layer 1) + SourceDocument (layer 0)

Only emit Op 2 if `article_id` is not NULL.

**Dependency error:** If the MATCH for subject or object entity would return zero results (entities not yet synced), set `depends_on` to the missing entity's `TypedbRef`. The consumer will place this in the `PendingQueue`.

### 5. `transformer/workspaces.rs` — workspaces -> workspace anchor node

**Trigger:** `event_type = 'workspaces_inserted'`

**PG query:**
```sql
SELECT id, user_id, name, created_at
FROM workspaces
WHERE id = $1
```

**TypeQL output:**
```typeql
match
  not { $w isa workspace, has workspace-id "<workspace_id>"; };
insert
  $w isa workspace,
    has workspace-id "<workspace_id>",
    has user-id "<user_id>";
```

- Produces: `TypedbRef { kind: Workspace, id: workspace_id }`
- Depends on: None (layer 0)

Note: The TypeDB `workspace` entity only holds `workspace-id @key` and `user-id`. Operational metadata (name, description, settings) stays in PostgreSQL.

## Acceptance Criteria

- [ ] `articles -> source-document` inserts correct TypeDB attributes; nullable columns omitted when NULL
- [ ] `extracted_entities` maps `person`/`organization`/`geo-location`/`event`/`concept` to correct TypeDB subtypes
- [ ] Unknown `entity_type` values produce `extracted-entity` with `has entity-type` attribute
- [ ] `claims` produces three TypeqlOp entries: claim entity, claim-source relation, claim-about relation
- [ ] `claim-about` op is placed in pending queue when subject entity is not found in PG join
- [ ] `entity_links` produces two TypeqlOp entries: extracted-link and provenance
- [ ] Typed entity-link subtypes (`affiliation`, `funding`, etc.) are used when link_type matches
- [ ] `workspaces` produces workspace anchor node with `workspace-id` and `user-id`
- [ ] All inserts use idempotent `not { ... }` guard pattern matching on the `@key` attribute
- [ ] Datetime values are formatted as ISO 8601 UTC without timezone offset
- [ ] Every TypeDB insert includes `has user-id` — enforced by transformer, not caller
- [ ] All user-controlled strings are escaped via `escape_typeql_string()`
- [ ] Unit test: transformer produces correct TypeQL for an article INSERT
- [ ] Unit test: transformer produces correct TypeQL for a person entity INSERT
- [ ] Unit test: transformer produces correct TypeQL for a claim INSERT (3 ops, correct layers)
- [ ] Unit test: transformer produces correct TypeQL for an entity_link INSERT (2 ops, correct layers)
