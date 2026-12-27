# relam-audit

**Sweep a governed system up, sweep it down, wipe it, sweep it again — and find out whether the path mattered, and whether the wipe actually reset anything.**

`relam-audit` is a zero-dependency Rust library implementing the relaminarization ("relam") hysteresis audit protocol. It was extracted from the flow experiments in [SuperInstance/relam](https://github.com/SuperInstance/relam), where the protocol was run by hand against real governed systems. This crate is the protocol as a reusable instrument: implement one small trait for your system, run the audit, read the report.

## Why

Governed systems — anything with a budget, a ledger, a threshold, a rate limiter, a safety governor — carry state. That means the same control setting can produce different behaviour depending on how you got there: push the control up through a system's history and back down, and the down-leg may not retrace the up-leg. That difference is **hysteresis**, and it is invisible to any test that only visits each control value on a fresh system.

The second question is sharper. Every governed system has a reset: clear the ledger, restart the service, wipe the state. Operators assume the reset restores the system. The audit splits that assumption in two:

1. **Did the wipe restore the state?** This is directly verifiable — hash the state before the experiment and after the wipe.
2. **Did the wipe restore the behaviour?** Run the up-sweep again after the wipe and compare. State you cannot hash — caches, learned thresholds, flags set once and never cleared, anything living outside the store you wiped — does not show up in (1). It shows up in (2).

On both real systems audited so far (see *Measured* below), the answer was: **state resets, behaviour does not.** The reset arm landed on a third, distinct operating point — neither the fresh system nor the carried-state system. If your system's reset matters, this is the test that tells you whether it works.

## How

Implement `GovernedSystem` — four methods:

- `set_control(f64)` — set the control parameter (a threshold θ, a budget fraction, …).
- `step() -> bool` — advance one step; return the outcome you are counting (`true` = it happened, e.g. a refusal).
- `state_hash() -> u64` — a hash of the *verifiable* state: the state your wipe claims to restore. Do not fold in state you cannot snapshot; the gap between this hash and the post-wipe behaviour is the measurement.
- `wipe()` — reset the verifiable state to its initial condition.

Then run the audit. This is the whole API surface, and it is the example from `examples/toy_governor.rs` in miniature:

```rust
use relam_audit::{Audit, GovernedSystem};

struct LedgerGovernor { /* budget ledger γ + H = C, threshold θ */ }
impl GovernedSystem for LedgerGovernor { /* … */ }

let controls = vec![0.1, 0.3, 0.5, 0.7, 0.9];
let report = Audit::new(controls, 5).run(&mut LedgerGovernor::new());
println!("{report}");
```

The audit runs three arms, in order, on the one system you hand it:

1. **Up** — wipe, snapshot the state hash, sweep the controls ascending on the fresh system.
2. **Down** — sweep the same controls descending *on the state the up-sweep left behind*. No wipe in between; the carried state is the point.
3. **Reset** — wipe, check the state hash against the snapshot (→ `state_restored`), sweep ascending again and compare against the up-sweep (→ `behaviour_restored`, judged against a tolerance in percentage points, 5.0 pp by default).

`AuditReport` gives you the per-point outcome rates for all three arms (down-sweep points are returned in ascending order, matched to the up-sweep by control), the **peak hysteresis gap** in percentage points and the control value where it occurs, and the two-part reset verdict. `report.verdict()` renders the verdict as one line: e.g. `"state resets, behaviour does not"`.

Run the full toy example — a budget-ledger governor whose ledger wipes clean but whose once-tripped caution flag does not — with:

```
cargo run --example toy_governor
```

It finds a real gap, and its verdict matches the real systems': the ledger (its verifiable state) is restored, the behaviour is not.

**The audit can say no.** A path-independent system — outcome a function of the control alone — reports a peak gap of 0.0 pp and a full reset. That negative control is in the test suite (`tests/audit.rs`), because an instrument that always finds hysteresis is not measuring anything.

## Measured

The protocol was run on two real systems on 2026-12-27, before this crate existed; the crate codifies exactly that procedure. In both, the governed system was an LLM behind a ledger governor (budget ledger γ + H = C = 6000), the control was the refusal threshold θ, and the outcome rate was the refusal rate. Each experiment pre-stated a kill threshold for the gap: the peak gap that would count as a real effect rather than noise.

| System | Peak refusal-rate gap | Pre-stated kill threshold | Reset arm |
|---|---|---|---|
| Thor — Qwen3-Coder-30B behind ledger governor, C = 6000 | **85 pp** at θ = 0.50 | 21.2 pp | 0% refusal where the up-sweep showed 100% at strict θ |
| ProArt (replication) — gemma2:2b, same protocol | **50.0 pp** | 19.76 pp | again a third distinct operating point |

Verdict on both systems, both times: **state resets, behaviour does not.** The wipe verifiably restored the ledger; the post-wipe system behaved like neither the fresh system nor the carried-state system. The gaps were 4× and 2.5× their pre-stated kill thresholds — not borderline effects.

## Near-miss routing

- **Looking for the flow experiments themselves** — the relaminarization science, the original runs, the data → [SuperInstance/relam](https://github.com/SuperInstance/relam). This crate only packages the audit protocol those experiments used.
- **Looking for a budget governor** — a ledger governor to put in front of your own system → `constraint-governor`. This crate does not govern anything; it only audits.
- **Looking to audit your own governed system** → you are in the right place.

## Contract

See [CONTRACT.md](CONTRACT.md) for the API contract, guarantees, and non-goals.

## Licence

MIT.
