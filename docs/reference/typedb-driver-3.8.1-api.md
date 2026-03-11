# typedb-driver 3.8.1 Rust API Reference

> **Source of truth** for agents implementing TypeDB client code in Veracity.
> All type names, method signatures, and import paths are extracted directly
> from the `typedb-driver = "3.8.1"` crate source code.

## Cargo dependency

```toml
[dependencies]
typedb-driver = "3.8.1"
```

---

## Top-level re-exports (`use typedb_driver::*`)

```rust
// These are the PUBLIC re-exports from typedb_driver::lib.rs
pub use typedb_driver::{
    TypeDBDriver,           // main driver struct
    Transaction,            // transaction handle
    Credentials,            // auth credentials
    DriverOptions,          // TLS / connection settings
    Database,               // database handle
    DatabaseManager,        // manages databases
    TransactionType,        // enum: Read, Write, Schema
    TransactionOptions,     // timeout settings
    QueryOptions,           // query execution options
    Error,                  // error type
    Result,                 // Result<T> = std::result::Result<T, Error>
    Promise,                // trait: alias for Future (async)
    BoxPromise,             // BoxFuture alias
    BoxStream,              // pinned stream alias
    IID,                    // instance ID
    User,                   // user management
    UserManager,            // user manager
};

// Answer types (query results)
pub use typedb_driver::answer::{
    QueryAnswer,            // enum: Ok | ConceptRowStream | ConceptDocumentStream
    QueryType,              // enum: ReadQuery | WriteQuery | SchemaQuery
    ConceptRow,             // single row of concepts
    ConceptDocument,        // single document of concepts
    JSON,                   // custom JSON type for fetch results
};

// Concept types
pub use typedb_driver::concept::{
    Concept,                // enum: EntityType | RelationType | ... | Value
    Value,                  // enum: Boolean | Integer | Double | String | ...
    ValueType,              // enum: Boolean | Integer | Double | String | ...
    Attribute,
    Entity,
    Relation,
    EntityType,
    RelationType,
    RoleType,
    AttributeType,
    Kind,                   // enum: Entity | Attribute | Relation | Role
};
```

---

## TypeDBDriver

```rust
pub struct TypeDBDriver { /* private fields */ }

impl TypeDBDriver {
    pub const DEFAULT_ADDRESS: &'static str = "localhost:1729";

    // CONSTRUCTOR — the ONLY way to create a driver
    // NOTE: credentials is NOT Option-wrapped, it is required
    // NOTE: driver_options returns Result, not a plain value
    pub async fn new(
        address: impl AsRef<str>,       // e.g. "localhost:1729"
        credentials: Credentials,        // NOT Option<Credentials>
        driver_options: DriverOptions,   // NOT a Default — must construct via ::new()
    ) -> Result<Self>;

    pub fn is_open(&self) -> bool;
    pub fn databases(&self) -> &DatabaseManager;
    pub fn users(&self) -> &UserManager;

    pub async fn transaction(
        &self,
        database_name: impl AsRef<str>,
        transaction_type: TransactionType,
    ) -> Result<Transaction>;

    pub async fn transaction_with_options(
        &self,
        database_name: impl AsRef<str>,
        transaction_type: TransactionType,
        options: TransactionOptions,
    ) -> Result<Transaction>;

    pub fn force_close(&self) -> Result;
}
```

### Usage example

```rust
use typedb_driver::{TypeDBDriver, Credentials, DriverOptions, TransactionType};

let credentials = Credentials::new("admin", "password");
let driver_options = DriverOptions::new(false, None)?;  // returns Result!
let driver = TypeDBDriver::new("localhost:1729", credentials, driver_options).await?;

let tx = driver.transaction("my_database", TransactionType::Read).await?;
```

---

## Credentials

```rust
pub struct Credentials { /* private */ }

impl Credentials {
    pub fn new(username: &str, password: &str) -> Self;
    pub fn username(&self) -> &str;
    pub fn password(&self) -> &str;
}
```

---

## DriverOptions

```rust
pub struct DriverOptions { /* private */ }

impl DriverOptions {
    // IMPORTANT: Returns Result<Self>, NOT Self
    pub fn new(
        is_tls_enabled: bool,
        tls_root_ca: Option<&Path>,  // None for no custom CA
    ) -> crate::Result<Self>;

    pub fn is_tls_enabled(&self) -> bool;
}
```

