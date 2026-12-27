# CONTRACT — relam-audit

What this crate promises, what it does not, and what it will not become.

## API contract

- `GovernedSystem` is the only trait a user implements: `set_control`,
  `step`, `state_hash`, `wipe`. It has no required dependencies beyond
  `std` — the crate itself has **zero external dependencies**, and that
  is a contract, not a current fact: no dependency will be added
  without a major version bump and a note in this file.
- `Audit::run` executes the arms in this fixed order on the system as
  handed in: wipe → up-sweep (controls as given, expected ascending) →
  down-sweep (same controls, descending, carried state) → wipe →
  reset-sweep (controls as given). It calls `wipe` exactly twice and
  `set_control` once per control per arm.
- `AuditReport.down` is stored in the same order as `up` and `reset`
  (ascending by the given control order), so points match by index.
- Rates are fractions in `0.0..=1.0`. Gaps and deviations
  (`peak_gap_pp`, `max_reset_deviation_pp`) are in **percentage
  points**, never ratios and never relative percent.
- `state_restored` is exactly `state_hash()` after the second wipe
  equalling the hash taken after the first wipe. The crate never
  inspects state by any other means.
- `behaviour_restored` is exactly `max_reset_deviation_pp <=
  behaviour_tolerance_pp` (default tolerance 5.0 pp).
- `Audit::run` panics on an empty `controls` list or
  `steps_per_point == 0`. It does not return `Result`; there is no
  other failure mode inside the crate — a `GovernedSystem`'s own
  panics propagate.

## Guarantees

- **Determinism in, determinism out.** The crate adds no randomness,
  no timing, no I/O, and no threads. Given a deterministic
  `GovernedSystem`, two runs produce identical reports.
- **The negative is reachable.** A path-independent system yields
  `peak_gap_pp == 0.0` and a full-reset verdict; the test suite pins
  this.
- **Semver.** The public items named above are the stable surface.
  Fields on `Audit` and `AuditReport` are public by design (they are
  the report); adding a field to `AuditReport` is a breaking change
  and will be versioned as one.

## Non-goals

- **Not a governor.** This crate imposes no control, keeps no ledger,
  and refuses nothing. For the governor itself, see
  `constraint-governor`.
- **Not the science.** The relaminarization experiments, their data,
  and their interpretation live in SuperInstance/relam. This crate is
  the instrument, not the result.
- **No statistics.** No confidence intervals, no significance tests,
  no multiple-comparison correction. The report is the measured rates
  and gaps; judging them against a pre-stated threshold (as the
  original experiments did) is the caller's discipline, and the crate
  recommends it.
- **No hidden-state discovery.** The audit can prove behaviour was
  not restored; it cannot tell you *which* hidden state survived the
  wipe. That investigation starts where the report ends.
- **One control parameter.** Multi-parameter sweeps are out of scope;
  compose audits if you need them.
