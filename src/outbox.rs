//! A staging area for messages a producer wants delivered.
//!
//! The [`Outbox`] is intentionally dumb: producers push messages onto it, and
//! the dispatcher later drains it. Producers never touch the dispatcher or the
//! ring buffer directly.

use crate::message::Message;

/// Holds outgoing messages until the dispatcher drains them.
#[derive(Debug, Default)]
pub struct Outbox {
    messages: Vec<Message>,
}

impl Outbox {
    /// Create an empty outbox.
    pub fn new() -> Self {
        Self {
            messages: Vec::new(),
        }
    }

    /// Queue a message for later dispatch.
    pub fn push(&mut self, message: Message) {
        self.messages.push(message);
    }

    /// Number of queued messages.
    pub fn len(&self) -> usize {
        self.messages.len()
    }

    /// `true` if no messages are queued.
    pub fn is_empty(&self) -> bool {
        self.messages.is_empty()
    }

    /// Remove and return all queued messages, leaving the outbox empty.
    pub fn drain(&mut self) -> Vec<Message> {
        std::mem::take(&mut self.messages)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::Event;
    use crate::ids::{AgentId, EventId};

    fn msg(id: u64) -> Message {
        Message::new(
            EventId(id),
            AgentId(1),
            AgentId(2),
            Event::TestExecutionRequested { scenario_id: id },
            id,
        )
    }

    #[test]
    fn new_outbox_is_empty() {
        let ob = Outbox::new();
        assert!(ob.is_empty());
        assert_eq!(ob.len(), 0);
    }

    #[test]
    fn push_increases_len() {
        let mut ob = Outbox::new();
        ob.push(msg(1));
        ob.push(msg(2));
        assert_eq!(ob.len(), 2);
        assert!(!ob.is_empty());
    }

    #[test]
    fn drain_returns_all_and_empties() {
        let mut ob = Outbox::new();
        ob.push(msg(1));
        ob.push(msg(2));
        let drained = ob.drain();
        assert_eq!(drained.len(), 2);
        assert!(ob.is_empty());
        // Second drain yields nothing — no panic.
        assert!(ob.drain().is_empty());
    }
}
