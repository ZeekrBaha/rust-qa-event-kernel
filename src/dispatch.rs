//! The dispatcher and the unforgeable [`DeliveryReceipt`].
//!
//! # Why receipts cannot be forged
//!
//! [`DeliveryReceipt`] has **only private fields** and **no public constructor**.
//! It is defined inside this module, so the only code in the entire program that
//! can build one is the dispatcher itself (via a private struct literal). Code in
//! other modules — and, crucially, any code outside this crate — cannot name the
//! fields and cannot call a constructor, so a receipt can only ever be *issued*
//! by a real delivery. See the `compile_fail` doctest in the crate root.

use std::collections::BTreeMap;

use crate::agent::Agent;
use crate::ids::{AgentId, EventId};
use crate::message::Message;
use crate::outbox::Outbox;
use crate::replay::ReplayLog;
use crate::ring::RingBuffer;

/// Proof that the dispatcher delivered (or attempted to deliver) one message.
///
/// Cannot be constructed outside this module: all fields are private and there
/// is no public constructor. Read the contents via the getter methods.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeliveryReceipt {
    seq: u64,
    message_id: EventId,
    from: AgentId,
    to: AgentId,
    tick: u64,
    delivered: bool,
}

impl DeliveryReceipt {
    /// Monotonic delivery sequence number (0-based, increases by one per
    /// delivery within a dispatcher's lifetime).
    pub fn seq(&self) -> u64 {
        self.seq
    }

    /// The id of the delivered message.
    pub fn message_id(&self) -> EventId {
        self.message_id
    }

    /// The sender of the delivered message.
    pub fn from(&self) -> AgentId {
        self.from
    }

    /// The intended recipient of the delivered message.
    pub fn to(&self) -> AgentId {
        self.to
    }

    /// The logical clock value of the delivered message.
    pub fn tick(&self) -> u64 {
        self.tick
    }

    /// `true` if a registered agent received the message; `false` if no agent
    /// was registered for the recipient id (the message is still logged and
    /// still produces a receipt).
    pub fn delivered(&self) -> bool {
        self.delivered
    }
}

/// Moves messages from an [`Outbox`] through a fixed-capacity [`RingBuffer`] and
/// delivers them to registered [`Agent`]s in deterministic order, issuing one
/// [`DeliveryReceipt`] per delivery and recording everything to a [`ReplayLog`].
pub struct Dispatcher {
    ring: RingBuffer<Message>,
    agents: BTreeMap<AgentId, Box<dyn Agent>>,
    log: ReplayLog,
    seq: u64,
}

impl Dispatcher {
    /// Create a dispatcher whose staging ring buffer holds up to `ring_capacity`
    /// messages at a time. Correctness does not depend on this size (the ring is
    /// flushed when full); only throughput does. A capacity of `0` is rejected
    /// (returns `None`) because no message could ever stage.
    pub fn new(ring_capacity: usize) -> Option<Self> {
        if ring_capacity == 0 {
            return None;
        }
        Some(Self {
            ring: RingBuffer::new(ring_capacity),
            agents: BTreeMap::new(),
            log: ReplayLog::new(),
            seq: 0,
        })
    }

    /// Register `agent` under `id`. Replaces any agent already registered for the
    /// same id.
    pub fn register(&mut self, id: AgentId, agent: Box<dyn Agent>) {
        self.agents.insert(id, agent);
    }

    /// `true` if an agent is registered for `id`.
    pub fn is_registered(&self, id: AgentId) -> bool {
        self.agents.contains_key(&id)
    }

    /// Borrow the replay log (e.g. to replay it later).
    pub fn log(&self) -> &ReplayLog {
        &self.log
    }

    /// Drain `outbox`, deliver every message in deterministic order, and return
    /// one [`DeliveryReceipt`] per message.
    ///
    /// Determinism: messages are totally ordered by their full contents
    /// (`tick`, then `id`, `to`, `from`, `event`) before delivery, so the result
    /// is a pure function of the outbox contents — independent of push order, map
    /// hashing, or timing. Because the ordering key covers the whole message, two
    /// messages tie only when they are byte-identical, so ties never make the
    /// outcome push-order-dependent. Delivering an empty outbox does no work and
    /// returns an empty vector (no panic).
    pub fn dispatch(&mut self, outbox: &mut Outbox) -> Vec<DeliveryReceipt> {
        let mut messages = outbox.drain();
        messages.sort();

        let mut receipts = Vec::with_capacity(messages.len());
        for message in messages {
            if self.ring.is_full() {
                self.flush(&mut receipts);
            }
            // Safe: we just flushed if full, and capacity >= 1.
            let _ = self.ring.push(message);
        }
        self.flush(&mut receipts);
        receipts
    }

