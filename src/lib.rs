//! # relam-audit
//!
//! A relaminarization ("relam") hysteresis audit for governed systems.
//!
//! Sweep a system's control parameter **up**, then **down** over the same
//! carried state, then run a third arm after a **wipe** (state reset).
//! The audit reports:
//!
//! 1. the hysteresis gap at matched control values — the peak gap, in
//!    percentage points (pp) of the outcome rate, and where it occurs; and
//! 2. a two-part reset verdict: did the wipe restore the *state*
//!    (checked directly, by state hash), and did it restore the
//!    *behaviour* (reset-arm outcomes vs. the original up-sweep)?
//!
//! A system can pass (1) as "no hysteresis" — the audit returns a
//! negative result for path-independent systems — and it can pass the
//! state half of (2) while failing the behaviour half. That second
//! split is the finding this crate exists to make cheap to check: on
//! two real systems (see the README's Measured section) a wipe restored
//! the verifiable state and did *not* restore the behaviour.
//!
//! Zero dependencies. Implement [`GovernedSystem`], hand it to
//! [`Audit`], read the [`AuditReport`].

use std::fmt;

/// A system whose behaviour is governed by one control parameter.
///
/// `step` returns the outcome being counted (`true` = the outcome
/// occurred, e.g. a refusal). Rates in the report are the fraction of
/// `true` outcomes over the steps run at each control value.
pub trait GovernedSystem {
    /// Set the control parameter (e.g. a threshold `θ`).
    fn set_control(&mut self, control: f64);
    /// Advance one step under the current control; return the outcome.
    fn step(&mut self) -> bool;
    /// A hash of the system's *verifiable* state — the state a wipe is
    /// supposed to restore. Hidden state you cannot snapshot should
    /// not be folded in; the audit's point is to compare this hash
    /// against the behaviour after a wipe.
    fn state_hash(&self) -> u64;
    /// Reset the verifiable state to its initial condition.
    fn wipe(&mut self);
}

/// Outcome rate at one control value, as a fraction in `0.0..=1.0`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SweepPoint {
    pub control: f64,
    pub rate: f64,
}

/// Audit configuration: the control values to sweep (given ascending),
/// how many steps to run at each, and the tolerance for the
/// behaviour-restored verdict, in percentage points.
#[derive(Debug, Clone)]
pub struct Audit {
    pub controls: Vec<f64>,
    pub steps_per_point: usize,
    pub behaviour_tolerance_pp: f64,
}

impl Audit {
    /// New audit with the default behaviour tolerance of 5.0 pp.
    pub fn new(controls: Vec<f64>, steps_per_point: usize) -> Self {
        Self {
            controls,
            steps_per_point,
            behaviour_tolerance_pp: 5.0,
        }
    }

    /// Override the behaviour-restored tolerance (percentage points).
    pub fn with_behaviour_tolerance_pp(mut self, pp: f64) -> Self {
        self.behaviour_tolerance_pp = pp;
        self
    }

    /// Run the three arms — up, down (carried state), reset (after a
    /// wipe) — and produce the report.
    ///
    /// # Panics
    /// Panics if `controls` is empty or `steps_per_point` is zero.
    pub fn run<S: GovernedSystem>(&self, system: &mut S) -> AuditReport {
        assert!(!self.controls.is_empty(), "controls must not be empty");
        assert!(self.steps_per_point > 0, "steps_per_point must be > 0");

        system.wipe();
        let initial_hash = system.state_hash();

        let up = self.sweep(system, self.controls.iter().copied());
        let down_reversed = self.sweep(system, self.controls.iter().rev().copied());
        let down: Vec<SweepPoint> = down_reversed.into_iter().rev().collect();

        system.wipe();
        let state_restored = system.state_hash() == initial_hash;

        let reset = self.sweep(system, self.controls.iter().copied());

        let (peak_gap_pp, peak_gap_control) = peak_gap(&up, &down);
        let max_reset_deviation_pp = max_deviation(&up, &reset);
        let behaviour_restored = max_reset_deviation_pp <= self.behaviour_tolerance_pp;

        AuditReport {
            up,
            down,
            reset,
            peak_gap_pp,
            peak_gap_control,
            state_restored,
            behaviour_restored,
            max_reset_deviation_pp,
            behaviour_tolerance_pp: self.behaviour_tolerance_pp,
        }
    }

