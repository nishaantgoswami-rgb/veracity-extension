//! Sync checkpoint publishing.
//!
//! After a batch is fully committed to TypeDB, publishes a sync completion
//! checkpoint to Redis for tracking and monitoring purposes.

use redis::aio::MultiplexedConnection;
use redis::AsyncCommands;

use crate::error::Result;

const CHECKPOINT_TTL_SECS: u64 = 3600;
const CHECKPOINT_STREAM: &str = "veracity:cdc:sync-checkpoints";
const CHECKPOINT_PREFIX: &str = "veracity:cdc:sync:";

pub async fn publish_sync_completion(
    redis: &mut MultiplexedConnection,
    batch_id: &str,
) -> Result<()> {
    let key = format!("{}{}", CHECKPOINT_PREFIX, batch_id);
    let completed_at = chrono::Utc::now().to_rfc3339();

    redis
        .set_ex::<_, _, ()>(&key, "completed", CHECKPOINT_TTL_SECS)
        .await?;

    redis
        .xadd::<_, _, _, _, ()>(
            CHECKPOINT_STREAM,
            "*",
            &[
                ("batch_id", batch_id),
                ("status", "completed"),
                ("completed_at", &completed_at),
            ],
        )
        .await?;

    tracing::debug!("Published sync completion for batch: {}", batch_id);

    Ok(())
}
