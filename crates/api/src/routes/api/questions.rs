//! Research question CRUD and evidence linking — native sqlx handlers.

use axum::{
    extract::{Path, State},
    routing::{get, post, put},
    Json, Router,
};
use serde::Deserialize;
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

use crate::auth::AuthUser;
use crate::repositories::focus_repo;
use crate::AppState;

// ═══════════════════════════════════════════════════════════════════════════
// ID generation
// ═══════════════════════════════════════════════════════════════════════════

/// Generate a research question ID: `rq_{timestamp}_{hex6}`.
fn generate_question_id() -> String {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let hex = &Uuid::new_v4().to_string().replace('-', "")[..6];
    format!("rq_{ts}_{hex}")
}

// ═══════════════════════════════════════════════════════════════════════════
// Helpers
// ═══════════════════════════════════════════════════════════════════════════

/// Helper to get the PgPool from AppState, returning 503 if unavailable.
fn require_pg_pool(
    state: &AppState,
) -> Result<&sqlx::PgPool, (axum::http::StatusCode, String)> {
    state.pg_pool.as_ref().ok_or_else(|| {
        (
            axum::http::StatusCode::SERVICE_UNAVAILABLE,
            "Postgres not configured".to_string(),
        )
    })
}

/// Verify the focus belongs to the given user, returning 404 if not found.
async fn verify_focus_ownership(
    pool: &sqlx::PgPool,
    focus_id: &str,
    user_id: &str,
) -> Result<(), (axum::http::StatusCode, String)> {
    focus_repo::get_focus(pool, focus_id, user_id)
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to verify focus ownership");
            (
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                format!("Database error: {e}"),
            )
        })?
        .ok_or_else(|| {
            (
                axum::http::StatusCode::NOT_FOUND,
                "Focus not found".to_string(),
            )
        })?;
    Ok(())
}

// ═══════════════════════════════════════════════════════════════════════════
// Request / response types
// ═══════════════════════════════════════════════════════════════════════════

#[derive(Debug, Deserialize)]
pub struct CreateQuestionRequest {
    pub question: String,
    #[serde(default)]
    pub position: Option<i32>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateQuestionRequest {
    pub question: Option<String>,
    pub status: Option<String>,
    pub position: Option<i32>,
}

// ═══════════════════════════════════════════════════════════════════════════
// Router
// ═══════════════════════════════════════════════════════════════════════════

/// Build the router for research question routes under /focuses/{focus_id}/questions.
pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/focuses/{focus_id}/questions",
            get(list_questions_handler).post(create_question_handler),
        )
        .route(
            "/focuses/{focus_id}/questions/{question_id}",
            put(update_question_handler).delete(delete_question_handler),
        )
        .route(
            "/focuses/{focus_id}/questions/{question_id}/evidence/{node_id}",
            post(link_evidence_handler).delete(unlink_evidence_handler),
        )
}

// ═══════════════════════════════════════════════════════════════════════════
// Handlers
// ═══════════════════════════════════════════════════════════════════════════

/// GET /focuses/{focus_id}/questions — List questions for a focus with evidence node IDs.
async fn list_questions_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path(focus_id): Path<String>,
) -> Result<Json<Vec<serde_json::Value>>, (axum::http::StatusCode, String)> {
    let pool = require_pg_pool(&state)?;
    let user_id = user.id.to_string();
    verify_focus_ownership(pool, &focus_id, &user_id).await?;

    // Fetch questions ordered by position.
    let rows = sqlx::query_as::<_, (String, String, String, i32, String, chrono::DateTime<chrono::Utc>, chrono::DateTime<chrono::Utc>)>(
        r#"
        SELECT id, focus_id, question, position, status, created_at, updated_at
        FROM research_questions
        WHERE focus_id = $1 AND user_id = $2
        ORDER BY position ASC, created_at ASC
        "#,
    )
    .bind(&focus_id)
    .bind(&user_id)
    .fetch_all(pool)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to list research questions");
        (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            format!("Database error: {e}"),
        )
    })?;

    // Collect all question IDs so we can batch-fetch evidence links.
    let question_ids: Vec<&str> = rows.iter().map(|r| r.0.as_str()).collect();

    // Fetch all evidence links for these questions in one query.
    let evidence_rows = if !question_ids.is_empty() {
        sqlx::query_as::<_, (String, String, String, chrono::DateTime<chrono::Utc>)>(
            r#"
            SELECT question_id, node_id, relevance, linked_at
            FROM question_evidence_links
            WHERE question_id = ANY($1)
            ORDER BY linked_at ASC
            "#,
        )
        .bind(&question_ids)
        .fetch_all(pool)
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to fetch evidence links");
            (
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                format!("Database error: {e}"),
            )
        })?
    } else {
        vec![]
    };

    // Build a map: question_id -> Vec<{node_id, relevance}>
    let mut evidence_map: std::collections::HashMap<&str, Vec<serde_json::Value>> =
        std::collections::HashMap::new();
    for (qid, nid, rel, linked_at) in &evidence_rows {
        evidence_map
            .entry(qid.as_str())
            .or_default()
            .push(serde_json::json!({ "node_id": nid, "relevance": rel, "linked_at": linked_at }));
    }

    let values: Vec<serde_json::Value> = rows
        .iter()
        .map(|(id, fid, question, position, status, created_at, updated_at)| {
            let evidence = evidence_map
                .get(id.as_str())
                .cloned()
                .unwrap_or_default();
            serde_json::json!({
                "id": id,
                "focus_id": fid,
                "question": question,
                "position": position,
                "status": status,
                "evidence": evidence,
                "created_at": created_at,
                "updated_at": updated_at,
            })
        })
        .collect();

    Ok(Json(values))
}

