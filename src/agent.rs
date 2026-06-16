//! The [`Agent`] trait: anything that can receive a delivered [`Message`].
//!
//! Delivery is simply a call to [`Agent::handle`]. Implementors own their state;
//! the kernel never inspects it, which keeps behavior local and testable.

use crate::message::Message;

/// A participant in a pipeline that handles messages routed to it.
pub trait Agent {
    /// Handle one delivered message. Called by the dispatcher, in deterministic
    /// order, for each message addressed to this agent.
    fn handle(&mut self, message: &Message);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::Event;
    use crate::ids::{AgentId, EventId};

    /// Minimal agent that records every event it handled, in order.
    struct Recorder {
        seen: Vec<Event>,
    }

    impl Agent for Recorder {
        fn handle(&mut self, message: &Message) {
            self.seen.push(message.event);
        }
    }

    #[test]
    fn agent_handles_and_records() {
        let mut r = Recorder { seen: Vec::new() };
        let m = Message::new(
            EventId(1),
            AgentId(1),
            AgentId(2),
            Event::TestPassed { scenario_id: 7 },
            0,
        );
        r.handle(&m);
        assert_eq!(r.seen, vec![Event::TestPassed { scenario_id: 7 }]);
    }
}
