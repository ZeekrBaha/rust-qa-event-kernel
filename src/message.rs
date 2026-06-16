//! The unit of delivery: a [`Message`] wraps an [`Event`] with routing and a
//! logical clock (`tick`).

use crate::event::Event;
use crate::ids::{AgentId, EventId};

/// A routable, timestamped event.
///
/// `tick` is a logical clock supplied by the producer; it is the primary key
/// used to order delivery deterministically (see the dispatcher).
///
/// The derived ordering is total and lists `tick` first, so sorting a batch of
/// messages yields a deterministic delivery order that is a pure function of the
/// messages' contents — independent of the order they were pushed, and robust
/// even when two messages share the same `id` but carry different payloads. The
/// field order below (`tick, id, to, from, event`) defines that ordering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Message {
    /// Logical clock value (primary deterministic ordering key).
    pub tick: u64,
    /// Id of this message.
    pub id: EventId,
    /// Intended recipient agent.
    pub to: AgentId,
    /// Sending agent.
    pub from: AgentId,
    /// The payload event (final ordering tiebreaker; makes the key cover the
    /// whole message).
    pub event: Event,
}

impl Message {
    /// Construct a new message.
    pub fn new(id: EventId, from: AgentId, to: AgentId, event: Event, tick: u64) -> Self {
        Self {
            id,
            from,
            to,
            event,
            tick,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Message {
        Message::new(
            EventId(1),
            AgentId(10),
            AgentId(20),
            Event::TestPassed { scenario_id: 5 },
            3,
        )
    }

    #[test]
    fn new_sets_all_fields() {
        let m = sample();
        assert_eq!(m.id, EventId(1));
        assert_eq!(m.from, AgentId(10));
        assert_eq!(m.to, AgentId(20));
        assert_eq!(m.event, Event::TestPassed { scenario_id: 5 });
        assert_eq!(m.tick, 3);
    }

    #[test]
    fn message_is_copy() {
        let m = sample();
        let n = m; // Copy
        assert_eq!(m, n);
    }
}
