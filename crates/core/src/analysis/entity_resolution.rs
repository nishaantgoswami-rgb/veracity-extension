//! Within-document entity deduplication.
//!
//! Implements Rules 1–3 from the extraction-pipeline design doc §3.3:
//!
//! 1. **Exact match** — case-insensitive NFC-normalised name comparison.
//! 2. **Substring match** — shorter name is alias of longer when the longer
//!    entity appears earlier in the document.
//! 3. **Jaro-Winkler similarity ≥ 0.92** — fuzzy merge keeping the entity
//!    with more aliases.
//!
//! Cross-document resolution and LLM disambiguation (Rule 4) are out of scope.

use unicode_normalization::UnicodeNormalization;

use super::kg_types::KgEntity;

// ---------------------------------------------------------------------------
// Public result types
// ---------------------------------------------------------------------------

/// Result of within-document entity resolution.
pub struct ResolutionResult {
    /// Deduplicated entities. Aliases are merged. Lower-confidence duplicates removed.
    pub entities: Vec<KgEntity>,
    /// Merge decisions recorded for audit. Each entry describes one merge.
    pub merge_log: Vec<MergeRecord>,
}

/// Records one entity merge for audit purposes.
#[derive(Debug)]
pub struct MergeRecord {
    /// ID of the entity that was kept as canonical.
    pub kept_id: uuid::Uuid,
    /// ID of the entity that was merged (removed).
    pub merged_id: uuid::Uuid,
    /// Which resolution rule triggered this merge.
    pub rule_applied: ResolutionRule,
    /// Confidence of the merged (removed) entity at the time of merging.
    pub confidence: f64,
}

/// Which resolution rule triggered a merge.
#[derive(Debug)]
pub enum ResolutionRule {
    /// Exact name match after NFC normalisation and case-folding.
    ExactMatch,
    /// Shorter name was found to be a substring of the longer name.
    SubstringMatch,
    /// Jaro-Winkler similarity was at or above the merge threshold.
    FuzzyMatch {
        /// The computed Jaro-Winkler similarity score.
        similarity: f64,
    },
}

// ---------------------------------------------------------------------------
// Internal helpers
// ---------------------------------------------------------------------------

/// NFC-normalise and lower-case a name for comparison.
fn normalise(name: &str) -> String {
    name.nfc().collect::<String>().to_lowercase()
}

/// Follow the canonical chain to find the ultimate canonical index.
///
/// This handles transitive merges: if A→B and B→C, `find_root(canonical, A)` returns C.
fn find_root(canonical: &[usize], mut idx: usize) -> usize {
    while canonical[idx] != idx {
        idx = canonical[idx];
    }
    idx
}

// ---------------------------------------------------------------------------
// Public API
// ---------------------------------------------------------------------------

