//! SQLite storage adapter implementations.
//!
//! This module provides SQLite-backed implementations of all repository traits.
//! Enable the `sqlite` feature to use these adapters.
//!
//! # Example
//!
//! ```no_run
//! use veracity_core::storage::sqlite::{SqlitePool, SqliteArticleRepository};
//! use veracity_core::storage::ArticleRepository;
//!
//! # async fn example() -> Result<(), Box<dyn std::error::Error>> {
//! // Create a connection pool
//! let pool = SqlitePool::connect("veracity.db").await?;
//!
//! // Create repositories
//! let article_repo = SqliteArticleRepository::new(pool.clone());
//!
//! // Use the repository
//! let count = article_repo.count().await?;
//! println!("Total articles: {count}");
//! # Ok(())
//! # }
//! ```

mod article_repo;
mod claim_repo;
mod connection;
mod evidence_chain_repo;
mod media_repo;
pub mod monitor_repo;
mod read_state_repo;
mod subscription_repo;
mod topic_repo;
mod workspace_repo;

pub use article_repo::SqliteArticleRepository;
pub use claim_repo::SqliteClaimRepository;
pub use connection::SqlitePool;
pub use evidence_chain_repo::SqliteEvidenceChainRepository;
pub use media_repo::SqliteMediaRepository;
pub use monitor_repo::SqliteMonitorRepository;
pub use read_state_repo::SqliteReadStateRepository;
pub use subscription_repo::SqliteSubscriptionRepository;
pub use topic_repo::SqliteTopicRepository;
pub use workspace_repo::SqliteWorkspaceRepository;
