//! PostgreSQL storage adapter implementations.
//!
//! This module provides PostgreSQL-backed implementations of all repository traits.
//! Enable the `postgres` feature to use these adapters.
//!
//! # Example
//!
//! ```no_run
//! use veracity_core::storage::postgres::{PgPool, PgArticleRepository};
//! use veracity_core::storage::ArticleRepository;
//!
//! # async fn example() -> Result<(), Box<dyn std::error::Error>> {
//! // Create a connection pool
//! let pool = PgPool::connect("postgresql://postgres:password@localhost/veracity").await?;
//!
//! // Create repositories
//! let article_repo = PgArticleRepository::new(pool.clone());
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

pub use article_repo::PgArticleRepository;
pub use claim_repo::PgClaimRepository;
pub use connection::PgPool;
pub use evidence_chain_repo::PgEvidenceChainRepository;
pub use media_repo::PgMediaRepository;
pub use monitor_repo::PgMonitorRepository;
pub use read_state_repo::PgReadStateRepository;
pub use subscription_repo::PgSubscriptionRepository;
pub use topic_repo::PgTopicRepository;
pub use workspace_repo::PgWorkspaceRepository;
