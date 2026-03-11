# Block 6: Research Graph Write API

## Overview

Add REST endpoints under `/api/research/{workspace_id}/` that write user-generated Research Graph data directly to TypeDB, bypassing the CDC pipeline entirely. Unlike evidence entities (which originate in PostgreSQL and reach TypeDB via CDC), Research Graph data — questions, theories, reasoning steps, annotations — has no PostgreSQL representation and writes directly to TypeDB as its sole source of truth. This block modifies `crates/api` to add a new route module and wires it into the existing router. Each endpoint acquires a write transaction from Block 4's `QueryRouter` write pool, executes TypeQL via Block 1's `QueryBuilder` (which mandatorily injects `user-id`), invalidates relevant Redis cache keys, publishes a Redis pub/sub event, and returns the created/updated resource. TypeDB unavailability returns HTTP 503, not 500.

## References

- Design doc: `docs/design/query-router.md` — Section 9 "Research Graph Write API (D-03)"
- Schema: `schemas/typedb/veracity-schema.tql` — Research Graph entity types and relations
- Existing route pattern: `crates/api/src/routes/api/workspaces.rs`
- Auth extractor: `crates/api/src/auth.rs` — `AuthUser` (field `id: Uuid`)
- Block 1 spec: `specs/kg-implementation/block-1-typedb-client.md` — `QueryBuilder`, `TypeDbPool`, `TypeDbError`
- Block 4 spec (forthcoming): `QueryRouter` — `research_graph_write()`, `TypeDBConnectionPools`

## Files to Create

- `crates/api/src/routes/api/research_graph.rs` — All Research Graph write handlers, request/response types, and route registration

## Files to Modify

- `crates/api/src/routes/api/mod.rs` — Declare `mod research_graph;` and merge `research_graph::router()` into the API router
- `crates/api/src/main.rs` — Wire `QueryRouter` into `AppState` when Block 4 is integrated (no change needed in this block if `AppState` already has `query_router`; add it if not)

## Implementation Details

### 1. Architectural Constraints

**TypeDB is source of truth.** Research Graph data exists only in TypeDB. There is no PostgreSQL fallback. If TypeDB is unavailable, all research write endpoints return HTTP 503 with `Retry-After: 30`. Never return HTTP 500 for a TypeDB-unavailability condition — use `QueryRouterError::TypeDBUnavailable` which maps to 503.

**Write path (per request):**
1. Extract `AuthUser` from request extensions (set by `require_jwt` middleware).
2. Extract `workspace_id` from path.
3. Call `state.query_router.research_graph_write(user_id, workspace_id, operation)`.
4. Inside `research_graph_write`: acquire write transaction from `write_pool`, build `ScopedQuery` via `QueryBuilder::for_user(user_id)`, execute TypeQL, commit.
5. On commit success: invalidate Redis cache keys synchronously.
6. After cache invalidation: publish Redis pub/sub event to `graph:events:{user_id}:{workspace_id}`.
7. Return the created/updated resource to the caller.

**Write transaction timeout:** 5 seconds. No retry — if the write times out, return 503 immediately.

**user-id on all relations.** Every TypeQL insert for a relation must include `has user-id "<user_id>"` even when the relation's attributes include it. Check the schema — `theory-addresses-question`, `theory-evidence-link`, `theory-relationship`, `question-decomposition`, `annotation-on`, `interaction-produced`, `reasoning-chain`, and `step-anchored-by` all own `user-id`.

**Schema attribute alignment.** The design doc uses some attribute names that do not match the actual schema. The schema is authoritative:

| Design doc uses | Schema attribute | Notes |
|---|---|---|
| `question-status` | Does not exist | `research-question` owns `asked-at`, not a status attribute |
| `chain-position` | `step-order` (integer) | `reasoning-step` owns `step-order`, not `chain-position` |
| `linked-at` | Does not exist | `theory-evidence-link` owns `created-at`; use that instead |
| `interacted-at` | Does not exist | `llm-interaction` owns `created-at`; use that instead |
| `annotation-target` relation | `annotation-on` relation | Roles: `annotation`, `target` |
| `reasoning-chain` (theory:$t, step:$step) | `step-anchored-by` relation | `step-anchored-by` relates `anchored-step` and `anchor`; `reasoning-chain` relates `prior-step` and `next-step` |

