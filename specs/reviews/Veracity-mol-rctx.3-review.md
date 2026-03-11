## Review: Block 4c — TypeDB Write Operations

### Status: NEEDS_CHANGES

**Branch:** `kg/Veracity-mol-rctx.3`
**Primary file reviewed:** `crates/api/src/query_router/typedb_write.rs`
**Review iteration:** 3 (previous C3–C6, W1–W4 all resolved ✓)

---

### Critical Issues (must fix)

- [ ] **[C1] Embedded `insert` keyword in `insert_query` patterns — invalid TypeQL** (`typedb_write.rs`)

  `QueryBuilder::insert_query(pattern)` wraps the entire pattern in `match $uid == "..."; insert <pattern>` (see `crates/typedb/src/query.rs:159–164`). Six functions embed the word `insert` inside the pattern, producing double `insert` keywords that TypeDB will reject at parse time:

  - `link_theory_to_evidence` line 229–234
  - `link_theory_to_question` line 259–264
  - `create_theory_relationship` line 292–297
  - `add_reasoning_step` line 336–345
  - `create_annotation` line 386–395
  - `record_llm_interaction` line 432–436

  Example (link_theory_to_evidence), actual generated TypeQL:
  ```
  match $uid == "abc";
  insert
  $t isa working-theory, has theory-id "...", has user-id $uid;
  $e isa evidence-entity, has entity-id "...", has user-id $uid;
  insert (theory: $t, evidence: $e) isa theory-evidence-link, ...
  ```
  TypeDB will reject this. The correct TypeQL must split the existing-entity match from the new-relation insert. Since `QueryBuilder` has no combined match+insert builder, construct the full `match ... insert ...` string and pass it via `match_query` (which does not wrap with `insert`), or replicate the two-argument split that `delete_query` uses.

- [ ] **[C2] `update_working_theory` insert step creates duplicate entities instead of updating** (`typedb_write.rs:172–179`, `typedb_write.rs:197–204`)

  After correctly deleting the old attribute value, the insert step passes this pattern to `insert_query`:
  ```
  $t isa working-theory, has theory-id "<id>", has user-id $uid; $t has theory-text "<new>";
  ```
  `insert_query` places the entire pattern in the INSERT clause:
  ```
  match $uid == "abc";
  insert
  $t isa working-theory, has theory-id "<id>", has user-id $uid; $t has theory-text "<new>"
  ```
  In TypeDB 3.x, `$t isa working-theory, has theory-id "<id>"` in the INSERT clause creates a **new entity**, not a reference to an existing one. Since `theory-id` is `@key`, TypeDB raises a uniqueness violation — the update silently fails instead of writing the new attribute value. The correct pattern must match `$t` in the MATCH clause and only put `$t has theory-text "<new>"` in INSERT.

- [ ] **[C3] `create_research_question` parent-link queries insert into the wrong clause** (`typedb_write.rs:82–101`)

  The `link_parent` query (lines 82–90) passes two entity declarations to `insert_query` with no new data to create. Generated TypeQL:
  ```
  match $uid == "abc";
  insert
  $q isa research-question, has question-id "<new_id>", has user-id $uid;
  $parent isa research-question, has question-id "<parent_id>", has user-id $uid
  ```
  Both entities already exist (`question-id @key`), so this hits key constraint violations. The `$q` entity was just inserted by the prior query.

  The `insert_rel` query (lines 92–101) has the same entity-in-INSERT problem PLUS an inline `insert` keyword (C1 above), compounding the failure.

- [ ] **[C4] `record_llm_interaction` loop attempts to create duplicate `llm-interaction` on each iteration** (`typedb_write.rs:431–442`)

  The `llm-interaction` entity is inserted once before the loop (lines 422–429). Inside the loop, each iteration's pattern includes:
  ```
  $i isa llm-interaction, has interaction-id "<id>", has user-id $uid;
  ```
  in the INSERT clause. Since `interaction-id` is `@key`, every iteration after the first hits a key constraint violation. The entity match must live in the MATCH clause; only the relation insert belongs in INSERT.

---

### Warnings (should fix)

- [ ] **[W1] `QueryBuilder::for_user()` panics on invalid user_id** — all write functions (`typedb_write.rs`)

  `QueryBuilder::for_user(user_id)` panics if `user_id` is not a valid UUID (`crates/typedb/src/query.rs:83–85`). A panic in an async context aborts the task uncleanly. Use `QueryBuilder::for_user_result(user_id).map_err(|e| QueryRouterError::TypeDB(e.to_string()))?` at the top of each function.

- [ ] **[W2] `produced_question_ids` silently ignored without a follow-up task** (`typedb_write.rs:415`)

  The parameter is suppressed with `_produced_question_ids`. The doc comment acknowledges the schema gap but no bead was filed. The spec (section 9.8) explicitly requires linking produced questions — this is unfinished work that should be tracked.

---

### Notes (optional improvements)

- `delete_working_theory` uses 4 separate delete queries (adds `theory-relationship` cleanup for both `primary-theory` and `secondary-theory` roles), going beyond the spec's required 3 queries. Correct and thorough. ✓
- `validate_target_type()` allowlist and `get_key_attribute_for_target()` map in `create_annotation` are good security/correctness practice. ✓
- `escape_text()` applied consistently to all user-provided text fields. ✓
- Explicit `tx.rollback()` before every early-return error path. ✓
- Implementation correctly uses schema-level names (`interaction-produced`, `step-anchored-by`, `annotation-on`) where `docs/design/query-router.md` has outdated/inconsistent names. ✓
- Tests cover `escape_text` only. TypeQL snapshot tests (without live TypeDB) would catch the double-`insert` structural bugs mechanically.