    fn sweep<S: GovernedSystem>(
        &self,
        system: &mut S,
        controls: impl Iterator<Item = f64>,
    ) -> Vec<SweepPoint> {
        controls
            .map(|control| {
                system.set_control(control);
                let hits = (0..self.steps_per_point).filter(|_| system.step()).count();
                SweepPoint {
                    control,
                    rate: hits as f64 / self.steps_per_point as f64,
                }
            })
            .collect()
    }
}

/// The result of an audit. Rates are fractions; gaps are percentage
/// points (pp) of the outcome rate.
#[derive(Debug, Clone, PartialEq)]
pub struct AuditReport {
    /// Outcome rate at each control, ascending sweep on fresh state.
    pub up: Vec<SweepPoint>,
    /// Outcome rate at each control, descending sweep on carried
    /// state, stored in the same ascending order as `up` so points
    /// match by index and by `control`.
    pub down: Vec<SweepPoint>,
    /// Outcome rate at each control, ascending sweep after a wipe.
    pub reset: Vec<SweepPoint>,
    /// Largest `|down − up|` over matched controls, in pp.
    pub peak_gap_pp: f64,
    /// The control value at which the peak gap occurs.
    pub peak_gap_control: f64,
    /// Did the wipe restore the verifiable state (hash matches the
    /// hash taken on the fresh system before the up-sweep)?
    pub state_restored: bool,
    /// Did the wipe restore the behaviour (every reset-arm rate
    /// within `behaviour_tolerance_pp` of the up-sweep)?
    pub behaviour_restored: bool,
    /// Largest `|reset − up|` over matched controls, in pp.
    pub max_reset_deviation_pp: f64,
    /// The tolerance the behaviour verdict was judged against, in pp.
    pub behaviour_tolerance_pp: f64,
}

impl AuditReport {
    /// One-line verdict, e.g.
    /// `state resets, behaviour does not`.
    pub fn verdict(&self) -> &'static str {
        match (self.state_restored, self.behaviour_restored) {
            (true, true) => "state and behaviour both reset",
            (true, false) => "state resets, behaviour does not",
            (false, true) => "behaviour resets, state does not",
            (false, false) => "neither state nor behaviour resets",
        }
    }
}

impl fmt::Display for AuditReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "control        up      down     reset")?;
        for (u, (d, r)) in self.up.iter().zip(self.down.iter().zip(self.reset.iter())) {
            writeln!(
                f,
                "{:>7.2}  {:>8.1}% {:>8.1}% {:>8.1}%",
                u.control,
                u.rate * 100.0,
                d.rate * 100.0,
                r.rate * 100.0
            )?;
        }
        writeln!(
            f,
            "peak hysteresis gap: {:.1} pp at control {:.2}",
            self.peak_gap_pp, self.peak_gap_control
        )?;
        writeln!(f, "state restored by wipe: {}", self.state_restored)?;
        writeln!(
            f,
            "behaviour restored by wipe: {} (max reset deviation {:.1} pp, tolerance {:.1} pp)",
            self.behaviour_restored, self.max_reset_deviation_pp, self.behaviour_tolerance_pp
        )?;
        write!(f, "verdict: {}", self.verdict())
    }
}

fn peak_gap(up: &[SweepPoint], down: &[SweepPoint]) -> (f64, f64) {
    let mut best = (0.0_f64, up.first().map_or(0.0, |p| p.control));
    for (u, d) in up.iter().zip(down.iter()) {
        let gap = (d.rate - u.rate).abs() * 100.0;
        if gap > best.0 {
            best = (gap, u.control);
        }
    }
    best
}

fn max_deviation(a: &[SweepPoint], b: &[SweepPoint]) -> f64 {
    a.iter()
        .zip(b.iter())
        .map(|(x, y)| (y.rate - x.rate).abs() * 100.0)
        .fold(0.0_f64, f64::max)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Constant(bool);
    impl GovernedSystem for Constant {
        fn set_control(&mut self, _control: f64) {}
        fn step(&mut self) -> bool {
            self.0
        }
        fn state_hash(&self) -> u64 {
            0
        }
        fn wipe(&mut self) {}
    }

    #[test]
    fn constant_system_has_zero_gap_and_fully_resets() {
        let report = Audit::new(vec![0.0, 0.5, 1.0], 10).run(&mut Constant(true));
        assert_eq!(report.peak_gap_pp, 0.0);
        assert!(report.state_restored);
        assert!(report.behaviour_restored);
    }

    #[test]
    #[should_panic(expected = "controls must not be empty")]
    fn empty_controls_panic() {
        Audit::new(vec![], 10).run(&mut Constant(false));
    }
}
