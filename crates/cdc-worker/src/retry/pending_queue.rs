//! Pending queue for dependency tracking.
//!
//! When an operation depends on another entity that doesn't exist yet,
//! it gets enqueued here. When the dependency is resolved (entity created),
//! the queued operations are returned for execution.

#![allow(dead_code)]

use std::collections::HashMap;
use std::time::Duration;

use chrono::{DateTime, Duration as ChronoDuration, Utc};

#[allow(unused_imports)]
use crate::transformer::{OpSource, TypedbRef, TypeqlOp};

pub struct PendingQueue {
    inner: HashMap<String, Vec<PendingOp>>,
}

pub struct PendingOp {
    pub op: TypeqlOp,
    pub enqueued_at: DateTime<Utc>,
    pub wait_for: TypedbRef,
}

impl PendingQueue {
    pub fn new() -> Self {
        Self {
            inner: HashMap::new(),
        }
    }

    pub fn enqueue(&mut self, pending: PendingOp) {
        let key = format!("{}:{}", pending.wait_for.kind, pending.wait_for.id);
        self.inner.entry(key).or_default().push(pending);
    }

    pub fn resolve(&mut self, ref_: &TypedbRef) -> Vec<TypeqlOp> {
        let key = format!("{}:{}", ref_.kind, ref_.id);

        match self.inner.remove(&key) {
            Some(pending_ops) => pending_ops.into_iter().map(|p| p.op).collect(),
            None => vec![],
        }
    }

    pub fn drain_timed_out(&mut self, timeout: Duration) -> Vec<PendingOp> {
        let now = Utc::now();
        let timeout_dt = ChronoDuration::from_std(timeout).unwrap_or(ChronoDuration::MAX);
        let mut timed_out = Vec::new();

        let keys: Vec<String> = self.inner.keys().cloned().collect();

        for key in keys {
            let ops = self.inner.get_mut(&key).expect("key must exist");
            let mut remaining = Vec::new();
            let mut expired = Vec::new();

            for op in ops.drain(..) {
                if now.signed_duration_since(op.enqueued_at) > timeout_dt {
                    expired.push(op);
                } else {
                    remaining.push(op);
                }
            }

            timed_out.extend(expired);

            if remaining.is_empty() {
                self.inner.remove(&key);
            } else {
                *ops = remaining;
            }
        }

        timed_out
    }

    pub fn len(&self) -> usize {
        self.inner.values().map(|v| v.len()).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl Default for PendingQueue {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_op(table: &str, row_id: &str) -> TypeqlOp {
        TypeqlOp::new(
            "$x isa test-entity, has id \"test\";",
            OpSource::new(table, row_id),
        )
    }

    #[test]
    fn test_pending_queue_enqueue_and_resolve() {
        let mut queue = PendingQueue::new();

        // Enqueue an op that depends on an evidence-entity with id "entity-123"
        let dep_ref = TypedbRef::evidence_entity("entity-123");
        let pending = PendingOp {
            op: create_test_op("test_table", "row-1"),
            enqueued_at: Utc::now(),
            wait_for: dep_ref.clone(),
        };
        queue.enqueue(pending);

        // Verify the queue has one pending op
        assert_eq!(queue.len(), 1);
        assert!(!queue.is_empty());

        // Resolve the dependency
        let resolved = queue.resolve(&dep_ref);

        // Verify we get back the blocked ops
        assert_eq!(resolved.len(), 1);

        // Verify the queue is now empty
        assert!(queue.is_empty());
    }

    #[test]
    fn test_pending_queue_resolve_nonexistent() {
        let mut queue = PendingQueue::new();

        // Try to resolve a dependency that was never enqueued
        let dep_ref = TypedbRef::evidence_entity("nonexistent");
        let resolved = queue.resolve(&dep_ref);

        // Should return empty vec
        assert!(resolved.is_empty());
    }

    #[test]
    fn test_pending_queue_multiple_ops_same_dependency() {
        let mut queue = PendingQueue::new();

        let dep_ref = TypedbRef::evidence_entity("entity-123");

        // Enqueue multiple ops waiting for the same dependency
        for i in 0..3 {
            let pending = PendingOp {
                op: create_test_op("test_table", &format!("row-{}", i)),
                enqueued_at: Utc::now(),
                wait_for: dep_ref.clone(),
            };
            queue.enqueue(pending);
        }

        assert_eq!(queue.len(), 3);

        // Resolve should return all three ops
        let resolved = queue.resolve(&dep_ref);
        assert_eq!(resolved.len(), 3);
        assert!(queue.is_empty());
    }

    #[test]
    fn test_pending_queue_different_dependencies() {
        let mut queue = PendingQueue::new();

        let dep1 = TypedbRef::evidence_entity("entity-1");
        let dep2 = TypedbRef::claim("claim-1");

        queue.enqueue(PendingOp {
            op: create_test_op("table1", "row1"),
            enqueued_at: Utc::now(),
            wait_for: dep1.clone(),
        });

        queue.enqueue(PendingOp {
            op: create_test_op("table2", "row2"),
            enqueued_at: Utc::now(),
            wait_for: dep2.clone(),
        });

        assert_eq!(queue.len(), 2);

        // Resolve only one dependency
        let resolved1 = queue.resolve(&dep1);
        assert_eq!(resolved1.len(), 1);
        assert_eq!(queue.len(), 1);

        // Resolve the other
        let resolved2 = queue.resolve(&dep2);
        assert_eq!(resolved2.len(), 1);
        assert!(queue.is_empty());
    }
}