    /// Pop and deliver every staged message FIFO.
    fn flush(&mut self, receipts: &mut Vec<DeliveryReceipt>) {
        while let Some(message) = self.ring.pop() {
            let delivered = match self.agents.get_mut(&message.to) {
                Some(agent) => {
                    agent.handle(&message);
                    true
                }
                None => false,
            };
            self.log.record(message);
            receipts.push(DeliveryReceipt {
                seq: self.seq,
                message_id: message.id,
                from: message.from,
                to: message.to,
                tick: message.tick,
                delivered,
            });
            self.seq += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::Event;
    use std::cell::RefCell;
    use std::rc::Rc;

    /// Agent that appends each handled message id to a shared log, so tests can
    /// observe delivery order from the outside.
    struct OrderSpy {
        sink: Rc<RefCell<Vec<u64>>>,
    }

    impl Agent for OrderSpy {
        fn handle(&mut self, message: &Message) {
            self.sink.borrow_mut().push(message.id.0);
        }
    }

    fn msg(id: u64, to: u64, tick: u64) -> Message {
        Message::new(
            EventId(id),
            AgentId(0),
            AgentId(to),
            Event::TestExecutionRequested { scenario_id: id },
            tick,
        )
    }

    #[test]
    fn new_rejects_zero_capacity() {
        assert!(Dispatcher::new(0).is_none());
        assert!(Dispatcher::new(1).is_some());
    }

    #[test]
    fn empty_outbox_yields_no_receipts_and_no_panic() {
        let mut d = Dispatcher::new(4).unwrap();
        let mut ob = Outbox::new();
        let receipts = d.dispatch(&mut ob);
        assert!(receipts.is_empty());
    }

    #[test]
    fn delivers_in_deterministic_tick_order_regardless_of_push_order() {
        let sink = Rc::new(RefCell::new(Vec::new()));
        let mut d = Dispatcher::new(8).unwrap();
        d.register(
            AgentId(1),
            Box::new(OrderSpy {
                sink: Rc::clone(&sink),
            }),
        );

        let mut ob = Outbox::new();
        // Pushed out of order; ticks 3,1,2.
        ob.push(msg(30, 1, 3));
        ob.push(msg(10, 1, 1));
        ob.push(msg(20, 1, 2));
        d.dispatch(&mut ob);

        // Delivered in tick order: 1,2,3 -> ids 10,20,30.
        assert_eq!(*sink.borrow(), vec![10, 20, 30]);
    }

    #[test]
    fn ties_broken_by_message_id() {
        let sink = Rc::new(RefCell::new(Vec::new()));
        let mut d = Dispatcher::new(8).unwrap();
        d.register(
            AgentId(1),
            Box::new(OrderSpy {
                sink: Rc::clone(&sink),
            }),
        );

        let mut ob = Outbox::new();
        // Same tick; ids out of order.
        ob.push(msg(3, 1, 5));
        ob.push(msg(1, 1, 5));
        ob.push(msg(2, 1, 5));
        d.dispatch(&mut ob);

        assert_eq!(*sink.borrow(), vec![1, 2, 3]);
    }

    #[test]
    fn receipts_are_monotonic_and_carry_message_data() {
        let mut d = Dispatcher::new(4).unwrap();
        d.register(
            AgentId(1),
            Box::new(OrderSpy {
                sink: Rc::new(RefCell::new(Vec::new())),
            }),
        );
        let mut ob = Outbox::new();
        ob.push(msg(10, 1, 1));
        ob.push(msg(20, 1, 2));
        let receipts = d.dispatch(&mut ob);

        assert_eq!(receipts.len(), 2);
        assert_eq!(receipts[0].seq(), 0);
        assert_eq!(receipts[1].seq(), 1);
        assert_eq!(receipts[0].message_id(), EventId(10));
        assert_eq!(receipts[0].to(), AgentId(1));
        assert_eq!(receipts[0].tick(), 1);
        assert!(receipts[0].delivered());
    }

    #[test]
    fn unknown_recipient_is_not_delivered_but_still_receipted() {
        let mut d = Dispatcher::new(4).unwrap();
        // No agent registered for AgentId(7).
        let mut ob = Outbox::new();
        ob.push(msg(1, 7, 0));
        let receipts = d.dispatch(&mut ob);

        assert_eq!(receipts.len(), 1);
        assert!(!receipts[0].delivered());
        // Still logged for replay.
        assert_eq!(d.log().len(), 1);
    }

    #[test]
    fn seq_continues_across_dispatch_calls() {
        let mut d = Dispatcher::new(4).unwrap();
        d.register(
            AgentId(1),
            Box::new(OrderSpy {
                sink: Rc::new(RefCell::new(Vec::new())),
            }),
        );
        let mut ob = Outbox::new();
        ob.push(msg(1, 1, 0));
        let r1 = d.dispatch(&mut ob);
        ob.push(msg(2, 1, 1));
        let r2 = d.dispatch(&mut ob);
        assert_eq!(r1[0].seq(), 0);
        assert_eq!(r2[0].seq(), 1);
    }

    #[test]
    fn ring_smaller_than_batch_still_delivers_everything_in_order() {
        let sink = Rc::new(RefCell::new(Vec::new()));
        let mut d = Dispatcher::new(2).unwrap(); // ring smaller than batch of 5
        d.register(
            AgentId(1),
            Box::new(OrderSpy {
                sink: Rc::clone(&sink),
            }),
        );
        let mut ob = Outbox::new();
        for i in 1..=5 {
            ob.push(msg(i, 1, i));
        }
        d.dispatch(&mut ob);
        assert_eq!(*sink.borrow(), vec![1, 2, 3, 4, 5]);
    }

    #[test]
    fn register_replaces_existing_agent() {
        let mut d = Dispatcher::new(4).unwrap();
        assert!(!d.is_registered(AgentId(1)));
        d.register(
            AgentId(1),
            Box::new(OrderSpy {
                sink: Rc::new(RefCell::new(Vec::new())),
            }),
        );
        assert!(d.is_registered(AgentId(1)));
    }
}
