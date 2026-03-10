//! Payment database — subscription and pricing operations.
//!
//! Extracted from the legacy `db.rs` to support the payment/subscription
//! routes without the full monolithic Database wrapper.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use sqlx::{sqlite::SqlitePoolOptions, FromRow, SqlitePool};

/// Payment database connection.
#[derive(Clone)]
pub struct PaymentDb {
    pub pool: SqlitePool,
}

impl PaymentDb {
    /// Connect to the payment database.
    pub async fn connect(url: &str) -> Result<Self> {
        let pool = SqlitePoolOptions::new()
            .max_connections(5)
            .connect(url)
            .await
            .context("Failed to connect to payment database")?;

        sqlx::query("PRAGMA journal_mode = WAL")
            .execute(&pool)
            .await?;
        sqlx::query("PRAGMA busy_timeout = 30000")
            .execute(&pool)
            .await?;
        sqlx::query("PRAGMA foreign_keys = ON")
            .execute(&pool)
            .await?;

        Ok(Self { pool })
    }

    /// Run payment-related migrations.
    pub async fn run_migrations(&self) -> Result<()> {
        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS subscriptions (
                id TEXT PRIMARY KEY,
                user_id TEXT UNIQUE NOT NULL,
                plan TEXT NOT NULL DEFAULT 'free',
                status TEXT NOT NULL DEFAULT 'active',
                payment_provider TEXT,
                provider_subscription_id TEXT,
                current_period_start TEXT,
                current_period_end TEXT,
                created_at TEXT NOT NULL DEFAULT (datetime('now')),
                updated_at TEXT NOT NULL DEFAULT (datetime('now'))
            );
            CREATE INDEX IF NOT EXISTS idx_subscriptions_user ON subscriptions(user_id);
            CREATE INDEX IF NOT EXISTS idx_subscriptions_status ON subscriptions(status);
            "#,
        )
        .execute(&self.pool)
        .await?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS pricing (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                country_code TEXT NOT NULL,
                plan TEXT NOT NULL,
                amount INTEGER NOT NULL,
                currency TEXT NOT NULL,
                UNIQUE(country_code, plan)
            );
            "#,
        )
        .execute(&self.pool)
        .await?;

        sqlx::query(
            r#"
            INSERT OR IGNORE INTO pricing (country_code, plan, amount, currency) VALUES
            ('US', 'standard', 999, 'USD'),
            ('US', 'premium', 2499, 'USD'),
            ('GB', 'standard', 799, 'GBP'),
            ('GB', 'premium', 1999, 'GBP'),
            ('DE', 'standard', 899, 'EUR'),
            ('DE', 'premium', 2299, 'EUR'),
            ('IN', 'standard', 19900, 'INR'),
            ('IN', 'premium', 49900, 'INR'),
            ('XX', 'standard', 699, 'USD'),
            ('XX', 'premium', 1799, 'USD')
            "#,
        )
        .execute(&self.pool)
        .await?;

        tracing::info!("Payment database migrations complete");
        Ok(())
    }

    /// Get user's subscription.
    pub async fn get_subscription(&self, user_id: &str) -> Result<Option<PaymentSubscription>> {
        let sub = sqlx::query_as::<_, PaymentSubscription>(
            "SELECT * FROM subscriptions WHERE user_id = ?",
        )
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await
        .context("Failed to get subscription")?;
        Ok(sub)
    }

    /// Create a default free subscription for a user.
    pub async fn ensure_subscription(&self, user_id: &str) -> Result<()> {
        let now = chrono::Utc::now().to_rfc3339();
        let id = uuid::Uuid::new_v4().to_string();
        sqlx::query(
            r#"
            INSERT OR IGNORE INTO subscriptions (id, user_id, plan, status, created_at, updated_at)
            VALUES (?, ?, 'free', 'active', ?, ?)
            "#,
        )
        .bind(&id)
        .bind(user_id)
        .bind(&now)
        .bind(&now)
        .execute(&self.pool)
        .await
        .context("Failed to ensure subscription")?;
        Ok(())
    }
}

/// Subscription record.
#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct PaymentSubscription {
    pub id: String,
    pub user_id: String,
    pub plan: String,
    pub status: String,
    pub payment_provider: Option<String>,
    pub provider_subscription_id: Option<String>,
    pub current_period_start: Option<String>,
    pub current_period_end: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}
