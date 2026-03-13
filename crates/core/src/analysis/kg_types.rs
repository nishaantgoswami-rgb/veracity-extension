//! KG pipeline types: Rust representations of rows inserted into the KG bridge tables.
//!
//! These types bridge the existing [`ExtractedFact`] output of the extraction pipeline
//! to the PostgreSQL tables (`extracted_entities`, `entity_links`, `claims`) that the
//! CDC pipeline (Block 3) reads and syncs into TypeDB.

use chrono::Utc;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::types::{ExtractedFact, FactConfidence, HearsayType};

// ---------------------------------------------------------------------------
// KgEntityType
// ---------------------------------------------------------------------------

/// Canonical entity type used throughout the KG pipeline.
///
/// Maps NER labels and user-supplied strings to TypeDB `evidence-entity` subtypes.
/// The mapping follows the extraction-pipeline design doc §2.1.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum KgEntityType {
    /// Maps to TypeDB `person`.
    Person,
    /// Maps to TypeDB `organization`.
    Organization,
    /// Maps to TypeDB `geo-location`.
    GeoLocation,
    /// Maps to TypeDB `event`.
    Event,
    /// Maps to TypeDB `concept`.
    Concept,
    /// Catch-all for entity types not modeled as first-class TypeDB subtypes.
    /// The inner string is the raw label (e.g. "DATE", "MONEY", "weapon").
    /// Maps to the `extracted-entity` TypeDB subtype with `entity-type = inner`.
    Other(String),
}

impl KgEntityType {
    /// Parse a NER label or free-form entity type string into a [`KgEntityType`].
    ///
    /// Recognized labels follow the spaCy NER vocabulary and the extraction
    /// pipeline's internal vocabulary.
    pub fn from_label(label: &str) -> Self {
        match label {
            "PERSON" | "person" => Self::Person,
            "ORG" | "organization" => Self::Organization,
            "GPE" | "LOC" | "FAC" | "location" | "geo_location" => Self::GeoLocation,
            "EVENT" | "event" => Self::Event,
            "LAW" | "WORK_OF_ART" | "PRODUCT" | "concept" | "idea" => Self::Concept,
            other => Self::Other(other.to_string()),
        }
    }

    /// The TypeDB entity subtype name for TypeQL insert statements.
    pub fn typedb_subtype(&self) -> &str {
        match self {
            Self::Person => "person",
            Self::Organization => "organization",
            Self::GeoLocation => "geo-location",
            Self::Event => "event",
            Self::Concept => "concept",
            Self::Other(_) => "extracted-entity",
        }
    }

    /// The `entity_type` column value to write to `extracted_entities`.
    pub fn as_pg_str(&self) -> &str {
        match self {
            Self::Person => "person",
            Self::Organization => "organization",
            Self::GeoLocation => "location",
            Self::Event => "event",
            Self::Concept => "concept",
            Self::Other(s) => s.as_str(),
        }
    }
}

// ---------------------------------------------------------------------------
// KgLinkSubtype
// ---------------------------------------------------------------------------

/// TypeDB `entity-link` subtype for a relationship.
///
/// Drives which TypeDB relation subtype the CDC pipeline creates. Typed subtypes
/// encode the relationship semantics; `ExtractedLink` is the catch-all that
/// carries the raw label string.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum KgLinkSubtype {
    /// Maps to TypeDB `affiliation`.
    Affiliation,
    /// Maps to TypeDB `funding`.
    Funding,
    /// Maps to TypeDB `participation`.
    Participation,
    /// Maps to TypeDB `location-link`.
    LocationLink,
    /// Maps to TypeDB `authorship`.
    Authorship,
    /// Maps to TypeDB `ownership`.
    Ownership,
    /// Maps to TypeDB `communication`.
    Communication,
    /// Catch-all for unrecognized relationship labels.
    /// The inner string is the raw link type (stored in `entity_links.link_type`).
    ExtractedLink(String),
}

impl KgLinkSubtype {
    /// Normalize a raw relationship label string into a [`KgLinkSubtype`].
    ///
    /// Recognized labels follow the extraction vocabulary defined in
    /// extraction-pipeline.md §2.2.
    pub fn from_label(label: &str) -> Self {
        match label {
            "employs" | "appointed_by" | "affiliated_with" | "member_of" | "employed_by"
            | "works_for" => Self::Affiliation,
            "funded_by" | "funds" | "financed_by" => Self::Funding,
            "participated_in" | "attended" | "involved_in" => Self::Participation,
            "located_in" | "occurred_at" | "based_in" | "headquartered_in" => Self::LocationLink,
            "authored_by" | "written_by" | "published_by" => Self::Authorship,
            "owns" | "owned_by" | "controls" | "controlled_by" => Self::Ownership,
            "communicated_with" | "contacted" | "met_with" | "testified_against" | "married_to" => {
                Self::Communication
            }
            other => Self::ExtractedLink(other.to_string()),
        }
    }

