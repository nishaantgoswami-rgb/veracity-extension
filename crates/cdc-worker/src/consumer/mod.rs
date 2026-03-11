//! Consumer module for Redis Streams CDC processing.

pub mod handler;

pub use handler::StreamConsumer;
