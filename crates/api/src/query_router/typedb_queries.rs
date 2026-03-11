//! TypeDB Read Query Functions
//!
//! Implements all 11 read query functions for the knowledge graph.
//! Each function acquires a read transaction, builds a user-scoped TypeQL query
//! via QueryBuilder, executes it, and returns a typed Rust struct.

use veracity_typedb::{QueryBuilder, TypeDbPool};

use crate::query_router::QueryRouterError;

pub mod result_types {
    use serde::Serialize;

    #[derive(Debug, Clone, Serialize)]
    pub struct EntityResult {
        pub entity_id: String,
        pub name: String,
        pub entity_type: Option<String>,
        pub first_seen: Option<String>,
        pub last_seen: Option<String>,
        pub lifecycle_state: String,
    }

    #[derive(Debug, Clone, Serialize)]
    pub struct RelationshipResult {
        pub link_entity_id: String,
        pub link_entity_name: String,
        pub link_entity_type: String,
        pub relationship_type: Option<String>,
    }

    #[derive(Debug, Clone, Serialize)]
    pub struct EvidenceItem {
        pub entity_id: String,
        pub name: String,
        pub entity_type: Option<String>,
        pub lifecycle_state: String,
    }

    #[derive(Debug, Clone, Serialize)]
    pub struct TheoryItem {
        pub theory_id: String,
        pub theory_text: String,
        pub theory_status: Option<String>,
        pub confidence_score: Option<f64>,
    }

    #[derive(Debug, Clone, Serialize)]
    pub struct TheoryEvidenceLinkResult {
        pub evidence_entity_id: String,
        pub evidence_name: String,
        pub qualification: String,
    }

    #[derive(Debug, Clone, Serialize)]
    pub struct CitationNode {
        pub document_id: String,
        pub title: Option<String>,
        pub source_url: Option<String>,
        pub cited_documents: Vec<CitationNode>,
    }

    #[derive(Debug, Clone, Serialize)]
    pub struct LifecycleEvent {
        pub event_type: String,
        pub transitioned_at: Option<String>,
        pub transition_reason: Option<String>,
    }

    #[derive(Debug, Clone, Serialize)]
    pub struct TheoryRelationshipResult {
        pub related_theory_id: String,
        pub related_theory_text: String,
        pub relationship_type: String,
    }

    #[derive(Debug, Clone, Serialize)]
    pub struct CorroborationResult {
        pub source_document_id: Option<String>,
        pub publisher: Option<String>,
        pub source_count: i64,
    }

    #[derive(Debug, Clone, Serialize)]
    pub struct SinglePointOfOriginResult {
        pub link_id: String,
        pub is_single_origin: bool,
    }

    #[derive(Debug, Clone, Serialize)]
    pub struct CascadingNegationResult {
        pub affected_entity_id: String,
        pub blast_radius: i64,
    }
}

pub use result_types::*;

/// Fetch a single entity by ID with full attribute set.
/// Query 4.1 from the spec.
pub async fn fetch_entity(
    typedb: &TypeDbPool,
    entity_id: &str,
    user_id: &str,
) -> Result<EntityResult, QueryRouterError> {
    let tx = typedb
        .read_transaction()
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let query = QueryBuilder::for_user(user_id).fetch_query(
        &format!(
            "$e isa evidence-entity, has entity-id \"{}\", has user-id $uid;",
            entity_id
        ),
        "$e: entity-id, name, entity-type, created-at, lifecycle-state;",
    );

    let row = tx
        .execute_one(&query)
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    match row {
        Some(row) => Ok(EntityResult {
            entity_id: row.get_string("entity-id").unwrap_or_default(),
            name: row.get_string("name").unwrap_or_default(),
            entity_type: row.get_string("entity-type"),
            first_seen: row.get_datetime("created-at"),
            last_seen: None,
            lifecycle_state: row.get_string("lifecycle-state").unwrap_or_default(),
        }),
        None => Err(QueryRouterError::TypeDB(format!(
            "Entity not found: {}",
            entity_id
        ))),
    }
}

