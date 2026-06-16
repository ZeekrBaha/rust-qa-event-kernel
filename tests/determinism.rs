//! Cross-module determinism: the same outbox contents always produce the same
//! delivery order and the same receipts, regardless of push order.

use std::cell::RefCell;
use std::rc::Rc;

use rust_qa_event_kernel::*;

/// Agent that records the ids of messages it handled, in order.
struct OrderSpy {
    sink: Rc<RefCell<Vec<u64>>>,
}

impl Agent for OrderSpy {
    fn handle(&mut self, message: &Message) {
        self.sink.borrow_mut().push(message.id.0);
    }
}

fn msg(id: u64, tick: u64) -> Message {
    Message::new(
        EventId(id),
        AgentId(0),
        AgentId(1),
        Event::TestExecutionRequested { scenario_id: id },
        tick,
    )
}

/// Build a dispatcher, feed `pushes` in the given order, return the handled-id
/// sequence plus the receipt seq/delivered fields.
fn run(pushes: &[(u64, u64)]) -> (Vec<u64>, Vec<(u64, bool)>) {
    let sink = Rc::new(RefCell::new(Vec::new()));
    let mut d = Dispatcher::new(8).unwrap();
    d.register(
        AgentId(1),
        Box::new(OrderSpy {
            sink: Rc::clone(&sink),
        }),
    );
    let mut ob = Outbox::new();
    for &(id, tick) in pushes {
        ob.push(msg(id, tick));
    }
    let receipts = d.dispatch(&mut ob);
    let order = sink.borrow().clone();
    let r = receipts.iter().map(|x| (x.seq(), x.delivered())).collect();
    (order, r)
}

#[test]
fn same_messages_different_push_order_give_identical_output() {
    let forward = [(1, 1), (2, 2), (3, 3), (4, 4)];
    let shuffled = [(3, 3), (1, 1), (4, 4), (2, 2)];

    let (order_a, receipts_a) = run(&forward);
    let (order_b, receipts_b) = run(&shuffled);

    assert_eq!(order_a, vec![1, 2, 3, 4]);
    assert_eq!(
        order_a, order_b,
        "delivery order must be insertion-independent"
    );
    assert_eq!(receipts_a, receipts_b, "receipts must be identical");
}

#[test]
fn repeated_runs_are_byte_identical() {
    let pushes = [(10, 5), (20, 5), (30, 1), (40, 3)];
    let first = run(&pushes);
    let second = run(&pushes);
    assert_eq!(first, second);
}

#[test]
fn colliding_ids_with_different_payloads_are_still_push_order_independent() {
    // Regression: two messages share (tick, id, to, from) but carry different
    // event payloads. Delivery order must depend only on contents, not push
    // order, so the recorded event sequence must be identical either way.
    fn run(reversed: bool) -> Vec<Event> {
        let sink = Rc::new(RefCell::new(Vec::new()));
        let mut d = Dispatcher::new(8).unwrap();
        let recorder = EventRecorder {
            sink: Rc::clone(&sink),
        };
        d.register(AgentId(1), Box::new(recorder));

        let a = Message::new(
            EventId(5),
            AgentId(0),
            AgentId(1),
            Event::TestPassed { scenario_id: 100 },
            0,
        );
        let b = Message::new(
            EventId(5),
            AgentId(0),
            AgentId(1),
            Event::TestPassed { scenario_id: 200 },
            0,
        );
        let mut ob = Outbox::new();
        if reversed {
            ob.push(b);
            ob.push(a);
        } else {
            ob.push(a);
            ob.push(b);
        }
        d.dispatch(&mut ob);
        sink.borrow().clone()
    }

    assert_eq!(
        run(false),
        run(true),
        "payload tiebreak must remove push-order dependence"
    );
}

/// Records full event payloads in delivery order.
struct EventRecorder {
    sink: Rc<RefCell<Vec<Event>>>,
}

impl Agent for EventRecorder {
    fn handle(&mut self, message: &Message) {
        self.sink.borrow_mut().push(message.event);
    }
}

#[test]
fn order_is_stable_across_many_agents() {
    // Two agents; messages interleaved by tick must still deliver in tick order
    // to each respective agent.
    let sink1 = Rc::new(RefCell::new(Vec::new()));
    let sink2 = Rc::new(RefCell::new(Vec::new()));
    let mut d = Dispatcher::new(16).unwrap();
    d.register(
        AgentId(1),
        Box::new(OrderSpy {
            sink: Rc::clone(&sink1),
        }),
    );
    d.register(
        AgentId(2),
        Box::new(OrderSpy {
            sink: Rc::clone(&sink2),
        }),
    );

    let mut ob = Outbox::new();
    // (id, to, tick)
    let rows = [(1, 1, 4), (2, 2, 1), (3, 1, 2), (4, 2, 3)];
    for (id, to, tick) in rows {
        ob.push(Message::new(
            EventId(id),
            AgentId(0),
            AgentId(to),
            Event::TestPassed { scenario_id: id },
            tick,
        ));
    }
    d.dispatch(&mut ob);

    // Agent 1 got ids 3 (tick2) then 1 (tick4); agent 2 got 2 (tick1) then 4 (tick3).
    assert_eq!(*sink1.borrow(), vec![3, 1]);
    assert_eq!(*sink2.borrow(), vec![2, 4]);
}