Note on reasoning steps: The design doc uses `reasoning-chain (theory: $t, step: $step)` to link a theory to a step. In the actual schema, linking a step to a theory uses `step-anchored-by` (roles: `anchored-step` and `anchor`; both `research-question` and `working-theory` play the `anchor` role). Sequential chaining between steps uses `reasoning-chain` (roles: `prior-step` and `next-step`). The `/reasoning` endpoint creates the step and anchors it; the `/reasoning/{id}/chain` endpoint links two existing steps.

### 2. Route Module Structure (`crates/api/src/routes/api/research_graph.rs`)

The module has three sections:
1. **Request/response types** — `#[derive(Deserialize)]` request bodies and `#[derive(Serialize)]` response types.
2. **Route registration** — `pub fn router() -> Router<AppState>`.
3. **Handler functions** — one async function per endpoint.

Each handler follows the same pattern:
```
extract AuthUser → extract path params → validate input → call query_router → invalidate cache → publish event → return Json(response)
```

Error mapping: `QueryRouterError::TypeDBUnavailable` → 503, `QueryRouterError::TypeDB(_)` → 502, validation errors → 400.

### 3. Endpoints and TypeQL Patterns

All endpoints are under the path prefix `/api/research/{workspace_id}/`.

#### 3.1 POST /questions — Create Research Question

**Request body:**
```json
{ "question_text": "...", "parent_question_id": null }
```

`parent_question_id` is optional. When absent, creates a top-level question. When present, creates the question and links it as a sub-question of the parent in the same transaction.

**TypeQL — create question:**
```typeql
insert
  $q isa research-question,
    has question-id "<new_uuid>",
    has workspace-id "<workspace_id>",
    has user-id "<user_id>",
    has question-text "<question_text>",
    has asked-at <now>,
    has created-at <now>;
```

**TypeQL — add decomposition relation (when `parent_question_id` is present, same transaction):**
```typeql
match
  $parent isa research-question, has question-id "<parent_question_id>";
  $child  isa research-question, has question-id "<new_uuid>";
insert
  $decomp isa question-decomposition (parent-question: $parent, sub-question: $child),
    has user-id "<user_id>";
```

**Response:** `ResearchQuestion` struct with the created `question_id`.

**Cache invalidation:** `qr:questions:{workspace_id}:{user_id}`

#### 3.2 POST /questions/{question_id}/decompose — Add Sub-Question

Creates a new question and links it as a sub-question of the specified parent. Equivalent to POST /questions with a `parent_question_id`, but scoped to an existing question as the explicit parent.

**Request body:**
```json
{ "question_text": "..." }
```

TypeQL: same as 3.1, with `parent_question_id` set to the path parameter `question_id`.

**Cache invalidation:** `qr:questions:{workspace_id}:{user_id}`

#### 3.3 POST /questions/{question_id}/answer — Mark Question Answered

