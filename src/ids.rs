//! Identifier newtypes for events and agents.
//!
//! Both are transparent `u64` wrappers. They are plain identifiers — not
//! capability tokens — so the inner value is public for ergonomic construction.

/// Identifies a single event/message within a pipeline run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EventId(pub u64);

/// Identifies an agent (a sender or recipient of messages).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AgentId(pub u64);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_id_exposes_inner_value() {
        let id = EventId(42);
        assert_eq!(id.0, 42);
    }

    #[test]
    fn agent_id_is_copy_and_comparable() {
        let a = AgentId(1);
        let b = a; // Copy, not move
        assert_eq!(a, b);
        assert!(AgentId(1) < AgentId(2));
    }

    #[test]
    fn ids_are_orderable_for_deterministic_sorting() {
        let mut ids = [EventId(3), EventId(1), EventId(2)];
        ids.sort();
        assert_eq!(ids, [EventId(1), EventId(2), EventId(3)]);
    }
}
