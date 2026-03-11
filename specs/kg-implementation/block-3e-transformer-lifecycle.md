# Block 3e: Lifecycle Transitions & Delete Propagation (lifecycle.rs, deletes.rs)

## Overview

Implement the lifecycle transition transformer and delete propagation logic. Lifecycle events update evidence states in TypeDB (negation, retraction, supersession, fabrication, recontextualization). Delete handlers propagate soft deletes, hard deletes (with cascade), and GDPR account purges from PostgreSQL to TypeDB.

Depends on Block 3c (transformer core types).

## References

- Parent spec: `specs/kg-implementation/block-3-cdc-pipeline.md` (Components 13, 14, "Delete Processing Protocol")
- TypeDB schema: `schemas/typedb/veracity-schema.tql` — lifecycle relations and role names

## Files to Create

```
crates/cdc-worker/src/transformer/
├── lifecycle.rs
└── deletes.rs
```

## Relevant TypeDB Schema

### Lifecycle relations from `veracity-schema.tql`

```typeql
relation supersession,
    relates superseding-evidence,
    relates superseded-evidence,
    owns transitioned-at,
    owns transition-reason,
    owns user-id;

relation negation,
    relates negating-evidence,
    relates negated-evidence,
    owns transitioned-at,
    owns transition-reason,
    owns user-id;

relation retraction,
    relates retracting-source,
    relates retracted-evidence,
    owns transitioned-at,
    owns transition-reason,
    owns user-id;

relation fabrication-marker,
    relates marker-evidence,
    relates fabricated-evidence,
    owns transitioned-at,
    owns transition-reason,
    owns user-id;

relation recontextualization,
    relates new-context-evidence,
    relates recontextualized-evidence,
    owns transitioned-at,
    owns transition-reason,
    owns user-id;
```

### Relevant PG Tables

#### `evidence_lifecycle_events` (from migration 0002)

```sql
CREATE TABLE IF NOT EXISTS evidence_lifecycle_events (
    id               UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id          UUID        NOT NULL,
    transition_type  TEXT        NOT NULL,   -- 'negated','retracted','superseded','fabricated','recontextualized'
    target_entity_id UUID,
    target_claim_id  UUID,
    target_link_id   UUID,
    actor_entity_id  UUID,
    transition_reason TEXT,
    transitioned_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    created_at       TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
```

#### `cdc_delete_log` (from migration 0002)

```sql
CREATE TABLE IF NOT EXISTS cdc_delete_log (
    id           BIGSERIAL   PRIMARY KEY,
    entity_id    UUID        NOT NULL,
    entity_type  TEXT        NOT NULL,   -- 'extracted_entities','claims','entity_links'
    user_id      UUID        NOT NULL,
    deleted_at   TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    hard_delete  BOOLEAN     NOT NULL DEFAULT FALSE,
    processed    BOOLEAN     NOT NULL DEFAULT FALSE,
    processed_at TIMESTAMPTZ
);
```

## Implementation Details

### 1. `transformer/lifecycle.rs` — Evidence Lifecycle Events

**Trigger:** `event_type = 'lifecycle_transition'`

**PG query:**
```sql
SELECT id, user_id, transition_type, target_entity_id, target_claim_id, target_link_id,
       actor_entity_id, transition_reason, transitioned_at
FROM evidence_lifecycle_events
WHERE id = $1
```

**Lifecycle events bypass batching** — they are processed immediately as single-operation transactions. Do not buffer them in the batch accumulator.

Each lifecycle event produces TWO `TypeqlOp` entries:
1. Insert the lifecycle relation
2. Update the `lifecycle-state` attribute on the target entity

#### TypeQL patterns by `transition_type`

**`negated`:**
```typeql
-- Op 1: Insert negation relation
match
  $actor isa evidence-entity, has entity-id "<actor_entity_id>";
  $target isa evidence-entity, has entity-id "<target_entity_id>";
insert
  (negating-evidence: $actor, negated-evidence: $target) isa negation,
    has transitioned-at <transitioned_at>,
    has transition-reason "<transition_reason>",
    has user-id "<user_id>";
```
```typeql
-- Op 2: Update lifecycle-state on the negated entity
match
  $e isa evidence-entity, has entity-id "<target_entity_id>", has lifecycle-state $s;
delete
  $e has lifecycle-state $s;
insert
  $e has lifecycle-state "negated";
```

**`retracted`** (actor is a source-document, not evidence-entity):
```typeql
-- Op 1: Insert retraction relation
match
  $src isa source-document, has document-id "<actor_entity_id>";
  $target isa evidence-entity, has entity-id "<target_entity_id>";
insert
  (retracting-source: $src, retracted-evidence: $target) isa retraction,
    has transitioned-at <transitioned_at>,
    has transition-reason "<transition_reason>",
    has user-id "<user_id>";
```

**`superseded`:**
```typeql
match
  $actor isa evidence-entity, has entity-id "<actor_entity_id>";
  $target isa evidence-entity, has entity-id "<target_entity_id>";
insert
  (superseding-evidence: $actor, superseded-evidence: $target) isa supersession,
    has transitioned-at <transitioned_at>,
    has transition-reason "<transition_reason>",
    has user-id "<user_id>";
```

