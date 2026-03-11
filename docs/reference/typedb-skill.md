# TypeDB Skill File for AI Agents

## Overview
TypeDB is a next-generation database with a modern programming paradigm featuring a strongly-typed conceptual data model and declarative query language. Latest stable version: **3.7.2** (as of February 2026).

**Repository**: https://github.com/typedb/typedb  
**Documentation**: https://typedb.com/docs  
**License**: Mozilla Public License 2.0 (MPL 2.0)

## Core Architecture Principles

### Conceptual Data Model
TypeDB implements the **Polymorphic Entity-Relation-Attribute (PERA)** model:
- **Entities**: Independent objects (e.g., user, company, product)
- **Relations**: Connections that depend on role interfaces (e.g., employment, ownership)
- **Attributes**: Properties with values that can be owned (e.g., name, email, age)

### Key Differentiators
- **Type System**: Full inheritance, interfaces, and polymorphism
- **Inference Engine**: Built-in deductive reasoning with rules
- **Declarative**: Query patterns without execution strategy concerns
- **Strongly-Typed**: Compile-time type checking for safety
- **Fully Variablizable**: Everything including types can be variables

### Data Storage
- Built in Rust for performance
- Uses RocksDB as storage engine
- Distributed architecture support
- ACID transactions

## TypeQL Syntax & Structure

### Query Types

TypeDB has two main query categories:

**1. Schema Queries** (Single-stage, no output except confirmation)
- `define` - Define new types, relations, attributes, rules, functions
- `undefine` - Remove schema definitions
- `redefine` - Modify existing definitions

**2. Data Pipelines** (Multi-stage, with data output)
- `match` - Pattern matching to retrieve data
- `insert` - Insert new data instances
- `delete` - Remove data instances (TypeDB 3.x: use `$var;` or `$var of $entity;`)
- `update` - Modify existing single-valued attributes in-place
- `fetch` - Retrieve data with specific structure
- `get` - **Only valid before aggregations** (e.g., `get $x; count;`). NOT a standalone stage.
- `limit` - Limit number of results (e.g., `match ...; limit 1;`)

## Schema Definition

### 1. Defining Attributes

```typeql
define

# Simple attributes
attribute name, value string;
attribute age, value long;
attribute email, value string;
attribute salary, value double;
attribute is-active, value boolean;
attribute birth-date, value datetime;

# Attribute hierarchies (inheritance)
attribute id, value string;
attribute email, sub id;         # email IS AN id
attribute employee-id, sub id;   # employee-id IS AN id
```

### 2. Defining Entities

```typeql
define

# Basic entity
entity person,
    owns name,
    owns email @unique,
    owns age;

# Entity with inheritance
entity user, sub person,
    owns username @key,
    plays membership:member;

entity employee, sub person,
    owns employee-id @key,
    owns salary,
    plays employment:employee;

# Abstract entity (cannot be instantiated directly)
abstract entity content,
    owns id;

entity article, sub content,
    owns title,
    owns body;
```

### 3. Defining Relations

Relations are first-class citizens in TypeDB, not just edges.

```typeql
define

# Basic relation with roles
relation friendship,
    relates friend,
    owns since;  # Relations can own attributes too

# Relation with multiple roles
relation employment,
    relates employer,
    relates employee,
    owns start-date,
    owns position;

# Relation connecting to other relations
relation marriage,
    relates spouse,
    owns marriage-date;

relation location,
    relates located,  # Can be marriage relation
    relates place;

# N-ary relations (hypergraph)
relation transaction,
    relates buyer,
    relates seller,
    relates product,
    relates payment-method,
    owns amount,
    owns timestamp;
```

### 4. Role Interfaces

```typeql
define

# Entities declare what roles they play
entity person,
    plays friendship:friend,
    plays employment:employee,
    plays marriage:spouse;

entity company,
    plays employment:employer;

entity city,
    plays location:place;

# Relations can play roles in other relations
relation marriage,
    plays location:located;
```

### 5. Ownership & Constraints

```typeql
define

entity user,
    owns username @key,        # Unique + mandatory identifier
    owns email @unique,        # Must be unique across all users
    owns phone,                # Optional attribute
    owns nickname;

# Cardinality constraints
entity person,
    owns name @card(1..1),     # Exactly one (mandatory)
    owns phone @card(0..3),    # 0 to 3 phones
    owns hobby @card(1..);     # At least one hobby

# Regex constraints
attribute username, value string,
    @regex("^[a-zA-Z0-9_]{3,16}$");

# Range constraints  
attribute age, value long,
    @range(0, 150);
```