/// Fetch direct relationships (entity-links) for an entity.
/// Query 4.2 from the spec.
pub async fn fetch_direct_relationships(
    typedb: &TypeDbPool,
    entity_id: &str,
    user_id: &str,
) -> Result<Vec<RelationshipResult>, QueryRouterError> {
    let tx = typedb
        .read_transaction()
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let query = QueryBuilder::for_user(user_id).fetch_query(
        &format!(
            "$e isa evidence-entity, has entity-id \"{}\", has user-id $uid; \
             $link isa entity-link, has user-id $uid, has link-id $lid; \
             ($link, $e); \
             $other isa evidence-entity, has entity-id $other_id, has name $other_name; \
             ($link, $other);",
            entity_id
        ),
        "$link: link-id, link-type, lifecycle-state; \
         $other: entity-id, name;",
    );

    let result = tx
        .execute(&query)
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let relationships: Vec<RelationshipResult> = result
        .rows
        .into_iter()
        .map(|row| RelationshipResult {
            link_entity_id: row.get_string("link-id").unwrap_or_default(),
            link_entity_name: row.get_string("name").unwrap_or_default(),
            link_entity_type: "entity-link".to_string(),
            relationship_type: row.get_string("link-type"),
        })
        .collect();

    Ok(relationships)
}

/// Fetch all evidence referenced in a workspace.
/// Query 4.3 from the spec.
pub async fn fetch_workspace_evidence(
    typedb: &TypeDbPool,
    workspace_id: &str,
    user_id: &str,
) -> Result<Vec<EvidenceItem>, QueryRouterError> {
    let tx = typedb
        .read_transaction()
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let query = QueryBuilder::for_user(user_id).fetch_query(
        &format!(
            "$w isa workspace, has workspace-id \"{}\", has user-id $uid; \
             $ref isa workspace-evidence-ref (workspace: $w, referenced-evidence: $ev), has user-id $uid; \
             $ev isa evidence-entity, has entity-id $eid, has name $ename, has lifecycle-state $state;",
            workspace_id
        ),
        "$ev: entity-id, name, entity-type, lifecycle-state;",
    );

    let result = tx
        .execute(&query)
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let evidence: Vec<EvidenceItem> = result
        .rows
        .into_iter()
        .map(|row| EvidenceItem {
            entity_id: row.get_string("entity-id").unwrap_or_default(),
            name: row.get_string("name").unwrap_or_default(),
            entity_type: row.get_string("entity-type"),
            lifecycle_state: row.get_string("lifecycle-state").unwrap_or_default(),
        })
        .collect();

    Ok(evidence)
}

/// Fetch all working theories for a workspace.
/// Query 4.4 from the spec.
pub async fn fetch_working_theories(
    typedb: &TypeDbPool,
    workspace_id: &str,
    user_id: &str,
) -> Result<Vec<TheoryItem>, QueryRouterError> {
    let tx = typedb
        .read_transaction()
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let query = QueryBuilder::for_user(user_id).fetch_query(
        &format!(
            "$t isa working-theory, has workspace-id \"{}\", has user-id $uid, has theory-id $tid, has theory-text $text, has theory-status $status;",
            workspace_id
        ),
        "$t: theory-id, theory-text, theory-status;",
    );

    let result = tx
        .execute(&query)
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let theories: Vec<TheoryItem> = result
        .rows
        .into_iter()
        .map(|row| TheoryItem {
            theory_id: row.get_string("theory-id").unwrap_or_default(),
            theory_text: row.get_string("theory-text").unwrap_or_default(),
            theory_status: row.get_string("theory-status"),
            confidence_score: None,
        })
        .collect();

    Ok(theories)
}

