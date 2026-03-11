//! CDC Worker configuration loaded from environment variables.

#![allow(clippy::unnecessary_lazy_evaluations)]

use std::env;

use tracing::warn;
use veracity_typedb::TypeDbConfig;

use crate::error::{CdcError, Result};

fn parse_env_u16(var: &str, default: u16) -> Result<u16> {
    env::var(var)
        .map_err(|_| CdcError::Config(format!("{} must be set", var)))
        .and_then(|v| {
            v.parse::<u16>()
                .map_err(|_| CdcError::Config(format!("{} must be a valid u16", var)))
        })
        .or_else(|_| Ok(default))
}

fn parse_env_usize(var: &str, default: usize) -> Result<usize> {
    env::var(var)
        .map_err(|_| CdcError::Config(format!("{} must be set", var)))
        .and_then(|v| {
            v.parse::<usize>()
                .map_err(|_| CdcError::Config(format!("{} must be a valid usize", var)))
        })
        .or_else(|_| Ok(default))
}

fn parse_env_u32(var: &str, default: u32) -> Result<u32> {
    env::var(var)
        .map_err(|_| CdcError::Config(format!("{} must be set", var)))
        .and_then(|v| {
            v.parse::<u32>()
                .map_err(|_| CdcError::Config(format!("{} must be a valid u32", var)))
        })
        .or_else(|_| Ok(default))
}

fn parse_env_u64(var: &str, default: u64) -> Result<u64> {
    env::var(var)
        .map_err(|_| CdcError::Config(format!("{} must be set", var)))
        .and_then(|v| {
            v.parse::<u64>()
                .map_err(|_| CdcError::Config(format!("{} must be a valid u64", var)))
        })
        .or_else(|_| Ok(default))
}

fn parse_env_bool(var: &str, default: bool) -> Result<bool> {
    env::var(var)
        .map_err(|_| CdcError::Config(format!("{} must be set", var)))
        .and_then(|v| {
            v.parse::<bool>()
                .map_err(|_| CdcError::Config(format!("{} must be a valid boolean", var)))
        })
        .or_else(|_| Ok(default))
}

#[allow(dead_code)]
#[derive(Clone)]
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

        let typedb_host =
            env::var("TYPEDB_HOST").map_err(|_| CdcConfig::missing_error("TYPEDB_HOST"))?;

        let typedb_port = parse_env_u16("TYPEDB_PORT", 1729)?;

        let typedb_database =
            env::var("TYPEDB_DATABASE").unwrap_or_else(|_| "veracity".to_string());

        let poll_interval_ms = parse_env_u64("CDC_POLL_INTERVAL_MS", 100)?;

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

        let batch_size = parse_env_usize("CDC_BATCH_SIZE", 100)?;

        let batch_timeout_ms = parse_env_u64("CDC_BATCH_TIMEOUT_MS", 5000)?;

        let max_per_op_retries = parse_env_u32("CDC_MAX_OP_RETRIES", 3)?;

        let max_batch_retries = parse_env_u32("CDC_MAX_BATCH_RETRIES", 5)?;

        let dependency_timeout_secs = parse_env_u64("CDC_DEPENDENCY_TIMEOUT_SECS", 3600)?;

        let health_port = parse_env_u16("CDC_HEALTH_PORT", 9090)?;

        let alert_webhook_url = env::var("CDC_ALERT_WEBHOOK_URL").ok();

        let lag_warn_secs = parse_env_u64("CDC_LAG_WARN_SECS", 60)?;

        let lag_critical_secs = parse_env_u64("CDC_LAG_CRITICAL_SECS", 300)?;

        let dlq_warn_depth = parse_env_u64("CDC_DLQ_WARN_DEPTH", 100)?;

        let dlq_critical_depth = parse_env_u64("CDC_DLQ_CRITICAL_DEPTH", 1000)?;

        let backfill_enabled = parse_env_bool("CDC_BACKFILL_ENABLED", false)?;

        let backfill_batch_size = parse_env_usize("CDC_BACKFILL_BATCH_SIZE", 500)?;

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
        CdcError::Config(var.to_string())
    }

    pub fn into_typedb_config(self) -> TypeDbConfig {
        let password = env::var("TYPEDB_PASSWORD").unwrap_or_else(|_| {
            warn!("Using default TypeDB password — set TYPEDB_PASSWORD in production");
            "password".to_string()
        });

        TypeDbConfig {
            host: self.typedb_host,
            port: self.typedb_port,
            database: self.typedb_database,
            username: env::var("TYPEDB_USERNAME").unwrap_or_else(|_| "admin".to_string()),
            password,
            read_pool_size: parse_env_usize("TYPEDB_READ_POOL_SIZE", 12).unwrap_or(12),
            write_pool_size: parse_env_usize("TYPEDB_WRITE_POOL_SIZE", 4).unwrap_or(4),
            connect_timeout_secs: parse_env_u64("TYPEDB_CONNECT_TIMEOUT_SECS", 10).unwrap_or(10),
            query_timeout_secs: parse_env_u64("TYPEDB_QUERY_TIMEOUT_SECS", 30).unwrap_or(30),
        }
    }
}