### 6. Type Hierarchies (Inheritance)

```typeql
define

# Attribute hierarchy
attribute identifier, value string;
attribute email, sub identifier;
attribute username, sub identifier;

# Entity hierarchy
entity person,
    owns name,
    owns birth-date;

entity employee, sub person,
    owns employee-id,
    owns salary;

entity manager, sub employee,
    owns department;

# Relation hierarchy
relation partnership,
    relates partner;

relation business-partnership, sub partnership,
    relates business as partner,  # Role override
    owns contract-date;
```

## Data Operations

### 1. Inserting Data

```typeql
# Insert entity with attributes
insert
$p isa person,
    has name "Alice Smith",
    has email "alice@example.com",
    has age 30;

# Insert multiple instances
insert
$p1 isa person, has name "Bob", has age 25;
$p2 isa person, has name "Carol", has age 28;

# Insert relation linking entities
match
$alice isa person, has name "Alice Smith";
$bob isa person, has name "Bob";
insert
$f (friend: $alice, friend: $bob) isa friendship,
    has since 2020;

# Insert with complex structure
match
$company isa company, has name "TechCorp";
$person isa person, has email "alice@example.com";
insert
$emp (employer: $company, employee: $person) isa employment,
    has start-date 2024-01-15,
    has position "Software Engineer";
```

### 2. Querying Data (Match)

#### Basic Pattern Matching

```typeql
# Match all persons
match
$p isa person;

# Match with attribute filter
match
$p isa person,
    has name $n,
    has age $a;
$a > 25;

# Match specific type (not subtypes)
match
$p isa! employee;  # Only employees, not managers

# Match with attribute value
match
$p isa person, has email "alice@example.com";

# Multiple conditions
match
$p isa person,
    has name $n,
    has age $a;
$a >= 18;
$a <= 65;
```

#### Relation Pattern Matching

```typeql
# Match relation with roles
match
$f (friend: $p1, friend: $p2) isa friendship;

# Match employment relationship
match
$emp (employer: $company, employee: $person) isa employment;
$company has name "TechCorp";

# Asymmetric roles
match
$m (spouse: $p1, spouse: $p2) isa marriage;
$l (located: $m, place: $city) isa location;
$city has name "Paris";
```

#### Polymorphic Queries (Leverage Inheritance)

```typeql
# Match all persons (including employees, managers)
match
$p isa person, has name $n;

# Match only specific type
match
$e isa! employee, has name $n;  # Excludes managers

# Match types and their subtypes explicitly
match
$person-type sub person;
$p isa $person-type, has name $n;
```

#### Graph Traversal Patterns

```typeql
# Find friends of a person
match
$alice isa person, has name "Alice";
$f (friend: $alice, friend: $friend) isa friendship;

# Multi-hop: friends of friends
match
$alice isa person, has name "Alice";
$f1 (friend: $alice, friend: $friend1) isa friendship;
$f2 (friend: $friend1, friend: $friend2) isa friendship;

# Complex pattern: company colleagues
match
$person isa person, has name "Alice";
$emp1 (employer: $company, employee: $person) isa employment;
$emp2 (employer: $company, employee: $colleague) isa employment;
not { $person is $colleague; };  # Exclude self
```

### 3. Updating Data

```typeql
# OPTION A: Update stage for single-valued attributes (TypeDB 3.x preferred)
match
$p isa person, has email "alice@example.com";
update
$p has age 31, has name "Alice Johnson";

# OPTION B: Match-delete-insert for attribute replacement
# TypeDB 3.x: delete uses `$old_var of $entity` NOT `$entity has $old_var`
match
$p isa person, has email "alice@example.com";
$p has name $old_name;
delete
$old_name of $p;
insert
$p has name "Alice Johnson";

# IMPORTANT: Multi-valued attributes (@card(0..)) CANNOT use `update` stage
# They will fail with INF5 error. Must use delete+insert pattern above.
```

### 4. Deleting Data

**CRITICAL TypeDB 3.x syntax rules:**
- Delete entity: `delete $var;` NOT `delete $var isa type;`
- Delete attribute: `delete $attr_var of $entity;` or `delete $attr_var;` NOT `delete $entity has $attr_var;`
- Delete relation: `delete $rel_var;` NOT `delete $rel_var isa rel-type;`
- Match relation for delete: use `$b isa rel-type, links(role: $entity);` NOT `$b (role: $a, role: $b) isa rel;`

