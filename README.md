# rust-qa-event-kernel

A small but serious **deterministic event/message kernel** for QA automation and
AI-agent evaluation pipelines.

- Rust **stable**, **`std` only**, **zero external dependencies**.
- **`#![forbid(unsafe_code)]`** — no `unsafe` anywhere.
- **Deterministic**: same inputs → same delivery order → same final state → same replay.
- **`DeliveryReceipt` cannot be forged** from outside the crate (proven by a `compile_fail` doctest).
- **`RingBuffer` allocates only once**, at construction — never after.

```text
producers → Outbox → Dispatcher → RingBuffer → Agents
                          │                       │
                          └──────── ReplayLog ◄───┘   (replay reproduces final state)
                          └──────── DeliveryReceipt (issued only by the dispatcher)
```

## Core concepts

| Type | Role |
|------|------|
| `EventId`, `AgentId` | `u64` newtype identifiers |
| `Event` | enum: `TestCaseDiscovered`, `ScenarioGenerated`, `TestExecutionRequested`, `TestPassed`, `TestFailed`, `BugDetected` |
| `Message` | `{ id, from, to, event, tick }` — `tick` is the logical clock used to order delivery |
| `RingBuffer<T>` | fixed-capacity FIFO; `push` → `Err(value)` when full, `pop` → `None` when empty; no alloc after init |
| `Outbox` | staging area producers push outgoing messages into |
| `Agent` | trait with `handle(&mut self, &Message)`; delivery = a call to `handle` |
| `Dispatcher` | drains the outbox, orders deterministically, stages through the ring, delivers to agents |
| `DeliveryReceipt` | unforgeable proof of a delivery; only the dispatcher can issue one |
| `ReplayLog` | ordered record of delivered messages; `replay` reproduces the same final state |

## Why receipts cannot be forged

`DeliveryReceipt` is defined inside the `dispatch` module with **only private
fields** and **no public constructor**. The only code in the whole program that
can build one is the dispatcher itself. Outside code can read a receipt (via
getters) but can never fabricate one. This is enforced at compile time:

```rust,compile_fail
use rust_qa_event_kernel::{DeliveryReceipt, EventId, AgentId};
// Does NOT compile: fields are private.
let forged = DeliveryReceipt {
    seq: 0, message_id: EventId(1), from: AgentId(0),
    to: AgentId(1), tick: 0, delivered: true,
};
```

## Determinism

The dispatcher totally orders each batch by `(tick, message id, recipient,
sender)` before delivery, and uses a `BTreeMap` (not a `HashMap`) for the agent
registry. Delivery order is therefore a pure function of the message contents —
independent of push order, map hashing, or timing. Replaying the `ReplayLog` into
a fresh set of agents reproduces the identical final state.

## Quickstart

Requires a Rust stable toolchain (`rustup` recommended).

```bash
# Run the test suite (unit + integration + doctests, incl. compile_fail).
cargo test

# Run the end-to-end example pipeline.
cargo run --example basic_pipeline

# Run the throughput benchmark (use --release for a real number).
cargo run --release --example benchmark
```

### Example output (`basic_pipeline`)

Messages are pushed out of order; the dispatcher delivers them in `tick` order
and replay reproduces the same state:

```text
  [runner]  executing scenario 100 (tick 1)
  [runner]  executing scenario 101 (tick 2)
  [analyst] scenario 101 PASSED (tick 3)
  [analyst] scenario 100 FAILED code=42 (tick 4)
  [analyst] BUG in scenario 100 severity=8 (tick 5)
...
Replay matched original state. ✔
```

### Benchmark

Sends **1,000,000** messages through the single-threaded dispatcher in batches
sized to the ring buffer (so the ring never reallocates) and prints throughput:

```text
Dispatched 1000000 messages in ~20ms
Throughput: ~50,000,000 messages/sec   (release build, varies by machine)
```

## File tree

```text
rust-qa-event-kernel/
├── Cargo.toml
├── README.md
├── docs/
│   ├── implementation/
│   │   ├── constitution.md        # non-negotiable principles
│   │   ├── design.md              # design & architecture
│   │   ├── implementation-plan.md # task → test mapping
│   │   ├── validation-plan.md     # how it is verified
│   │   ├── validation-report.md   # results
│   │   └── progress.md            # live handoff log
│   └── prompts/
├── src/
│   ├── lib.rs        # public API re-exports, crate docs, compile_fail doctests
│   ├── ids.rs        # EventId, AgentId
│   ├── event.rs      # Event enum
│   ├── message.rs    # Message
│   ├── ring.rs       # RingBuffer<T>
│   ├── outbox.rs     # Outbox
│   ├── agent.rs      # Agent trait
│   ├── replay.rs     # ReplayLog
│   └── dispatch.rs   # Dispatcher + DeliveryReceipt (unforgeable)
├── examples/
│   ├── basic_pipeline.rs
│   └── benchmark.rs
└── tests/
    ├── determinism.rs
    └── replay.rs
```

## Design notes

- **No panics on normal operation.** Empty outbox → empty result; full ring →
  `Err(value)` handed back; unknown recipient → receipt with `delivered=false`,
  still logged.
- **The ring buffer is a bounded staging area.** Correctness does not depend on
  its size — it is flushed when full — only throughput does.
## Limitations / Next steps

`v0.1` is deliberately small. Current limitations, all by design:

- **Single-threaded.** No concurrency, no `async`. The dispatcher runs on one thread.
- **In-memory only.** No persistence; the `ReplayLog` lives in process memory.
- **No serialization.** Messages and the replay log are not (yet) `serde`-able, so
  traces cannot be saved to disk or shipped between processes.
- **No priorities / TTL / backpressure signalling** beyond ring fullness.
- **Receipt forgery via caller `unsafe`.** A consumer can fabricate a
  `DeliveryReceipt` only by writing their own `std::mem::transmute` — i.e. by
  leaving safe Rust in their own code. The crate's guarantee (no construction from
  *safe* outside code) holds; this is outside that boundary.

Candidate next steps (non-goals for `v0.1`): property-based determinism fuzzing,
a `no_std + alloc` feature, an optional `serde` replay trace, and a criterion
throughput-regression gate.

## License

MIT (or your preferred license — set in `Cargo.toml`).