    /// The TypeDB `entity-link` subtype name for TypeQL insert statements.
    pub fn typedb_subtype(&self) -> &str {
        match self {
            Self::Affiliation => "affiliation",
            Self::Funding => "funding",
            Self::Participation => "participation",
            Self::LocationLink => "location-link",
            Self::Authorship => "authorship",
            Self::Ownership => "ownership",
            Self::Communication => "communication",
            Self::ExtractedLink(_) => "extracted-link",
        }
    }

    /// The `link_subtype` column value for `entity_links`.
    pub fn as_pg_str(&self) -> &str {
        self.typedb_subtype()
    }

    /// The raw `link_type` column value. Only `Some` for [`KgLinkSubtype::ExtractedLink`].
    pub fn raw_link_type(&self) -> Option<&str> {
        match self {
            Self::ExtractedLink(s) => Some(s.as_str()),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------
// KgSourceLocation
// ---------------------------------------------------------------------------

/// Fine-grained provenance pointer used in `source_location` JSONB columns.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KgSourceLocation {
    /// Zero-based index of the sentence within the document.
    pub sentence_index: Option<u32>,
    /// Character offset of the start of the mention within the document.
    pub char_offset_start: Option<u32>,
    /// Character offset of the end of the mention within the document.
    pub char_offset_end: Option<u32>,
}

// ---------------------------------------------------------------------------
// KgEntity
// ---------------------------------------------------------------------------

/// Represents one row to be inserted into `extracted_entities`.
///
/// Produced by the entity extraction stage and the [`fact_to_kg`] conversion.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KgEntity {
    /// Primary key; maps to TypeDB `entity-id` key attribute.
    pub id: Uuid,
    /// Owning user (multi-tenancy boundary).
    pub user_id: Uuid,
    /// Optional workspace scope.
    pub workspace_id: Option<Uuid>,
    /// The article this entity was extracted from.
    pub article_id: Uuid,
    /// Batch identifier grouping all entities from a single pipeline run.
    pub batch_id: Uuid,
    /// Canonical name of the entity.
    pub name: String,
    /// Alternative names / surface forms for the same entity.
    pub aliases: Vec<String>,
    /// Optional free-text description.
    pub description: Option<String>,
    /// TypeDB subtype selector for this entity.
    pub entity_type: KgEntityType,
    /// Lifecycle state; default `"active"`.
    pub lifecycle_state: String,
    /// How the entity was extracted (`"ner_regex"` | `"ner_spacy"` | `"llm_extraction"` | `"user_annotation"`).
    pub extraction_method: String,
    /// Confidence in [0.0, 1.0].
    pub confidence: f64,
    /// Optional fine-grained source location within the document.
    pub source_location: Option<KgSourceLocation>,
    /// When the entity was extracted.
    pub extracted_at: chrono::DateTime<Utc>,
}

// ---------------------------------------------------------------------------
// KgRelation
// ---------------------------------------------------------------------------

/// Represents one row to be inserted into `entity_links`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KgRelation {
    /// Primary key; maps to TypeDB `link-id` key attribute.
    pub id: Uuid,
    /// Owning user (multi-tenancy boundary).
    pub user_id: Uuid,
    /// Optional workspace scope.
    pub workspace_id: Option<Uuid>,
    /// The article this relation was extracted from.
    pub article_id: Uuid,
    /// Batch identifier.
    pub batch_id: Uuid,
    /// FK to `extracted_entities.id` — the source entity.
    pub subject_entity_id: Uuid,
    /// FK to `extracted_entities.id` — the target entity.
    pub object_entity_id: Uuid,
    /// Typed or untyped link subtype.
    pub link_subtype: KgLinkSubtype,
    /// Lifecycle state; default `"active"`.
    pub lifecycle_state: String,
    /// How the relation was extracted.
    pub extraction_method: String,
    /// Confidence in [0.0, 1.0].
    pub confidence: f64,
    /// Optional fine-grained source location.
    pub source_location: Option<KgSourceLocation>,
    /// When the relation was extracted.
    pub extracted_at: chrono::DateTime<Utc>,
}

// ---------------------------------------------------------------------------
// KgClaimType
// ---------------------------------------------------------------------------

