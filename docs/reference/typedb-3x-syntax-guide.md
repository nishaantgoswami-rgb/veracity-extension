# TypeDB 3.x Syntax Guide for Yantra

> Reference document for TypeDB 3.x TypeQL syntax used in the Yantra codebase.
> Created: 2026-01-27

## Quick Reference

### Schema Definition (DEFINE)

| Construct | TypeDB 2.x (OLD) | TypeDB 3.x (CORRECT) |
|-----------|------------------|----------------------|
| Entity | `define person sub entity` | `define entity person` |
| Relation | `define employment sub relation` | `define relation employment` |
| Attribute | `define name sub attribute` | `define attribute name` |
| Value type | `value long` | `value integer` |
| Abstract | `abstract` (keyword) | `@abstract` (annotation) |
| Regex | `regex "\\d+"` | `@regex("\\d+")` |
| Cardinality | N/A | `@card(0..1)`, `@card(1..*)` |

### Data Queries

#### INSERT - Entities
```typeql
# TypeDB 3.x - Entities (unchanged from 2.x)
insert $person isa person, has name "John", has age 30;
```

#### INSERT - Relations
```typeql
# TypeDB 2.x (WRONG)
insert $rel (employee: $person, employer: $company) isa employment, has start-date 2024-01-01;

# TypeDB 3.x (CORRECT)
insert employment (employee: $person, employer: $company), has start-date 2024-01-01;
```

#### MATCH - Entities
```typeql
# TypeDB 3.x - Entities (unchanged from 2.x)
match $person isa person, has name "John";
```

#### MATCH - Relations (with variable binding)
```typeql
# TypeDB 2.x (WRONG)
match $rel (employee: $person, employer: $company) isa employment;

# TypeDB 3.x (CORRECT)
match $rel isa employment, links (employee: $person, employer: $company);
```

#### MATCH - Relations (shorthand, no binding)
```typeql
# TypeDB 3.x shorthand when you don't need to bind the relation
match employment (employee: $person, employer: $company);
```

#### DELETE - Instances
```typeql
# TypeDB 2.x (WRONG)
match $person isa person, has name "John";
delete $person isa person;

# TypeDB 3.x (CORRECT)
match $person isa person, has name "John";
delete $person;
```

#### DELETE - Ownerships
```typeql
# TypeDB 3.x
match $person isa person, has name $name; $name == "John";
delete has $name of $person;
```

#### DELETE - Role Players
```typeql
# TypeDB 3.x
match $rel isa employment, links (employee: $person);
delete links ($person) of $rel;
```

### Schema Introspection

TypeDB 3.x removed `sub` from match queries. Use driver API instead:

```typescript
// TypeDB 2.x (WRONG)
const query = 'match $x sub entity; select $x;';

// TypeDB 3.x (CORRECT) - Use driver schema API
const types = await driver.databases.get(dbName).schema().getEntityTypes();
```

---

## Migration Checklist for Yantra

### Files Requiring Updates

#### 1. `src/storage/typedb/typedb-adapter.ts`

| Line | Issue | Fix |
|------|-------|-----|
| ~474 | `$path (roles) isa type` pattern | Change to `$path isa type, links (roles)` |
| ~961 | `$entity sub entity` query | Use driver schema API |

#### 2. `src/storage/typedb/schema/schema-init.ts`

| Line | Issue | Fix |
|------|-------|-----|
| ~150 | `$x sub salesforce-entity` | Use driver schema API or instance match |
| ~250 | `$x sub salesforce-entity` | Use driver schema API or instance match |
| ~265 | `$x sub relation` | Use driver schema API |
| ~294 | `$x sub salesforce-entity` | Use driver schema API or instance match |

#### 3. `src/storage/sync/typeql-transformer.ts`

| Line | Issue | Fix |
|------|-------|-----|
| ~207 | `delete $e isa code-entity;` | Change to `delete $e;` |

#### 4. `src/storage/sync/salesforce-typeql-transformer.ts`

| Line | Issue | Fix |
|------|-------|-----|
| ~338 | `delete $existing isa sf-object;` | Change to `delete $existing;` |
| ~362 | `delete $obj isa sf-object;` | Change to `delete $obj;` |
| ~490 | `delete $field isa sf-field;` | Change to `delete $field;` |
| ~676 | `delete $rule isa sf-validation-rule;` | Change to `delete $rule;` |
| ~797 | `delete $flow isa sf-flow;` | Change to `delete $flow;` |
| ~912 | `delete $trigger isa sf-trigger;` | Change to `delete $trigger;` |
| ~1011 | `delete $rt isa sf-record-type;` | Change to `delete $rt;` |

### Already Correct (No Changes Needed)

- `src/storage/typedb/schema/salesforce-schema.tql` - Uses 3.x syntax
- `src/storage/typedb/schema/tribal-knowledge-schema.tql` - Uses 3.x syntax
- `src/storage/typedb/data/tribal-knowledge-rules.tql` - Uses 3.x syntax
- `src/services/salesforce/schema-sync-service.ts` - DELETE statements fixed
- `src/services/salesforce/context-assembly-service.ts` - MATCH relations fixed
- `src/services/salesforce/scope-matching-service.ts` - MATCH relations fixed

---

## TypeDB 3.x Key Concepts

### Query Pipelines

TypeDB 3.x queries are pipelines of stages. Each stage accepts a stream of answers and outputs a stream:

```typeql
match $person isa person, has name $name;  # Stage 1: Match
sort $name;                                  # Stage 2: Sort
limit 10;                                    # Stage 3: Limit
```

### No More `get` Clause

In TypeDB 3.x, `match` produces visible results directly. No need for `get`:

```typeql
# TypeDB 2.x (WRONG)
match $x isa person; get $x;

# TypeDB 3.x (CORRECT)
match $x isa person;
# Or with select for specific variables:
match $x isa person, has name $n;
select $n;
```

### Value Variables

All variables now use `$` prefix (no more `?` for value variables):

```typeql
# TypeDB 3.x
match $person isa person, has age $age;
$age > 18;
```

### Default Cardinalities

- `plays`: `@card(0..)` (unlimited) by default
- `owns`: `@card(0..1)` (at most one) by default
- `relates`: `@card(0..1)` (at most one) by default

Explicitly define cardinality for multi-valued attributes:

```typeql
define
  entity person,
    owns email @card(0..);  # Multiple emails allowed
```

### Functions Replace Rules

TypeDB 3.x replaced rules with functions:

```typeql
# TypeDB 2.x rules are gone
# Use functions instead:

define
fun transitive_manager($employee: person) -> { person }:
  match
    $manager isa person;
    { manages($manager, $employee); } or
    { manages($m, $employee); transitive_manager($m, $manager); };
  return { $manager };
```

---

## Official Documentation

- [TypeDB 2.x vs 3.x Changes](https://typedb.com/docs/reference/typedb-2-vs-3/diff/)
- [TypeQL Reference](https://typedb.com/docs/typeql-reference/)
- [Insert Stage](https://typedb.com/docs/typeql-reference/pipelines/insert/)
- [Delete Stage](https://typedb.com/docs/typeql-reference/pipelines/delete/)
- [Links Statement](https://typedb.com/docs/typeql-reference/statements/links/)
- [Query Clauses & Pipelining](https://typedb.com/docs/core-concepts/typeql/query-clauses/)