/// POST /focuses/{focus_id}/questions — Create a research question.
async fn create_question_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path(focus_id): Path<String>,
    Json(body): Json<CreateQuestionRequest>,
) -> Result<Json<serde_json::Value>, (axum::http::StatusCode, String)> {
    let pool = require_pg_pool(&state)?;
    let user_id = user.id.to_string();
    verify_focus_ownership(pool, &focus_id, &user_id).await?;

    let question_text = body.question.trim();
    if question_text.is_empty() {
        return Err((
            axum::http::StatusCode::BAD_REQUEST,
            "Question text cannot be empty".to_string(),
        ));
    }

    let id = generate_question_id();

    let row = sqlx::query_as::<_, (String, String, String, i32, String, chrono::DateTime<chrono::Utc>, chrono::DateTime<chrono::Utc>)>(
        r#"
        INSERT INTO research_questions (id, focus_id, user_id, question, position)
        VALUES ($1, $2, $3, $4,
            CASE WHEN $5::integer IS NOT NULL THEN $5::integer
            ELSE COALESCE((SELECT MAX(position) + 1 FROM research_questions WHERE focus_id = $2 AND user_id = $3), 0)
            END
        )
        RETURNING id, focus_id, question, position, status, created_at, updated_at
        "#,
    )
    .bind(&id)
    .bind(&focus_id)
    .bind(&user_id)
    .bind(question_text)
    .bind(body.position)
    .fetch_one(pool)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to create research question");
        (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            format!("Database error: {e}"),
        )
    })?;

    Ok(Json(serde_json::json!({
        "id": row.0,
        "focus_id": row.1,
        "question": row.2,
        "position": row.3,
        "status": row.4,
        "evidence": [],
        "created_at": row.5,
        "updated_at": row.6,
    })))
}

/// PUT /focuses/{focus_id}/questions/{question_id} — Update question text/status/position.
async fn update_question_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((focus_id, question_id)): Path<(String, String)>,
    Json(body): Json<UpdateQuestionRequest>,
) -> Result<Json<serde_json::Value>, (axum::http::StatusCode, String)> {
    let pool = require_pg_pool(&state)?;
    let user_id = user.id.to_string();
    verify_focus_ownership(pool, &focus_id, &user_id).await?;

    // Validate question text if provided.
    if let Some(ref q) = body.question {
        if q.trim().is_empty() {
            return Err((
                axum::http::StatusCode::BAD_REQUEST,
                "Question text cannot be empty".to_string(),
            ));
        }
    }

    // Validate status if provided.
    if let Some(ref s) = body.status {
        if !matches!(s.as_str(), "open" | "answered" | "parked") {
            return Err((
                axum::http::StatusCode::BAD_REQUEST,
                format!("Invalid status '{s}'. Must be open, answered, or parked"),
            ));
        }
    }

    let row = sqlx::query_as::<_, (String, String, String, i32, String, chrono::DateTime<chrono::Utc>, chrono::DateTime<chrono::Utc>)>(
        r#"
        UPDATE research_questions
        SET question   = COALESCE($1, question),
            status     = COALESCE($2, status),
            position   = COALESCE($3, position),
            updated_at = NOW()
        WHERE id = $4 AND focus_id = $5 AND user_id = $6
        RETURNING id, focus_id, question, position, status, created_at, updated_at
        "#,
    )
    .bind(body.question.as_deref())
    .bind(body.status.as_deref())
    .bind(body.position)
    .bind(&question_id)
    .bind(&focus_id)
    .bind(&user_id)
    .fetch_optional(pool)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to update research question");
        (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            format!("Database error: {e}"),
        )
    })?
    .ok_or_else(|| {
        (
            axum::http::StatusCode::NOT_FOUND,
            "Question not found".to_string(),
        )
    })?;

    // Fetch current evidence for the updated question
    let ev_rows = sqlx::query_as::<_, (String, String, chrono::DateTime<chrono::Utc>)>(
        "SELECT node_id, relevance, linked_at FROM question_evidence_links WHERE question_id = $1 ORDER BY linked_at ASC",
    )
    .bind(&row.0)
    .fetch_all(pool)
    .await
    .unwrap_or_default();

    let evidence: Vec<serde_json::Value> = ev_rows
        .iter()
        .map(|(nid, rel, la)| serde_json::json!({ "node_id": nid, "relevance": rel, "linked_at": la }))
        .collect();

    Ok(Json(serde_json::json!({
        "id": row.0,
        "focus_id": row.1,
        "question": row.2,
        "position": row.3,
        "status": row.4,
        "created_at": row.5,
        "updated_at": row.6,
        "evidence": evidence,
    })))
}

