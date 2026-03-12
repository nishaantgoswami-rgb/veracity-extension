//! Redis cache layer for the Query Router.
//!
//! Provides read-through caching with configurable TTL, stale-while-revalidate
//! for inference results, CDC lag reads, and pub/sub bridge for graph events.

use std::time::Duration;

use redis::AsyncCommands;
use serde::{de::DeserializeOwned, Serialize};

use super::CDC_LAG_KEY;

/// A subscription handle returned by [`RedisCache::subscribe`].
pub struct RedisSubscription {
    rx: tokio::sync::mpsc::Receiver<String>,
}

impl RedisSubscription {
    /// Receive the next message from the subscribed channel, or `None` if the sender closed.
    pub async fn next_message(&mut self) -> Option<String> {
        self.rx.recv().await
    }
}

/// Redis-backed cache for the query router.
///
/// Uses a `ConnectionManager` for multiplexed async access and a separate
/// `Client` for pub/sub operations that require an exclusive connection.
pub struct RedisCache {
    /// Raw client for pub/sub connections.
    client: redis::Client,
    /// Multiplexed connection manager for cache read/write operations.
    manager: redis::aio::MultiplexedConnection,
    /// Logical Redis database index (default 1; 0 is reserved for CDC stream).
    #[allow(dead_code)]
    db_index: u8,
}

impl RedisCache {
    /// Create a new `RedisCache`.
    ///
    /// `manager` must already be connected. Construct with
    /// `ConnectionManager::new(client.clone()).await?` before calling this.
    pub fn new(
        client: redis::Client,
        manager: redis::aio::MultiplexedConnection,
        db_index: u8,
    ) -> Self {
        Self {
            client,
            manager,
            db_index,
        }
    }

    /// Read-through cache get.
    ///
    /// Returns `None` on miss, deserialization error, or 200ms timeout.
    pub async fn get<T: DeserializeOwned>(&self, key: &str) -> Option<T> {
        let mut conn = self.manager.clone();
        let result = tokio::time::timeout(
            Duration::from_millis(200),
            conn.get::<_, Option<String>>(key),
        )
        .await;

        match result {
            Ok(Ok(Some(s))) => serde_json::from_str(&s).ok(),
            Ok(Ok(None)) => None,
            Ok(Err(e)) => {
                tracing::warn!(key, error = %e, "Redis get error — cache miss");
                None
            }
            Err(_) => {
                tracing::warn!(key, "Redis get timeout (200ms) — cache miss");
                None
            }
        }
    }

    /// Write a value to the cache with a TTL in seconds.
    ///
    /// Also stores the original TTL under `{key}:_orig_ttl` to support
    /// [`is_near_expiry`]. Timeout: 500ms — logs a warning, always returns `Ok(())`.
    pub async fn set<T: Serialize>(&self, key: &str, value: &T, ttl_s: u64) -> Result<(), String> {
        let json = serde_json::to_string(value).map_err(|e| e.to_string())?;
        let key_owned = key.to_string();
        let orig_ttl_key = format!("{}:_orig_ttl", key);
        let ttl_str = ttl_s.to_string();
        let mut conn = self.manager.clone();

        let result = tokio::time::timeout(Duration::from_millis(500), async move {
            conn.set_ex::<_, _, ()>(&key_owned, &json, ttl_s)
                .await
                .map_err(|e: redis::RedisError| e.to_string())?;
            conn.set_ex::<_, _, ()>(&orig_ttl_key, &ttl_str, ttl_s)
                .await
                .map_err(|e: redis::RedisError| e.to_string())?;
            Ok::<(), String>(())
        })
        .await;

        match result {
            Ok(Ok(())) => Ok(()),
            Ok(Err(e)) => {
                tracing::warn!(key, error = %e, "Redis set failed — result not cached");
                Ok(())
            }
            Err(_) => {
                tracing::warn!(key, "Redis set timeout (500ms) — result not cached");
                Ok(())
            }
        }
    }

    /// Delete a single cache key.
    pub async fn del(&self, key: &str) -> Result<(), String> {
        let mut conn = self.manager.clone();
        conn.del::<_, ()>(key).await.map_err(|e| e.to_string())
    }

    /// Delete all keys matching a glob `pattern` via SCAN + DEL.
    ///
    /// Not atomic but acceptable for cache invalidation.
    pub async fn del_pattern(&self, pattern: &str) -> Result<(), String> {
        let mut conn = self.manager.clone();
        let mut cursor: u64 = 0;
        loop {
            let (new_cursor, keys): (u64, Vec<String>) = redis::cmd("SCAN")
                .arg(cursor)
                .arg("MATCH")
                .arg(pattern)
                .arg("COUNT")
                .arg(100u64)
                .query_async(&mut conn)
                .await
                .map_err(|e| e.to_string())?;

            if !keys.is_empty() {
                conn.del::<_, ()>(keys).await.map_err(|e| e.to_string())?;
            }

            cursor = new_cursor;
            if cursor == 0 {
                break;
            }
        }
        Ok(())
    }