/// Claim classification derived from [`ExtractedFact`] hearsay flags and confidence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum KgClaimType {
    /// Direct assertion with named attribution. Maps `claim_type = "attributed_assertion"`.
    AttributedAssertion,
    /// Assertion attributed to anonymous source. Maps `claim_type = "anonymous_assertion"`.
    AnonymousAssertion,
    /// Direct factual claim with no attribution hedge. Maps `claim_type = "factual_assertion"`.
    FactualAssertion,
    /// Claim flagged as hearsay by extraction. Maps `claim_type = "hearsay"`.
    Hearsay,
}

// ---------------------------------------------------------------------------
// KgClaim
// ---------------------------------------------------------------------------

/// KG-aware representation of a row in the `claims` table.
///
/// Maps to three TypeDB operations: a `claim` entity, a `claim-source` relation
/// (linking the claim to its source article), and a `claim-about` relation
/// (linking the claim to its subject entity).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KgClaim {
    /// Primary key; maps to TypeDB `claim-id` key attribute.
    pub id: Uuid,
    /// Owning user (multi-tenancy boundary).
    pub user_id: Uuid,
    /// The article this claim originated from (`claim-source` relation target).
    pub article_id: Uuid,
    /// `"<predicate> <object>"` from [`ExtractedFact`].
    pub claim_text: String,
    /// Classification of this claim.
    pub claim_type: KgClaimType,
    /// Raw subject text (`claim-about` target; resolved to an entity if possible).
    pub subject_text: String,
    /// Resolved entity ID for the subject, if known.
    pub subject_entity_id: Option<Uuid>,
    /// Confidence in [0.0, 1.0].
    pub confidence: f64,
    /// Lifecycle state; default `"active"`.
    pub lifecycle_state: String,
    /// When the claim was extracted.
    pub extracted_at: chrono::DateTime<Utc>,
}

// ---------------------------------------------------------------------------
// fact_to_kg
// ---------------------------------------------------------------------------

/// Derive a [`KgClaimType`] from the hearsay indicators and confidence of an
/// [`ExtractedFact`].
fn derive_claim_type(fact: &ExtractedFact) -> KgClaimType {
    if fact.is_hearsay {
        let has_anonymous = fact.hearsay_indicators.iter().any(|i| {
            i.indicator_type == HearsayType::AnonymousSource
                || i.indicator_type == HearsayType::UnnamedOfficial
        });
        if has_anonymous {
            KgClaimType::AnonymousAssertion
        } else {
            KgClaimType::Hearsay
        }
    } else {
        match fact.confidence {
            FactConfidence::VeryHigh | FactConfidence::High => KgClaimType::AttributedAssertion,
            _ => KgClaimType::FactualAssertion,
        }
    }
}

