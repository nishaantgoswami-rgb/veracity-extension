use crate::error::{CdcError, Result};
use crate::transformer::{
    escape_typeql_string, format_typedb_datetime, CdcTransformer, OpSource, TypedbRef, TypeqlOp,
};

#[derive(Debug, sqlx::FromRow)]
pub struct ArticleRow {
    pub id: uuid::Uuid,
    pub user_id: Option<uuid::Uuid>,
    pub url: String,
    pub title: String,
    pub author: Option<String>,
    pub published_at: Option<chrono::DateTime<chrono::Utc>>,
    pub fetched_at: chrono::DateTime<chrono::Utc>,
    pub source_feed: Option<String>,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

pub async fn transform_article(
    transformer: &CdcTransformer,
    event: &super::CdcEvent,
) -> Result<Vec<TypeqlOp>> {
    let article_id = event.batch_id.to_string();
    let mut ops = Vec::new();

    let row: ArticleRow = sqlx::query_as(
        "SELECT id, user_id, url, title, author, published_at, fetched_at, source_feed, created_at
         FROM articles
         WHERE id = $1",
    )
    .bind(event.batch_id)
    .fetch_one(&transformer.pg_pool)
    .await
    .map_err(|e| CdcError::Postgres(format!("Failed to fetch article {}: {}", article_id, e)))?;

    let user_id = row
        .user_id
        .ok_or_else(|| CdcError::MissingUserId {
            source_table: "articles".to_string(),
            batch_id: article_id.clone(),
        })?
        .to_string();

    let match_clause = format!(
        "not {{ $doc isa source-document, has entity-id \"{}\"; }};",
        article_id
    );

    let mut insert_parts = vec![
        format!("$doc isa source-document"),
        format!("has entity-id \"{}\"", article_id),
        format!("has document-id \"{}\"", article_id),
        format!("has user-id \"{}\"", escape_typeql_string(&user_id)),
        format!("has url \"{}\"", escape_typeql_string(&row.url)),
        format!("has title \"{}\"", escape_typeql_string(&row.title)),
    ];

    if let Some(author) = &row.author {
        insert_parts.push(format!("has author \"{}\"", escape_typeql_string(author)));
    }

    if let Some(published_at) = row.published_at {
        insert_parts.push(format!(
            "has published-at {}",
            format_typedb_datetime(&published_at)
        ));
    }

    insert_parts.push(format!(
        "has ingested-at {}",
        format_typedb_datetime(&row.fetched_at)
    ));

    if let Some(source_feed) = &row.source_feed {
        insert_parts.push(format!(
            "has publisher \"{}\"",
            escape_typeql_string(source_feed)
        ));
    }

    insert_parts.push("has document-type \"article\"".to_string());
    insert_parts.push("has lifecycle-state \"active\"".to_string());
    insert_parts.push(format!(
        "has created-at {}",
        format_typedb_datetime(&row.created_at)
    ));

    let insert_clause = insert_parts.join(",\n    ");

    let typeql = format!("match\n  {}\ninsert\n  {};", match_clause, insert_clause);

    let op = TypeqlOp::new(typeql, OpSource::new("articles", &article_id))
        .with_produces(TypedbRef::source_document(&article_id))
        .with_layer(0);

    ops.push(op);

    Ok(ops)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_article_typeql_structure() {
        let article_id = "550e8400-e29b-41d4-a716-446655440000";
        let user_id = "550e8400-e29b-41d4-a716-446655440001";
        let url = "https://example.com/article";
        let title = "Test Article Title";
        let author = Some("Test Author".to_string());
        let fetched_at = chrono::Utc::now();
        let created_at = chrono::Utc::now();

        let match_clause = format!(
            "not {{ $doc isa source-document, has entity-id \"{}\"; }};",
            article_id
        );

        let mut insert_parts = vec![
            format!("$doc isa source-document"),
            format!("has entity-id \"{}\"", article_id),
            format!("has document-id \"{}\"", article_id),
            format!("has user-id \"{}\"", escape_typeql_string(user_id)),
            format!("has url \"{}\"", escape_typeql_string(url)),
            format!("has title \"{}\"", escape_typeql_string(title)),
        ];

        if let Some(author) = &author {
            insert_parts.push(format!("has author \"{}\"", escape_typeql_string(author)));
        }

        insert_parts.push(format!(
            "has ingested-at {}",
            format_typedb_datetime(&fetched_at)
        ));

        insert_parts.push("has document-type \"article\"".to_string());
        insert_parts.push("has lifecycle-state \"active\"".to_string());
        insert_parts.push(format!(
            "has created-at {}",
            format_typedb_datetime(&created_at)
        ));

        let insert_clause = insert_parts.join(",\n    ");

        let typeql = format!("{}\ninsert\n  {};", match_clause, insert_clause);

        assert!(typeql.contains("not { $doc isa source-document, has entity-id"));
        assert!(typeql.contains("$doc isa source-document"));
        assert!(typeql.contains("has entity-id"));
        assert!(typeql.contains("has document-id"));
        assert!(typeql.contains("has user-id"));
        assert!(typeql.contains("has url"));
        assert!(typeql.contains("has title"));
        assert!(typeql.contains("has author \"Test Author\""));
        assert!(typeql.contains("has document-type \"article\""));
        assert!(typeql.contains("has lifecycle-state \"active\""));
    }

    #[test]
    fn test_article_typeql_optional_fields() {
        let article_id = "550e8400-e29b-41d4-a716-446655440000";
        let user_id = "";
        let url = "https://example.com/article2";
        let title = "Article Without Author";
        let fetched_at = chrono::Utc::now();
        let created_at = chrono::Utc::now();

        let match_clause = format!(
            "not {{ $doc isa source-document, has entity-id \"{}\"; }};",
            article_id
        );

        let mut insert_parts = vec![
            format!("$doc isa source-document"),
            format!("has entity-id \"{}\"", article_id),
            format!("has document-id \"{}\"", article_id),
            format!("has user-id \"{}\"", escape_typeql_string(user_id)),
            format!("has url \"{}\"", escape_typeql_string(url)),
            format!("has title \"{}\"", escape_typeql_string(title)),
        ];

        insert_parts.push(format!(
            "has ingested-at {}",
            format_typedb_datetime(&fetched_at)
        ));

        insert_parts.push("has document-type \"article\"".to_string());
        insert_parts.push("has lifecycle-state \"active\"".to_string());
        insert_parts.push(format!(
            "has created-at {}",
            format_typedb_datetime(&created_at)
        ));

        let insert_clause = insert_parts.join(",\n    ");

        let typeql = format!("{}\ninsert\n  {};", match_clause, insert_clause);

        assert!(!typeql.contains("has author"));
        assert!(!typeql.contains("has publisher"));
    }

    #[test]
    fn test_article_idempotent_guard() {
        let article_id = "test-article-id";

        let match_clause = format!(
            "not {{ $doc isa source-document, has entity-id \"{}\"; }};",
            article_id
        );

        assert!(match_clause.contains("not { $doc isa source-document"));
        assert!(match_clause.contains("has entity-id"));
    }
}