    /// Read the CDC replication lag (ms) written by the CDC consumer.
    ///
    /// Returns `0` on any error or 200ms timeout (safe default — no assumed lag).
    pub async fn get_cdc_lag(&self) -> u64 {
        let mut conn = self.manager.clone();
        let result = tokio::time::timeout(
            Duration::from_millis(200),
            conn.get::<_, Option<String>>(CDC_LAG_KEY),
        )
        .await;
        match result {
            Ok(Ok(Some(s))) => s.parse::<u64>().unwrap_or(0),
            _ => 0,
        }
    }

    /// Publish a payload string to a Redis channel.
    ///
    /// Timeout: 500ms — fire-and-forget on error. Always returns `Ok(())`.
    pub async fn publish(&self, channel: &str, payload: &str) -> Result<(), String> {
        let mut conn = self.manager.clone();
        let result = tokio::time::timeout(
            Duration::from_millis(500),
            conn.publish::<_, _, ()>(channel, payload),
        )
        .await;
        match result {
            Ok(Ok(())) => Ok(()),
            Ok(Err(e)) => {
                tracing::warn!(channel, error = %e, "Redis publish failed");
                Ok(())
            }
            Err(_) => {
                tracing::warn!(channel, "Redis publish timeout (500ms)");
                Ok(())
            }
        }
    }

    /// Subscribe to a Redis channel.
    ///
    /// Spawns a background task that bridges Redis pub/sub messages into the
    /// returned [`RedisSubscription`] receiver.
    pub async fn subscribe(&self, channel: &str) -> RedisSubscription {
        let (tx, rx) = tokio::sync::mpsc::channel::<String>(32);
        let client = self.client.clone();
        let channel_owned = channel.to_string();

        tokio::spawn(async move {
            use futures::StreamExt;
            match client.get_async_pubsub().await {
                Ok(mut pubsub) => {
                    if let Err(e) = pubsub.subscribe(&channel_owned).await {
                        tracing::warn!(channel = %channel_owned, error = %e, "PubSub subscribe failed");
                        return;
                    }
                    let mut stream = pubsub.on_message();
                    while let Some(msg) = stream.next().await {
                        if let Ok(payload) = msg.get_payload::<String>() {
                            if tx.send(payload).await.is_err() {
                                break; // receiver dropped
                            }
                        }
                    }
                }
                Err(e) => {
                    tracing::warn!(channel = %channel_owned, error = %e, "PubSub connection failed");
                }
            }
        });

        RedisSubscription { rx }
    }

    /// Ping Redis to verify connectivity.
    ///
    /// Returns `(healthy: bool, latency_ms: u64)`. Timeout: 500ms.
    pub async fn ping(&self) -> (bool, u64) {
        let mut conn = self.manager.clone();
        let start = std::time::Instant::now();
        let result = tokio::time::timeout(
            Duration::from_millis(500),
            redis::cmd("PING").query_async::<String>(&mut conn),
        )
        .await;
        let latency_ms = start.elapsed().as_millis() as u64;
        let healthy = matches!(result, Ok(Ok(ref s)) if s == "PONG");
        (healthy, latency_ms)
    }

    /// Check whether a cached entry is in the last `(1 - fraction)` of its TTL.
    ///
    /// Returns `true` when `remaining_ttl / original_ttl < (1.0 - fraction)`.
    /// Call with `fraction = 0.8` to trigger background refresh after 80% of TTL elapsed.
    /// Returns `false` on any error (safe default — no spurious background refreshes).
    pub async fn is_near_expiry(&self, key: &str, fraction: f64) -> bool {
        let orig_ttl_key = format!("{}:_orig_ttl", key);
        let mut conn = self.manager.clone();

        let ttl: i64 = match conn.ttl(key).await {
            Ok(t) => t,
            Err(_) => return false,
        };

        if ttl < 0 {
            return false; // -2: key missing, -1: no expiry
        }

        let orig_str: Option<String> = match conn.get(&orig_ttl_key).await {
            Ok(v) => v,
            Err(_) => return false,
        };

        let original_ttl: u64 = match orig_str.and_then(|s| s.parse().ok()) {
            Some(t) => t,
            None => return false,
        };

        if original_ttl == 0 {
            return false;
        }

        let remaining_fraction = ttl as f64 / original_ttl as f64;
        remaining_fraction < (1.0 - fraction)
    }
}
