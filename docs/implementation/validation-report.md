# Validation Report — rust-qa-event-kernel

Date: 2026-06-16. Toolchain: rustc/cargo 1.96.0 stable (rustup, minimal profile).

## Commands run

| Check | Command | Result |
|-------|---------|--------|
| Build | `cargo build` | clean, zero warnings |
| Release build | `cargo build --release` | clean |
| Tests | `cargo test` | **39 passed, 0 failed** |
| Example | `cargo run --example basic_pipeline` | runs; replay matched original state |
| Benchmark | `cargo run --release --example benchmark` | 1,000,000 msgs in ~20ms, ≈50M msgs/sec |

Test breakdown: 30 unit (src) + 4 `tests/determinism.rs` + 2 `tests/replay.rs`
+ 1 doctest + 2 `compile_fail` doctests = **39**.

## Constitution compliance

- Rust stable, `std` only, `[dependencies]` empty — confirmed (`Cargo.lock` lists
  only this crate).
- `#![forbid(unsafe_code)]` present; no `unsafe` in `src/` or `examples/`.
- No panics on empty/full/unknown-recipient paths — covered by tests.
- Every public item documented; `#![warn(missing_docs)]` produces no warnings.

## Independent refutation (grader ≠ doer)

A separate adversarial agent attempted to break all five guarantees by writing
probe tests (then deleting them). Results:

| Claim | Verdict | Evidence |
|-------|---------|----------|
| Receipt unforgeable from outside crate | HELD | struct literal → `E0451`; `::new()` → `E0599`; `Default` → `E0277`. Only a *caller-authored* `unsafe transmute` can fabricate one — that is the consumer opting out of safety, not a crate defect. |
| Delivery order push-order-independent | **BROKEN → FIXED** | Original sort key `(tick,id,to,from)` excluded the payload; two messages with the same id but different `Event` delivered in push order. |
| RingBuffer no alloc after init, never panics | HELD | 1000-round wraparound + full/empty/zero-capacity stress, no panic. |
| No panic on empty queues | HELD | empty outbox/ring/replay are no-ops. |
| No `unsafe`, std-only | HELD | `forbid` attr holds; deps empty. |

### Remediation of the determinism finding

Root cause: the ordering key did not cover the whole message, so equal-key ties
fell back to (push-order-preserving) stable-sort order.

Fix:
1. Derived `PartialOrd, Ord` on `Event`.
2. Reordered `Message` fields to `(tick, id, to, from, event)` and derived
   `Ord`, making the derived order a total order over the **entire** message.
3. Dispatcher now calls `messages.sort()`; two messages tie only when
   byte-identical, so delivery order is a pure function of outbox contents.
4. Added regression test
   `tests/determinism.rs::colliding_ids_with_different_payloads_are_still_push_order_independent`.

Re-verified: build clean, all 39 tests green. **Verdict: SHIP.**

## Residual notes

- A consumer can still fabricate a `DeliveryReceipt` by writing their own
  `unsafe { std::mem::transmute(...) }`. This requires the consumer to opt out of
  safety in their own code; the crate's guarantee ("no construction from *safe*
  outside code") holds and matches the `#![forbid(unsafe_code)]` boundary.
- Message ids are not required to be globally unique; determinism no longer
  depends on uniqueness after the fix.
