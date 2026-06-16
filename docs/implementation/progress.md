# Progress — rust-qa-event-kernel

Status: **COMPLETE & VERIFIED (ship-ready).**

## Done + verified

- Toolchain: installed Rust stable 1.96.0 via rustup (minimal).
- Crate scaffolded: `cargo new --lib`. `[dependencies]` empty.
- All 8 modules implemented with embedded unit tests:
  `ids, event, message, ring, outbox, agent, replay, dispatch`.
- `DeliveryReceipt` defined inside `dispatch` with private fields + getters only;
  no public constructor. Unforgeability proven by 2 `compile_fail` doctests.
- `RingBuffer<T>`: fixed capacity, no alloc after init, `push`→`Err` when full,
  `pop`→`None` when empty, capacity-0 safe, wraparound correct.
- `Dispatcher`: drains outbox → total-order sort → ring staging → deterministic
  delivery → per-message receipt → `ReplayLog`.
- Integration tests: `tests/determinism.rs` (4), `tests/replay.rs` (2).
- `examples/basic_pipeline.rs` (end-to-end + replay check) and
  `examples/benchmark.rs` (1M msgs, ≈50M msgs/sec release).
- README + full docs package.
- `#![forbid(unsafe_code)]`, `#![warn(missing_docs)]` — zero warnings.

## Independent refutation → one real bug found & fixed

A fresh adversarial agent proved the original delivery order was **not**
push-order-independent: the sort key omitted the `event` payload, so colliding
message ids with different payloads delivered in push order.

Fix: derived `Ord` on `Event` and `Message`, reordered `Message` fields to
`(tick, id, to, from, event)`, switched dispatcher to `messages.sort()`, and added
a regression test. Re-verified green.

## Final state

- `cargo test` → **39 passed, 0 failed** (30 unit + 4 + 2 integration + 3 doctests).
- `cargo build` / `--release` → clean.
- Benchmark prints messages/sec.

## Known residual (not a blocker)

- A consumer can fabricate a receipt only by writing their OWN `unsafe transmute`
  — that is the caller leaving the safe-Rust boundary, outside the crate's
  guarantee. Documented in `validation-report.md`.

## Decisions / rejected approaches

- Integer-only `Event` payloads (no `String`) → keeps `Message: Copy` and the
  kernel alloc-free.
- `BTreeMap` for the agent registry, not `HashMap` → deterministic iteration.
- Ring buffer is a bounded staging area; flushed when full, so correctness is
  independent of its size (only throughput depends on it).