```typeql
# Delete entity - TypeDB 3.x: just `$p;` not `$p isa person;`
match
$p isa person, has email "alice@example.com";
delete
$p;

# Delete attribute - TypeDB 3.x: `$old of $p` not `$p has $old`
match
$p isa person, has name "Alice";
$p has phone $phone;
delete
$phone of $p;

# Delete relation - TypeDB 3.x: `$f;` not `$f isa friendship;`
# Use `links` for matching relations in delete context
match
$alice isa person, has name "Alice";
$f isa friendship, links (friend: $alice);
delete
$f;

# Combined delete: multiple vars in one delete clause
match
$p isa person, has email "old@example.com";
$p has name $old_name;
$b isa membership, links (member: $p);
delete
$old_name of $p;
$b;
```

### TypeDB 3.x Error Reference

| Error | Meaning | Fix |
|-------|---------|-----|
| `expected OF` | Delete uses `$entity has $var` | Change to `$var of $entity` |
| `REP1: variable cannot be declared as both Thing and ThingType` | Delete uses `$var isa type;` | Change to just `$var;` |
| `INF5: schema cardinality should not exceed 1` | Using `update` on `@card(0..)` attr | Must use delete+insert instead |
| `expected type_constraint_base or relation` | Using `get $var;` or `select $var;` | Remove - use `match ... limit N;` |
| `INF11: Type-inference unable to find compatible types` | Entity doesn't play the role being used | Check schema role declarations |
| `WCP4: Could not determine the type of the insert variable` | Named variable on relation insert in match+insert pipeline | Remove the variable: `(role: $a) isa rel;` not `$b (role: $a) isa rel;` |

### 5. Aggregation & Fetch

```typeql
# Count instances (`get` is only valid before aggregations like count)
match
$p isa person;
get $p;
count;

# Group and aggregate
match
$p isa person, has age $age;
get $age;
group $age;
count;

# Existence check (DON'T use `get` or `select` standalone - use `limit`)
match
$p isa person, has email "alice@example.com";
limit 1;

# Fetch specific structure
match
$p isa person, has name $n;
fetch
$p: name, age;

# Nested fetch
match
$emp (employer: $c, employee: $p) isa employment;
fetch
$p: name, age,
    employer: {
        $c: name
    };
```

## Inference & Rules

TypeDB's killer feature: automated deductive reasoning.

### 1. Defining Rules

```typeql
define

# Transitive sibling rule
rule sibling-transitivity:
when {
    (parent: $p, child: $c1) isa parentship;
    (parent: $p, child: $c2) isa parentship;
    not { $c1 is $c2; };
} then {
    (sibling: $c1, sibling: $c2) isa siblingship;
};

# Cousin inference
rule cousin-inference:
when {
    (parent: $p1, child: $person) isa parentship;
    (sibling: $p1, sibling: $p2) isa siblingship;
    (parent: $p2, child: $cousin) isa parentship;
} then {
    (cousin: $person, cousin: $cousin) isa cousinship;
};
```

### 2. Chaining Rules

Rules can trigger other rules, creating inference chains.

```typeql
define

# Base rule: direct reports
rule direct-report:
when {
    (employer: $company, employee: $manager) isa employment,
        has position "Manager";
    (employer: $company, employee: $employee) isa employment;
    (manager: $manager, report: $employee) isa manages;
} then {
    (superior: $manager, subordinate: $employee) isa hierarchy;
};

# Chained rule: indirect reports (uses previous rule output)
rule indirect-report:
when {
    (superior: $s1, subordinate: $s2) isa hierarchy;
    (superior: $s2, subordinate: $s3) isa hierarchy;
} then {
    (superior: $s1, subordinate: $s3) isa indirect-hierarchy;
};
```

### 3. Attribute Inference

```typeql
define

# Infer risk level based on age
rule high-risk-driver:
when {
    $person isa person, has age $age;
    { $age < 25; } or { $age > 70; };
} then {
    $person has risk-level "high";
};

# Infer status from aggregation
rule premium-user:
when {
    $user isa user;
    $orders (buyer: $user) isa order;
    $total = sum($orders.amount);
    $total > 10000;
} then {
    $user has status "premium";
};
```

### 4. Using Inferred Data

```typeql
# Query includes both base and inferred data
match
$p isa person, has name $name;
(sibling: $p, sibling: $sibling) isa siblingship;
$sibling has name $sibling-name;

# TypeDB automatically:
# 1. Finds explicitly inserted siblingships
# 2. Applies sibling-transitivity rule
# 3. Returns combined results
```

