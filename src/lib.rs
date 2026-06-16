//! # rust-qa-event-kernel
//!
//! A deterministic, single-threaded event/message kernel for QA automation and
//! AI-agent evaluation pipelines. `std`-only, zero dependencies, no `unsafe`.
//!
//! Producers emit [`Event`]s wrapped in [`Message`]s into an [`Outbox`]. A
//! [`Dispatcher`] drains the outbox, orders messages deterministically, stages
//! them through a fixed-capacity [`RingBuffer`], delivers each to the registered
//! [`Agent`], issues an unforgeable [`DeliveryReceipt`], and records the delivery
//! into a [`ReplayLog`] that can reproduce the exact same final state.
//!
//! ## Quick example
//!
//! ```
//! use rust_qa_event_kernel::*;
//! use std::cell::RefCell;
//! use std::rc::Rc;
//!
//! struct Counter { seen: Rc<RefCell<u32>> }
//! impl Agent for Counter {
//!     fn handle(&mut self, _m: &Message) { *self.seen.borrow_mut() += 1; }
//! }
//!
//! let seen = Rc::new(RefCell::new(0));
//! let mut dispatcher = Dispatcher::new(16).unwrap();
//! dispatcher.register(AgentId(1), Box::new(Counter { seen: Rc::clone(&seen) }));
//!
//! let mut outbox = Outbox::new();
//! outbox.push(Message::new(
//!     EventId(1), AgentId(0), AgentId(1),
//!     Event::TestPassed { scenario_id: 42 }, 0,
//! ));
//!
//! let receipts = dispatcher.dispatch(&mut outbox);
//! assert_eq!(receipts.len(), 1);
//! assert!(receipts[0].delivered());
//! assert_eq!(*seen.borrow(), 1);
//! ```
//!
//! ## Receipts are unforgeable
//!
//! A [`DeliveryReceipt`] can only be produced by the dispatcher. Its fields are
//! private and it has no public constructor, so outside code cannot build one.
//!
//! Constructing one via a struct literal does not compile:
//!
//! ```compile_fail
//! use rust_qa_event_kernel::{DeliveryReceipt, EventId, AgentId};
//! // error[E0451]: fields `seq`, `message_id`, ... are private
//! let forged = DeliveryReceipt {
//!     seq: 0,
//!     message_id: EventId(1),
//!     from: AgentId(0),
//!     to: AgentId(1),
//!     tick: 0,
//!     delivered: true,
//! };
//! ```
//!
//! And there is no public constructor to call:
//!
//! ```compile_fail
//! use rust_qa_event_kernel::DeliveryReceipt;
//! // error[E0599]: no function or associated item named `new` found
//! let forged = DeliveryReceipt::new();
//! ```

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod agent;
mod dispatch;
mod event;
mod ids;
mod message;
mod outbox;
mod replay;
mod ring;

pub use agent::Agent;
pub use dispatch::{DeliveryReceipt, Dispatcher};
pub use event::Event;
pub use ids::{AgentId, EventId};
pub use message::Message;
pub use outbox::Outbox;
pub use replay::ReplayLog;
pub use ring::RingBuffer;
