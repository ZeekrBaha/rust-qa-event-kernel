# Design & Architecture — rust-qa-event-kernel

Constitution: `docs/implementation/constitution.md` (its hard rules govern this doc).

## 1. Goal

A deterministic, single-threaded event/message kernel for QA automation and AI
agent evaluation pipelines. Producers emit `Event`s wrapped in `Message`s into an
`Outbox`; a `Dispatcher` moves them through a fixed-capacity `RingBuffer` and
delivers them to registered `Agent`s in a deterministic order, issuing an
unforgeable `DeliveryReceipt` per delivery and recording everything to a
`ReplayLog` that can reproduce the exact same final state.

## 2. Module map (dependency direction — lower never depends on higher)

```text
ids        (EventId, AgentId)                 — leaf, no deps
event      (Event enum)                       — leaf
message    (Message)                          — depends on ids, event
ring       (RingBuffer<T>)                    — generic, leaf
outbox     (Outbox)                           — depends on message
agent      (Agent trait)                      — depends on message
replay     (ReplayLog)                        — depends on message, agent
dispatch   (Dispatcher, DeliveryReceipt)      — depends on all of the above
lib        (re-exports public API)            — top
```

Rule: `dispatch` may use everything below it; nothing below may reach up into
`dispatch`. This keeps the kernel discoverable from the outside.

## 3. Types

### EventId / AgentId
Transparent `u64` newtypes: `pub struct EventId(pub u64)`. `Copy`, `Eq`, `Ord`,
`Hash`, `Debug`. Public field is fine — these are plain identifiers, not capability
tokens.

### Event (enum, `Copy`)
Integer payloads only (keeps `Message: Copy`, keeps the kernel alloc-free):

| Variant | Fields |
|---|---|
| `TestCaseDiscovered`     | `case_id: u64` |
| `ScenarioGenerated`      | `case_id: u64, scenario_id: u64` |
| `TestExecutionRequested` | `scenario_id: u64` |
| `TestPassed`             | `scenario_id: u64` |
| `TestFailed`             | `scenario_id: u64, reason_code: u32` |
| `BugDetected`            | `scenario_id: u64, severity: u8` |

### Message (`Copy`)
`{ id: EventId, from: AgentId, to: AgentId, event: Event, tick: u64 }`.
`tick` is the logical clock used as the primary deterministic ordering key.

### RingBuffer<T>
Backing store: `Vec<Option<T>>` pre-filled with `None` to `capacity` at `new`.
Indices: `head: usize`, `len: usize`. `push` writes at `(head+len) % cap` and
increments `len`, returning `Err(value)` when full. `pop` reads at `head`, advances
head, decrements `len`, returning `None` when empty. No realloc ever — capacity is
fixed and we never exceed it. `capacity == 0` is rejected at `new` (returns `None`)
to avoid a modulo-by-zero, OR `new` takes `NonZero`-style guard; we use a
`new(capacity) -> Self` that treats 0 as "always full" safely (len can never exceed
0, push always Err, pop always None — no panic). Decision: allow 0, push always
fails, no UB.

### Outbox
Thin wrapper over `Vec<Message>`. `push(msg)`, `len`, `is_empty`, `drain() ->
Vec<Message>`. Producers never touch the dispatcher directly.

### Agent (trait)
```rust
pub trait Agent {
    fn handle(&mut self, message: &Message);
}
```
Implementors hold their own state. Delivery = calling `handle`.

### DeliveryReceipt — UNFORGEABLE
Defined **inside the `dispatch` module** with **all private fields** and **no
public constructor**. Only `dispatch` code can build one (private struct literal).
External crates: cannot name the fields, cannot call a constructor → compile error.
Public read-only getters expose the data. `Copy`.
Fields: `seq: u64` (monotonic delivery sequence), `message_id: EventId`,
`from: AgentId`, `to: AgentId`, `tick: u64`, `delivered: bool`.
`delivered == false` means the recipient was not registered (still a real receipt,
issued only by the dispatcher).

### Dispatcher
Owns: `ring: RingBuffer<Message>`, `agents: BTreeMap<AgentId, Box<dyn Agent>>`
(BTreeMap → deterministic ordered iteration, no HashMap nondeterminism), `log:
ReplayLog`, `seq: u64`.

`dispatch(&mut self, outbox: &mut Outbox) -> Vec<DeliveryReceipt>`:
1. `let mut msgs = outbox.drain();`
2. **Deterministic sort:** `msgs.sort_by_key(|m| (m.tick, m.id.0, m.to.0, m.from.0));`
   (total order; stable sort on a total key → fully deterministic).
3. For each msg: if ring full, `flush`; then `ring.push(msg)`.
4. Final `flush`.
5. `flush` pops every message FIFO and `deliver`s it.
6. `deliver`: look up `agents.get_mut(&msg.to)`; if present call `handle` and
   record `delivered=true`, else `delivered=false`; append `msg` to `log`; mint a
   `DeliveryReceipt` with the next `seq`; push to results.

The RingBuffer here is the bounded staging area that guarantees backpressure
without unbounded memory; correctness does not depend on its size (it flushes when
full), only throughput does.

### ReplayLog
`Vec<Message>` of delivered messages in delivery order. `record(msg)`,
`messages() -> &[Message]`, `len`. `replay(&self, agents: &mut BTreeMap<AgentId,
Box<dyn Agent>>)` re-delivers the recorded sequence to a fresh agent set, producing
the identical final state (proven by test).

## 4. Determinism argument

- Delivery order is a pure function of message content (total-order sort key),
  independent of insertion order, map hashing, or timing.
- `BTreeMap` iteration/lookup is order-stable.
- No clocks, no RNG, no threads in the kernel.
- Therefore: same `Outbox` contents → same receipts → same `ReplayLog` → replay
  reproduces the same agent state.

## 5. Error & edge handling (no panics)

| Situation | Behavior |
|---|---|
| `pop` empty ring | `None` |
| `push` full ring | `Err(value)` returned to caller |
| `dispatch` empty outbox | returns empty `Vec`, no work |
| message `to` an unregistered agent | receipt with `delivered=false`, logged, no panic |
| `RingBuffer::new(0)` | constructs; push always `Err`, pop always `None` |

## 6. Non-goals (v0.1)

Multithreading, async, network, persistence, priorities/QoS, message TTL,
backpressure signalling beyond ring fullness, external serialization formats.