/// Convert an [`ExtractedFact`] into KG-ready structures.
///
/// Returns:
/// - `subject_entity`: a [`KgEntity`] for `fact.subject` (entity_type defaults to
///   `Other("subject")`; NER-based type refinement happens in the NER layer, not here)
/// - `object_entity`: a [`KgEntity`] for `fact.object`
/// - `claim`: a [`KgClaim`] whose `claim_text` = `"<predicate> <object>"` and
///   `subject_text` = `fact.subject`
///
/// Both entities get `extraction_method = "ner_regex"` and confidence derived from
/// `fact.confidence.score()` normalised to [0.0, 1.0].
pub fn fact_to_kg(
    fact: &ExtractedFact,
    article_id: Uuid,
    user_id: Uuid,
    batch_id: Uuid,
    workspace_id: Option<Uuid>,
) -> (KgEntity, KgEntity, KgClaim) {
    let now = Utc::now();
    let confidence = f64::from(fact.confidence.score()) / 100.0;

    let subject_entity = KgEntity {
        id: Uuid::new_v4(),
        user_id,
        workspace_id,
        article_id,
        batch_id,
        name: fact.subject.clone(),
        aliases: Vec::new(),
        description: None,
        entity_type: KgEntityType::Other("subject".to_string()),
        lifecycle_state: "active".to_string(),
        extraction_method: "ner_regex".to_string(),
        confidence,
        source_location: None,
        extracted_at: now,
    };

    let object_entity = KgEntity {
        id: Uuid::new_v4(),
        user_id,
        workspace_id,
        article_id,
        batch_id,
        name: fact.object.clone(),
        aliases: Vec::new(),
        description: None,
        entity_type: KgEntityType::Other("object".to_string()),
        lifecycle_state: "active".to_string(),
        extraction_method: "ner_regex".to_string(),
        confidence,
        source_location: None,
        extracted_at: now,
    };

    let claim_text = format!("{} {}", fact.predicate, fact.object);
    let claim_type = derive_claim_type(fact);

    let claim = KgClaim {
        id: Uuid::new_v4(),
        user_id,
        article_id,
        claim_text,
        claim_type,
        subject_text: fact.subject.clone(),
        subject_entity_id: None,
        confidence,
        lifecycle_state: "active".to_string(),
        extracted_at: now,
    };

    (subject_entity, object_entity, claim)
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::types::{HearsayIndicator, HearsayType};

    #[test]
    fn test_entity_type_from_label_person() {
        assert_eq!(KgEntityType::from_label("PERSON"), KgEntityType::Person);
        assert_eq!(KgEntityType::from_label("person"), KgEntityType::Person);
    }

    #[test]
    fn test_entity_type_from_label_org() {
        assert_eq!(KgEntityType::from_label("ORG"), KgEntityType::Organization);
        assert_eq!(
            KgEntityType::from_label("organization"),
            KgEntityType::Organization
        );
    }

    #[test]
    fn test_entity_type_from_label_geo() {
        assert_eq!(KgEntityType::from_label("GPE"), KgEntityType::GeoLocation);
        assert_eq!(KgEntityType::from_label("LOC"), KgEntityType::GeoLocation);
        assert_eq!(KgEntityType::from_label("FAC"), KgEntityType::GeoLocation);
        assert_eq!(
            KgEntityType::from_label("location"),
            KgEntityType::GeoLocation
        );
        assert_eq!(
            KgEntityType::from_label("geo_location"),
            KgEntityType::GeoLocation
        );
    }

    #[test]
    fn test_entity_type_from_label_event() {
        assert_eq!(KgEntityType::from_label("EVENT"), KgEntityType::Event);
        assert_eq!(KgEntityType::from_label("event"), KgEntityType::Event);
    }

    #[test]
    fn test_entity_type_from_label_concept() {
        assert_eq!(KgEntityType::from_label("LAW"), KgEntityType::Concept);
        assert_eq!(
            KgEntityType::from_label("WORK_OF_ART"),
            KgEntityType::Concept
        );
        assert_eq!(KgEntityType::from_label("PRODUCT"), KgEntityType::Concept);
        assert_eq!(KgEntityType::from_label("concept"), KgEntityType::Concept);
        assert_eq!(KgEntityType::from_label("idea"), KgEntityType::Concept);
    }

    #[test]
    fn test_entity_type_from_label_other() {
        assert_eq!(
            KgEntityType::from_label("DATE"),
            KgEntityType::Other("DATE".to_string())
        );
    }

    #[test]
    fn test_entity_type_typedb_subtype() {
        assert_eq!(KgEntityType::Person.typedb_subtype(), "person");
        assert_eq!(KgEntityType::Organization.typedb_subtype(), "organization");
        assert_eq!(KgEntityType::GeoLocation.typedb_subtype(), "geo-location");
        assert_eq!(KgEntityType::Event.typedb_subtype(), "event");
        assert_eq!(KgEntityType::Concept.typedb_subtype(), "concept");
        assert_eq!(
            KgEntityType::Other("DATE".to_string()).typedb_subtype(),
            "extracted-entity"
        );
    }

    #[test]
    fn test_link_subtype_from_label() {
        assert_eq!(
            KgLinkSubtype::from_label("employed_by"),
            KgLinkSubtype::Affiliation
        );
        assert_eq!(
            KgLinkSubtype::from_label("funded_by"),
            KgLinkSubtype::Funding
        );
        assert_eq!(
            KgLinkSubtype::from_label("participated_in"),
            KgLinkSubtype::Participation
        );
        assert_eq!(
            KgLinkSubtype::from_label("located_in"),
            KgLinkSubtype::LocationLink
        );
        assert_eq!(
            KgLinkSubtype::from_label("authored_by"),
            KgLinkSubtype::Authorship
        );
        assert_eq!(KgLinkSubtype::from_label("owns"), KgLinkSubtype::Ownership);
        assert_eq!(
            KgLinkSubtype::from_label("married_to"),
            KgLinkSubtype::Communication
        );
        assert_eq!(
            KgLinkSubtype::from_label("investigated_by"),
            KgLinkSubtype::ExtractedLink("investigated_by".to_string())
        );
    }

    #[test]
    fn test_link_subtype_typedb_subtype() {
        assert_eq!(KgLinkSubtype::Affiliation.typedb_subtype(), "affiliation");
        assert_eq!(
            KgLinkSubtype::LocationLink.typedb_subtype(),
            "location-link"
        );
        assert_eq!(
            KgLinkSubtype::ExtractedLink("foo".to_string()).typedb_subtype(),
            "extracted-link"
        );
    }

    #[test]
    fn test_link_subtype_raw_link_type() {
        assert_eq!(
            KgLinkSubtype::ExtractedLink("foo".to_string()).raw_link_type(),
            Some("foo")
        );
        assert_eq!(KgLinkSubtype::Affiliation.raw_link_type(), None);
    }

    fn make_fact(
        subject: &str,
        predicate: &str,
        object: &str,
        is_hearsay: bool,
        confidence: FactConfidence,
        indicators: Vec<HearsayIndicator>,
    ) -> ExtractedFact {
        let mut fact = ExtractedFact::new(subject, predicate, object, "sentence");
        fact.is_hearsay = is_hearsay;
        fact.confidence = confidence;
        fact.hearsay_indicators = indicators;
        fact
    }

    #[test]
    fn test_fact_to_kg_claim_text() {
        let fact = make_fact(
            "Senator Smith",
            "introduced",
            "Bill 2024-456",
            false,
            FactConfidence::High,
            vec![],
        );
        let (_, _, claim) = fact_to_kg(&fact, Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4(), None);
        assert_eq!(claim.claim_text, "introduced Bill 2024-456");
    }

    #[test]
    fn test_fact_to_kg_anonymous_assertion() {
        let fact = make_fact(
            "CEO",
            "announced",
            "merger",
            true,
            FactConfidence::Low,
            vec![HearsayIndicator {
                phrase: "anonymous sources".to_string(),
                indicator_type: HearsayType::AnonymousSource,
            }],
        );
        let (_, _, claim) = fact_to_kg(&fact, Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4(), None);
        assert_eq!(claim.claim_type, KgClaimType::AnonymousAssertion);
    }

    #[test]
    fn test_fact_to_kg_unnamed_official_is_anonymous() {
        let fact = make_fact(
            "CEO",
            "said",
            "something",
            true,
            FactConfidence::Low,
            vec![HearsayIndicator {
                phrase: "officials say".to_string(),
                indicator_type: HearsayType::UnnamedOfficial,
            }],
        );
        let (_, _, claim) = fact_to_kg(&fact, Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4(), None);
        assert_eq!(claim.claim_type, KgClaimType::AnonymousAssertion);
    }

    #[test]
    fn test_fact_to_kg_hearsay_weasel() {
        let fact = make_fact(
            "A",
            "said",
            "B",
            true,
            FactConfidence::Low,
            vec![HearsayIndicator {
                phrase: "some say".to_string(),
                indicator_type: HearsayType::WeaselPhrase,
            }],
        );
        let (_, _, claim) = fact_to_kg(&fact, Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4(), None);
        assert_eq!(claim.claim_type, KgClaimType::Hearsay);
    }

    #[test]
    fn test_fact_to_kg_factual_assertion_medium_confidence() {
        let fact = make_fact(
            "President",
            "signed",
            "bill",
            false,
            FactConfidence::Medium,
            vec![],
        );
        let (_, _, claim) = fact_to_kg(&fact, Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4(), None);
        assert_eq!(claim.claim_type, KgClaimType::FactualAssertion);
    }

    #[test]
    fn test_fact_to_kg_attributed_assertion_high_confidence() {
        let fact = make_fact(
            "Director",
            "confirmed",
            "deal",
            false,
            FactConfidence::High,
            vec![],
        );
        let (_, _, claim) = fact_to_kg(&fact, Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4(), None);
        assert_eq!(claim.claim_type, KgClaimType::AttributedAssertion);
    }

    #[test]
    fn test_fact_to_kg_attributed_assertion_very_high_confidence() {
        let fact = make_fact(
            "Source",
            "stated",
            "fact",
            false,
            FactConfidence::VeryHigh,
            vec![],
        );
        let (_, _, claim) = fact_to_kg(&fact, Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4(), None);
        assert_eq!(claim.claim_type, KgClaimType::AttributedAssertion);
    }

    #[test]
    fn test_fact_to_kg_confidence_normalised() {
        let fact = make_fact("A", "said", "B", false, FactConfidence::High, vec![]);
        let (subj, obj, _) =
            fact_to_kg(&fact, Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4(), None);
        assert!((subj.confidence - 0.8).abs() < f64::EPSILON);
        assert!((obj.confidence - 0.8).abs() < f64::EPSILON);
    }

    #[test]
    fn test_fact_to_kg_subject_text() {
        let fact = make_fact(
            "Senator Smith",
            "introduced",
            "Bill",
            false,
            FactConfidence::Medium,
            vec![],
        );
        let (_, _, claim) = fact_to_kg(&fact, Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4(), None);
        assert_eq!(claim.subject_text, "Senator Smith");
    }
}
