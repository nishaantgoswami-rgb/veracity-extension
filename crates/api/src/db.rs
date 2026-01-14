//! Database connection and migrations.

use anyhow::{Context, Result};
use chrono::{Duration, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{sqlite::SqlitePoolOptions, FromRow, SqlitePool};

/// Database connection wrapper.
#[derive(Clone)]
pub struct Database {
    pub pool: SqlitePool,
}

impl Database {
    /// Connect to the database.
    pub async fn connect(url: &str) -> Result<Self> {
        let pool = SqlitePoolOptions::new()
            .max_connections(10)
            .connect(url)
            .await
            .context("Failed to connect to database")?;

        // Enable WAL mode and other pragmas
        sqlx::query("PRAGMA journal_mode = WAL")
            .execute(&pool)
            .await?;
        sqlx::query("PRAGMA busy_timeout = 30000")
            .execute(&pool)
            .await?;
        sqlx::query("PRAGMA synchronous = NORMAL")
            .execute(&pool)
            .await?;
        sqlx::query("PRAGMA foreign_keys = ON")
            .execute(&pool)
            .await?;

        Ok(Self { pool })
    }

    /// Run database migrations.
    pub async fn run_migrations(&self) -> Result<()> {
        sqlx::query(
            r#"
            -- Users table
            CREATE TABLE IF NOT EXISTS users (
                id TEXT PRIMARY KEY,
                email TEXT UNIQUE NOT NULL,
                name TEXT,
                avatar_url TEXT,
                oauth_provider TEXT,
                oauth_id TEXT,
                created_at TEXT NOT NULL DEFAULT (datetime('now')),
                updated_at TEXT NOT NULL DEFAULT (datetime('now'))
            );
            CREATE INDEX IF NOT EXISTS idx_users_email ON users(email);
            CREATE INDEX IF NOT EXISTS idx_users_oauth ON users(oauth_provider, oauth_id);
            "#,
        )
        .execute(&self.pool)
        .await?;

        sqlx::query(
            r#"
            -- Sessions table
            CREATE TABLE IF NOT EXISTS sessions (
                id TEXT PRIMARY KEY,
                user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                refresh_token_hash TEXT NOT NULL,
                expires_at TEXT NOT NULL,
                created_at TEXT NOT NULL DEFAULT (datetime('now'))
            );
            CREATE INDEX IF NOT EXISTS idx_sessions_user ON sessions(user_id);
            CREATE INDEX IF NOT EXISTS idx_sessions_expires ON sessions(expires_at);
            "#,
        )
        .execute(&self.pool)
        .await?;

        sqlx::query(
            r#"
            -- Magic links table (for email auth)
            CREATE TABLE IF NOT EXISTS magic_links (
                id TEXT PRIMARY KEY,
                email TEXT NOT NULL,
                token_hash TEXT NOT NULL,
                expires_at TEXT NOT NULL,
                used INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL DEFAULT (datetime('now'))
            );
            CREATE INDEX IF NOT EXISTS idx_magic_links_email ON magic_links(email);
            "#,
        )
        .execute(&self.pool)
        .await?;

        sqlx::query(
            r#"
            -- Subscriptions table
            CREATE TABLE IF NOT EXISTS subscriptions (
                id TEXT PRIMARY KEY,
                user_id TEXT UNIQUE NOT NULL REFERENCES users(id) ON DELETE CASCADE,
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
            -- Pricing table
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
            -- User profiles (synced settings)
            CREATE TABLE IF NOT EXISTS user_profiles (
                user_id TEXT PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
                settings TEXT,
                updated_at TEXT NOT NULL DEFAULT (datetime('now'))
            );
            "#,
        )
        .execute(&self.pool)
        .await?;

        sqlx::query(
            r#"
            -- User source subscriptions (news feeds)
            CREATE TABLE IF NOT EXISTS user_sources (
                id TEXT PRIMARY KEY,
                user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                feed_url TEXT NOT NULL,
                source_name TEXT,
                source_type TEXT,
                created_at TEXT NOT NULL DEFAULT (datetime('now')),
                UNIQUE(user_id, feed_url)
            );
            CREATE INDEX IF NOT EXISTS idx_user_sources_user ON user_sources(user_id);
            "#,
        )
        .execute(&self.pool)
        .await?;

        sqlx::query(
            r#"
            -- Usage tracking (for rate limiting)
            CREATE TABLE IF NOT EXISTS usage (
                user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                month TEXT NOT NULL,
                analyses_count INTEGER NOT NULL DEFAULT 0,
                PRIMARY KEY (user_id, month)
            );
            "#,
        )
        .execute(&self.pool)
        .await?;

        // Insert default pricing
        sqlx::query(
            r#"
            INSERT OR IGNORE INTO pricing (country_code, plan, amount, currency) VALUES
            -- Tier 1: US, UK, EU
            ('US', 'standard', 999, 'USD'),
            ('US', 'premium', 2499, 'USD'),
            ('GB', 'standard', 799, 'GBP'),
            ('GB', 'premium', 1999, 'GBP'),
            ('DE', 'standard', 899, 'EUR'),
            ('DE', 'premium', 2299, 'EUR'),
            -- Tier 3: India
            ('IN', 'standard', 19900, 'INR'),
            ('IN', 'premium', 49900, 'INR'),
            -- Tier 4: Default/Rest of World
            ('XX', 'standard', 699, 'USD'),
            ('XX', 'premium', 1799, 'USD')
            "#,
        )
        .execute(&self.pool)
        .await?;

        tracing::info!("Database migrations complete");
        Ok(())
    }

    // ========== User Operations ==========

    /// Find user by email.
    pub async fn find_user_by_email(&self, email: &str) -> Result<Option<User>> {
        let user = sqlx::query_as::<_, User>("SELECT * FROM users WHERE email = ?")
            .bind(email)
            .fetch_optional(&self.pool)
            .await
            .context("Failed to find user by email")?;
        Ok(user)
    }

    /// Find user by OAuth provider and ID.
    pub async fn find_user_by_oauth(&self, provider: &str, oauth_id: &str) -> Result<Option<User>> {
        let user = sqlx::query_as::<_, User>(
            "SELECT * FROM users WHERE oauth_provider = ? AND oauth_id = ?",
        )
        .bind(provider)
        .bind(oauth_id)
        .fetch_optional(&self.pool)
        .await
        .context("Failed to find user by OAuth")?;
        Ok(user)
    }

    /// Find user by ID.
    pub async fn find_user_by_id(&self, id: &str) -> Result<Option<User>> {
        let user = sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .context("Failed to find user by ID")?;
        Ok(user)
    }

    /// Create a new user.
    pub async fn create_user(&self, user: &NewUser) -> Result<User> {
        let id = uuid::Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();

        sqlx::query(
            r#"
            INSERT INTO users (id, email, name, avatar_url, oauth_provider, oauth_id, created_at, updated_at)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(&id)
        .bind(&user.email)
        .bind(&user.name)
        .bind(&user.avatar_url)
        .bind(&user.oauth_provider)
        .bind(&user.oauth_id)
        .bind(&now)
        .bind(&now)
        .execute(&self.pool)
        .await
        .context("Failed to create user")?;

        // Create default free subscription
        let sub_id = uuid::Uuid::new_v4().to_string();
        sqlx::query(
            r#"
            INSERT INTO subscriptions (id, user_id, plan, status, created_at, updated_at)
            VALUES (?, ?, 'free', 'active', ?, ?)
            "#,
        )
        .bind(&sub_id)
        .bind(&id)
        .bind(&now)
        .bind(&now)
        .execute(&self.pool)
        .await
        .context("Failed to create default subscription")?;

        self.find_user_by_id(&id)
            .await?
            .ok_or_else(|| anyhow::anyhow!("User not found after creation"))
    }

    /// Update user profile.
    pub async fn update_user(
        &self,
        id: &str,
        name: Option<&str>,
        avatar_url: Option<&str>,
    ) -> Result<()> {
        let now = Utc::now().to_rfc3339();
        sqlx::query(
            "UPDATE users SET name = COALESCE(?, name), avatar_url = COALESCE(?, avatar_url), updated_at = ? WHERE id = ?",
        )
        .bind(name)
        .bind(avatar_url)
        .bind(&now)
        .bind(id)
        .execute(&self.pool)
        .await
        .context("Failed to update user")?;
        Ok(())
    }

    // ========== Session Operations ==========

    /// Create a new session with refresh token.
    pub async fn create_session(&self, user_id: &str, refresh_token_hash: &str) -> Result<Session> {
        let id = uuid::Uuid::new_v4().to_string();
        let now = Utc::now();
        let expires_at = (now + Duration::days(30)).to_rfc3339();
        let created_at = now.to_rfc3339();

        sqlx::query(
            r#"
            INSERT INTO sessions (id, user_id, refresh_token_hash, expires_at, created_at)
            VALUES (?, ?, ?, ?, ?)
            "#,
        )
        .bind(&id)
        .bind(user_id)
        .bind(refresh_token_hash)
        .bind(&expires_at)
        .bind(&created_at)
        .execute(&self.pool)
        .await
        .context("Failed to create session")?;

        Ok(Session {
            id,
            user_id: user_id.to_string(),
            refresh_token_hash: refresh_token_hash.to_string(),
            expires_at,
            created_at,
        })
    }

    /// Find session by refresh token hash.
    pub async fn find_session_by_token_hash(&self, token_hash: &str) -> Result<Option<Session>> {
        let session = sqlx::query_as::<_, Session>(
            "SELECT * FROM sessions WHERE refresh_token_hash = ? AND expires_at > datetime('now')",
        )
        .bind(token_hash)
        .fetch_optional(&self.pool)
        .await
        .context("Failed to find session")?;
        Ok(session)
    }

    /// Delete a session (logout).
    pub async fn delete_session(&self, id: &str) -> Result<()> {
        sqlx::query("DELETE FROM sessions WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await
            .context("Failed to delete session")?;
        Ok(())
    }

    /// Delete all sessions for a user (logout everywhere).
    pub async fn delete_user_sessions(&self, user_id: &str) -> Result<()> {
        sqlx::query("DELETE FROM sessions WHERE user_id = ?")
            .bind(user_id)
            .execute(&self.pool)
            .await
            .context("Failed to delete user sessions")?;
        Ok(())
    }

    // ========== Subscription Operations ==========

    /// Get user's subscription.
    pub async fn get_subscription(&self, user_id: &str) -> Result<Option<Subscription>> {
        let sub =
            sqlx::query_as::<_, Subscription>("SELECT * FROM subscriptions WHERE user_id = ?")
                .bind(user_id)
                .fetch_optional(&self.pool)
                .await
                .context("Failed to get subscription")?;
        Ok(sub)
    }
}

// ========== Models ==========

/// User record from the database.
#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct User {
    pub id: String,
    pub email: String,
    pub name: Option<String>,
    pub avatar_url: Option<String>,
    pub oauth_provider: Option<String>,
    pub oauth_id: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

/// Data for creating a new user.
#[derive(Debug)]
pub struct NewUser {
    pub email: String,
    pub name: Option<String>,
    pub avatar_url: Option<String>,
    pub oauth_provider: Option<String>,
    pub oauth_id: Option<String>,
}

/// Session record from the database.
#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct Session {
    pub id: String,
    pub user_id: String,
    pub refresh_token_hash: String,
    pub expires_at: String,
    pub created_at: String,
}

/// Subscription record from the database.
#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct Subscription {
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
