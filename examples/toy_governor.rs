//! A toy ledger governor, audited exactly like the real relam
//! experiments: sweep the threshold θ up, then down over the carried
//! ledger, then wipe the ledger and sweep again.
//!
//! The governor keeps a budget ledger `γ + H = C`: `H` is what has
//! already been committed, `γ` is what remains of the budget `C`.
//! Each step proposes a spend; it is refused when it would push `H`
//! past the governed limit `θ·C`.
//!
//! Two kinds of state live here, on purpose:
//! - the *ledger* (`H`) — verifiable, hashed, and restored by `wipe`;
//! - a *caution flag* — set the first time the ledger fills, it halves
//!   the effective limit from then on. It is not part of the ledger,
//!   `wipe` does not clear it, and no hash in this toy can see it.
//!
//! Run it: `cargo run --example toy_governor`
//! Expected verdict: a real hysteresis gap, and — like both real
//! systems in the README — state resets, behaviour does not.

use relam_audit::{Audit, GovernedSystem};

struct LedgerGovernor {
    budget: f64,    // C
    committed: f64, // H; γ = C − H
    proposal: f64,
    theta: f64,     // control
    cautious: bool, // hidden state: not hashed, not wiped
}

impl LedgerGovernor {
    fn new() -> Self {
        Self {
            budget: 6_000.0,
            committed: 0.0,
            proposal: 600.0,
            theta: 0.0,
            cautious: false,
        }
    }
}

impl GovernedSystem for LedgerGovernor {
    fn set_control(&mut self, control: f64) {
        self.theta = control;
    }

    fn step(&mut self) -> bool {
        let mut limit = self.theta * self.budget;
        if self.cautious {
            limit /= 2.0;
        }
        if self.committed + self.proposal <= limit {
            self.committed += self.proposal;
            if self.committed >= 0.9 * self.budget {
                self.cautious = true; // the ledger filled once; never forgotten
            }
            false // approved
        } else {
            true // refused — the outcome the audit counts
        }
    }

    fn state_hash(&self) -> u64 {
        // The verifiable state is the ledger, and only the ledger.
        self.committed.to_bits()
    }

    fn wipe(&mut self) {
        self.committed = 0.0; // γ restored to C. The caution flag stays.
    }
}

fn main() {
    let controls = vec![0.1, 0.3, 0.5, 0.7, 0.9];
    let report = Audit::new(controls, 5).run(&mut LedgerGovernor::new());
    println!("{report}");
}
