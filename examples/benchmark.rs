//! Single-threaded throughput benchmark: push 1,000,000 messages through the
//! dispatcher and print messages/sec.
//!
//! Run (use `--release` for a meaningful number):
//!
//! ```text
//! cargo run --release --example benchmark
//! ```
//!
//! Messages are dispatched in batches sized to the ring buffer so that, by
//! design, the ring never allocates after construction.

use std::time::Instant;

use rust_qa_event_kernel::*;

/// Counts deliveries with negligible per-message work, isolating kernel overhead.
struct Sink {
    count: u64,
}

impl Agent for Sink {
    fn handle(&mut self, _message: &Message) {
        self.count += 1;
    }
}

const TOTAL: u64 = 1_000_000;
const RING_CAPACITY: usize = 1024;
const BATCH: u64 = 1024;
const SINK_ID: AgentId = AgentId(1);

fn main() {
    let mut dispatcher = Dispatcher::new(RING_CAPACITY).expect("non-zero capacity");
    dispatcher.register(SINK_ID, Box::new(Sink { count: 0 }));

    let mut outbox = Outbox::new();
    let start = Instant::now();

    let mut sent: u64 = 0;
    while sent < TOTAL {
        let n = BATCH.min(TOTAL - sent);
        for i in 0..n {
            let id = sent + i;
            outbox.push(Message::new(
                EventId(id),
                AgentId(0),
                SINK_ID,
                Event::TestExecutionRequested { scenario_id: id },
                id,
            ));
        }
        dispatcher.dispatch(&mut outbox);
        sent += n;
    }

    let elapsed = start.elapsed();
    let secs = elapsed.as_secs_f64();
    let per_sec = TOTAL as f64 / secs;

    println!("Dispatched {TOTAL} messages in {:.3?}", elapsed);
    println!("Throughput: {:.0} messages/sec", per_sec);
    println!("Recorded in replay log: {}", dispatcher.log().len());
}
