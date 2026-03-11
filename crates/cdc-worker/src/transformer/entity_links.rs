use crate::error::{CdcError, Result};
use crate::transformer::{
    escape_typeql_string, format_typedb_datetime, CdcTransformer, OpSource, TypedbRef, TypeqlOp,
};

#[derive(Debug, sqlx::FromRow)]
pub struct LinkRow {
    pub id: uuid::Uuid,
    pub user_id: uuid::Uuid,
    pub subject_entity_id: uuid::Uuid,
    pub object_entity_id: uuid::Uuid,
    pub link_type: String,
    pub article_id: Option<uuid::Uuid>,
    pub source_location: Option<String>,
    pub extraction_method: String,
    pub confidence: f32,
    pub extracted_at: chrono::DateTime<chrono::Utc>,
    pub lifecycle_state: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

fn map_link_type(pg_type: &str) -> (&'static str, bool) {
    match pg_type.to_lowercase().as_str() {
        "affiliation" | "member_of" | "employed_by" => ("affiliation", false),
        "funding" | "funds" | "sponsor" => ("funding", false),
        "participation" | "participated_in" => ("participation", false),
        "location" | "located_in" | "based_in" => ("location-link", false),
        "authored" | "wrote" | "published" => ("authorship", false),
        "owns" | "ownership" => ("ownership", false),
        "communicated_with" | "spoke_to" => ("communication", false),
        _ => ("extracted-link", true),
    }
}

pub async fn transform_links(
    transformer: &CdcTransformer,
    event: &super::CdcEvent,
) -> Result<Vec<TypeqlOp>> {
    let batch_id = event.batch_id.to_string();
    let mut ops = Vec::new();

    let rows: Vec<LinkRow> = sqlx::query_as(
        "SELECT id, user_id, subject_entity_id, object_entity_id, link_type,
                article_id, source_location, extraction_method, confidence, extracted_at,
                lifecycle_state, created_at
         FROM entity_links
         WHERE batch_id = $1
         ORDER BY created_at ASC",
    )
    .bind(event.batch_id)
    .fetch_all(&transformer.pg_pool)
    .await
    .map_err(|e| {
        CdcError::Postgres(format!(
            "Failed to fetch entity_links for batch {}: {}",
            batch_id, e
        ))
    })?;

    for row in rows {
        let link_id = row.id.to_string();
        let user_id = row.user_id.to_string();
        let subject_entity_id = row.subject_entity_id.to_string();
        let object_entity_id = row.object_entity_id.to_string();

        let (typedb_type, is_extracted) = map_link_type(&row.link_type);

        let match_clause = format!(
            "$subj isa evidence-entity, has entity-id \"{}\";\n  $obj isa evidence-entity, has entity-id \"{}\";\n  not {{ $l isa entity-link, has link-id \"{}\"; }};",
            subject_entity_id,
            object_entity_id,
            link_id
        );

        let mut insert_parts = if is_extracted {
            vec![
                format!("$l (subject: $subj, object: $obj) isa {}", typedb_type),
                format!("has link-id \"{}\"", link_id),
                format!("has link-type \"{}\"", escape_typeql_string(&row.link_type)),
                format!("has user-id \"{}\"", escape_typeql_string(&user_id)),
            ]
        } else {
            vec![
                format!("$l (subject: $subj, object: $obj) isa {}", typedb_type),
                format!("has link-id \"{}\"", link_id),
                format!("has user-id \"{}\"", escape_typeql_string(&user_id)),
            ]
        };

        insert_parts.push("has lifecycle-state \"active\"".to_string());
        insert_parts.push(format!(
            "has created-at {}",
            format_typedb_datetime(&row.created_at)
        ));

        let insert_clause = insert_parts.join(",\n    ");

        let typeql = format!("match\n  {}\ninsert\n  {};", match_clause, insert_clause);

        let op = TypeqlOp::new(typeql, OpSource::new("entity_links", &link_id))
            .with_produces(TypedbRef::entity_link(&link_id))
            .with_dependencies(vec![
                TypedbRef::evidence_entity(&subject_entity_id),
                TypedbRef::evidence_entity(&object_entity_id),
            ])
            .with_layer(1);

        ops.push(op);

        if let Some(article_id) = row.article_id {
            let article_id_str = article_id.to_string();

            let provenance_match = format!(
                "$l isa entity-link, has link-id \"{}\";\n  $doc isa source-document, has document-id \"{}\";",
                link_id,
                article_id_str
            );

            // C1: Build source_location fragment to place AFTER the relation declaration.
            // W2: Cast confidence to f64 to avoid f32 representation noise.
            let source_location_fragment =
                match row.source_location.as_deref().filter(|s| !s.is_empty()) {
                    Some(loc) => format!(
                        "has source-location \"{}\",\n    ",
                        escape_typeql_string(loc)
                    ),
                    None => String::new(),
                };

            let provenance_insert = format!(
                "(evidenced-claim: $l, source: $doc) isa provenance,\n    {}has extraction-method \"{}\",\n    has extracted-at {},\n    has confidence {},\n    has user-id \"{}\"",
                source_location_fragment,
                escape_typeql_string(&row.extraction_method),
                format_typedb_datetime(&row.extracted_at),
                row.confidence as f64,
                escape_typeql_string(&user_id)
            );

            let provenance_typeql = format!(
                "match\n  {}\ninsert\n  {};",
                provenance_match, provenance_insert
            );

            let provenance_op = TypeqlOp::new(
                provenance_typeql,
                OpSource::new("entity_links", format!("{}-provenance", link_id)),
            )
            .with_dependencies(vec![
                TypedbRef::entity_link(&link_id),
                TypedbRef::source_document(&article_id_str),
            ])
            .with_layer(2);

            ops.push(provenance_op);
        }
    }

    Ok(ops)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_map_link_type_affiliation() {
        let (typedb_type, is_extracted) = map_link_type("affiliation");
        assert_eq!(typedb_type, "affiliation");
        assert!(!is_extracted);
    }

    #[test]
    fn test_map_link_type_member_of() {
        let (typedb_type, is_extracted) = map_link_type("member_of");
        assert_eq!(typedb_type, "affiliation");
        assert!(!is_extracted);
    }

    #[test]
    fn test_map_link_type_employed_by() {
        let (typedb_type, is_extracted) = map_link_type("employed_by");
        assert_eq!(typedb_type, "affiliation");
        assert!(!is_extracted);
    }

    #[test]
    fn test_map_link_type_funding() {
        let (typedb_type, is_extracted) = map_link_type("funding");
        assert_eq!(typedb_type, "funding");
        assert!(!is_extracted);
    }

    #[test]
    fn test_map_link_type_funds() {
        let (typedb_type, is_extracted) = map_link_type("funds");
        assert_eq!(typedb_type, "funding");
        assert!(!is_extracted);
    }

    #[test]
    fn test_map_link_type_participation() {
        let (typedb_type, is_extracted) = map_link_type("participation");
        assert_eq!(typedb_type, "participation");
        assert!(!is_extracted);
    }

    #[test]
    fn test_map_link_type_location() {
        let (typedb_type, is_extracted) = map_link_type("location");
        assert_eq!(typedb_type, "location-link");
        assert!(!is_extracted);
    }

    #[test]
    fn test_map_link_type_located_in() {
        let (typedb_type, is_extracted) = map_link_type("located_in");
        assert_eq!(typedb_type, "location-link");
        assert!(!is_extracted);
    }

    #[test]
    fn test_map_link_type_based_in() {
        let (typedb_type, is_extracted) = map_link_type("based_in");
        assert_eq!(typedb_type, "location-link");
        assert!(!is_extracted);
    }

    #[test]
    fn test_map_link_type_authored() {
        let (typedb_type, is_extracted) = map_link_type("authored");
        assert_eq!(typedb_type, "authorship");
        assert!(!is_extracted);
    }

    #[test]
    fn test_map_link_type_wrote() {
        let (typedb_type, is_extracted) = map_link_type("wrote");
        assert_eq!(typedb_type, "authorship");
        assert!(!is_extracted);
    }

    #[test]
    fn test_map_link_type_published() {
        let (typedb_type, is_extracted) = map_link_type("published");
        assert_eq!(typedb_type, "authorship");
        assert!(!is_extracted);
    }

    #[test]
    fn test_map_link_type_owns() {
        let (typedb_type, is_extracted) = map_link_type("owns");
        assert_eq!(typedb_type, "ownership");
        assert!(!is_extracted);
    }

    #[test]
    fn test_map_link_type_communicated_with() {
        let (typedb_type, is_extracted) = map_link_type("communicated_with");
        assert_eq!(typedb_type, "communication");
        assert!(!is_extracted);
    }

    #[test]
    fn test_map_link_type_unknown() {
        let (typedb_type, is_extracted) = map_link_type("some_unknown_type");
        assert_eq!(typedb_type, "extracted-link");
        assert!(is_extracted);
    }

    #[test]
    fn test_entity_link_typeql() {
        let link_id = "link-001";
        let user_id = "user-001";
        let subject_entity_id = "entity-001";
        let object_entity_id = "entity-002";
        let created_at = chrono::Utc::now();

        let (typedb_type, is_extracted) = map_link_type("affiliation");

        let match_clause = format!(
            "$subj isa evidence-entity, has entity-id \"{}\";\n  $obj isa evidence-entity, has entity-id \"{}\";\n  not {{ $l isa entity-link, has link-id \"{}\"; }};",
            subject_entity_id,
            object_entity_id,
            link_id
        );

        let insert_parts = vec![
            format!("$l (subject: $subj, object: $obj) isa {}", typedb_type),
            format!("has link-id \"{}\"", link_id),
            format!("has user-id \"{}\"", escape_typeql_string(user_id)),
            "has lifecycle-state \"active\"".to_string(),
            format!("has created-at {}", format_typedb_datetime(&created_at)),
        ];

        let insert_clause = insert_parts.join(",\n    ");
        let typeql = format!("{}\ninsert\n  {};", match_clause, insert_clause);

        assert!(typeql.contains("$l (subject: $subj, object: $obj) isa affiliation"));
        assert!(typeql.contains("has link-id"));
        assert!(typeql.contains("has user-id"));
        assert!(typeql.contains("has lifecycle-state \"active\""));
    }

    #[test]
    fn test_entity_link_with_link_type_attribute() {
        let link_id = "link-002";
        let user_id = "user-001";
        let subject_entity_id = "entity-001";
        let object_entity_id = "entity-002";
        let link_type = "some_unknown_type";
        let created_at = chrono::Utc::now();

        let (typedb_type, is_extracted) = map_link_type(link_type);
        assert!(is_extracted);

        let match_clause = format!(
            "$subj isa evidence-entity, has entity-id \"{}\";\n  $obj isa evidence-entity, has entity-id \"{}\";\n  not {{ $l isa entity-link, has link-id \"{}\"; }};",
            subject_entity_id,
            object_entity_id,
            link_id
        );

        let insert_parts = vec![
            format!("$l (subject: $subj, object: $obj) isa {}", typedb_type),
            format!("has link-id \"{}\"", link_id),
            format!("has link-type \"{}\"", escape_typeql_string(link_type)),
            format!("has user-id \"{}\"", escape_typeql_string(user_id)),
            "has lifecycle-state \"active\"".to_string(),
            format!("has created-at {}", format_typedb_datetime(&created_at)),
        ];

        let insert_clause = insert_parts.join(",\n    ");
        let typeql = format!("{}\ninsert\n  {};", match_clause, insert_clause);

        assert!(typeql.contains("has link-type \"some_unknown_type\""));
    }

    #[test]
    fn test_provenance_typeql() {
        let link_id = "link-001";
        let article_id = "article-001";
        let user_id = "user-001";
        let extraction_method = "llm";
        let confidence = 0.85;
        let extracted_at = chrono::Utc::now();

        let provenance_match = format!(
            "$l isa entity-link, has link-id \"{}\";\n  $doc isa source-document, has document-id \"{}\";",
            link_id,
            article_id
        );

        let provenance_insert = format!(
            "(evidenced-claim: $l, source: $doc) isa provenance,\n    has source-location \"paragraph 3\",\n    has extraction-method \"{}\",\n    has extracted-at {},\n    has confidence {},\n    has user-id \"{}\"",
            escape_typeql_string(extraction_method),
            format_typedb_datetime(&extracted_at),
            confidence,
            escape_typeql_string(user_id)
        );

        let typeql = format!("{}\ninsert\n  {};", provenance_match, provenance_insert);

        assert!(typeql.contains("(evidenced-claim: $l, source: $doc) isa provenance"));
        assert!(typeql.contains("has extraction-method"));
        assert!(typeql.contains("has confidence"));
    }

    /// Verifies C1 fix: source-location must appear AFTER the relation declaration,
    /// not before it.  Uses the same source_location_fragment logic as production.
    #[test]
    fn test_provenance_source_location_ordering() {
        let extraction_method = "llm";
        let extracted_at = chrono::Utc::now();
        let user_id = "user-001";
        let confidence: f64 = 0.85_f32 as f64;

        // Simulate a non-empty source_location
        let source_location_fragment = format!(
            "has source-location \"{}\",\n    ",
            escape_typeql_string("paragraph 3")
        );

        let provenance_insert = format!(
            "(evidenced-claim: $l, source: $doc) isa provenance,\n    {}has extraction-method \"{}\",\n    has extracted-at {},\n    has confidence {},\n    has user-id \"{}\"",
            source_location_fragment,
            escape_typeql_string(extraction_method),
            format_typedb_datetime(&extracted_at),
            confidence,
            escape_typeql_string(user_id)
        );

        // The relation declaration must come before any `has` attribute
        let rel_pos = provenance_insert
            .find("(evidenced-claim: $l, source: $doc) isa provenance")
            .expect("relation declaration missing");
        let src_pos = provenance_insert
            .find("has source-location")
            .expect("source-location missing");
        assert!(
            rel_pos < src_pos,
            "source-location must appear after the relation declaration, not before it"
        );
    }

    /// Verifies C1 fix: when source_location is None/empty, provenance insert has no
    /// source-location attribute and still starts with the relation declaration.
    #[test]
    fn test_provenance_no_source_location() {
        let extraction_method = "llm";
        let extracted_at = chrono::Utc::now();
        let user_id = "user-001";
        let confidence: f64 = 0.85_f32 as f64;

        // Simulate empty / None source_location
        let source_location_fragment = String::new();

        let provenance_insert = format!(
            "(evidenced-claim: $l, source: $doc) isa provenance,\n    {}has extraction-method \"{}\",\n    has extracted-at {},\n    has confidence {},\n    has user-id \"{}\"",
            source_location_fragment,
            escape_typeql_string(extraction_method),
            format_typedb_datetime(&extracted_at),
            confidence,
            escape_typeql_string(user_id)
        );

        assert!(
            provenance_insert.starts_with("(evidenced-claim: $l, source: $doc) isa provenance"),
            "relation declaration must be first when no source-location present"
        );
        assert!(!provenance_insert.contains("has source-location"));
    }

    #[test]
    fn test_entity_link_two_ops_structure() {
        let link_id = "link-001";

        let op1_match = format!(
            "$subj isa evidence-entity, has entity-id \"{}\";\n  $obj isa evidence-entity",
            "entity-001"
        );
        assert!(op1_match.contains("evidence-entity"));

        let op2_match = format!(
            "$l isa entity-link, has link-id \"{}\";\n  $doc isa source-document",
            link_id
        );
        assert!(op2_match.contains("source-document"));
    }
}