`research-question` does not own a status attribute in the current schema. This endpoint is **deferred** — do not implement it in this block. Create a follow-up task when encountered. The schema will need a `question-status` attribute added (schema change requires Block 1's schema migration support).

#### 3.4 POST /theories — Create Working Theory

**Request body:**
```json
{ "theory_text": "...", "status": "active" }
```

Valid `status` values: `"active"`, `"abandoned"`, `"confirmed"`. Default to `"active"` if omitted.

**TypeQL:**
```typeql
insert
  $t isa working-theory,
    has theory-id "<new_uuid>",
    has workspace-id "<workspace_id>",
    has user-id "<user_id>",
    has theory-text "<theory_text>",
    has theory-status "<status>",
    has created-at <now>;
```

**Response:** `WorkingTheory` struct with the created `theory_id`.

**Cache invalidation:** `qr:theories:{workspace_id}:{user_id}`

**Redis event:** `theory-updated` with `change: "created"`

#### 3.5 PATCH /theories/{theory_id} — Update Working Theory

**Request body (all fields optional, at least one required):**
```json
{ "theory_text": "...", "status": "abandoned" }
```

**TypeQL (TypeDB 3.x `update` statement):**
```typeql
match
  $t isa working-theory,
    has theory-id "<theory_id>",
    has user-id "<user_id>",
    has theory-text $old_text,
    has theory-status $old_status;
update
  $t has theory-text "<new_theory_text>",
     has theory-status "<new_status>";
```

If only `theory_text` is provided, omit the `theory-status` from both the `match` and `update` clauses. If only `status` is provided, omit `theory-text`. The handler must build the query dynamically based on which fields are present.

**Response:** `WorkingTheory` struct reflecting the updated state.

**Cache invalidation:** `qr:theories:{workspace_id}:{user_id}`

**Redis event:** `theory-updated` with `change: "updated"`

#### 3.6 DELETE /theories/{theory_id} — Delete Working Theory

Deletes the theory and all its relations in a single transaction. TypeDB does not cascade deletes automatically — all related relations must be deleted explicitly.

**TypeQL:**
```typeql
match
  $t isa working-theory,
    has theory-id "<theory_id>",
    has user-id "<user_id>";
  $links isa theory-evidence-link (theory: $t);
  $questions isa theory-addresses-question (theory: $t);
delete
  $links isa theory-evidence-link;
  $questions isa theory-addresses-question;
  $t isa working-theory;
```

Also match and delete `theory-relationship` relations where `$t` plays either `primary-theory` or `secondary-theory`, and `step-anchored-by` relations where `$t` plays `anchor`. These require separate match/delete clauses in the transaction.

**Response:** `204 No Content`

**Cache invalidation:** `qr:theories:{workspace_id}:{user_id}`, `qr:tel:{theory_id}:{user_id}`

**Redis event:** `theory-updated` with `change: "deleted"`

#### 3.7 POST /theories/{theory_id}/evidence — Link Evidence to Theory

**Request body:**
```json
{ "evidence_id": "...", "qualification": "supports" }
```

Valid `qualification` values: `"supports"`, `"weakens"`, `"inconclusive"`.

**TypeQL:**
```typeql
match
  $t isa working-theory,
    has theory-id "<theory_id>",
    has user-id "<user_id>";
  $ev isa evidence-entity,
    has entity-id "<evidence_id>",
    has user-id "<user_id>";
insert
  $link isa theory-evidence-link (theory: $t, evidence: $ev),
    has qualification "<qualification>",
    has user-id "<user_id>",
    has workspace-id "<workspace_id>",
    has created-at <now>;
```

Note: `evidence-entity` is abstract. The match will succeed for any concrete subtype (`person`, `organization`, `source-document`, `claim`, etc.) because TypeDB matches subtypes polymorphically.

**Response:** `TheoryEvidenceLink` struct with both IDs and qualification.

**Cache invalidation:** `qr:tel:{theory_id}:{user_id}`, `qr:theories:{workspace_id}:{user_id}`

#### 3.8 DELETE /theories/{theory_id}/evidence/{evidence_id} — Unlink Evidence from Theory

**TypeQL:**
```typeql
match
  $t isa working-theory,
    has theory-id "<theory_id>",
    has user-id "<user_id>";
  $ev isa evidence-entity,
    has entity-id "<evidence_id>",
    has user-id "<user_id>";
  $link isa theory-evidence-link (theory: $t, evidence: $ev);
delete
  $link isa theory-evidence-link;
```

**Response:** `204 No Content`

**Cache invalidation:** `qr:tel:{theory_id}:{user_id}`, `qr:theories:{workspace_id}:{user_id}`

#### 3.9 POST /theories/{theory_id}/questions/{question_id} — Link Theory to Question

Links a theory to the research question it addresses. Uses the `theory-addresses-question` relation (schema revision S-01).

**TypeQL:**
```typeql
match
  $t isa working-theory,
    has theory-id "<theory_id>",
    has user-id "<user_id>";
  $q isa research-question,
    has question-id "<question_id>",
    has user-id "<user_id>";
insert
  $rel isa theory-addresses-question (addressing-theory: $t, addressed-question: $q),
    has user-id "<user_id>",
    has workspace-id "<workspace_id>";
```

**Response:** `201 Created` with `{ "theory_id": "...", "question_id": "..." }`

**Cache invalidation:** `qr:theories:{workspace_id}:{user_id}`

#### 3.10 POST /theories/{theory_id}/relationships — Relate Two Theories

**Request body:**
```json
{ "related_theory_id": "...", "relationship_type": "mutually_exclusive" }
```

Valid `relationship_type` values: `"mutually_exclusive"`, `"overlaps"`, `"subsumes"`. For `"subsumes"`, `theory_id` (primary) acts on `related_theory_id` (secondary).

**TypeQL:**
```typeql
match
  $t1 isa working-theory,
    has theory-id "<theory_id>",
    has user-id "<user_id>";
  $t2 isa working-theory,
    has theory-id "<related_theory_id>",
    has user-id "<user_id>";
insert
  $rel isa theory-relationship (primary-theory: $t1, secondary-theory: $t2),
    has relationship-type "<relationship_type>",
    has user-id "<user_id>",
    has workspace-id "<workspace_id>";
```

**Response:** `201 Created` with `{ "theory_id": "...", "related_theory_id": "...", "relationship_type": "..." }`

**Cache invalidation:** `qr:theories:{workspace_id}:{user_id}`

#### 3.11 POST /reasoning — Create Reasoning Step (anchored to theory or question)

**Request body:**
```json
{ "step_text": "...", "step_order": 1, "anchor_id": "...", "anchor_type": "working-theory" }
```

`anchor_type` is one of `"working-theory"` or `"research-question"`. `step_order` is an integer indicating position in the chain (1-based).

**TypeQL — create step and anchor in same transaction:**
```typeql
insert
  $step isa reasoning-step,
    has step-id "<new_uuid>",
    has user-id "<user_id>",
    has workspace-id "<workspace_id>",
    has step-text "<step_text>",
    has step-order <step_order>,
    has created-at <now>;
```

Then in the same transaction, match the anchor and insert `step-anchored-by`:

For `anchor_type = "working-theory"`:
```typeql
match
  $anchor isa working-theory,
    has theory-id "<anchor_id>",
    has user-id "<user_id>";
  $step isa reasoning-step,
    has step-id "<new_step_uuid>";
insert
  $sa isa step-anchored-by (anchored-step: $step, anchor: $anchor),
    has user-id "<user_id>";
```

For `anchor_type = "research-question"`:
```typeql
match
  $anchor isa research-question,
    has question-id "<anchor_id>",
    has user-id "<user_id>";
  $step isa reasoning-step,
    has step-id "<new_step_uuid>";
insert
  $sa isa step-anchored-by (anchored-step: $step, anchor: $anchor),
    has user-id "<user_id>";
```

**Response:** `ReasoningStep` struct with `step_id`.

**Cache invalidation:** `qr:theories:{workspace_id}:{user_id}`

#### 3.12 POST /reasoning/{step_id}/chain — Link Step to Next Step

Creates a `reasoning-chain` relation connecting two sequential steps. The `step_id` in the path is the prior step; the request body specifies the next step.

**Request body:**
```json
{ "next_step_id": "..." }
```

**TypeQL:**
```typeql
match
  $prior isa reasoning-step,
    has step-id "<step_id>",
    has user-id "<user_id>";
  $next isa reasoning-step,
    has step-id "<next_step_id>",
    has user-id "<user_id>";
insert
  $chain isa reasoning-chain (prior-step: $prior, next-step: $next),
    has user-id "<user_id>";
```

**Response:** `201 Created` with `{ "prior_step_id": "...", "next_step_id": "..." }`

**Cache invalidation:** `qr:theories:{workspace_id}:{user_id}`

#### 3.13 POST /annotations — Create User Annotation

Annotations target any TypeDB entity: `evidence-entity` subtypes, `working-theory`, `research-question`, `reasoning-step`, or `claim`. The `annotation-on` relation (roles: `annotation`, `target`) attaches the annotation to its target. The schema uses `user-annotation` as the entity type (not `annotation`).

**Request body:**
```json
{
  "target_id": "...",
  "target_type": "working-theory",
  "annotation_text": "..."
}
```

Valid `target_type` values (maps to TypeDB type for the match clause): `"working-theory"`, `"research-question"`, `"reasoning-step"`, `"evidence-entity"`, `"claim"`, `"source-document"`.

**TypeQL — insert annotation entity:**
```typeql
insert
  $ann isa user-annotation,
    has annotation-id "<new_uuid>",
    has user-id "<user_id>",
    has workspace-id "<workspace_id>",
    has annotation-text "<annotation_text>",
    has created-at <now>;
```

**TypeQL — match target and link (same transaction):**

For `target_type = "working-theory"` (use `entity-id` for evidence types, `theory-id` for theories, `question-id` for questions, `step-id` for steps, `claim-id` for claims):
```typeql
match
  $target isa working-theory, has theory-id "<target_id>", has user-id "<user_id>";
  $ann isa user-annotation, has annotation-id "<new_uuid>";
insert
  $ref isa annotation-on (annotation: $ann, target: $target),
    has user-id "<user_id>";
```

The handler must select the correct key attribute (`theory-id`, `question-id`, `step-id`, `entity-id`, `claim-id`) based on `target_type`.

**Response:** `UserAnnotation` struct with `annotation_id`.

**Cache invalidation:** `qr:entity:{user_id}:{target_id}` (when target is an evidence entity or claim); `qr:theories:{workspace_id}:{user_id}` (when target is a theory or question).

#### 3.14 POST /workspace-anchor — Create Workspace Node and Anchor Question in TypeDB

Creates the workspace anchor node in TypeDB and links it to a root research question. This is called once when a workspace is first used with the Research Graph. The workspace metadata already exists in PostgreSQL; this creates the TypeDB structural node.

**Request body:**
```json
{ "anchor_question_text": "..." }
```

**TypeQL — insert workspace node:**
```typeql
insert
  $ws isa workspace,
    has workspace-id "<workspace_id>",
    has user-id "<user_id>";
```

**TypeQL — insert anchor question (same transaction):**
```typeql
insert
  $q isa research-question,
    has question-id "<new_uuid>",
    has workspace-id "<workspace_id>",
    has user-id "<user_id>",
    has question-text "<anchor_question_text>",
    has asked-at <now>,
    has created-at <now>;
```

**TypeQL — link workspace to anchor question (same transaction):**
```typeql
match
  $ws isa workspace, has workspace-id "<workspace_id>";
  $q isa research-question, has question-id "<new_uuid>";
insert
  $anchor isa workspace-anchored-by (anchored-workspace: $ws, anchor-question: $q),
    has user-id "<user_id>";
```

**Response:** `WorkspaceAnchor` struct with `workspace_id` and `anchor_question_id`.

**Cache invalidation:** `qr:questions:{workspace_id}:{user_id}`

#### 3.15 POST /llm-interactions — Record LLM Interaction Provenance

Records which Research Graph artifacts an LLM interaction produced. The full prompt/response text is stored in PostgreSQL (`llm_interactions` table); this writes only the TypeDB provenance graph.

**Request body:**
```json
{
  "interaction_id": "...",
  "produced_theory_ids": ["..."],
  "produced_question_ids": ["..."],
  "produced_step_ids": ["..."]
}
```

`interaction_id` is the PostgreSQL UUID (ID bridge pattern). At least one `produced_*` array must be non-empty.

**TypeQL — insert interaction node:**
```typeql
insert
  $interaction isa llm-interaction,
    has interaction-id "<interaction_id>",
    has user-id "<user_id>",
    has workspace-id "<workspace_id>",
    has created-at <now>;
```

**TypeQL — link each produced theory (repeated per theory_id, same transaction):**
```typeql
match
  $interaction isa llm-interaction, has interaction-id "<interaction_id>";
  $artifact isa working-theory, has theory-id "<produced_theory_id>", has user-id "<user_id>";
insert
  $produced isa interaction-produced (interaction: $interaction, produced-artifact: $artifact),
    has user-id "<user_id>";
```

Repeat for each `produced_question_id` (matching `research-question`) and `produced_step_id` (matching `reasoning-step`). All artifact links execute in the same transaction as the interaction node insertion.

**Response:** `201 Created` with `{ "interaction_id": "..." }`

**Cache invalidation:** None required (provenance is append-only; no read queries are cached against interaction IDs).

### 4. Cache Invalidation Table

| Operation | Keys invalidated |
|---|---|
| Create / update / delete theory | `qr:theories:{workspace_id}:{user_id}` |
| Link theory to evidence | `qr:tel:{theory_id}:{user_id}`, `qr:theories:{workspace_id}:{user_id}` |
| Unlink theory from evidence | `qr:tel:{theory_id}:{user_id}`, `qr:theories:{workspace_id}:{user_id}` |
| Link theory to question | `qr:theories:{workspace_id}:{user_id}` |
| Create theory relationship | `qr:theories:{workspace_id}:{user_id}` |
| Create annotation (evidence target) | `qr:entity:{user_id}:{target_id}` |
| Create annotation (theory/question target) | `qr:theories:{workspace_id}:{user_id}` |
| Create question / decompose | `qr:questions:{workspace_id}:{user_id}` |
| Create reasoning step / chain link | `qr:theories:{workspace_id}:{user_id}` |
| Create workspace anchor | `qr:questions:{workspace_id}:{user_id}` |
| Delete theory | `qr:theories:{workspace_id}:{user_id}`, `qr:tel:{theory_id}:{user_id}` |

Cache invalidation calls `redis.del(key)` synchronously before the HTTP response is sent. Redis errors during invalidation are logged as warnings but do not fail the request.

### 5. Redis Pub/Sub Events

After cache invalidation, publish to channel `graph:events:{user_id}:{workspace_id}`:

| Operation | Event type | Payload fields |
|---|---|---|
| Create theory | `theory-updated` | `workspace_id`, `theory_id`, `change: "created"`, `at` |
| Update theory | `theory-updated` | `workspace_id`, `theory_id`, `change: "updated"`, `at` |
| Delete theory | `theory-updated` | `workspace_id`, `theory_id`, `change: "deleted"`, `at` |
| Create question | `question-updated` | `workspace_id`, `question_id`, `change: "created"`, `at` |
| Link evidence | `theory-updated` | `workspace_id`, `theory_id`, `change: "updated"`, `at` |

Redis publish errors are fire-and-forget: log a warning and do not fail the request.

### 6. Error Handling

Route handlers return `RouteError` (the existing API error type). Map `QueryRouterError` variants as follows:

| `QueryRouterError` variant | HTTP status | Notes |
|---|---|---|
| `TypeDBUnavailable` | 503 Service Unavailable | Include `Retry-After: 30` header |
| `TypeDB(_)` | 502 Bad Gateway | TypeDB returned an error |
| `InferenceTimeout { .. }` | 503 Service Unavailable | Should not occur on writes, but handle defensively |
| `Cache(_)` | Log warning, continue | Cache failures do not fail writes |
| Validation error (bad input) | 400 Bad Request | Checked before calling `query_router` |

Extend the existing `From<QueryRouterError> for RouteError` impl (or add it if not present) to handle the 502/503 mappings. The `RouteError` type lives in `crates/api/src/routes/api/mod.rs`.

**Not found case:** If a `match` clause in a TypeQL write returns zero results (e.g., the theory or question being linked does not exist for this user), TypeDB does not execute the insert and returns an empty result. The handler must detect this and return 404 with a descriptive message. Detect by checking if the write transaction affected zero rows/concepts.

### 7. Input Validation

Validate before calling `query_router`:

- `question_text`, `theory_text`, `step_text`, `annotation_text` — non-empty, max 10,000 characters
- `theory-status` — must be one of `"active"`, `"abandoned"`, `"confirmed"`
- `qualification` — must be one of `"supports"`, `"weakens"`, `"inconclusive"`
- `relationship_type` — must be one of `"mutually_exclusive"`, `"overlaps"`, `"subsumes"`
- `anchor_type` — must be one of `"working-theory"`, `"research-question"`
- `target_type` — must be one of `"working-theory"`, `"research-question"`, `"reasoning-step"`, `"evidence-entity"`, `"claim"`, `"source-document"`
- All UUID path parameters — must be valid non-empty strings (UUIDs are not re-validated server-side since TypeDB enforces `@key` uniqueness)
- `step_order` — must be >= 1
- `produced_theory_ids`, `produced_question_ids`, `produced_step_ids` — at least one non-empty across all three arrays

Return `400 Bad Request` with a descriptive message for any validation failure.

## Type Definitions

```rust
// Request bodies

#[derive(Debug, Deserialize)]
pub struct CreateQuestionBody {
    pub question_text: String,
    pub parent_question_id: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct DecomposeQuestionBody {
    pub question_text: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateTheoryBody {
    pub theory_text: String,
    pub status: Option<TheoryStatus>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateTheoryBody {
    pub theory_text: Option<String>,
    pub status: Option<TheoryStatus>,
}

#[derive(Debug, Deserialize, Serialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TheoryStatus {
    Active,
    Abandoned,
    Confirmed,
}

impl TheoryStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Abandoned => "abandoned",
            Self::Confirmed => "confirmed",
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct LinkEvidenceBody {
    pub evidence_id: String,
    pub qualification: EvidenceQualification,
}

#[derive(Debug, Deserialize, Serialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceQualification {
    Supports,
    Weakens,
    Inconclusive,
}

impl EvidenceQualification {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Supports => "supports",
            Self::Weakens => "weakens",
            Self::Inconclusive => "inconclusive",
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct CreateTheoryRelationshipBody {
    pub related_theory_id: String,
    pub relationship_type: TheoryRelationshipType,
}

#[derive(Debug, Deserialize, Serialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TheoryRelationshipType {
    MutuallyExclusive,
    Overlaps,
    Subsumes,
}

impl TheoryRelationshipType {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::MutuallyExclusive => "mutually_exclusive",
            Self::Overlaps => "overlaps",
            Self::Subsumes => "subsumes",
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct CreateReasoningStepBody {
    pub step_text: String,
    pub step_order: u32,
    pub anchor_id: String,
    pub anchor_type: StepAnchorType,
}

#[derive(Debug, Deserialize, Serialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum StepAnchorType {
    WorkingTheory,
    ResearchQuestion,
}

#[derive(Debug, Deserialize)]
pub struct ChainStepBody {
    pub next_step_id: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateAnnotationBody {
    pub target_id: String,
    pub target_type: AnnotationTargetType,
    pub annotation_text: String,
}

#[derive(Debug, Deserialize, Serialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum AnnotationTargetType {
    WorkingTheory,
    ResearchQuestion,
    ReasoningStep,
    EvidenceEntity,
    Claim,
    SourceDocument,
}

#[derive(Debug, Deserialize)]
pub struct CreateWorkspaceAnchorBody {
    pub anchor_question_text: String,
}

#[derive(Debug, Deserialize)]
pub struct RecordLlmInteractionBody {
    pub interaction_id: String,
    pub produced_theory_ids: Vec<String>,
    pub produced_question_ids: Vec<String>,
    pub produced_step_ids: Vec<String>,
}

// Response types

#[derive(Debug, Serialize)]
pub struct ResearchQuestion {
    pub question_id: String,
    pub workspace_id: String,
    pub question_text: String,
    pub parent_question_id: Option<String>,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Serialize)]
pub struct WorkingTheory {
    pub theory_id: String,
    pub workspace_id: String,
    pub theory_text: String,
    pub status: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Serialize)]
pub struct TheoryEvidenceLink {
    pub theory_id: String,
    pub evidence_id: String,
    pub qualification: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Serialize)]
pub struct TheoryQuestionLink {
    pub theory_id: String,
    pub question_id: String,
}

#[derive(Debug, Serialize)]
pub struct TheoryRelationship {
    pub theory_id: String,
    pub related_theory_id: String,
    pub relationship_type: String,
}

#[derive(Debug, Serialize)]
pub struct ReasoningStep {
    pub step_id: String,
    pub workspace_id: String,
    pub step_text: String,
    pub step_order: u32,
    pub anchor_id: String,
    pub anchor_type: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Serialize)]
pub struct StepChainLink {
    pub prior_step_id: String,
    pub next_step_id: String,
}

#[derive(Debug, Serialize)]
pub struct UserAnnotation {
    pub annotation_id: String,
    pub workspace_id: String,
    pub target_id: String,
    pub target_type: String,
    pub annotation_text: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Serialize)]
pub struct WorkspaceAnchor {
    pub workspace_id: String,
    pub anchor_question_id: String,
}

#[derive(Debug, Serialize)]
pub struct LlmInteractionRecord {
    pub interaction_id: String,
}
```

## Example Usage

```rust
// Route registration in research_graph.rs
pub fn router() -> Router<AppState> {
    Router::new()
        // Questions
        .route(
            "/research/{workspace_id}/questions",
            post(create_question),
        )
        .route(
            "/research/{workspace_id}/questions/{question_id}/decompose",
            post(decompose_question),
        )
        // Theories
        .route(
            "/research/{workspace_id}/theories",
            post(create_theory),
        )
        .route(
            "/research/{workspace_id}/theories/{theory_id}",
            patch(update_theory).delete(delete_theory),
        )
        // Evidence links
        .route(
            "/research/{workspace_id}/theories/{theory_id}/evidence",
            post(link_evidence),
        )
        .route(
            "/research/{workspace_id}/theories/{theory_id}/evidence/{evidence_id}",
            delete(unlink_evidence),
        )
        // Theory-question links
        .route(
            "/research/{workspace_id}/theories/{theory_id}/questions/{question_id}",
            post(link_theory_to_question),
        )
        // Theory-theory relationships
        .route(
            "/research/{workspace_id}/theories/{theory_id}/relationships",
            post(create_theory_relationship),
        )
        // Reasoning steps
        .route(
            "/research/{workspace_id}/reasoning",
            post(create_reasoning_step),
        )
        .route(
            "/research/{workspace_id}/reasoning/{step_id}/chain",
            post(chain_reasoning_step),
        )
        // Annotations
        .route(
            "/research/{workspace_id}/annotations",
            post(create_annotation),
        )
        // Workspace anchor
        .route(
            "/research/{workspace_id}/workspace-anchor",
            post(create_workspace_anchor),
        )
        // LLM provenance
        .route(
            "/research/{workspace_id}/llm-interactions",
            post(record_llm_interaction),
        )
}

// Handler pattern (create_theory shown as example)
async fn create_theory(
    State(state): State<AppState>,
    Extension(auth_user): Extension<AuthUser>,
    Path(workspace_id): Path<String>,
    Json(body): Json<CreateTheoryBody>,
) -> Result<(StatusCode, Json<WorkingTheory>), RouteError> {
    // Validate input
    if body.theory_text.is_empty() || body.theory_text.len() > 10_000 {
        return Err(RouteError(StatusCode::BAD_REQUEST, "theory_text must be 1-10000 chars".into()));
    }

    let user_id = auth_user.id.to_string();
    let theory_id = uuid::Uuid::new_v4().to_string();
    let status = body.status.unwrap_or(TheoryStatus::Active);

    // Execute TypeDB write via QueryRouter
    let result = state.query_router
        .research_graph_write(
            &user_id,
            &workspace_id,
            ResearchGraphOp::CreateTheory {
                theory_id: theory_id.clone(),
                theory_text: body.theory_text.clone(),
                status: status.as_str().to_string(),
            },
        )
        .await
        .map_err(|e| match e {
            QueryRouterError::TypeDBUnavailable => {
                RouteError(StatusCode::SERVICE_UNAVAILABLE, "TypeDB unavailable".into())
            }
            QueryRouterError::TypeDB(msg) => {
                RouteError(StatusCode::BAD_GATEWAY, msg)
            }
            _ => RouteError(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
        })?;

    Ok((StatusCode::CREATED, Json(WorkingTheory {
        theory_id,
        workspace_id,
        theory_text: body.theory_text,
        status: status.as_str().to_string(),
        created_at: chrono::Utc::now(),
    })))
}
```

Note: The `Extension(auth_user)` extractor works because `require_jwt` middleware inserts `AuthUser` into request extensions. This is already the pattern used in the codebase — see `crates/api/src/auth.rs` line 193.

## Acceptance Criteria

- [ ] `cargo check -p veracity-api` passes with `research_graph` module added
- [ ] All 14 endpoints are registered in `research_graph::router()`
- [ ] `mod research_graph;` declared in `crates/api/src/routes/api/mod.rs` and `research_graph::router()` merged
- [ ] Every handler extracts `AuthUser` from request extensions (not by re-decoding JWT)
- [ ] Every TypeQL insert goes through `QueryBuilder::for_user(user_id)` — no raw TypeQL strings constructed outside the query builder
- [ ] Every TypeQL insert includes `has user-id` on both entities and relations where the schema defines `user-id` ownership
- [ ] Schema attributes used match `veracity-schema.tql`: `asked-at` (not `question-status`), `step-order` (not `chain-position`), `created-at` (not `linked-at`), `user-annotation` (not `annotation`), `annotation-on` (not `annotation-target`)
- [ ] TypeDB unavailability returns HTTP 503 (not 500) with `Retry-After: 30`
- [ ] TypeDB query error returns HTTP 502 (not 500)
- [ ] Cache invalidation keys match the table in Section 4
- [ ] Redis pub/sub publish fires after cache invalidation, errors are fire-and-forget
- [ ] Input validation returns 400 before any TypeDB call for invalid enum values, empty text, or oversized text
- [ ] Not-found condition (match returns zero results) returns 404 with descriptive message
- [ ] `cargo test -p veracity-api` passes (or new tests added for the route module)
- [ ] All public items have doc comments

## Dependencies

- **Blocks this depends on:** Block 1 (`veracity-typedb` — `QueryBuilder`, `TypeDbPool`) and Block 4 (`QueryRouter` — `research_graph_write()`, `TypeDBConnectionPools`, `QueryRouterError`)
- **Block 4 must expose on `AppState`:** `query_router: Arc<QueryRouter>` and the `ResearchGraphOp` enum (or equivalent operation type)
- **Crates already in workspace:** `axum`, `serde`, `serde_json`, `uuid`, `chrono`, `tracing`, `thiserror`
- **No new crate dependencies** — all dependencies come from Block 1 and Block 4
