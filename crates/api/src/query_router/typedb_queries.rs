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
        pub claim_id: String,
        pub source_document_id: String,
    }

    #[derive(Debug, Clone, Serialize)]
    pub struct CascadingNegationResult {
        pub impacted_theory_id: String,
        pub impacted_theory_text: String,
    }
}

pub use result_types::*;

/// Fetch a single entity by ID with full attribute set.
/// Query 4.1 from the spec.
pub async fn fetch_entity(
    typedb: &TypeDbPool,
    entity_id: &str,
    user_id: &str,
) -> Result<Option<EntityResult>, QueryRouterError> {
    let tx = typedb
        .read_transaction()
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let query = QueryBuilder::for_user_result(user_id)
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?
        .fetch_query(
            &format!(
                "$e isa $etype, has entity-id \"{}\", has user-id $uid;",
                entity_id
            ),
            "$e: entity-id, name, lifecycle-state, created-at; \
             $etype;",
        );

    let row = tx
        .execute_one(&query)
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    match row {
        Some(row) => Ok(Some(EntityResult {
            entity_id: row.get_string("entity-id").unwrap_or_default(),
            name: row.get_string("name").unwrap_or_default(),
            entity_type: row.get_nested("etype", "label"),
            first_seen: row.get_datetime("created-at"),
            last_seen: None,
            lifecycle_state: row.get_string("lifecycle-state").unwrap_or_default(),
        })),
        None => Ok(None),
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

    let query = QueryBuilder::for_user_result(user_id)
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?
        .fetch_query(
            &format!(
                "$e isa evidence-entity, has entity-id \"{}\", has user-id $uid; \
                 {{ $link (subject: $e, object: $other) isa entity-link, has user-id $uid, has link-id $lid, has lifecycle-state $lstate; }} or \
                  {{ $link (object: $e, subject: $other) isa entity-link, has user-id $uid, has link-id $lid, has lifecycle-state $lstate; }}; \
                 $other isa evidence-entity, has user-id $uid, has entity-id $other_id, has name $other_name;",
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

    let query = QueryBuilder::for_user_result(user_id)
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?
        .fetch_query(
            &format!(
                "$w isa workspace, has workspace-id \"{}\", has user-id $uid; \
                 $ref (workspace: $w, referenced-evidence: $ev) isa workspace-evidence-ref, has user-id $uid; \
                 $ev isa evidence-entity, has user-id $uid, has entity-id $eid, has name $ename, has lifecycle-state $state;",
                workspace_id
            ),
            "$ev: entity-id, name, lifecycle-state;",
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
            entity_type: None,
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

    let query = QueryBuilder::for_user_result(user_id)
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?
        .fetch_query(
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

    let query = QueryBuilder::for_user_result(user_id)
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?
        .fetch_query(
            &format!(
                "$t isa working-theory, has theory-id \"{}\", has user-id $uid; \
                 $link (theory: $t, evidence: $ev) isa theory-evidence-link, has user-id $uid, has qualification $qual; \
                 $ev isa evidence-entity, has user-id $uid, has entity-id $eid, has name $ename;",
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

    let query = QueryBuilder::for_user_result(user_id)
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?
        .fetch_query(
            &format!(
                "$e isa evidence-entity, has entity-id \"{}\", has user-id $uid; \
                 {{ $tr (superseded-evidence: $e) isa $trtype, has user-id $uid, has transitioned-at $tat, has transition-reason $reason; }} or \
                  {{ $tr (negated-evidence: $e) isa $trtype, has user-id $uid, has transitioned-at $tat, has transition-reason $reason; }} or \
                  {{ $tr (retracted-evidence: $e) isa $trtype, has user-id $uid, has transitioned-at $tat, has transition-reason $reason; }} or \
                  {{ $tr (fabricated-evidence: $e) isa $trtype, has user-id $uid, has transitioned-at $tat, has transition-reason $reason; }} or \
                  {{ $tr (recontextualized-evidence: $e) isa $trtype, has user-id $uid, has transitioned-at $tat, has transition-reason $reason; }};",
                entity_id
            ),
            "$tr: transitioned-at, transition-reason; \
             $trtype;",
        );

    let result = tx
        .execute(&query)
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let events: Vec<LifecycleEvent> = result
        .rows
        .into_iter()
        .map(|row| {
            let event_type = row
                .get_nested("trtype", "label")
                .unwrap_or_else(|| "lifecycle_transition".to_string());
            LifecycleEvent {
                event_type,
                transitioned_at: row.get_datetime("transitioned-at"),
                transition_reason: row.get_string("transition-reason"),
            }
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
             $cite1 (citing-document: $doc, cited-document: $cited1) isa citation, has user-id $uid; \
             $cited1 isa source-document, has user-id $uid, has document-id $cid1, has title $title1, has url $url1; \
             optional {{ \
               $cite2 (citing-document: $cited1, cited-document: $cited2) isa citation, has user-id $uid; \
               $cited2 isa source-document, has user-id $uid, has document-id $cid2, has title $title2, has url $url2; \
             }};",
            document_id
        )
    } else {
        format!(
            "$doc isa source-document, has document-id \"{}\", has user-id $uid; \
             $cite1 (citing-document: $doc, cited-document: $cited1) isa citation, has user-id $uid; \
             $cited1 isa source-document, has user-id $uid, has document-id $cid1, has title $title1, has url $url1;",
            document_id
        )
    };

    let fetch_clause = if depth >= 2 {
        "$cid1, $title1, $url1, $cid2, $title2, $url2;"
    } else {
        "$cid1, $title1, $url1;"
    };

    let query = QueryBuilder::for_user_result(user_id)
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?
        .fetch_query(&pattern, fetch_clause);

    let result = tx
        .execute(&query)
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let mut cited_documents = Vec::new();
    let mut seen_ids = std::collections::HashSet::new();

    for row in result.rows {
        if depth >= 2 {
            let doc_id = row.get_string("cid1").unwrap_or_default();
            if !doc_id.is_empty() && !seen_ids.contains(&doc_id) {
                seen_ids.insert(doc_id.clone());
                let mut node = CitationNode {
                    document_id: doc_id,
                    title: row.get_string("title1"),
                    source_url: row.get_string("url1"),
                    cited_documents: Vec::new(),
                };

                if let Some(doc_id2) = row.get_string("cid2") {
                    if !doc_id2.is_empty() && !seen_ids.contains(&doc_id2) {
                        seen_ids.insert(doc_id2.clone());
                        node.cited_documents.push(CitationNode {
                            document_id: doc_id2,
                            title: row.get_string("title2"),
                            source_url: row.get_string("url2"),
                            cited_documents: Vec::new(),
                        });
                    }
                }
                cited_documents.push(node);
            }
        } else {
            let doc_id = row.get_string("cid1").unwrap_or_default();
            if !doc_id.is_empty() && !seen_ids.contains(&doc_id) {
                seen_ids.insert(doc_id.clone());
                cited_documents.push(CitationNode {
                    document_id: doc_id,
                    title: row.get_string("title1"),
                    source_url: row.get_string("url1"),
                    cited_documents: Vec::new(),
                });
            }
        }
    }

    Ok(CitationNode {
        document_id: document_id.to_string(),
        title: None,
        source_url: None,
        cited_documents,
    })
}

/// Run single-point-of-origin inference.
/// Query 4.8 from the spec.
/// Uses the TypeDB function `detect_single_point_of_origin`.
pub async fn run_single_point_of_origin(
    typedb: &TypeDbPool,
    user_id: &str,
) -> Result<Vec<SinglePointOfOriginResult>, QueryRouterError> {
    let tx = typedb
        .read_transaction()
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let query = QueryBuilder::for_user_result(user_id)
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?
        .function_call(
            "detect_single_point_of_origin",
            &[&format!("\"{}\"", user_id)],
        );

    let result = tx
        .execute(&query)
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let origins: Vec<SinglePointOfOriginResult> = result
        .rows
        .into_iter()
        .map(|row| {
            let claim_id = row.get_string("claim-id").unwrap_or_default();
            let source_document_id = row.get_string("document-id").unwrap_or_default();
            SinglePointOfOriginResult {
                claim_id,
                source_document_id,
            }
        })
        .collect();

    Ok(origins)
}

/// Run cascading-negation inference function.
/// Query 4.9 from the spec.
///
/// SPEC DEVIATION: The spec acceptance criterion states to use `function_call()`,
/// but the TypeDB function `negation_impacted_theories($negated: evidence-entity)`
/// takes an entity-typed parameter which cannot be passed as a string argument
/// to `function_call()`. This implementation uses an inline match query that
/// replicates the function's logic instead. A follow-up issue should address
/// either modifying the function to accept a string ID or finding an alternative
/// approach.
pub async fn run_cascading_negation(
    typedb: &TypeDbPool,
    negated_entity_id: &str,
    user_id: &str,
) -> Result<Vec<CascadingNegationResult>, QueryRouterError> {
    let tx = typedb
        .read_transaction()
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let query = QueryBuilder::for_user_result(user_id)
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?
        .fetch_query(
            &format!(
                "$negated isa evidence-entity, has entity-id \"{}\", has user-id $uid; \
                 {{ (theory: $t, evidence: $negated) isa theory-evidence-link, has user-id $uid; }} or \
                   {{ $link (subject: $negated, object: $o) isa entity-link, has user-id $uid; \
                  (theory: $t, evidence: $link) isa theory-evidence-link, has user-id $uid; }} or \
                   {{ $link (subject: $s, object: $negated) isa entity-link, has user-id $uid; \
                  (theory: $t, evidence: $link) isa theory-evidence-link, has user-id $uid; }};",
                negated_entity_id
            ),
            "$t: theory-id, theory-text;",
        );

    let result = tx
        .execute(&query)
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let negations: Vec<CascadingNegationResult> = result
        .rows
        .into_iter()
        .map(|row| CascadingNegationResult {
            impacted_theory_id: row.get_string("theory-id").unwrap_or_default(),
            impacted_theory_text: row.get_string("theory-text").unwrap_or_default(),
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

    let query = QueryBuilder::for_user_result(user_id)
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?
        .fetch_query(
            &format!(
                "$t1 isa working-theory, has theory-id \"{}\", has user-id $uid; \
                 {{ $rel (primary-theory: $t1, secondary-theory: $t2) isa theory-relationship, has user-id $uid, has relationship-type $rtype; }} or \
                  {{ $rel (secondary-theory: $t1, primary-theory: $t2) isa theory-relationship, has user-id $uid, has relationship-type $rtype; }}; \
                 $t2 isa working-theory, has user-id $uid, has theory-id $t2id, has theory-text $t2text;",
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

    let query = QueryBuilder::for_user_result(user_id)
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?
        .match_query(&format!(
            "$link isa entity-link, has link-id \"{}\", has user-id $uid; \
             $prov (evidenced-claim: $link, source: $src) isa provenance, has user-id $uid; \
             $src isa source-document, has user-id $uid, has document-id $docid, has publisher $pub;",
            link_id
        ));

    let result = tx
        .execute(&query)
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let source_count = result.rows.len() as i64;

    let first_row = result.rows.into_iter().next();
    match first_row {
        Some(row) => Ok(CorroborationResult {
            source_document_id: row.get_string("docid"),
            publisher: row.get_string("pub"),
            source_count,
        }),
        None => Ok(CorroborationResult {
            source_document_id: None,
            publisher: None,
            source_count: 0,
        }),
    }
}
