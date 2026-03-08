//! # Storage Module
//!
//! Repository traits for persistence (ports in hexagonal architecture).
//!
//! This module defines the interfaces for data persistence. Concrete implementations
//! (SQLite, PostgreSQL, in-memory) will be provided as adapters.
//!
//! ## Repository Traits
//! - [`ArticleRepository`]: CRUD operations for articles
//! - [`ClaimRepository`]: CRUD operations for extracted claims
//! - [`EvidenceChainRepository`]: Storage for evidence chains
//! - [`SubscriptionRepository`]: Feed subscription management
//!
//! ## SQLite Adapter
//!
//! Enable the `sqlite` feature to use SQLite-backed repositories:
//!
//! ```toml
//! [dependencies]
//! veracity-core = { version = "0.1", features = ["sqlite"] }
//! ```

mod traits;
mod types;

// SQLite adapter (feature-gated)
#[cfg(feature = "sqlite")]
pub mod sqlite;

pub use traits::{
    ArticleRepository, ClaimRepository, EvidenceChainRepository, MediaRepository,
    SubscriptionRepository, TopicRepository,
};
pub use types::{Article, Claim, StoredEvidenceChain, Subscription, SubscriptionType, Topic};