## Functions (TypeDB 3.0+)

Functions are reusable query abstractions.

### 1. Defining Functions

```typeql
define

# Scalar function (single value return)
fun full-name($person: person) -> string:
match
$person has first-name $first, has last-name $last;
let $full = $first + " " + $last;
return first $full;

# Tuple function (multiple values)
fun person-details($person: person) -> string, long:
match
$person has name $n, has age $a;
return first $n, $a;

# Stream function (multiple rows)
fun friends($person: person) -> { person }:
match
(friend: $person, friend: $f) isa friendship;
return { $f };

# Aggregate function
fun friend-count($person: person) -> long:
match
(friend: $person, friend: $f) isa friendship;
return count($f);
```

### 2. Using Functions

```typeql
# Call scalar function
match
$p isa person;
let $name = full-name($p);

# Call tuple function
match
$p isa person;
let $name, $age = person-details($p);

# Call stream function
match
$p isa person, has name "Alice";
let $f in friends($p);
$f has name $friend-name;

# Compose functions
match
$p isa person;
let $f in friends($p);
let $count = friend-count($f);
```

### 3. Temporary Query-Level Functions

```typeql
# Define function only for this query
with fun recent-posts($user: user) -> { post }:
    match
    $post isa post, has author $user, has created $date;
    $date > 2024-01-01;
    return { $post };

match
$user isa user, has username "alice";
let $post in recent-posts($user);
fetch $post: title, content;
```

### 4. Recursive Functions

```typeql
define

# Find all ancestors (recursive)
fun ancestors($person: person) -> { person }:
match
(parent: $parent, child: $person) isa parentship;
{ return { $parent }; } or
{ let $ancestor in ancestors($parent); return { $ancestor }; };
```

## Best Practices

### 1. Schema Design

**Start with Conceptual Model**
- Identify real-world entities (person, company, product)
- Identify relationships between entities (employment, ownership)
- Identify properties (name, age, price)

**Leverage Type Hierarchy**
```typeql
# Good: Use inheritance
entity content,
    owns id,
    owns created-date;

entity article, sub content,
    owns title,
    owns body;

entity video, sub content,
    owns duration,
    owns url;

# Now polymorphic queries work:
match $c isa content;  # Returns articles AND videos
```

**Use Relations, Not Attributes**
```typeql
# Bad: Storing relationships as attributes
entity person, owns manager-name;

# Good: Using proper relations
relation management,
    relates manager,
    relates report;

entity person,
    plays management:manager,
    plays management:report;
```

### 2. Query Optimization

**Be Specific with Types**
```typeql
# Less efficient (searches all subtypes)
match $p isa person;

# More efficient (exact type)
match $p isa! employee;
```

**Use Constraints Early**
```typeql
# Better: Filter early
match
$p isa person, has email "specific@example.com";
(friend: $p, friend: $f) isa friendship;

# Worse: Filter late
match
(friend: $p, friend: $f) isa friendship;
$p has email "specific@example.com";
```

**Limit Variables in Patterns**
```typeql
# Avoid: Too many variables
match
$p1 isa person, has name $n1, has age $a1;
$p2 isa person, has name $n2, has age $a2;
$f (friend: $p1, friend: $p2) isa friendship;

# Better: Only necessary variables
match
$p1 isa person, has email "alice@example.com";
$p2 isa person;
$f (friend: $p1, friend: $p2) isa friendship;
```

### 3. Inference Best Practices

**Keep Rules Simple**
- One logical inference per rule
- Avoid complex computations in rule bodies
- Use rule chaining instead of complex single rules

**Use Inference Judiciously**
```typeql
# Good use: Logical deduction
rule sibling-from-parents:
when {
    (parent: $p, child: $c1) isa parentship;
    (parent: $p, child: $c2) isa parentship;
} then {
    (sibling: $c1, sibling: $c2) isa siblingship;
};

# Overuse: Heavy computation (better in application)
rule complex-risk-score:
when {
    # Many complex conditions...
} then {
    # Complex calculation...
};
```

**Test Rules Incrementally**
- Define schema
- Insert sample data
- Add one rule at a time
- Verify inference results

### 4. Transaction Patterns

```typeql
# Read transaction (multiple queries)
// TypeDB drivers handle transactions

# Write transaction
match $company isa company, has name "TechCorp";
insert
$dept isa department, has name "Engineering";
$rel (company: $company, department: $dept) isa has-department;
```