### Common construction pattern

```rust
// No TLS (local development)
let options = DriverOptions::new(false, None)?;

// With TLS, system CAs
let options = DriverOptions::new(true, None)?;

// With TLS, custom CA
let options = DriverOptions::new(true, Some(Path::new("/path/to/ca.pem")))?;
```

---

## TransactionType

```rust
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum TransactionType {
    Read = 0,
    Write = 1,
    Schema = 2,
}
```

---

## Transaction

```rust
pub struct Transaction { /* private fields */ }

impl Transaction {
    // Query execution — returns impl Promise (which is an alias for Future)
    // In async code, just .await the result
    pub fn query(&self, query: impl AsRef<str>) -> impl Promise<'static, Result<QueryAnswer>>;

    pub fn query_with_options(
        &self,
        query: impl AsRef<str>,
        options: QueryOptions,
    ) -> impl Promise<'static, Result<QueryAnswer>>;

    pub fn type_(&self) -> TransactionType;
    pub fn is_open(&self) -> bool;

    // Commit CONSUMES self (takes ownership)
    pub fn commit(self) -> impl Promise<'static, Result>;

    // Rollback does NOT consume self
    pub fn rollback(&self) -> impl Promise<'_, Result>;

    // Close does NOT consume self
    pub fn close(&self) -> impl Promise<'_, Result<()>>;

    pub fn on_close(
        &self,
        callback: impl FnOnce(Option<Error>) + Send + Sync + 'static,
    ) -> impl Promise<'_, Result<()>>;
}
```

### CRITICAL: Promise trait and .await

The `Promise` trait is just an alias for `Future`. To resolve a Promise, use `.await`:

```rust
// Correct:
let answer: QueryAnswer = tx.query("match $x isa person;").await?;

// Also correct (explicit resolve):
use typedb_driver::resolve;
let answer: QueryAnswer = resolve!(tx.query("match $x isa person;"))?;
```

---

## QueryAnswer

```rust
pub enum QueryAnswer {
    // For queries that don't return data (define, undefine, insert, delete without match)
    Ok(QueryType),

    // For match queries that return rows of concepts
    ConceptRowStream(Arc<ConceptRowHeader>, BoxStream<'static, Result<ConceptRow>>),

    // For fetch queries that return documents
    ConceptDocumentStream(Arc<ConceptDocumentHeader>, BoxStream<'static, Result<ConceptDocument>>),
}

impl QueryAnswer {
    pub fn get_query_type(&self) -> QueryType;

    pub fn is_ok(&self) -> bool;
    pub fn is_row_stream(&self) -> bool;
    pub fn is_document_stream(&self) -> bool;

    // Unwrap into stream (panics if wrong variant)
    pub fn into_rows(self) -> BoxStream<'static, Result<ConceptRow>>;
    pub fn into_documents(self) -> BoxStream<'static, Result<ConceptDocument>>;
}
```

### Usage pattern for match queries

```rust
use futures::StreamExt;  // for .next() on BoxStream

let answer = tx.query("match $x isa person;").await?;
let mut rows = answer.into_rows();
while let Some(row) = rows.next().await {
    let row = row?;
    // row is a ConceptRow
    if let Some(concept) = row.get("x")? {
        println!("{:?}", concept);
    }
}
```

### Usage pattern for schema/insert/delete (no-data responses)

```rust
let answer = tx.query("define entity person;").await?;
assert!(answer.is_ok());
tx.commit().await?;
```

---

## ConceptRow

```rust
pub struct ConceptRow {
    pub row: Vec<Option<Concept>>,
    // ... private fields
}

impl ConceptRow {
    pub fn get_column_names(&self) -> &[String];
    pub fn get_query_type(&self) -> QueryType;

    // Get concept by variable name (without $)
    pub fn get(&self, column_name: &str) -> Result<Option<&Concept>>;

    // Get concept by index
    pub fn get_index(&self, column_index: usize) -> Result<Option<&Concept>>;

    // Iterate all non-empty concepts
    pub fn get_concepts(&self) -> impl Iterator<Item = &Concept>;
}
```