/// Deduplicate a list of [`KgEntity`] candidates extracted from a single document.
///
/// Only within-document rules (Rules 1–3) are applied. Cross-document resolution
/// and LLM disambiguation (Rule 4) are out of scope.
///
/// Merged entities have their aliases appended to the canonical entity.
/// The merge log records every merge decision for audit purposes.
pub fn resolve_within_document(entities: Vec<KgEntity>) -> ResolutionResult {
    let n = entities.len();
    if n == 0 {
        return ResolutionResult {
            entities: Vec::new(),
            merge_log: Vec::new(),
        };
    }

    // canonical[i] = index of the canonical entity for entity i.
    // Initially every entity is its own canonical.
    let mut canonical: Vec<usize> = (0..n).collect();
    let mut merge_log: Vec<MergeRecord> = Vec::new();

    // -----------------------------------------------------------------------
    // Rule 1: Exact match (case-insensitive, NFC-normalised)
    // -----------------------------------------------------------------------
    for i in 0..n {
        if find_root(&canonical, i) != i {
            continue; // already merged
        }
        for j in (i + 1)..n {
            if find_root(&canonical, j) != j {
                continue; // already merged
            }
            if entities[i].entity_type != entities[j].entity_type {
                continue;
            }
            if normalise(&entities[i].name) == normalise(&entities[j].name) {
                let (kept, merged) = if entities[i].confidence >= entities[j].confidence {
                    (i, j)
                } else {
                    (j, i)
                };
                merge_log.push(MergeRecord {
                    kept_id: entities[kept].id,
                    merged_id: entities[merged].id,
                    rule_applied: ResolutionRule::ExactMatch,
                    confidence: entities[merged].confidence,
                });
                canonical[merged] = kept;
            }
        }
    }

    // -----------------------------------------------------------------------
    // Rule 2: Substring match
    // -----------------------------------------------------------------------
    for i in 0..n {
        if find_root(&canonical, i) != i {
            continue;
        }
        for j in (i + 1)..n {
            if find_root(&canonical, j) != j {
                continue;
            }
            if entities[i].entity_type != entities[j].entity_type {
                continue;
            }

            let name_i = entities[i].name.to_lowercase();
            let name_j = entities[j].name.to_lowercase();

            if name_i == name_j {
                continue; // identical — already handled by Rule 1
            }

            let (shorter_idx, longer_idx) = if name_i.len() <= name_j.len() {
                (i, j)
            } else {
                (j, i)
            };

            let shorter = entities[shorter_idx].name.to_lowercase();
            let longer = entities[longer_idx].name.to_lowercase();

            if !longer.contains(shorter.as_str()) {
                continue;
            }

            // Accept only when the longer entity appears earlier (lower sentence_index).
            let longer_appeared_first = match (
                &entities[longer_idx].source_location,
                &entities[shorter_idx].source_location,
            ) {
                (Some(loc_longer), Some(loc_shorter)) => {
                    match (loc_longer.sentence_index, loc_shorter.sentence_index) {
                        (Some(si_longer), Some(si_shorter)) => si_longer < si_shorter,
                        _ => false,
                    }
                }
                _ => false,
            };

            if !longer_appeared_first {
                continue;
            }

            // Longer entity has higher confidence? (required by spec)
            if entities[longer_idx].confidence <= entities[shorter_idx].confidence {
                continue;
            }

            // Merge shorter (A) into longer (B).
            merge_log.push(MergeRecord {
                kept_id: entities[longer_idx].id,
                merged_id: entities[shorter_idx].id,
                rule_applied: ResolutionRule::SubstringMatch,
                confidence: entities[shorter_idx].confidence,
            });
            canonical[shorter_idx] = longer_idx;
        }
    }

    // -----------------------------------------------------------------------
    // Rule 3: Jaro-Winkler similarity ≥ 0.92
    // -----------------------------------------------------------------------
    for i in 0..n {
        if find_root(&canonical, i) != i {
            continue;
        }
        for j in (i + 1)..n {
            if find_root(&canonical, j) != j {
                continue;
            }
            if entities[i].entity_type != entities[j].entity_type {
                continue;
            }

            let similarity = strsim::jaro_winkler(&entities[i].name, &entities[j].name);
            if similarity < 0.92 {
                continue;
            }

            // Keep the entity with more aliases as canonical.
            let (kept, merged) = if entities[i].aliases.len() >= entities[j].aliases.len() {
                (i, j)
            } else {
                (j, i)
            };

            merge_log.push(MergeRecord {
                kept_id: entities[kept].id,
                merged_id: entities[merged].id,
                rule_applied: ResolutionRule::FuzzyMatch { similarity },
                confidence: entities[merged].confidence,
            });
            canonical[merged] = kept;
        }
    }

    // -----------------------------------------------------------------------
    // Build result: flatten canonical, collect aliases from merged entities
    // -----------------------------------------------------------------------

    // Flatten transitive merges so every index points directly to its root.
    let canonical: Vec<usize> = (0..n).map(|i| find_root(&canonical, i)).collect();

    // Collect alias additions: for each merged entity, add its name (and existing
    // aliases) to the canonical entity's alias list.
    let mut alias_additions: std::collections::HashMap<usize, Vec<String>> =
        std::collections::HashMap::new();
    for (idx, &root) in canonical.iter().enumerate() {
        if root != idx {
            alias_additions
                .entry(root)
                .or_default()
                .push(entities[idx].name.clone());
            for alias in &entities[idx].aliases {
                alias_additions.entry(root).or_default().push(alias.clone());
            }
        }
    }

    let mut result_entities = Vec::new();
    for (idx, &root) in canonical.iter().enumerate() {
        if root == idx {
            let mut entity = entities[idx].clone();
            if let Some(new_aliases) = alias_additions.remove(&idx) {
                for alias in new_aliases {
                    if !entity.aliases.contains(&alias) {
                        entity.aliases.push(alias);
                    }
                }
            }
            result_entities.push(entity);
        }
    }

    ResolutionResult {
        entities: result_entities,
        merge_log,
    }
}

