use crate::error::{CdcError, Result};
use crate::transformer::{escape_typeql_string, CdcTransformer, OpSource, TypedbRef, TypeqlOp};

#[derive(Debug, sqlx::FromRow)]
pub struct WorkspaceRow {
    pub id: uuid::Uuid,
    pub user_id: Option<uuid::Uuid>,
    pub name: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

pub async fn transform_workspace(
    transformer: &CdcTransformer,
    event: &super::CdcEvent,
) -> Result<Vec<TypeqlOp>> {
    let workspace_id = event.batch_id.to_string();
    let mut ops = Vec::new();

    let row: WorkspaceRow = sqlx::query_as(
        "SELECT id, user_id, name, created_at
         FROM workspaces
         WHERE id = $1",
    )
    .bind(event.batch_id)
    .fetch_one(&transformer.pg_pool)
    .await
    .map_err(|e| {
        CdcError::Postgres(format!("Failed to fetch workspace {}: {}", workspace_id, e))
    })?;

    let user_id = row.user_id.map(|u| u.to_string()).unwrap_or_default();

    let match_clause = format!(
        "not {{ $w isa workspace, has workspace-id \"{}\"; }};",
        workspace_id
    );

    let insert_clause = format!(
        "$w isa workspace,\n    has workspace-id \"{}\",\n    has user-id \"{}\";",
        workspace_id,
        escape_typeql_string(&user_id)
    );

    let typeql = format!("{}\ninsert\n  {};", match_clause, insert_clause);

    let op = TypeqlOp::new(typeql, OpSource::new("workspaces", &workspace_id))
        .with_produces(TypedbRef::workspace(&workspace_id))
        .with_layer(0);

    ops.push(op);

    Ok(ops)
}