---

## Concept

```rust
#[derive(Clone, PartialEq)]
pub enum Concept {
    EntityType(EntityType),
    RelationType(RelationType),
    RoleType(RoleType),
    AttributeType(AttributeType),
    Entity(Entity),
    Relation(Relation),
    Attribute(Attribute),
    Value(Value),
}

impl Concept {
    // Type checks
    pub fn is_type(&self) -> bool;
    pub fn is_entity_type(&self) -> bool;
    pub fn is_relation_type(&self) -> bool;
    pub fn is_attribute_type(&self) -> bool;
    pub fn is_instance(&self) -> bool;
    pub fn is_entity(&self) -> bool;
    pub fn is_relation(&self) -> bool;
    pub fn is_attribute(&self) -> bool;
    pub fn is_value(&self) -> bool;

    // Value type checks
    pub fn is_boolean(&self) -> bool;
    pub fn is_integer(&self) -> bool;  // NOT is_long()
    pub fn is_double(&self) -> bool;
    pub fn is_string(&self) -> bool;
    pub fn is_decimal(&self) -> bool;
    pub fn is_date(&self) -> bool;
    pub fn is_datetime(&self) -> bool;
    pub fn is_datetime_tz(&self) -> bool;
    pub fn is_duration(&self) -> bool;
    pub fn is_struct(&self) -> bool;

    // Value extraction (returns None if wrong type)
    pub fn try_get_value(&self) -> Option<&Value>;
    pub fn try_get_boolean(&self) -> Option<bool>;
    pub fn try_get_integer(&self) -> Option<i64>;  // NOT try_get_long()
    pub fn try_get_double(&self) -> Option<f64>;
    pub fn try_get_string(&self) -> Option<&str>;
    pub fn try_get_decimal(&self) -> Option<Decimal>;
    pub fn try_get_date(&self) -> Option<NaiveDate>;
    pub fn try_get_datetime(&self) -> Option<NaiveDateTime>;

    // Labels
    pub fn get_label(&self) -> &str;
    pub fn try_get_label(&self) -> Option<&str>;
    pub fn try_get_iid(&self) -> Option<&IID>;
}
```

---

## Value

```rust
#[derive(Clone, PartialEq)]
pub enum Value {
    Boolean(bool),
    Integer(i64),      // NOT Long — TypeDB 3.x renamed long → integer
    Double(f64),
    Decimal(Decimal),  // fixed-point decimal
    String(String),
    Date(NaiveDate),
    Datetime(NaiveDateTime),
    DatetimeTZ(DateTime<TimeZone>),
    Duration(Duration),
    Struct(Struct, String),  // (struct_value, struct_type_name)
}

impl Value {
    pub fn get_type(&self) -> ValueType;
    pub fn get_type_name(&self) -> &str;

    pub fn get_boolean(&self) -> Option<bool>;
    pub fn get_integer(&self) -> Option<i64>;   // NOT get_long()
    pub fn get_double(&self) -> Option<f64>;
    pub fn get_string(&self) -> Option<&str>;
    pub fn get_decimal(&self) -> Option<Decimal>;
    pub fn get_date(&self) -> Option<NaiveDate>;
    pub fn get_datetime(&self) -> Option<NaiveDateTime>;
    pub fn get_duration(&self) -> Option<Duration>;
    pub fn get_struct(&self) -> Option<&Struct>;
}
```

---

## ValueType

```rust
#[derive(Clone, PartialEq, Eq)]
pub enum ValueType {
    Boolean,
    Integer,     // NOT Long
    Double,
    Decimal,
    String,
    Date,
    Datetime,
    DatetimeTZ,
    Duration,
    Struct(String),
}
```

---

## DatabaseManager

```rust
pub struct DatabaseManager { /* private */ }

impl DatabaseManager {
    pub async fn all(&self) -> Result<Vec<Arc<Database>>>;
    pub async fn get(&self, name: impl AsRef<str>) -> Result<Arc<Database>>;
    pub async fn contains(&self, name: impl Into<String>) -> Result<bool>;
    pub async fn create(&self, name: impl Into<String>) -> Result;
}
```

---

## Database

