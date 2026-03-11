//! CDC Worker configuration loaded from environment variables.

#![allow(dead_code)]

use std::env;

use veracity_typedb::TypeDbConfig;

use crate::error::{CdcError, Result};

pub struct CdcConfig {
    pub database_url: String,
    pub redis_url: String,
    pub typedb_host: String,
    pub typedb_port: u16,
    pub typedb_database: String,
    pub poll_interval_ms: u64,
    pub consumer_group: String,
    pub consumer_id: String,
    pub redis_stream_key: String,
    pub batch_size: usize,
    pub batch_timeout_ms: u64,
    pub max_per_op_retries: u32,
    pub max_batch_retries: u32,
    pub dependency_timeout_secs: u64,
    pub health_port: u16,
    pub alert_webhook_url: Option<String>,
    pub lag_warn_secs: u64,
    pub lag_critical_secs: u64,
    pub dlq_warn_depth: u64,
    pub dlq_critical_depth: u64,
    pub backfill_enabled: bool,
    pub backfill_batch_size: usize,
}

impl CdcConfig {
    pub fn from_env() -> Result<Self> {
        let database_url =
            env::var("DATABASE_URL").map_err(|_| CdcConfig::missing_error("DATABASE_URL"))?;

        let redis_url = env::var("REDIS_URL").map_err(|_| CdcConfig::missing_error("REDIS_URL"))?;

        let typedb_host = env::var("TYPEDB_HOST").unwrap_or_else(|_| "localhost".to_string());

        let typedb_port = env::var("TYPEDB_PORT")
            .unwrap_or_else(|_| "1729".to_string())
            .parse()
            .unwrap_or(1729);

        let typedb_database =
            env::var("TYPEDB_DATABASE").unwrap_or_else(|_| "veracity".to_string());

        let poll_interval_ms = env::var("CDC_POLL_INTERVAL_MS")
            .unwrap_or_else(|_| "100".to_string())
            .parse()
            .unwrap_or(100);

        let consumer_group =
            env::var("CDC_CONSUMER_GROUP").unwrap_or_else(|_| "typedb-sync".to_string());

        let consumer_id = env::var("CDC_CONSUMER_ID").unwrap_or_else(|_| {
            format!(
                "{}-{}",
                hostname::get().unwrap_or_default().to_string_lossy(),
                std::process::id()
            )
        });

        let redis_stream_key =
            env::var("CDC_STREAM_KEY").unwrap_or_else(|_| "veracity:cdc:events".to_string());

        let batch_size = env::var("CDC_BATCH_SIZE")
            .unwrap_or_else(|_| "100".to_string())
            .parse()
            .unwrap_or(100);

        let batch_timeout_ms = env::var("CDC_BATCH_TIMEOUT_MS")
            .unwrap_or_else(|_| "5000".to_string())
            .parse()
            .unwrap_or(5000);

        let max_per_op_retries = env::var("CDC_MAX_OP_RETRIES")
            .unwrap_or_else(|_| "3".to_string())
            .parse()
            .unwrap_or(3);

        let max_batch_retries = env::var("CDC_MAX_BATCH_RETRIES")
            .unwrap_or_else(|_| "5".to_string())
            .parse()
            .unwrap_or(5);

        let dependency_timeout_secs = env::var("CDC_DEPENDENCY_TIMEOUT_SECS")
            .unwrap_or_else(|_| "3600".to_string())
            .parse()
            .unwrap_or(3600);

        let health_port = env::var("CDC_HEALTH_PORT")
            .unwrap_or_else(|_| "9090".to_string())
            .parse()
            .unwrap_or(9090);

        let alert_webhook_url = env::var("CDC_ALERT_WEBHOOK_URL").ok();

        let lag_warn_secs = env::var("CDC_LAG_WARN_SECS")
            .unwrap_or_else(|_| "60".to_string())
            .parse()
            .unwrap_or(60);

        let lag_critical_secs = env::var("CDC_LAG_CRITICAL_SECS")
            .unwrap_or_else(|_| "300".to_string())
            .parse()
            .unwrap_or(300);

        let dlq_warn_depth = env::var("CDC_DLQ_WARN_DEPTH")
            .unwrap_or_else(|_| "100".to_string())
            .parse()
            .unwrap_or(100);

        let dlq_critical_depth = env::var("CDC_DLQ_CRITICAL_DEPTH")
            .unwrap_or_else(|_| "1000".to_string())
            .parse()
            .unwrap_or(1000);

        let backfill_enabled = env::var("CDC_BACKFILL_ENABLED")
            .unwrap_or_else(|_| "false".to_string())
            .parse()
            .unwrap_or(false);

        let backfill_batch_size = env::var("CDC_BACKFILL_BATCH_SIZE")
            .unwrap_or_else(|_| "500".to_string())
            .parse()
            .unwrap_or(500);

        Ok(Self {
            database_url,
            redis_url,
            typedb_host,
            typedb_port,
            typedb_database,
            poll_interval_ms,
            consumer_group,
            consumer_id,
            redis_stream_key,
            batch_size,
            batch_timeout_ms,
            max_per_op_retries,
            max_batch_retries,
            dependency_timeout_secs,
            health_port,
            alert_webhook_url,
            lag_warn_secs,
            lag_critical_secs,
            dlq_warn_depth,
            dlq_critical_depth,
            backfill_enabled,
            backfill_batch_size,
        })
    }

    fn missing_error(var: &str) -> CdcError {
        CdcError::Config(format!("Missing required env var: {}", var))
    }

    pub fn into_typedb_config(self) -> TypeDbConfig {
        TypeDbConfig {
            host: self.typedb_host,
            port: self.typedb_port,
            database: self.typedb_database,
            username: env::var("TYPEDB_USERNAME").unwrap_or_else(|_| "admin".to_string()),
            password: env::var("TYPEDB_PASSWORD").unwrap_or_else(|_| "password".to_string()),
            read_pool_size: env::var("TYPEDB_READ_POOL_SIZE")
                .unwrap_or_else(|_| "12".to_string())
                .parse()
                .unwrap_or(12),
            write_pool_size: env::var("TYPEDB_WRITE_POOL_SIZE")
                .unwrap_or_else(|_| "4".to_string())
                .parse()
                .unwrap_or(4),
            connect_timeout_secs: env::var("TYPEDB_CONNECT_TIMEOUT_SECS")
                .unwrap_or_else(|_| "10".to_string())
                .parse()
                .unwrap_or(10),
            query_timeout_secs: env::var("TYPEDB_QUERY_TIMEOUT_SECS")
                .unwrap_or_else(|_| "30".to_string())
                .parse()
                .unwrap_or(30),
        }
    }
}
