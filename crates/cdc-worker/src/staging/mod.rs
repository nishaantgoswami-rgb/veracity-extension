//! Staging publisher module.
//!
//! Polls the cdc_staging_events table for unpublished rows and publishes them
//! to the Redis stream via XADD.

pub mod publisher;

pub use publisher::StagingPublisher;
