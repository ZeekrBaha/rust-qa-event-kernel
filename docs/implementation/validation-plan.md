# Validation Plan — rust-qa-event-kernel

Constitution: `docs/implementation/constitution.md`.

## Commands

| Check | Command | Gate |
|-------|---------|------|
| Build | `cargo build` | clean |
| Release build | `cargo build --release` | clean |
| Tests | `cargo test` | all pass |
| Doctests | (part of `cargo test`) | incl. 2 `compile_fail` |
| Example | `cargo run --example basic_pipeline` | runs, replay matches |
| Benchmark | `cargo run --release --example benchmark` | prints messages/sec |

## Required behaviors (spec → test)

| Spec requirement | Test |
|------------------|------|
| 20+ unit tests | unit tests across all `src/*` modules |
| Deterministic delivery order | `dispatch::tests::delivers_in_deterministic_tick_order…`, `tests/determinism.rs` |
| Ring buffer overflow (no panic) | `ring::tests::push_on_full_returns_err_without_panic` |
| Receipt cannot be forged | `compile_fail` doctests in `src/lib.rs` |
| Replay gives same result | `tests/replay.rs::replay_reproduces_identical_final_state` |
| No panic on empty queues | `outbox`/`ring`/`dispatch` empty-path tests |
| No `unsafe` | `#![forbid(unsafe_code)]` in `src/lib.rs` |
| No external deps | empty `[dependencies]` in `Cargo.toml` |

## Independent refutation

A fresh reviewer must attempt to break the acceptance criteria: forge a receipt,
make delivery order depend on push order, allocate in the ring after init, or
panic an empty queue. Record the result in `validation-report.md`.