// ---------------------------------------------------------------------------
// Label-level dedup for KG nodes
// ---------------------------------------------------------------------------

/// Configuration for label-level entity dedup at KG node creation time.
#[derive(Debug, Clone)]
pub struct DeduplicationConfig {
    /// Jaro-Winkler threshold for fuzzy matching. Default: 0.92.
    pub jw_threshold: f64,
    /// Whether dedup is enabled at all. Default: true.
    pub enabled: bool,
}

impl Default for DeduplicationConfig {
    fn default() -> Self {
        Self {
            jw_threshold: 0.92,
            enabled: true,
        }
    }
}

/// The kind of match found when checking an incoming label against existing labels.
#[derive(Debug, Clone)]
pub enum LabelMatchKind {
    /// NFC-normalised case-insensitive exact match.
    Exact,
    /// One label is a substring of the other.
    Substring,
    /// Jaro-Winkler similarity at or above the configured threshold.
    Fuzzy { similarity: f64 },
}

/// Result of checking a new label against existing KG node labels.
#[derive(Debug, Clone)]
pub struct LabelMatch {
    /// Index into the `existing_labels` slice that matched.
    pub matched_index: usize,
    /// What kind of match was found.
    pub kind: LabelMatchKind,
}

/// Check whether `new_label` matches any of `existing_labels` using the same
/// three-rule strategy as [`resolve_within_document`]:
///
/// 1. Exact match (NFC-normalised, case-insensitive)
/// 2. Substring containment
/// 3. Jaro-Winkler similarity >= threshold
///
/// Returns the first match found (rules are checked in priority order).
/// `node_type` filtering should be done by the caller before passing labels.
pub fn find_matching_label(
    new_label: &str,
    existing_labels: &[&str],
    config: &DeduplicationConfig,
) -> Option<LabelMatch> {
    if !config.enabled || existing_labels.is_empty() {
        return None;
    }

    let new_norm = normalise(new_label);

    // Rule 1: Exact match
    for (i, existing) in existing_labels.iter().enumerate() {
        if normalise(existing) == new_norm {
            return Some(LabelMatch {
                matched_index: i,
                kind: LabelMatchKind::Exact,
            });
        }
    }

    // Rule 2: Substring match
    for (i, existing) in existing_labels.iter().enumerate() {
        let existing_lower = existing.to_lowercase();
        let new_lower = new_label.to_lowercase();
        if existing_lower != new_lower
            && (existing_lower.contains(&new_lower) || new_lower.contains(&existing_lower))
        {
            return Some(LabelMatch {
                matched_index: i,
                kind: LabelMatchKind::Substring,
            });
        }
    }

    // Rule 3: Jaro-Winkler
    for (i, existing) in existing_labels.iter().enumerate() {
        let similarity = strsim::jaro_winkler(new_label, existing);
        if similarity >= config.jw_threshold {
            return Some(LabelMatch {
                matched_index: i,
                kind: LabelMatchKind::Fuzzy { similarity },
            });
        }
    }

    None
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::kg_types::{KgEntityType, KgSourceLocation};
    use chrono::Utc;
    use uuid::Uuid;

    fn make_entity(name: &str, entity_type: KgEntityType, confidence: f64) -> KgEntity {
        KgEntity {
            id: Uuid::new_v4(),
            user_id: Uuid::new_v4(),
            workspace_id: None,
            article_id: Uuid::new_v4(),
            batch_id: Uuid::new_v4(),
            name: name.to_string(),
            aliases: Vec::new(),
            description: None,
            entity_type,
            lifecycle_state: "active".to_string(),
            extraction_method: "ner_regex".to_string(),
            confidence,
            source_location: None,
            extracted_at: Utc::now(),
        }
    }

    fn make_entity_with_location(
        name: &str,
        entity_type: KgEntityType,
        confidence: f64,
        sentence_index: u32,
    ) -> KgEntity {
        let mut e = make_entity(name, entity_type, confidence);
        e.source_location = Some(KgSourceLocation {
            sentence_index: Some(sentence_index),
            char_offset_start: None,
            char_offset_end: None,
        });
        e
    }

    // -----------------------------------------------------------------------
    // Rule 1: Exact match
    // -----------------------------------------------------------------------

    #[test]
    fn test_rule1_exact_match_merges() {
        let entities = vec![
            make_entity("Barack Obama", KgEntityType::Person, 0.9),
            make_entity("Barack Obama", KgEntityType::Person, 0.6),
        ];
        let result = resolve_within_document(entities);
        assert_eq!(
            result.entities.len(),
            1,
            "two exact-match entities should merge"
        );
        assert_eq!(result.merge_log.len(), 1);
        assert!(matches!(
            result.merge_log[0].rule_applied,
            ResolutionRule::ExactMatch
        ));
    }

    #[test]
    fn test_rule1_case_insensitive() {
        let entities = vec![
            make_entity("barack obama", KgEntityType::Person, 0.9),
            make_entity("Barack Obama", KgEntityType::Person, 0.6),
        ];
        let result = resolve_within_document(entities);
        assert_eq!(result.entities.len(), 1);
    }

    #[test]
    fn test_rule1_keeps_higher_confidence() {
        let high = make_entity("Barack Obama", KgEntityType::Person, 0.9);
        let low = make_entity("Barack Obama", KgEntityType::Person, 0.3);
        let high_id = high.id;
        let result = resolve_within_document(vec![high, low]);
        assert_eq!(result.entities[0].id, high_id);
    }

    #[test]
    fn test_rule1_different_types_not_merged() {
        let entities = vec![
            make_entity("Amazon", KgEntityType::Organization, 0.9),
            make_entity("Amazon", KgEntityType::GeoLocation, 0.8),
        ];
        let result = resolve_within_document(entities);
        assert_eq!(
            result.entities.len(),
            2,
            "different entity types must not merge"
        );
    }

    // -----------------------------------------------------------------------
    // Rule 2: Substring match
    // -----------------------------------------------------------------------

    #[test]
    fn test_rule2_substring_merge() {
        // "Obama" appears at sentence 5 (after "Barack Obama" at sentence 0)
        let long_form = make_entity_with_location("Barack Obama", KgEntityType::Person, 0.9, 0);
        let short_form = make_entity_with_location("Obama", KgEntityType::Person, 0.7, 5);
        let long_id = long_form.id;
        let result = resolve_within_document(vec![long_form, short_form]);
        assert_eq!(result.entities.len(), 1);
        assert_eq!(result.entities[0].id, long_id);
        assert!(result.entities[0].aliases.contains(&"Obama".to_string()));
    }

    #[test]
    fn test_rule2_no_merge_when_short_form_appears_first() {
        // "Obama" at sentence 0, "Barack Obama" at sentence 5 — no merge
        let short_form = make_entity_with_location("Obama", KgEntityType::Person, 0.7, 0);
        let long_form = make_entity_with_location("Barack Obama", KgEntityType::Person, 0.9, 5);
        let result = resolve_within_document(vec![short_form, long_form]);
        assert_eq!(
            result.entities.len(),
            2,
            "short form first → no Rule 2 merge"
        );
    }

    #[test]
    fn test_rule2_different_types_not_merged() {
        let long_form =
            make_entity_with_location("Amazon River", KgEntityType::GeoLocation, 0.9, 0);
        let short_form = make_entity_with_location("Amazon", KgEntityType::Organization, 0.7, 5);
        let result = resolve_within_document(vec![long_form, short_form]);
        assert_eq!(result.entities.len(), 2);
    }

    // -----------------------------------------------------------------------
    // Rule 3: Jaro-Winkler
    // -----------------------------------------------------------------------

    #[test]
    fn test_rule3_fuzzy_merge() {
        // "Barack Obama" and "Barak Obama" are very similar
        let entities = vec![
            make_entity("Barack Obama", KgEntityType::Person, 0.9),
            make_entity("Barak Obama", KgEntityType::Person, 0.7),
        ];
        let result = resolve_within_document(entities);
        assert_eq!(result.entities.len(), 1);
        assert!(matches!(
            result.merge_log[0].rule_applied,
            ResolutionRule::FuzzyMatch { .. }
        ));
    }

    #[test]
    fn test_rule3_dissimilar_not_merged() {
        let entities = vec![
            make_entity("Barack Obama", KgEntityType::Person, 0.9),
            make_entity("Donald Trump", KgEntityType::Person, 0.9),
        ];
        let result = resolve_within_document(entities);
        assert_eq!(result.entities.len(), 2);
    }

    #[test]
    fn test_rule3_different_types_not_merged() {
        // Even high similarity across types must not merge
        let entities = vec![
            make_entity("Barack Obama", KgEntityType::Person, 0.9),
            make_entity("Barack Obama", KgEntityType::Organization, 0.9),
        ];
        // Rule 1 checks type equality and won't merge these (and Rule 3 won't either).
        let result = resolve_within_document(entities);
        assert_eq!(result.entities.len(), 2);
    }

    // -----------------------------------------------------------------------
    // Edge cases
    // -----------------------------------------------------------------------

    #[test]
    fn test_empty_input() {
        let result = resolve_within_document(vec![]);
        assert!(result.entities.is_empty());
        assert!(result.merge_log.is_empty());
    }

    #[test]
    fn test_single_entity_unchanged() {
        let entity = make_entity("Alice", KgEntityType::Person, 1.0);
        let id = entity.id;
        let result = resolve_within_document(vec![entity]);
        assert_eq!(result.entities.len(), 1);
        assert_eq!(result.entities[0].id, id);
        assert!(result.merge_log.is_empty());
    }

    // -----------------------------------------------------------------------
    // find_matching_label tests
    // -----------------------------------------------------------------------

    #[test]
    fn test_label_match_exact() {
        let config = DeduplicationConfig::default();
        let existing = vec!["Barack Obama", "Donald Trump"];
        let result = find_matching_label("barack obama", &existing, &config);
        assert!(result.is_some());
        let m = result.unwrap();
        assert_eq!(m.matched_index, 0);
        assert!(matches!(m.kind, LabelMatchKind::Exact));
    }

    #[test]
    fn test_label_match_substring() {
        let config = DeduplicationConfig::default();
        let existing = vec!["Barack Hussein Obama"];
        let result = find_matching_label("Obama", &existing, &config);
        assert!(result.is_some());
        let m = result.unwrap();
        assert_eq!(m.matched_index, 0);
        assert!(matches!(m.kind, LabelMatchKind::Substring));
    }

    #[test]
    fn test_label_match_fuzzy() {
        let config = DeduplicationConfig::default();
        let existing = vec!["Barack Obama"];
        let result = find_matching_label("Barak Obama", &existing, &config);
        assert!(result.is_some());
        let m = result.unwrap();
        assert!(matches!(m.kind, LabelMatchKind::Fuzzy { .. }));
    }

    #[test]
    fn test_label_match_no_match() {
        let config = DeduplicationConfig::default();
        let existing = vec!["Barack Obama"];
        let result = find_matching_label("Donald Trump", &existing, &config);
        assert!(result.is_none());
    }

    #[test]
    fn test_label_match_disabled() {
        let config = DeduplicationConfig {
            enabled: false,
            ..Default::default()
        };
        let existing = vec!["Barack Obama"];
        let result = find_matching_label("Barack Obama", &existing, &config);
        assert!(result.is_none());
    }

    #[test]
    fn test_label_match_custom_threshold() {
        let config = DeduplicationConfig {
            jw_threshold: 0.99, // very strict
            ..Default::default()
        };
        let existing = vec!["Barack Obama"];
        // "Barak Obama" is similar but not 0.99
        let result = find_matching_label("Barak Obama", &existing, &config);
        assert!(result.is_none());
    }

    #[test]
    fn test_label_match_empty_existing() {
        let config = DeduplicationConfig::default();
        let existing: Vec<&str> = vec![];
        let result = find_matching_label("Barack Obama", &existing, &config);
        assert!(result.is_none());
    }
}
