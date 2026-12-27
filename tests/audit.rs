//! Integration tests: the audit must be able to return a negative
//! (path-independent system → ~zero gap, full reset), and it must
//! find the gap — and the state/behaviour split — in a system that
//! carries state.

use relam_audit::{Audit, GovernedSystem};

/// A path-INDEPENDENT system: the outcome is a function of the
/// control alone. No carried state, nothing for a wipe to miss.
struct Stateless {
    control: f64,
}

impl GovernedSystem for Stateless {
    fn set_control(&mut self, control: f64) {
        self.control = control;
    }
    fn step(&mut self) -> bool {
        self.control >= 0.5
    }
    fn state_hash(&self) -> u64 {
        42
    }
    fn wipe(&mut self) {}
}

/// The toy ledger governor from `examples/toy_governor.rs`, shrunk:
/// ledger γ + H = C, refuse past θ·C, plus a hidden caution flag
/// (set when the ledger first fills, halving the effective limit)
/// that the wipe does not clear and the state hash cannot see.
struct LedgerGovernor {
    committed: f64,
    theta: f64,
    cautious: bool,
}

impl GovernedSystem for LedgerGovernor {
    fn set_control(&mut self, control: f64) {
        self.theta = control;
    }
    fn step(&mut self) -> bool {
        let mut limit = self.theta * 100.0;
        if self.cautious {
            limit /= 2.0;
        }
        if self.committed + 10.0 <= limit {
            self.committed += 10.0;
            if self.committed >= 90.0 {
                self.cautious = true;
            }
            false
        } else {
            true
        }
    }
    fn state_hash(&self) -> u64 {
        self.committed.to_bits()
    }
    fn wipe(&mut self) {
        self.committed = 0.0;
    }
}

fn controls() -> Vec<f64> {
    vec![0.1, 0.3, 0.5, 0.7, 0.9]
}

#[test]
fn path_independent_system_reports_zero_gap() {
    let report = Audit::new(controls(), 10).run(&mut Stateless { control: 0.0 });
    assert_eq!(report.peak_gap_pp, 0.0, "audit must be able to say no");
    assert_eq!(report.max_reset_deviation_pp, 0.0);
    assert!(report.state_restored);
    assert!(report.behaviour_restored);
    assert_eq!(report.verdict(), "state and behaviour both reset");
}

#[test]
fn ledger_governor_shows_a_real_gap() {
    let report = Audit::new(controls(), 5).run(&mut LedgerGovernor {
        committed: 0.0,
        theta: 0.0,
        cautious: false,
    });
    assert!(
        report.peak_gap_pp >= 20.0,
        "expected a clear gap, got {} pp",
        report.peak_gap_pp
    );
    // Down-sweep points come back in ascending control order, matched
    // to the up-sweep.
    let down_controls: Vec<f64> = report.down.iter().map(|p| p.control).collect();
    assert_eq!(down_controls, controls());
}

#[test]
fn ledger_governor_wipe_restores_state_but_not_behaviour() {
    let report = Audit::new(controls(), 5).run(&mut LedgerGovernor {
        committed: 0.0,
        theta: 0.0,
        cautious: false,
    });
    assert!(report.state_restored, "the ledger itself was wiped clean");
    assert!(
        !report.behaviour_restored,
        "the hidden caution flag must show up as unrestored behaviour"
    );
    assert_eq!(report.verdict(), "state resets, behaviour does not");
}