**`fabricated`:**
```typeql
match
  $actor isa evidence-entity, has entity-id "<actor_entity_id>";
  $target isa evidence-entity, has entity-id "<target_entity_id>";
insert
  (marker-evidence: $actor, fabricated-evidence: $target) isa fabrication-marker,
    has transitioned-at <transitioned_at>,
    has transition-reason "<transition_reason>",
    has user-id "<user_id>";
```

**`recontextualized`:**
```typeql
match
  $actor isa evidence-entity, has entity-id "<actor_entity_id>";
  $target isa evidence-entity, has entity-id "<target_entity_id>";
insert
  (new-context-evidence: $actor, recontextualized-evidence: $target) isa recontextualization,
    has transitioned-at <transitioned_at>,
    has transition-reason "<transition_reason>",
    has user-id "<user_id>";
```

**Target resolution:** The target may be an entity (`target_entity_id`), claim (`target_claim_id`), or link (`target_link_id`). Check which is non-NULL and match accordingly:
- `target_entity_id` non-NULL -> match on `evidence-entity, has entity-id`
- `target_claim_id` non-NULL -> match on `claim, has claim-id`
- `target_link_id` non-NULL -> match on `entity-link, has link-id`

All lifecycle state updates use the match-delete-insert pattern (Op 2 above) to replace the current `lifecycle-state` value.

### 2. `transformer/deletes.rs` — DELETE Propagation

The CDC worker reads the entity ID and type from `cdc_delete_log` (not the now-deleted source table row).

#### Soft delete

**Trigger:** `event_type = 'entity_soft_deleted'`

```typeql
match
  $e isa evidence-entity, has entity-id "<entity_id>", has lifecycle-state $s;
delete
  $e has lifecycle-state $s;
insert
  $e has lifecycle-state "deleted";
```

Works for claims (using `claim-id`) and entity-links (using `link-id`) as well. Determine the correct key attribute from `cdc_delete_log.entity_type`:
- `'extracted_entities'` -> match `evidence-entity, has entity-id`
- `'claims'` -> match `claim, has claim-id`
- `'entity_links'` -> match `entity-link, has link-id`

#### Hard delete (cascade)

**Trigger:** `event_type = 'entity_hard_deleted'`

Two ops in separate TypeDB write transactions, in order:

```typeql
-- Step 1: Delete all relations where this entity plays a role
match
  $e isa evidence-entity, has entity-id "<entity_id>";
  $rel ($e) isa relation;
delete
  $rel isa relation;

-- Step 2: Delete the entity itself
match
  $e isa evidence-entity, has entity-id "<entity_id>";
delete
  $e isa evidence-entity;
```

Set `is_delete = true` on both ops so the topological sort reverses order (relations before entities).

#### GDPR account purge

**Trigger:** `event_type = 'user_account_deleted'`

```typeql
-- Step 1: Delete all relations owned by this user
match
  $rel isa relation, has user-id "<user_id>";
delete
  $rel isa relation;

-- Step 2: Delete all entities owned by this user
match
  $e isa entity, has user-id "<user_id>";
delete
  $e isa entity;
```

After each step, issue a verification count query. The purge is retried if the count is non-zero. Write a row to `user_purge_log` (simple table: `user_id, initiated_at, completed_at, verified`) on success.

> **CRITICAL: Delete Processing Protocol**
>
> After reading unprocessed rows from `cdc_delete_log`:
> 1. Generate TypeQL delete operations
> 2. Execute against TypeDB in a single write transaction
> 3. **Only after TypeDB transaction commits successfully**:
>    ```sql
>    UPDATE cdc_delete_log SET processed = TRUE, processed_at = NOW()
>    WHERE id = ANY($processed_ids)
>    ```
> 4. If TypeDB commit fails, the `cdc_delete_log` rows remain unprocessed for retry on next cycle.
> 5. If the consumer crashes between TypeDB commit and the UPDATE, rows will be re-processed on restart — this is safe because deletes are idempotent.

## Acceptance Criteria

- [ ] Lifecycle transitions produce correct TypeDB relation inserts for all 5 transition types
- [ ] Lifecycle state update uses match-delete-insert pattern (not monolithic string)
- [ ] `retracted` transition correctly uses `source-document` for the actor (not evidence-entity)
- [ ] Target resolution handles entity, claim, and link targets correctly
- [ ] Lifecycle events bypass batch accumulation (processed immediately)
- [ ] Soft delete updates `lifecycle-state` to `"deleted"` for entities, claims, and links
- [ ] Hard delete issues relation cascade before entity delete (correct order)
- [ ] Hard delete sets `is_delete = true` on ops
- [ ] GDPR account purge deletes relations before entities and runs verification count
- [ ] Delete log rows are marked `processed = TRUE` only after TypeDB commit succeeds
- [ ] All string values in lifecycle ops are escaped via `escape_typeql_string()`
- [ ] Unit test: hard delete produces relation delete before entity delete
- [ ] Unit test: lifecycle transition produces both relation insert and state update ops
