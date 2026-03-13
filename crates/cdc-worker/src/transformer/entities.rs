use crate::error::{CdcError, Result};
use crate::transformer::{
    escape_typeql_string, format_typedb_datetime, CdcTransformer, OpSource, TypedbRef, TypeqlOp,
};

#[derive(Debug, sqlx::FromRow)]
pub struct EntityRow {
    pub id: uuid::Uuid,
    pub user_id: uuid::Uuid,
    pub workspace_id: Option<uuid::Uuid>,
    pub name: String,
    pub aliases: serde_json::Value,
    pub description: Option<String>,
    pub entity_type: String,
    pub lifecycle_state: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

fn map_entity_type(pg_type: &str) -> (&'static str, bool) {
    match pg_type.to_lowercase().as_str() {
        "person" => ("person", false),
        "organization" | "org" => ("organization", false),
        "location" | "geo_location" | "place" => ("geo-location", false),
        "event" => ("event", false),
        "concept" | "idea" | "topic" => ("concept", false),
        _ => ("extracted-entity", true),
    }
}

pub async fn transform_entities(
    transformer: &CdcTransformer,
    event: &super::CdcEvent,
) -> Result<Vec<TypeqlOp>> {
    let batch_id = event.batch_id.to_string();
    let mut ops = Vec::new();

    let rows: Vec<EntityRow> = sqlx::query_as(
        "SELECT id, user_id, workspace_id, name, aliases, description, entity_type, lifecycle_state, created_at
         FROM extracted_entities
         WHERE batch_id = $1
         ORDER BY created_at ASC",
    )
    .bind(event.batch_id)
    .fetch_all(&transformer.pg_pool)
    .await
    .map_err(|e| CdcError::Postgres(format!(
        "Failed to fetch entities for batch {}: {}",
        batch_id, e
    )))?;

    for row in rows {
        let entity_id = row.id.to_string();
        let user_id = row.user_id.to_string();

        let (typedb_type, is_extracted) = map_entity_type(&row.entity_type);

        let aliases: Vec<String> = row
            .aliases
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default();

        let match_clause = format!(
            "not {{ $e isa evidence-entity, has entity-id \"{}\"; }};",
            entity_id
        );

        let mut insert_parts = vec![
            format!("$e isa {}", typedb_type),
            format!("has user-id \"{}\"", escape_typeql_string(&user_id)),
            format!("has entity-id \"{}\"", entity_id),
            format!("has name \"{}\"", escape_typeql_string(&row.name)),
        ];

        for alias in &aliases {
            insert_parts.push(format!(
                "has entity-alias \"{}\"",
                escape_typeql_string(alias)
            ));
        }

        if let Some(desc) = &row.description {
            insert_parts.push(format!(
                "has description \"{}\"",
                escape_typeql_string(desc)
            ));
        }

        if is_extracted {
            insert_parts.push(format!(
                "has entity-type \"{}\"",
                escape_typeql_string(&row.entity_type)
            ));
        }

        insert_parts.push("has lifecycle-state \"active\"".to_string());
        insert_parts.push(format!(
            "has created-at {}",
            format_typedb_datetime(&row.created_at)
        ));

        let insert_clause = insert_parts.join(",\n    ");

        let typeql = format!("match\n  {}\ninsert\n  {};", match_clause, insert_clause);

        let op = TypeqlOp::new(typeql, OpSource::new("extracted_entities", &entity_id))
            .with_produces(TypedbRef::evidence_entity(&entity_id))
            .with_layer(0);

        ops.push(op);
    }

    Ok(ops)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_map_entity_type_person() {
        let (typedb_type, is_extracted) = map_entity_type("person");
        assert_eq!(typedb_type, "person");
        assert!(!is_extracted);
    }

    #[test]
    fn test_map_entity_type_organization() {
        let (typedb_type, is_extracted) = map_entity_type("organization");
        assert_eq!(typedb_type, "organization");
        assert!(!is_extracted);
    }

    #[test]
    fn test_map_entity_type_org_abbreviation() {
        let (typedb_type, is_extracted) = map_entity_type("org");
        assert_eq!(typedb_type, "organization");
        assert!(!is_extracted);
    }

    #[test]
    fn test_map_entity_type_geo_location() {
        let (typedb_type, is_extracted) = map_entity_type("geo_location");
        assert_eq!(typedb_type, "geo-location");
        assert!(!is_extracted);
    }

    #[test]
    fn test_map_entity_type_location() {
        let (typedb_type, is_extracted) = map_entity_type("location");
        assert_eq!(typedb_type, "geo-location");
        assert!(!is_extracted);
    }

    #[test]
    fn test_map_entity_type_event() {
        let (typedb_type, is_extracted) = map_entity_type("event");
        assert_eq!(typedb_type, "event");
        assert!(!is_extracted);
    }

    #[test]
    fn test_map_entity_type_concept() {
        let (typedb_type, is_extracted) = map_entity_type("concept");
        assert_eq!(typedb_type, "concept");
        assert!(!is_extracted);
    }

    #[test]
    fn test_map_entity_type_idea() {
        let (typedb_type, is_extracted) = map_entity_type("idea");
        assert_eq!(typedb_type, "concept");
        assert!(!is_extracted);
    }

    #[test]
    fn test_map_entity_type_unknown() {
        let (typedb_type, is_extracted) = map_entity_type("weapon");
        assert_eq!(typedb_type, "extracted-entity");
        assert!(is_extracted);
    }

    #[test]
    fn test_person_entity_typeql() {
        let entity_id = "entity-001";
        let user_id = "user-001";
        let name = "John Doe";
        let created_at = chrono::Utc::now();

        let (typedb_type, is_extracted) = map_entity_type("person");
        assert_eq!(typedb_type, "person");

        let match_clause = format!(
            "not {{ $e isa evidence-entity, has entity-id \"{}\"; }};",
            entity_id
        );

        let mut insert_parts = vec![
            format!("$e isa {}", typedb_type),
            format!("has user-id \"{}\"", escape_typeql_string(user_id)),
            format!("has entity-id \"{}\"", entity_id),
            format!("has name \"{}\"", escape_typeql_string(name)),
        ];

        insert_parts.push("has lifecycle-state \"active\"".to_string());
        insert_parts.push(format!(
            "has created-at {}",
            format_typedb_datetime(&created_at)
        ));

        let insert_clause = insert_parts.join(",\n    ");
        let typeql = format!("{}\ninsert\n  {};", match_clause, insert_clause);

        assert!(typeql.contains("$e isa person"));
        assert!(typeql.contains("has entity-id"));
        assert!(typeql.contains("has name \"John Doe\""));
        assert!(typeql.contains("has lifecycle-state \"active\""));
    }

    #[test]
    fn test_extracted_entity_with_type_attribute() {
        let entity_id = "entity-002";
        let user_id = "user-001";
        let name = "Nuclear Weapon X";
        let entity_type = "weapon";
        let created_at = chrono::Utc::now();

        let (typedb_type, is_extracted) = map_entity_type(entity_type);
        assert_eq!(typedb_type, "extracted-entity");
        assert!(is_extracted);

        let match_clause = format!(
            "not {{ $e isa evidence-entity, has entity-id \"{}\"; }};",
            entity_id
        );

        let mut insert_parts = vec![
            format!("$e isa {}", typedb_type),
            format!("has user-id \"{}\"", escape_typeql_string(user_id)),
            format!("has entity-id \"{}\"", entity_id),
            format!("has name \"{}\"", escape_typeql_string(name)),
        ];

        if is_extracted {
            insert_parts.push(format!(
                "has entity-type \"{}\"",
                escape_typeql_string(entity_type)
            ));
        }

        insert_parts.push("has lifecycle-state \"active\"".to_string());
        insert_parts.push(format!(
            "has created-at {}",
            format_typedb_datetime(&created_at)
        ));

        let insert_clause = insert_parts.join(",\n    ");
        let typeql = format!("{}\ninsert\n  {};", match_clause, insert_clause);

        assert!(typeql.contains("$e isa extracted-entity"));
        assert!(typeql.contains("has entity-type \"weapon\""));
    }

    #[test]
    fn test_entity_with_aliases() {
        let entity_id = "entity-003";
        let user_id = "user-001";
        let name = "Alice Smith";
        let aliases = vec![
            "Alice".to_string(),
            "A. Smith".to_string(),
            "Smithy".to_string(),
        ];
        let created_at = chrono::Utc::now();

        let match_clause = format!(
            "not {{ $e isa evidence-entity, has entity-id \"{}\"; }};",
            entity_id
        );

        let mut insert_parts = vec![
            "$e isa person".to_string(),
            format!("has user-id \"{}\"", escape_typeql_string(user_id)),
            format!("has entity-id \"{}\"", entity_id),
            format!("has name \"{}\"", escape_typeql_string(name)),
        ];

        for alias in &aliases {
            insert_parts.push(format!(
                "has entity-alias \"{}\"",
                escape_typeql_string(alias)
            ));
        }

        insert_parts.push("has lifecycle-state \"active\"".to_string());
        insert_parts.push(format!(
            "has created-at {}",
            format_typedb_datetime(&created_at)
        ));

        let insert_clause = insert_parts.join(",\n    ");
        let typeql = format!("{}\ninsert\n  {};", match_clause, insert_clause);

        assert!(typeql.contains("has entity-alias \"Alice\""));
        assert!(typeql.contains("has entity-alias \"A. Smith\""));
        assert!(typeql.contains("has entity-alias \"Smithy\""));
    }
}
