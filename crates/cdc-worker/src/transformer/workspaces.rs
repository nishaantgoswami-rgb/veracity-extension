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

    let user_id = row
        .user_id
        .ok_or_else(|| CdcError::MissingUserId {
            source_table: "workspaces".to_string(),
            batch_id: workspace_id.clone(),
        })?
        .to_string();

    let match_clause = format!(
        "not {{ $w isa workspace, has workspace-id \"{}\"; }};",
        workspace_id
    );

    let insert_clause = format!(
        "$w isa workspace,\n    has workspace-id \"{}\",\n    has user-id \"{}\";",
        workspace_id,
        escape_typeql_string(&user_id)
    );

    let typeql = format!("match\n  {}\ninsert\n  {};", match_clause, insert_clause);

    let op = TypeqlOp::new(typeql, OpSource::new("workspaces", &workspace_id))
        .with_produces(TypedbRef::workspace(&workspace_id))
        .with_layer(0);

    ops.push(op);

    Ok(ops)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transformer::TypedbRefKind;

    #[test]
    fn test_workspace_typeql_structure() {
        let workspace_id = "workspace-001";
        let user_id = "user-001";

        let match_clause = format!(
            "not {{ $w isa workspace, has workspace-id \"{}\"; }};",
            workspace_id
        );

        let insert_clause = format!(
            "$w isa workspace,\n    has workspace-id \"{}\",\n    has user-id \"{}\";",
            workspace_id,
            escape_typeql_string(user_id)
        );

        let typeql = format!("match\n  {}\ninsert\n  {};", match_clause, insert_clause);

        assert!(typeql.contains("match"));
        assert!(typeql.contains("not { $w isa workspace"));
        assert!(typeql.contains("has workspace-id"));
        assert!(typeql.contains("has user-id"));
        assert!(typeql.contains("$w isa workspace"));
    }

    #[test]
    fn test_workspace_idempotent_guard() {
        let workspace_id = "test-workspace-id";

        let match_clause = format!(
            "not {{ $w isa workspace, has workspace-id \"{}\"; }};",
            workspace_id
        );

        assert!(match_clause.contains("not { $w isa workspace"));
        assert!(match_clause.contains("has workspace-id"));
    }

    #[test]
    fn test_workspace_produces_correct_ref() {
        let workspace_id = "workspace-001";

        let op = TypeqlOp::new(
            "match not { $w isa workspace, has workspace-id \"workspace-001\"; } insert $w isa workspace;".to_string(),
            OpSource::new("workspaces", workspace_id),
        )
        .with_produces(TypedbRef::workspace(workspace_id))
        .with_layer(0);

        assert_eq!(op.produces.as_ref().unwrap().kind, TypedbRefKind::Workspace);
        assert_eq!(op.produces.as_ref().unwrap().id, workspace_id);
        assert_eq!(op.layer, 0);
    }
}
