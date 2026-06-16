//! A small end-to-end QA pipeline.
//!
//! Run with:
//!
//! ```text
//! cargo run --example basic_pipeline
//! ```
//!
//! A "runner" agent receives test-execution requests and an "analyst" agent
//! receives outcomes (passed / failed / bug). The dispatcher delivers everything
//! in deterministic tick order and issues a receipt per message.

use std::cell::RefCell;
use std::rc::Rc;

use rust_qa_event_kernel::*;

/// Tallies what each agent observed, for printing at the end.
#[derive(Default)]
struct Report {
    executions_requested: u32,
    passed: u32,
    failed: u32,
    bugs: u32,
}

struct Runner {
    report: Rc<RefCell<Report>>,
}

impl Agent for Runner {
    fn handle(&mut self, message: &Message) {
        if let Event::TestExecutionRequested { scenario_id } = message.event {
            self.report.borrow_mut().executions_requested += 1;
            println!(
                "  [runner]  executing scenario {scenario_id} (tick {})",
                message.tick
            );
        }
    }
}

struct Analyst {
    report: Rc<RefCell<Report>>,
}

impl Agent for Analyst {
    fn handle(&mut self, message: &Message) {
        let mut r = self.report.borrow_mut();
        match message.event {
            Event::TestPassed { scenario_id } => {
                r.passed += 1;
                println!(
                    "  [analyst] scenario {scenario_id} PASSED (tick {})",
                    message.tick
                );
            }
            Event::TestFailed {
                scenario_id,
                reason_code,
            } => {
                r.failed += 1;
                println!(
                    "  [analyst] scenario {scenario_id} FAILED code={reason_code} (tick {})",
                    message.tick
                );
            }
            Event::BugDetected {
                scenario_id,
                severity,
            } => {
                r.bugs += 1;
                println!(
                    "  [analyst] BUG in scenario {scenario_id} severity={severity} (tick {})",
                    message.tick
                );
            }
            _ => {}
        }
    }
}

const RUNNER: AgentId = AgentId(1);
const ANALYST: AgentId = AgentId(2);
const PRODUCER: AgentId = AgentId(0);

fn main() {
    let report = Rc::new(RefCell::new(Report::default()));

    let mut dispatcher = Dispatcher::new(8).expect("non-zero ring capacity");
    dispatcher.register(
        RUNNER,
        Box::new(Runner {
            report: Rc::clone(&report),
        }),
    );
    dispatcher.register(
        ANALYST,
        Box::new(Analyst {
            report: Rc::clone(&report),
        }),
    );

    // Producer fills the outbox. Note: pushed out of tick order on purpose to
    // show the dispatcher orders delivery deterministically by tick.
    let mut outbox = Outbox::new();
    outbox.push(Message::new(
        EventId(5),
        PRODUCER,
        ANALYST,
        Event::BugDetected {
            scenario_id: 100,
            severity: 8,
        },
        5,
    ));
    outbox.push(Message::new(
        EventId(1),
        PRODUCER,
        RUNNER,
        Event::TestExecutionRequested { scenario_id: 100 },
        1,
    ));
    outbox.push(Message::new(
        EventId(4),
        PRODUCER,
        ANALYST,
        Event::TestFailed {
            scenario_id: 100,
            reason_code: 42,
        },
        4,
    ));
    outbox.push(Message::new(
        EventId(2),
        PRODUCER,
        RUNNER,
        Event::TestExecutionRequested { scenario_id: 101 },
        2,
    ));
    outbox.push(Message::new(
        EventId(3),
        PRODUCER,
        ANALYST,
        Event::TestPassed { scenario_id: 101 },
        3,
    ));

    println!(
        "Dispatching {} messages (pushed out of order)...",
        outbox.len()
    );
    let receipts = dispatcher.dispatch(&mut outbox);

    println!("\nReceipts (issued only by the dispatcher, in delivery order):");
    for r in &receipts {
        println!(
            "  seq={} msg={} {:?}->{:?} tick={} delivered={}",
            r.seq(),
            r.message_id().0,
            r.from(),
            r.to(),
            r.tick(),
            r.delivered(),
        );
    }

    let r = report.borrow();
    println!(
        "\nSummary: {} executions requested, {} passed, {} failed, {} bugs",
        r.executions_requested, r.passed, r.failed, r.bugs
    );

    // Demonstrate replay: feed the recorded log into a fresh analyst and confirm
    // it reaches the same conclusions.
    println!("\nReplaying recorded log into a fresh analyst...");
    let replay_report = Rc::new(RefCell::new(Report::default()));
    let mut fresh: std::collections::BTreeMap<AgentId, Box<dyn Agent>> =
        std::collections::BTreeMap::new();
    fresh.insert(
        RUNNER,
        Box::new(Runner {
            report: Rc::clone(&replay_report),
        }),
    );
    fresh.insert(
        ANALYST,
        Box::new(Analyst {
            report: Rc::clone(&replay_report),
        }),
    );
    dispatcher.log().replay(&mut fresh);
    let rr = replay_report.borrow();
    println!(
        "Replay summary: {} executions requested, {} passed, {} failed, {} bugs",
        rr.executions_requested, rr.passed, rr.failed, rr.bugs
    );
    assert_eq!(
        (r.executions_requested, r.passed, r.failed, r.bugs),
        (rr.executions_requested, rr.passed, rr.failed, rr.bugs),
        "replay must reproduce the same final state",
    );
    println!("Replay matched original state. ✔");
}
