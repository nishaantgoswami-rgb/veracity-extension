//! Topic service operations.

use uuid::Uuid;
use veracity_core::storage::Topic as CoreTopic;

use crate::error::{ServiceError, ServiceResult};
use crate::state::ServiceState;
use crate::types::Topic;

/// Get all followed topics.
pub async fn get_topics(state: &ServiceState) -> ServiceResult<Vec<Topic>> {
    let topics = state
        .topics
        .find_active()
        .await
        .map_err(|e| ServiceError::Storage(e.to_string()))?;

    tracing::info!(count = topics.len(), "Loaded topics");
    Ok(topics.into_iter().map(Topic::from).collect())
}

/// Follow a new topic.
pub async fn follow_topic(
    state: &ServiceState,
    name: &str,
    query: Option<&str>,
    description: Option<&str>,
) -> ServiceResult<Topic> {
    let query = query.unwrap_or(name);

    // Check if already following
    if let Some(existing) = state
        .topics
        .find_by_name(name)
        .await
        .map_err(|e| ServiceError::Storage(e.to_string()))?
    {
        tracing::info!(name = %name, "Already following this topic");
        return Ok(Topic::from(existing));
    }

    let mut core_topic = CoreTopic::new(name, query);
    if let Some(desc) = description {
        core_topic = core_topic.with_description(desc);
    }

    state
        .topics
        .save(&core_topic)
        .await
        .map_err(|e| ServiceError::Storage(e.to_string()))?;

    tracing::info!(name = %name, query = %query, id = %core_topic.id, "Added topic");
    Ok(Topic::from(core_topic))
}

/// Unfollow a topic.
pub async fn unfollow_topic(state: &ServiceState, id: &str) -> ServiceResult<bool> {
    let uuid = Uuid::parse_str(id)
        .map_err(|e| ServiceError::InvalidInput(format!("Invalid topic ID: {}", e)))?;

    let deleted = state
        .topics
        .delete(uuid)
        .await
        .map_err(|e| ServiceError::Storage(e.to_string()))?;

    if deleted {
        tracing::info!(topic_id = %id, "Unfollowed topic");
    }
    Ok(deleted)
}
