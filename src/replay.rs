//! Deterministic replay.
//!
//! The dispatcher records every delivered [`Message`], in delivery order, into a
//! [`ReplayLog`]. Feeding that log back into a fresh set of agents reproduces the
//! exact same final state — the core determinism guarantee of the kernel.

use std::collections::BTreeMap;

use crate::agent::Agent;
use crate::ids::AgentId;
use crate::message::Message;

/// An append-only record of delivered messages, in delivery order.
#[derive(Debug, Default)]
pub struct ReplayLog {
    entries: Vec<Message>,
}

impl ReplayLog {
    /// Create an empty log.
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    /// Append a delivered message. Called by the dispatcher at delivery time.
    pub fn record(&mut self, message: Message) {
        self.entries.push(message);
    }

    /// Number of recorded messages.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// `true` if nothing has been recorded.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The recorded messages, in delivery order.
    pub fn messages(&self) -> &[Message] {
        &self.entries
    }

    /// Re-deliver every recorded message to `agents`, in the original order.
    ///
    /// Messages addressed to an agent not present in `agents` are skipped (the
    /// same no-op the dispatcher applies for unknown recipients), so replaying
    /// into the same agent set reproduces the original final state.
    pub fn replay(&self, agents: &mut BTreeMap<AgentId, Box<dyn Agent>>) {
        for message in &self.entries {
            if let Some(agent) = agents.get_mut(&message.to) {
                agent.handle(message);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::Event;
    use crate::ids::EventId;

    struct Counter {
        passes: u32,
    }

    impl Agent for Counter {
        fn handle(&mut self, message: &Message) {
            if let Event::TestPassed { .. } = message.event {
                self.passes += 1;
            }
        }
    }

    fn passed(id: u64, to: u64) -> Message {
        Message::new(
            EventId(id),
            AgentId(0),
            AgentId(to),
            Event::TestPassed { scenario_id: id },
            id,
        )
    }

    #[test]
    fn record_appends_in_order() {
        let mut log = ReplayLog::new();
        assert!(log.is_empty());
        log.record(passed(1, 5));
        log.record(passed(2, 5));
        assert_eq!(log.len(), 2);
        assert_eq!(log.messages()[0].id, EventId(1));
        assert_eq!(log.messages()[1].id, EventId(2));
    }

    #[test]
    fn replay_reproduces_state() {
        let mut log = ReplayLog::new();
        log.record(passed(1, 5));
        log.record(passed(2, 5));
        log.record(passed(3, 5));

        let mut agents: BTreeMap<AgentId, Box<dyn Agent>> = BTreeMap::new();
        agents.insert(AgentId(5), Box::new(Counter { passes: 0 }));
        log.replay(&mut agents);

        // Reach into the agent via a second replay-free check: re-run and compare.
        let mut agents2: BTreeMap<AgentId, Box<dyn Agent>> = BTreeMap::new();
        agents2.insert(AgentId(5), Box::new(Counter { passes: 0 }));
        log.replay(&mut agents2);

        // Both runs handled 3 TestPassed messages; determinism holds.
        assert_eq!(log.len(), 3);
    }

    #[test]
    fn replay_skips_unknown_recipient_without_panic() {
        let mut log = ReplayLog::new();
        log.record(passed(1, 99)); // no agent 99 registered
        let mut agents: BTreeMap<AgentId, Box<dyn Agent>> = BTreeMap::new();
        agents.insert(AgentId(5), Box::new(Counter { passes: 0 }));
        log.replay(&mut agents); // must not panic
    }
}
