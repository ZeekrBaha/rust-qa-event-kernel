//! Replay equality: replaying a dispatcher's log into a fresh agent set yields
//! the exact same final state as the original run.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use rust_qa_event_kernel::*;

/// Agent that accumulates a small piece of state we can compare across runs:
/// counts of passes, fails, and bugs.
#[derive(Default, Clone, PartialEq, Debug)]
struct Stats {
    passes: u32,
    fails: u32,
    bugs: u32,
}

struct StatsAgent {
    stats: Rc<RefCell<Stats>>,
}

impl Agent for StatsAgent {
    fn handle(&mut self, message: &Message) {
        let mut s = self.stats.borrow_mut();
        match message.event {
            Event::TestPassed { .. } => s.passes += 1,
            Event::TestFailed { .. } => s.fails += 1,
            Event::BugDetected { .. } => s.bugs += 1,
            _ => {}
        }
    }
}

fn workload() -> Vec<Message> {
    vec![
        Message::new(
            EventId(1),
            AgentId(0),
            AgentId(1),
            Event::TestPassed { scenario_id: 1 },
            1,
        ),
        Message::new(
            EventId(2),
            AgentId(0),
            AgentId(1),
            Event::TestFailed {
                scenario_id: 2,
                reason_code: 9,
            },
            2,
        ),
        Message::new(
            EventId(3),
            AgentId(0),
            AgentId(1),
            Event::BugDetected {
                scenario_id: 2,
                severity: 5,
            },
            3,
        ),
        Message::new(
            EventId(4),
            AgentId(0),
            AgentId(1),
            Event::TestPassed { scenario_id: 3 },
            4,
        ),
    ]
}

#[test]
fn replay_reproduces_identical_final_state() {
    // Original run through the dispatcher.
    let original_stats = Rc::new(RefCell::new(Stats::default()));
    let mut d = Dispatcher::new(8).unwrap();
    d.register(
        AgentId(1),
        Box::new(StatsAgent {
            stats: Rc::clone(&original_stats),
        }),
    );
    let mut ob = Outbox::new();
    for m in workload() {
        ob.push(m);
    }
    d.dispatch(&mut ob);
    let original = original_stats.borrow().clone();

    // Replay the recorded log into a fresh agent.
    let replay_stats = Rc::new(RefCell::new(Stats::default()));
    let mut fresh: BTreeMap<AgentId, Box<dyn Agent>> = BTreeMap::new();
    fresh.insert(
        AgentId(1),
        Box::new(StatsAgent {
            stats: Rc::clone(&replay_stats),
        }),
    );
    d.log().replay(&mut fresh);
    let replayed = replay_stats.borrow().clone();

    assert_eq!(
        original, replayed,
        "replay must reproduce the original state"
    );
    assert_eq!(
        original,
        Stats {
            passes: 2,
            fails: 1,
            bugs: 1
        }
    );
}

#[test]
fn replay_is_repeatable() {
    let mut d = Dispatcher::new(8).unwrap();
    d.register(
        AgentId(1),
        Box::new(StatsAgent {
            stats: Rc::new(RefCell::new(Stats::default())),
        }),
    );
    let mut ob = Outbox::new();
    for m in workload() {
        ob.push(m);
    }
    d.dispatch(&mut ob);

    let run_once = || {
        let stats = Rc::new(RefCell::new(Stats::default()));
        let mut agents: BTreeMap<AgentId, Box<dyn Agent>> = BTreeMap::new();
        agents.insert(
            AgentId(1),
            Box::new(StatsAgent {
                stats: Rc::clone(&stats),
            }),
        );
        d.log().replay(&mut agents);
        stats.borrow().clone()
    };

    assert_eq!(
        run_once(),
        run_once(),
        "replay must be deterministic across runs"
    );
}