/// Fetch evidence linked to a theory with their qualification.
/// Query 4.5 from the spec.
pub async fn fetch_theory_evidence_links(
    typedb: &TypeDbPool,
    theory_id: &str,
    user_id: &str,
) -> Result<Vec<TheoryEvidenceLinkResult>, QueryRouterError> {
    let tx = typedb
        .read_transaction()
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let query = QueryBuilder::for_user(user_id).fetch_query(
        &format!(
            "$t isa working-theory, has theory-id \"{}\", has user-id $uid; \
             $link isa theory-evidence-link (theory: $t, evidence: $ev), has user-id $uid, has qualification $qual; \
             $ev isa evidence-entity, has entity-id $eid, has name $ename;",
            theory_id
        ),
        "$ev: entity-id, name; \
         $link: qualification;",
    );

    let result = tx
        .execute(&query)
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let links: Vec<TheoryEvidenceLinkResult> = result
        .rows
        .into_iter()
        .map(|row| TheoryEvidenceLinkResult {
            evidence_entity_id: row.get_string("entity-id").unwrap_or_default(),
            evidence_name: row.get_string("name").unwrap_or_default(),
            qualification: row.get_string("qualification").unwrap_or_default(),
        })
        .collect();

    Ok(links)
}

/// Fetch the lifecycle history for an entity (supersession, negation, retraction, etc.).
/// Query 4.6 from the spec.
pub async fn fetch_evidence_lifecycle(
    typedb: &TypeDbPool,
    entity_id: &str,
    user_id: &str,
) -> Result<Vec<LifecycleEvent>, QueryRouterError> {
    let tx = typedb
        .read_transaction()
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let query = QueryBuilder::for_user(user_id).fetch_query(
        &format!(
            "$e isa evidence-entity, has entity-id \"{}\", has user-id $uid; \
             {{ $tr isa supersession (superseded-evidence: $e); }} or \
             {{ $tr isa negation (negated-evidence: $e); }} or \
             {{ $tr isa retraction (retracted-evidence: $e); }} or \
             {{ $tr isa fabrication-marker (fabricated-evidence: $e); }} or \
             {{ $tr isa recontextualization (recontextualized-evidence: $e); }}; \
             $tr has transitioned-at $tat, has transition-reason $reason;",
            entity_id
        ),
        "$tr: transitioned-at, transition-reason;",
    );

    let result = tx
        .execute(&query)
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let events: Vec<LifecycleEvent> = result
        .rows
        .into_iter()
        .map(|row| LifecycleEvent {
            event_type: "lifecycle_transition".to_string(),
            transitioned_at: row.get_datetime("transitioned-at"),
            transition_reason: row.get_string("transition-reason"),
        })
        .collect();

    Ok(events)
}

/// Fetch citation graph for a document up to specified depth.
/// Query 4.7 from the spec.
pub async fn fetch_citation_graph(
    typedb: &TypeDbPool,
    document_id: &str,
    depth: u8,
    user_id: &str,
) -> Result<CitationNode, QueryRouterError> {
    let tx = typedb
        .read_transaction()
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let pattern = if depth >= 2 {
        format!(
            "$doc isa source-document, has document-id \"{}\", has user-id $uid; \
             $cite1 isa citation (citing-document: $doc, cited-document: $cited1), has user-id $uid; \
             $cited1 isa source-document, has document-id $cid1, has title $title1, has url $url1; \
             optional {{ \
               $cite2 isa citation (citing-document: $cited1, cited-document: $cited2), has user-id $uid; \
               $cited2 isa source-document, has document-id $cid2, has title $title2, has url $url2; \
             }};",
            document_id
        )
    } else {
        format!(
            "$doc isa source-document, has document-id \"{}\", has user-id $uid; \
             $cite1 isa citation (citing-document: $doc, cited-document: $cited1), has user-id $uid; \
             $cited1 isa source-document, has document-id $cid1, has title $title1, has url $url1;",
            document_id
        )
    };

    let fetch_clause = if depth >= 2 {
        "$cited1: document-id, title, url; \
         $cited2: document-id, title, url;"
    } else {
        "$cited1: document-id, title, url;"
    };

    let query = QueryBuilder::for_user(user_id).fetch_query(&pattern, fetch_clause);

    let result = tx
        .execute(&query)
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let mut cited_documents = Vec::new();
    for row in result.rows {
        let doc_id = row.get_string("document-id").unwrap_or_default();
        if !doc_id.is_empty() {
            cited_documents.push(CitationNode {
                document_id: doc_id,
                title: row.get_string("title"),
                source_url: row.get_string("url"),
                cited_documents: Vec::new(),
            });
        }
    }

    Ok(CitationNode {
        document_id: document_id.to_string(),
        title: None,
        source_url: None,
        cited_documents,
    })
}