/// DELETE /focuses/{focus_id}/questions/{question_id} — Delete a question.
async fn delete_question_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((focus_id, question_id)): Path<(String, String)>,
) -> Result<Json<serde_json::Value>, (axum::http::StatusCode, String)> {
    let pool = require_pg_pool(&state)?;
    let user_id = user.id.to_string();
    verify_focus_ownership(pool, &focus_id, &user_id).await?;

    let result = sqlx::query(
        "DELETE FROM research_questions WHERE id = $1 AND focus_id = $2 AND user_id = $3",
    )
    .bind(&question_id)
    .bind(&focus_id)
    .bind(&user_id)
    .execute(pool)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to delete research question");
        (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            format!("Database error: {e}"),
        )
    })?;

    if result.rows_affected() == 0 {
        return Err((
            axum::http::StatusCode::NOT_FOUND,
            "Question not found".to_string(),
        ));
    }

    Ok(Json(serde_json::json!({"status": "deleted"})))
}

/// POST /focuses/{focus_id}/questions/{question_id}/evidence/{node_id} — Link evidence.
async fn link_evidence_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((focus_id, question_id, node_id)): Path<(String, String, String)>,
    body: Option<Json<serde_json::Value>>,
) -> Result<Json<serde_json::Value>, (axum::http::StatusCode, String)> {
    let pool = require_pg_pool(&state)?;
    let user_id = user.id.to_string();
    verify_focus_ownership(pool, &focus_id, &user_id).await?;

    // Verify question belongs to this focus and user.
    let exists = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM research_questions WHERE id = $1 AND focus_id = $2 AND user_id = $3)",
    )
    .bind(&question_id)
    .bind(&focus_id)
    .bind(&user_id)
    .fetch_one(pool)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to verify question ownership");
        (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            format!("Database error: {e}"),
        )
    })?;

    if !exists {
        return Err((
            axum::http::StatusCode::NOT_FOUND,
            "Question not found".to_string(),
        ));
    }

    // Extract relevance from optional body, default to "relevant".
    let relevance = body
        .as_ref()
        .and_then(|b| b.get("relevance"))
        .and_then(|v| v.as_str())
        .unwrap_or("relevant");

    if !matches!(relevance, "relevant" | "key" | "tangential") {
        return Err((
            axum::http::StatusCode::BAD_REQUEST,
            format!("Invalid relevance '{relevance}'. Must be relevant, key, or tangential"),
        ));
    }

    sqlx::query(
        r#"
        INSERT INTO question_evidence_links (question_id, node_id, relevance)
        VALUES ($1, $2, $3)
        ON CONFLICT (question_id, node_id) DO UPDATE SET relevance = $3
        "#,
    )
    .bind(&question_id)
    .bind(&node_id)
    .bind(relevance)
    .execute(pool)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to link evidence");
        (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            format!("Database error: {e}"),
        )
    })?;

    Ok(Json(serde_json::json!({
        "question_id": question_id,
        "node_id": node_id,
        "relevance": relevance,
        "status": "linked",
    })))
}

/// DELETE /focuses/{focus_id}/questions/{question_id}/evidence/{node_id} — Unlink evidence.
async fn unlink_evidence_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((focus_id, question_id, node_id)): Path<(String, String, String)>,
) -> Result<Json<serde_json::Value>, (axum::http::StatusCode, String)> {
    let pool = require_pg_pool(&state)?;
    let user_id = user.id.to_string();
    verify_focus_ownership(pool, &focus_id, &user_id).await?;

    // Verify question belongs to this focus and user.
    let exists = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM research_questions WHERE id = $1 AND focus_id = $2 AND user_id = $3)",
    )
    .bind(&question_id)
    .bind(&focus_id)
    .bind(&user_id)
    .fetch_one(pool)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to verify question ownership");
        (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            format!("Database error: {e}"),
        )
    })?;

    if !exists {
        return Err((
            axum::http::StatusCode::NOT_FOUND,
            "Question not found".to_string(),
        ));
    }

    let result = sqlx::query(
        "DELETE FROM question_evidence_links WHERE question_id = $1 AND node_id = $2",
    )
    .bind(&question_id)
    .bind(&node_id)
    .execute(pool)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to unlink evidence");
        (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            format!("Database error: {e}"),
        )
    })?;

    if result.rows_affected() == 0 {
        return Err((
            axum::http::StatusCode::NOT_FOUND,
            "Evidence link not found".to_string(),
        ));
    }

    Ok(Json(serde_json::json!({"status": "unlinked"})))
}
