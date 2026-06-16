# Implementation Plan — rust-qa-event-kernel

Constitution: `docs/implementation/constitution.md`. Design: `design.md`.
Method: TDD per task (RED → GREEN), then run full suite.

| # | Task | Files | Acceptance test |
|---|------|-------|-----------------|
| 1 | IDs | `src/ids.rs` | newtypes are `Copy/Ord/Hash`; field readable |
| 2 | Event enum | `src/event.rs` | all 6 variants construct + `PartialEq` |
| 3 | Message | `src/message.rs` | builds from ids+event+tick; `Copy` |
| 4 | RingBuffer | `src/ring.rs` | push/pop FIFO; full→`Err`; empty→`None`; overflow; cap 0; wraparound |
| 5 | Outbox | `src/outbox.rs` | push/drain empties; len/is_empty |
| 6 | Agent trait | `src/agent.rs` | a test agent records handled messages |
| 7 | ReplayLog | `src/replay.rs` | record appends; replay reproduces state |
| 8 | DeliveryReceipt + Dispatcher | `src/dispatch.rs` | deterministic order; receipts monotonic; unknown recipient `delivered=false`; empty outbox no panic |
| 9 | Public API | `src/lib.rs` | re-exports; `compile_fail` doctest for receipt forgery; crate docs |
| 10 | Example | `examples/basic_pipeline.rs` | end-to-end pipeline prints results |
| 11 | Benchmark | `examples/benchmark.rs` | 1,000,000 messages, prints messages/sec |
| 12 | Integration tests | `tests/determinism.rs`, `tests/replay.rs` | cross-module determinism + replay equality |
| 13 | README | `README.md` | quickstart, run instructions, design notes |

Test budget target: ≥ 20 unit tests across modules + integration tests + doctests.

Required test cases (from spec):
- deterministic delivery order (insertion order shuffled → same output order)
- ring buffer overflow returns `Err`, never panics
- receipt cannot be forged (`compile_fail` doctest)
- replay yields identical final state
- no panic on empty outbox / empty ring