/// Run single-point-of-origin inference function.
/// Query 4.8 from the spec.
pub async fn run_single_point_of_origin(
    typedb: &TypeDbPool,
    user_id: &str,
) -> Result<Vec<SinglePointOfOriginResult>, QueryRouterError> {
    let tx = typedb
        .read_transaction()
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let query = QueryBuilder::for_user(user_id).function_call(
        "single_point_of_origin",
        &[user_id],
    );

    let result = tx
        .execute(&query)
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let origins: Vec<SinglePointOfOriginResult> = result
        .rows
        .into_iter()
        .map(|row| SinglePointOfOriginResult {
            link_id: row.get_string("link-id").unwrap_or_default(),
            is_single_origin: true,
        })
        .collect();

    Ok(origins)
}

/// Run cascading-negation inference function.
/// Query 4.9 from the spec.
pub async fn run_cascading_negation(
    typedb: &TypeDbPool,
    negated_entity_id: &str,
    user_id: &str,
) -> Result<Vec<CascadingNegationResult>, QueryRouterError> {
    let tx = typedb
        .read_transaction()
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let query = QueryBuilder::for_user(user_id).function_call(
        "cascading_negation_blast",
        &[negated_entity_id, user_id],
    );

    let result = tx
        .execute(&query)
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let negations: Vec<CascadingNegationResult> = result
        .rows
        .into_iter()
        .map(|row| CascadingNegationResult {
            affected_entity_id: row.get_string("entity-id").unwrap_or_default(),
            blast_radius: row.get_i64("count").unwrap_or(0),
        })
        .collect();

    Ok(negations)
}

/// Fetch theories related to a given theory.
/// Query 4.10 from the spec.
pub async fn fetch_theory_relationships(
    typedb: &TypeDbPool,
    theory_id: &str,
    user_id: &str,
) -> Result<Vec<TheoryRelationshipResult>, QueryRouterError> {
    let tx = typedb
        .read_transaction()
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let query = QueryBuilder::for_user(user_id).fetch_query(
        &format!(
            "$t1 isa working-theory, has theory-id \"{}\", has user-id $uid; \
             $rel isa theory-relationship (primary-theory: $t1, secondary-theory: $t2), has user-id $uid, has relationship-type $rtype; \
             $t2 isa working-theory, has theory-id $t2id, has theory-text $t2text;",
            theory_id
        ),
        "$t2: theory-id, theory-text; \
         $rel: relationship-type;",
    );

    let result = tx
        .execute(&query)
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let relationships: Vec<TheoryRelationshipResult> = result
        .rows
        .into_iter()
        .map(|row| TheoryRelationshipResult {
            related_theory_id: row.get_string("theory-id").unwrap_or_default(),
            related_theory_text: row.get_string("theory-text").unwrap_or_default(),
            relationship_type: row.get_string("relationship-type").unwrap_or_default(),
        })
        .collect();

    Ok(relationships)
}

/// Fetch corroboration count for an entity-link (provenance sources).
/// Query 4.11 from the spec.
pub async fn fetch_corroboration_count(
    typedb: &TypeDbPool,
    link_id: &str,
    user_id: &str,
) -> Result<CorroborationResult, QueryRouterError> {
    let tx = typedb
        .read_transaction()
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let query = QueryBuilder::for_user(user_id).match_query(
        &format!(
            "$link isa entity-link, has link-id \"{}\", has user-id $uid; \
             $prov isa provenance (evidenced-claim: $link, source: $src), has user-id $uid; \
             $src isa source-document, has document-id $docid, has publisher $pub;",
            link_id
        ),
    );

    let result = tx
        .execute(&query)
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let source_count = result.rows.len() as i64;

    let first_row = result.rows.into_iter().next();
    match first_row {
        Some(row) => Ok(CorroborationResult {
            source_document_id: row.get_string("document-id"),
            publisher: row.get_string("publisher"),
            source_count,
        }),
        None => Ok(CorroborationResult {
            source_document_id: None,
            publisher: None,
            source_count: 0,
        }),
    }
}
