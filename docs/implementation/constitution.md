# Constitution — rust-qa-event-kernel

Immutable principles. If any later doc conflicts with this, the constitution wins.
Referenced by every downstream doc and prompt.

## Hard rules (non-negotiable)

1. **Rust stable only.** No nightly features. Must compile on stable `rustc`.
2. **Zero external dependencies for v0.1.** `std` only. `Cargo.toml` `[dependencies]`
   stays empty.
3. **`#![forbid(unsafe_code)]`** at crate root. No `unsafe` anywhere, ever.
4. **Test-first (TDD).** No production code without a failing test first
   (inherited from global CLAUDE.md Iron Law). A behavior is "done" only after its
   test went RED → GREEN and the full suite is green.
5. **Unforgeable receipts.** `DeliveryReceipt` MUST be impossible to construct from
   outside the crate. Enforced by private fields + no public constructor, and proven
   by a `compile_fail` doctest.
6. **Determinism is the product.** Same inputs → same delivery order → same final
   state → same replay. No `HashMap` iteration in any ordering-sensitive path; no
   wall-clock, no randomness, no thread scheduling in the core kernel.
7. **No allocation after init in `RingBuffer`.** Capacity is fixed at construction.
   `push`/`pop` never grow or shrink the backing store.
8. **No panics on normal operation.** Empty queues, full buffers, and unknown
   recipients return values (`Option`/`Result`/no-op), never `panic!`.
9. **Small, documented public API.** Every public item has a doc comment. Internals
   stay private.

## Anti-slop

- No speculative abstraction. Simplest code that passes the acceptance criteria.
- No invented business rules. The Event enum and delivery semantics are fixed by
  the spec; unknowns are escalated, not guessed.

## Verification

- `cargo test` green (unit + integration + doctests, including `compile_fail`).
- `cargo build --release` clean.
- Benchmark example runs and prints messages/sec.
- Determinism proven by test (two runs byte-identical state; replay equals original).
