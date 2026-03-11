//! DLQ module for dead letter queue management.

pub mod postgres_dlq;

pub use postgres_dlq::{DlqManager, DlqRow, DlqStats};
