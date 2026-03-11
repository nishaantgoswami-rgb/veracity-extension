//! Pending queue for dependency tracking.
//!
//! When an operation depends on another entity that doesn't exist yet,
//! it gets enqueued here. When the dependency is resolved (entity created),
//! the queued operations are returned for execution.

use std::collections::HashMap;
use std::time::Duration;

use chrono::{DateTime, Duration as ChronoDuration, Utc};

use crate::transformer::{TypedbRef, TypeqlOp};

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
        let timeout_dt = ChronoDuration::from_std(timeout).unwrap_or(ChronoDuration::max_value());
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
