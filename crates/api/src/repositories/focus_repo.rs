//! Focus repository — sqlx persistence for focuses and inquiry linking.

use sqlx::PgPool;
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

use crate::models::focus::{Focus, InquiryLink};

/// Generate a focus ID matching the project convention: `foc_{timestamp}_{hex6}`.
fn generate_focus_id() -> String {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let hex = &Uuid::new_v4().to_string().replace('-', "")[..6];
    format!("foc_{ts}_{hex}")
}

/// Create a new focus.
pub async fn create_focus(
    pool: &PgPool,
    user_id: &str,
    focus_type: &str,
    title: &str,
    focus_statement: Option<&str>,
) -> Result<Focus, sqlx::Error> {
    let id = generate_focus_id();
    sqlx::query_as::<_, Focus>(
        r#"
        INSERT INTO focuses (id, user_id, type, title, focus_statement)
        VALUES ($1, $2, $3, $4, $5)
        RETURNING id, user_id, type, title, focus_statement, status, engine_status, created_at, updated_at
        "#,
    )
    .bind(&id)
    .bind(user_id)
    .bind(focus_type)
    .bind(title)
    .bind(focus_statement)
    .fetch_one(pool)
    .await
}

/// Get a focus by ID, scoped to user_id.
pub async fn get_focus(
    pool: &PgPool,
    id: &str,
    user_id: &str,
) -> Result<Option<Focus>, sqlx::Error> {
    sqlx::query_as::<_, Focus>(
        r#"
        SELECT id, user_id, type, title, focus_statement, status, engine_status, created_at, updated_at
        FROM focuses
        WHERE id = $1 AND user_id = $2
        "#,
    )
    .bind(id)
    .bind(user_id)
    .fetch_optional(pool)
    .await
}

/// List focuses for a user, optionally filtered by type.
pub async fn list_focuses(
    pool: &PgPool,
    user_id: &str,
    type_filter: Option<&str>,
    limit: i64,
    offset: i64,
) -> Result<Vec<Focus>, sqlx::Error> {
    if let Some(t) = type_filter {
        sqlx::query_as::<_, Focus>(
            r#"
            SELECT id, user_id, type, title, focus_statement, status, engine_status, created_at, updated_at
            FROM focuses
            WHERE user_id = $1 AND type = $2
            ORDER BY updated_at DESC
            LIMIT $3 OFFSET $4
            "#,
        )
        .bind(user_id)
        .bind(t)
        .bind(limit)
        .bind(offset)
        .fetch_all(pool)
        .await
    } else {
        sqlx::query_as::<_, Focus>(
            r#"
            SELECT id, user_id, type, title, focus_statement, status, engine_status, created_at, updated_at
            FROM focuses
            WHERE user_id = $1
            ORDER BY updated_at DESC
            LIMIT $2 OFFSET $3
            "#,
        )
        .bind(user_id)
        .bind(limit)
        .bind(offset)
        .fetch_all(pool)
        .await
    }
}

/// Update focus fields. Only updates non-None fields.
pub async fn update_focus(
    pool: &PgPool,
    id: &str,
    user_id: &str,
    title: Option<&str>,
    focus_statement: Option<&str>,
    status: Option<&str>,
    engine_status: Option<&str>,
) -> Result<Option<Focus>, sqlx::Error> {
    sqlx::query_as::<_, Focus>(
        r#"
        UPDATE focuses
        SET title = COALESCE($3, title),
            focus_statement = COALESCE($4, focus_statement),
            status = COALESCE($5, status),
            engine_status = COALESCE($6, engine_status),
            updated_at = NOW()
        WHERE id = $1 AND user_id = $2
        RETURNING id, user_id, type, title, focus_statement, status, engine_status, created_at, updated_at
        "#,
    )
    .bind(id)
    .bind(user_id)
    .bind(title)
    .bind(focus_statement)
    .bind(status)
    .bind(engine_status)
    .fetch_optional(pool)
    .await
}

/// Delete a focus. CASCADE deletes linked data. Returns true if a row was deleted.
pub async fn delete_focus(
    pool: &PgPool,
    id: &str,
    user_id: &str,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query("DELETE FROM focuses WHERE id = $1 AND user_id = $2")
        .bind(id)
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(result.rows_affected() > 0)
}

/// Link an inquiry to a focus. Also sets inquiries.focus_id for quick lookup.
/// Idempotent via ON CONFLICT DO NOTHING.
pub async fn link_inquiry(
    pool: &PgPool,
    focus_id: &str,
    inquiry_id: &str,
    linked_by: &str,
) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;

    sqlx::query(
        r#"
        INSERT INTO inquiry_focus_links (focus_id, inquiry_id, linked_by)
        VALUES ($1, $2, $3)
        ON CONFLICT (focus_id, inquiry_id) DO NOTHING
        "#,
    )
    .bind(focus_id)
    .bind(inquiry_id)
    .bind(linked_by)
    .execute(&mut *tx)
    .await?;

    sqlx::query("UPDATE inquiries SET focus_id = $1 WHERE id = $2")
        .bind(focus_id)
        .bind(inquiry_id)
        .execute(&mut *tx)
        .await?;

    tx.commit().await
}

/// Unlink an inquiry from a focus and clear inquiries.focus_id.
pub async fn unlink_inquiry(
    pool: &PgPool,
    focus_id: &str,
    inquiry_id: &str,
) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;

    sqlx::query(
        "DELETE FROM inquiry_focus_links WHERE focus_id = $1 AND inquiry_id = $2",
    )
    .bind(focus_id)
    .bind(inquiry_id)
    .execute(&mut *tx)
    .await?;

    sqlx::query(
        "UPDATE inquiries SET focus_id = NULL WHERE id = $1 AND focus_id = $2",
    )
    .bind(inquiry_id)
    .bind(focus_id)
    .execute(&mut *tx)
    .await?;

    tx.commit().await
}

/// Get inquiries linked to a focus, with ownership check via user_id.
pub async fn get_linked_inquiries(
    pool: &PgPool,
    focus_id: &str,
    user_id: &str,
) -> Result<Vec<InquiryLink>, sqlx::Error> {
    sqlx::query_as::<_, InquiryLink>(
        r#"
        SELECT i.id, i.user_id, i.title, i.status, i.query, i.language,
               i.response_text, i.sources, i.error_message,
               i.created_at, i.updated_at, l.linked_at, l.linked_by
        FROM inquiries i
        JOIN inquiry_focus_links l ON l.inquiry_id = i.id
        WHERE l.focus_id = $1 AND i.user_id = $2
        ORDER BY l.linked_at DESC
        "#,
    )
    .bind(focus_id)
    .bind(user_id)
    .fetch_all(pool)
    .await
}

/// Ensure an inquiry exists in Postgres. If it doesn't, create a minimal record.
/// This handles the case where the inquiry only exists in client localStorage.
pub async fn ensure_inquiry_exists(
    pool: &PgPool,
    inquiry_id: &str,
    user_id: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        INSERT INTO inquiries (id, user_id, query, language)
        VALUES ($1, $2, '(linked from focus)', 'en')
        ON CONFLICT (id) DO NOTHING
        "#,
    )
    .bind(inquiry_id)
    .bind(user_id)
    .execute(pool)
    .await?;
    Ok(())
}
