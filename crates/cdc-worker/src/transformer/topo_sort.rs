#![allow(dead_code)]
#![allow(clippy::ptr_arg)]
#![allow(clippy::unnecessary_lazy_evaluations)]
#![allow(clippy::wrong_self_convention)]
#![allow(clippy::double_ended_iterator_last)]
#![allow(clippy::needless_borrow)]

//! Topological sort for TypeQL operations.
//!
//! Implements Kahn's algorithm to order `Vec<TypeqlOp>` by dependency layer.
//! Ensures that operations that depend on other operations are scheduled after
//! their dependencies.

use std::collections::HashMap;

#[allow(unused_imports)]
use crate::transformer::{TypedbRef, TypeqlOp};

/// Topologically sort a list of TypeqlOps using Kahn's algorithm.
///
/// Sets the `layer` field on each op. Returns ops sorted by layer (ascending for inserts,
/// descending for deletes).
///
/// Layer assignments for INSERT operations:
/// - Layer 0: source-document, evidence-entity subtypes, workspace, claim (no TypeDB dependencies)
/// - Layer 1: claim-source (requires claim + source-document), entity-link (requires two evidence-entity)
/// - Layer 2: claim-about (requires claim + evidence-entity), provenance (requires entity-link + source-document)
/// - Layer 3: Lifecycle relations (negation, retraction, etc.) - requires existing entities
///
/// For DELETE operations, the layer order is reversed: relations before entities.
/// Additionally, ALL delete operations run AFTER all insert operations in a batch.
pub fn topo_sort(ops: &mut Vec<TypeqlOp>) {
    if ops.is_empty() {
        return;
    }

    let has_delete = ops.iter().any(|op| op.is_delete);
    let has_insert = ops.iter().any(|op| !op.is_delete);

    if has_delete && has_insert {
        let mut insert_ops: Vec<TypeqlOp> =
            ops.iter().filter(|op| !op.is_delete).cloned().collect();
        let mut delete_ops: Vec<TypeqlOp> = ops.iter().filter(|op| op.is_delete).cloned().collect();

        topo_sort_insert(&mut insert_ops);
        topo_sort_delete(&mut delete_ops);

        ops.clear();
        ops.extend(insert_ops);
        ops.extend(delete_ops);
    } else if has_delete {
        topo_sort_delete(ops);
    } else {
        topo_sort_insert(ops);
    }
}

fn topo_sort_insert(ops: &mut Vec<TypeqlOp>) {
    let mut op_produces: HashMap<String, usize> = HashMap::new();

    for (idx, op) in ops.iter().enumerate() {
        if let Some(ref produces) = op.produces {
            let key = format!("{}:{}", produces.kind, produces.id);
            op_produces.insert(key, idx);
        }
    }

    let mut new_layers: Vec<u32> = vec![0; ops.len()];
    let max_iterations = ops.len();

    for _iteration in 0..max_iterations {
        let mut changed = false;

        for (idx, op) in ops.iter().enumerate() {
            // Handle multiple dependencies (Vec<TypedbRef> instead of Option<TypedbRef>)
            for depends_on in &op.depends_on {
                let key = format!("{}:{}", depends_on.kind, depends_on.id);
                if let Some(&dep_idx) = op_produces.get(&key) {
                    let required_layer = new_layers[dep_idx] + 1;
                    if new_layers[idx] < required_layer {
                        new_layers[idx] = required_layer;
                        changed = true;
                    }
                }
            }
        }

        if !changed {
            break;
        }
    }

    for (idx, op) in ops.iter_mut().enumerate() {
        op.layer = new_layers[idx];
    }

    ops.sort_by_key(|op| op.layer);
}

