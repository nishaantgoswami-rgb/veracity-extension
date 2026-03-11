//! Connection pool for TypeDB.
//!
//! Provides a managed wrapper around the TypeDB driver that handles connection
//! pooling and transaction management.

use typedb_driver::{Credentials, DriverOptions, TransactionType, TypeDBDriver};

use crate::config::TypeDbConfig;
use crate::error::{Result, TypeDbError};
use crate::health::HealthStatus;
use crate::transaction::TypeDbTransaction;

/// A connection pool for TypeDB.
///
/// TypeDB 3.x driver manages its own connection to the server. Our "pool" is a managed
/// wrapper that holds a `typedb_driver::TypeDBDriver` driver instance and provides
/// methods for creating read, write, and schema transactions.
pub struct TypeDbPool {
    driver: TypeDBDriver,
    database: String,
}

impl TypeDbPool {
    /// Connect to a TypeDB database using the provided configuration.
    ///
    /// If the database doesn't exist, it will be created.
    pub async fn connect(config: &TypeDbConfig) -> Result<Self> {
        let address = config.address();
        let credentials = Credentials::new(&config.username, &config.password);
        let driver_options =
            DriverOptions::new(false, None).map_err(|e| TypeDbError::Connection(e.to_string()))?;

        let driver = TypeDBDriver::new(&address, credentials, driver_options)
            .await
            .map_err(|e| TypeDbError::Connection(e.to_string()))?;

        let databases = driver.databases();
        if !databases
            .contains(&config.database)
            .await
            .map_err(|e| TypeDbError::Connection(e.to_string()))?
        {
            databases
                .create(&config.database)
                .await
                .map_err(|e| TypeDbError::Connection(e.to_string()))?;
        }

        Ok(Self {
            driver,
            database: config.database.clone(),
        })
    }

    /// Start a read transaction.
    pub async fn read_transaction(&self) -> Result<TypeDbTransaction> {
        let tx = self
            .driver
            .transaction(&self.database, TransactionType::Read)
            .await
            .map_err(|e| TypeDbError::Transaction(e.to_string()))?;
        Ok(TypeDbTransaction::new_read(tx))
    }

    /// Start a write transaction.
    pub async fn write_transaction(&self) -> Result<TypeDbTransaction> {
        let tx = self
            .driver
            .transaction(&self.database, TransactionType::Write)
            .await
            .map_err(|e| TypeDbError::Transaction(e.to_string()))?;
        Ok(TypeDbTransaction::new_write(tx))
    }

    /// Start a schema transaction for defining or modifying the database schema.
    pub async fn schema_transaction(&self) -> Result<TypeDbTransaction> {
        let tx = self
            .driver
            .transaction(&self.database, TransactionType::Schema)
            .await
            .map_err(|e| TypeDbError::Schema(e.to_string()))?;
        Ok(TypeDbTransaction::new_schema(tx))
    }

    /// Check if TypeDB is reachable and database exists.
    pub async fn health_check(&self) -> Result<HealthStatus> {
        let start = std::time::Instant::now();

        let driver = &self.driver;
        let databases = driver.databases();

        let database_exists = databases
            .contains(&self.database)
            .await
            .map_err(|e| TypeDbError::HealthCheck(e.to_string()))?;

        let schema_loaded = if database_exists {
            let db = databases
                .get(&self.database)
                .await
                .map_err(|e| TypeDbError::HealthCheck(e.to_string()))?;
            let schema = db.schema().await;
            match schema {
                Ok(schema_text) => !schema_text.is_empty(),
                Err(_) => false,
            }
        } else {
            false
        };

        let latency_ms = start.elapsed().as_millis() as u64;

        Ok(HealthStatus {
            connected: true,
            database_exists,
            schema_loaded,
            latency_ms,
        })
    }

    /// Get the name of the database this pool is connected to.
    pub fn database_name(&self) -> &str {
        &self.database
    }
}