### 5. Data Modeling Patterns

**1. Hierarchical Organizations**
```typeql
define
entity organization;
entity department, plays hierarchy:parent, plays hierarchy:child;
relation hierarchy, relates parent, relates child;
```

**2. Versioned Data**
```typeql
define
entity document, owns current-version;
entity document-version,
    plays versioning:version,
    owns content,
    owns version-number;
relation versioning,
    relates document,
    relates version;
```

**3. Temporal Relationships**
```typeql
define
relation employment,
    relates employer,
    relates employee,
    owns start-date,
    owns end-date;

# Query current employees
match
$emp (employer: $c, employee: $p) isa employment,
    has start-date $start,
    has end-date $end;
$start <= 2024-02-07;
{ not { $emp has end-date $end; }; } or { $end > 2024-02-07; };
```

## Common Patterns

### 1. User Management System

```typeql
define

# Attributes
attribute username, value string;
attribute email, value string;
attribute password-hash, value string;

# Entities
entity user,
    owns username @key,
    owns email @unique,
    owns password-hash,
    plays membership:member,
    plays authentication:authenticated-user;

entity role,
    owns name @key,
    plays permission-assignment:role;

entity permission,
    owns name @key,
    plays permission-assignment:permission;

# Relations
relation membership,
    relates member,
    relates organization;

relation permission-assignment,
    relates role,
    relates permission;

relation role-assignment,
    relates user,
    relates role;

# Insert user
insert
$u isa user,
    has username "alice",
    has email "alice@example.com",
    has password-hash "hashed_password";
```

### 2. Supply Chain Tracking

```typeql
define

# Parts hierarchy
entity part,
    owns part-id @key,
    owns name,
    plays composition:composed-part,
    plays composition:composing-part;

relation composition,
    relates composed-part,
    relates composing-part,
    owns quantity;

# Transitive composition inference
rule transitive-composition:
when {
    (composed-part: $x, composing-part: $y) isa composition;
    (composed-part: $y, composing-part: $z) isa composition;
} then {
    (composed-part: $x, composing-part: $z) isa inferred-composition;
};

# Query: All parts in a product
match
$product isa part, has name "Laptop";
(composed-part: $product, composing-part: $component) isa composition;
```

### 3. Knowledge Graph

```typeql
define

# Entities
entity concept,
    owns name,
    plays relationship:subject,
    plays relationship:object;

# Relations
relation relationship,
    relates subject,
    relates object,
    owns relationship-type;

# Inference rules
rule synonym-symmetry:
when {
    $r (subject: $c1, object: $c2) isa relationship,
        has relationship-type "synonym";
} then {
    (subject: $c2, object: $c1) isa relationship,
        has relationship-type "synonym";
};
```

## Common Errors & Solutions

### 1. Type Mismatch
```
Error: Type mismatch in pattern
Solution: Ensure entities play correct roles and own correct attributes
```

### 2. Cardinality Violation
```
Error: Cardinality constraint violated
Solution: Check @card constraints and ensure data matches
```

### 3. Key Constraint Violation
```
Error: Duplicate key value
Solution: @key attributes must be unique; check existing data
```

### 4. Circular Inference
```
Error: Cyclic dependency in rules
Solution: Review rule definitions for logical loops
```

## Version-Specific Features (v3.7+)

- **Functions**: Full support for user-defined functions
- **Reduce Returns**: Aggregate functions with built-in reductions
- **Improved Type System**: Enhanced interface definitions
- **Performance**: Optimized query planner
- **TypeDB Cloud**: Multi-cloud DBaaS available

## Summary Checklist for AI Agents

✅ **Use TypeQL syntax** (Declarative, pattern-based)  
✅ **Define schema properly** (entity, relation, attribute with roles)  
✅ **Leverage inheritance** (Type hierarchies for polymorphism)  
✅ **Use relations correctly** (First-class citizens, not edge tables)  
✅ **Apply constraints** (@key, @unique, @card, @regex, @range)  
✅ **Write inference rules** (Enable automated reasoning)  
✅ **Create functions** (Reusable query abstractions)  
✅ **Pattern match efficiently** (Specific types, early filtering)  
✅ **Test incrementally** (Schema → Data → Rules → Functions)  
✅ **Think conceptually** (Model domain, not implementation)

## References
- Official Docs: https://typedb.com/docs
- TypeQL Reference: https://typedb.com/docs/typeql-reference
- GitHub: https://github.com/typedb/typedb
- Learning: https://typedb.com/learn