```rust
pub struct Database { /* private */ }

impl Database {
    pub fn name(&self) -> &str;
    pub async fn schema(&self) -> Result<String>;
    pub async fn type_schema(&self) -> Result<String>;
    pub async fn delete(self: Arc<Self>) -> Result;
}
```

**NOTE**: `Database` does NOT have an `exists()` method. To check if a database
exists, use `driver.databases().contains("name").await?`.

---

## TransactionOptions

```rust
#[derive(Clone, Copy, Debug, Default)]
pub struct TransactionOptions {
    pub transaction_timeout: Option<Duration>,
    pub schema_lock_acquire_timeout: Option<Duration>,
}

impl TransactionOptions {
    pub fn new() -> Self;  // returns Default
    pub fn transaction_timeout(self, timeout: Duration) -> Self;
    pub fn schema_lock_acquire_timeout(self, timeout: Duration) -> Self;
}
```

---

## QueryOptions

```rust
pub struct QueryOptions { /* private */ }

impl QueryOptions {
    pub fn new() -> Self;
}
```

---

## QueryType

```rust
#[derive(Clone, Copy, Hash, PartialEq, Eq, Debug)]
pub enum QueryType {
    ReadQuery,
    WriteQuery,
    SchemaQuery,
}
```

---

## ConceptDocument (for fetch queries)

```rust
pub struct ConceptDocument {
    pub root: Option<Node>,
    // ...
}

impl ConceptDocument {
    pub fn into_json(self) -> JSON;
    pub fn get_query_type(&self) -> QueryType;
}
```

---

## Common Mistakes to AVOID

### WRONG type names

| WRONG                | CORRECT              | Notes                                |
| -------------------- | -------------------- | ------------------------------------ |
| `TypeDB`             | `TypeDBDriver`       | The struct is `TypeDBDriver`         |
| `TypeDB::new()`      | `TypeDBDriver::new()`| Constructor is on `TypeDBDriver`     |
| `Value::Long(i64)`   | `Value::Integer(i64)`| 3.x renamed long → integer          |
| `ValueType::Long`    | `ValueType::Integer` | Same rename applies to ValueType     |
| `Answer`             | `QueryAnswer`        | The enum is `QueryAnswer`            |
| `ConceptRowStream`   | `BoxStream<Result<ConceptRow>>` | It's a field inside QueryAnswer |
| `DriverOptions::default()` | `DriverOptions::new(false, None)?` | Returns Result, no Default impl |

### WRONG constructor signatures

```rust
// WRONG: Option-wrapped credentials
TypeDBDriver::new("addr", Some(credentials)).await?;

// CORRECT: credentials is required, not optional
TypeDBDriver::new("addr", credentials, driver_options).await?;

// WRONG: DriverOptions::default() or missing
TypeDBDriver::new("addr", credentials).await?;

// CORRECT: must construct DriverOptions explicitly (returns Result)
let options = DriverOptions::new(false, None)?;
TypeDBDriver::new("addr", credentials, options).await?;
```

### WRONG query result handling

```rust
// WRONG: .execute(), .run(), .get_answer()
let result = tx.execute(query);

// CORRECT: Transaction::query() returns impl Promise → .await
let answer: QueryAnswer = tx.query(typeql_string).await?;

// Then handle the answer variant:
match answer {
    QueryAnswer::Ok(_) => { /* define/insert/delete succeeded */ }
    QueryAnswer::ConceptRowStream(_, stream) => {
        // use stream, or call answer.into_rows()
    }
    QueryAnswer::ConceptDocumentStream(_, stream) => {
        // use stream, or call answer.into_documents()
    }
}
```

### WRONG commit/rollback

```rust
// WRONG: commit does not consume
tx.commit().await?;
tx.query("...").await?;  // tx is moved after commit!

// CORRECT: commit consumes self
tx.commit().await?;
// tx is no longer usable

// CORRECT: rollback does NOT consume self
tx.rollback().await?;
tx.query("...").await?;  // ok, tx still valid
```

### Database existence check

```rust
// WRONG: databases().get() then .exists()
let db = driver.databases().get("mydb").await?;
db.exists();  // no such method!

// CORRECT: use contains()
let exists: bool = driver.databases().contains("mydb").await?;
if !exists {
    driver.databases().create("mydb").await?;
}
```