fn topo_sort_delete(ops: &mut Vec<TypeqlOp>) {
    let mut op_produces: HashMap<String, usize> = HashMap::new();

    for (idx, op) in ops.iter().enumerate() {
        if let Some(ref produces) = op.produces {
            let key = format!("{}:{}", produces.kind, produces.id);
            op_produces.insert(key, idx);
        }
    }

    let mut new_layers: Vec<u32> = vec![0; ops.len()];
    let max_iterations = ops.len();

    for _iteration in 0..max_iterations {
        let mut changed = false;

        for (idx, op) in ops.iter().enumerate() {
            // Handle multiple dependencies (Vec<TypedbRef> instead of Option<TypedbRef>)
            for depends_on in &op.depends_on {
                let key = format!("{}:{}", depends_on.kind, depends_on.id);
                if let Some(&dep_idx) = op_produces.get(&key) {
                    let required_layer = new_layers[dep_idx] + 1;
                    if new_layers[idx] < required_layer {
                        new_layers[idx] = required_layer;
                        changed = true;
                    }
                }
            }
        }

        if !changed {
            break;
        }
    }

    for (idx, op) in ops.iter_mut().enumerate() {
        op.layer = new_layers[idx];
    }

    ops.sort_by(|a, b| b.layer.cmp(&a.layer));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_op(
        id: &str,
        layer: u32,
        produces: Option<TypedbRef>,
        depends_on: Vec<TypedbRef>,
        is_delete: bool,
    ) -> TypeqlOp {
        let mut op = TypeqlOp::new(
            format!("$op{} isa thing;", id),
            crate::transformer::OpSource::new("test", id),
        );
        op.layer = layer;
        op.produces = produces;
        op.depends_on = depends_on;
        op.is_delete = is_delete;
        op
    }

    #[test]
    fn test_topo_sort_insert_entities_before_relations() {
        let mut ops = vec![
            make_op(
                "entity1",
                0,
                Some(TypedbRef::evidence_entity("e1")),
                vec![],
                false,
            ),
            make_op("claim1", 0, Some(TypedbRef::claim("c1")), vec![], false),
            make_op("claim-source", 0, None, vec![TypedbRef::claim("c1")], false),
            make_op(
                "entity-link",
                0,
                None,
                vec![TypedbRef::evidence_entity("e1")],
                false,
            ),
        ];

        topo_sort(&mut ops);

        assert_eq!(ops[0].layer, 0);
        assert_eq!(ops[1].layer, 0);
    }

    #[test]
    fn test_topo_sort_insert_dependencies_respected() {
        let mut ops = vec![
            make_op(
                "entity1",
                0,
                Some(TypedbRef::evidence_entity("e1")),
                vec![],
                false,
            ),
            make_op("claim1", 0, Some(TypedbRef::claim("c1")), vec![], false),
            make_op("claim-source", 0, None, vec![TypedbRef::claim("c1")], false),
        ];

        topo_sort(&mut ops);

        let entity_layer = ops
            .iter()
            .find(|op| op.source.row_id == "entity1")
            .unwrap()
            .layer;
        let claim_layer = ops
            .iter()
            .find(|op| op.source.row_id == "claim1")
            .unwrap()
            .layer;
        let claim_source_layer = ops
            .iter()
            .find(|op| op.source.row_id == "claim-source")
            .unwrap()
            .layer;

        assert_eq!(entity_layer, 0);
        assert_eq!(claim_layer, 0);
        assert!(claim_source_layer >= 1);
    }

    #[test]
    fn test_topo_sort_delete_reverses_order() {
        let mut ops = vec![
            make_op(
                "entity1",
                0,
                Some(TypedbRef::evidence_entity("e1")),
                vec![],
                true,
            ),
            make_op("claim1", 0, Some(TypedbRef::claim("c1")), vec![], true),
            make_op("claim-source", 0, None, vec![TypedbRef::claim("c1")], true),
        ];

        topo_sort(&mut ops);

        let entity_layer = ops
            .iter()
            .find(|op| op.source.row_id == "entity1")
            .unwrap()
            .layer;
        let claim_layer = ops
            .iter()
            .find(|op| op.source.row_id == "claim1")
            .unwrap()
            .layer;
        let claim_source_layer = ops
            .iter()
            .find(|op| op.source.row_id == "claim-source")
            .unwrap()
            .layer;

        assert!(claim_source_layer > entity_layer);
        assert!(claim_source_layer > claim_layer);

        let claim_source_pos = ops
            .iter()
            .position(|op| op.source.row_id == "claim-source")
            .unwrap();
        let entity_pos = ops
            .iter()
            .position(|op| op.source.row_id == "entity1")
            .unwrap();
        let claim_pos = ops
            .iter()
            .position(|op| op.source.row_id == "claim1")
            .unwrap();

        assert!(
            claim_source_pos < entity_pos,
            "claim-source should appear before entity1 in delete order"
        );
        assert!(
            claim_source_pos < claim_pos,
            "claim-source should appear before claim1 in delete order"
        );
    }

    #[test]
    fn test_topo_sort_empty() {
        let mut ops: Vec<TypeqlOp> = vec![];
        topo_sort(&mut ops);
        assert!(ops.is_empty());
    }

    #[test]
    fn test_topo_sort_single_op() {
        let mut ops = vec![make_op(
            "op1",
            0,
            Some(TypedbRef::evidence_entity("e1")),
            vec![],
            false,
        )];
        topo_sort(&mut ops);
        assert_eq!(ops.len(), 1);
    }

    #[test]
    fn test_topo_sort_mixed_operations() {
        let mut ops = vec![
            make_op(
                "entity1",
                0,
                Some(TypedbRef::evidence_entity("e1")),
                vec![],
                false,
            ),
            make_op(
                "entity2",
                0,
                Some(TypedbRef::evidence_entity("e2")),
                vec![],
                true,
            ),
            make_op(
                "link",
                0,
                None,
                vec![TypedbRef::evidence_entity("e1")],
                false,
            ),
        ];

        topo_sort(&mut ops);

        let insert_count = ops.iter().filter(|op| !op.is_delete).count();
        let delete_count = ops.iter().filter(|op| op.is_delete).count();

        assert!(insert_count > 0);
        assert!(delete_count > 0);

        let first_delete_idx = ops.iter().position(|op| op.is_delete);
        let last_insert_idx = ops.iter().rposition(|op| !op.is_delete);

        assert!(
            first_delete_idx.is_some() && last_insert_idx.is_some(),
            "Should have both inserts and deletes"
        );

        assert!(
            first_delete_idx.unwrap() > last_insert_idx.unwrap(),
            "All deletes should be sorted after all inserts"
        );
    }

    #[test]
    fn test_topo_sort_provenance_after_entity_link() {
        let mut ops = vec![
            make_op(
                "entity1",
                0,
                Some(TypedbRef::evidence_entity("e1")),
                vec![],
                false,
            ),
            make_op(
                "entity2",
                0,
                Some(TypedbRef::evidence_entity("e2")),
                vec![],
                false,
            ),
            make_op(
                "entity-link",
                0,
                Some(TypedbRef::entity_link("l1")),
                vec![TypedbRef::evidence_entity("e1")],
                false,
            ),
            make_op(
                "provenance",
                0,
                None,
                vec![TypedbRef::entity_link("l1")],
                false,
            ),
        ];

        topo_sort(&mut ops);

        let entity_link_layer = ops
            .iter()
            .find(|op| op.source.row_id == "entity-link")
            .unwrap()
            .layer;
        let provenance_layer = ops
            .iter()
            .find(|op| op.source.row_id == "provenance")
            .unwrap()
            .layer;

        assert!(provenance_layer > entity_link_layer);
    }
}
