use typedb_driver::{Credentials, DriverOptions, TransactionType, TypeDBDriver};

use crate::config::TypeDbConfig;
use crate::error::{Result, TypeDbError};
use crate::health::HealthStatus;
use crate::transaction::TypeDbTransaction;

pub struct TypeDbPool {
    driver: TypeDBDriver,
    database: String,
}

impl TypeDbPool {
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

    pub async fn read_transaction(&self) -> Result<TypeDbTransaction> {
        let tx = self
            .driver
            .transaction(&self.database, TransactionType::Read)
            .await
            .map_err(|e| TypeDbError::Transaction(e.to_string()))?;
        Ok(TypeDbTransaction::new_read(tx))
    }

    pub async fn write_transaction(&self) -> Result<TypeDbTransaction> {
        let tx = self
            .driver
            .transaction(&self.database, TransactionType::Write)
            .await
            .map_err(|e| TypeDbError::Transaction(e.to_string()))?;
        Ok(TypeDbTransaction::new_write(tx))
    }

    pub async fn schema_transaction(&self) -> Result<TypeDbTransaction> {
        let tx = self
            .driver
            .transaction(&self.database, TransactionType::Schema)
            .await
            .map_err(|e| TypeDbError::Schema(e.to_string()))?;
        Ok(TypeDbTransaction::new_schema(tx))
    }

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

    pub fn database_name(&self) -> &str {
        &self.database
    }
}
