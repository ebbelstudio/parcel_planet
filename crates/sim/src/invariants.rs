//! Self-checks of the simulation. Each rule is its own function with a fixed
//! error code. Violations are logged as errors and returned to the caller,
//! who attaches the replay.

use crate::citizens::NO_BUILDING;
use crate::game::Game;
use content::BuildingKind;
use protocol::Account;
use serde::Serialize;
use std::collections::BTreeSet;

/// One broken rule.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct InvariantViolation {
    /// Fixed error code, e.g. `E-SIM-0001`.
    pub code: &'static str,
    pub rule: &'static str,
    pub tick: u64,
    pub message: String,
}

/// Rules with their codes, for the error code catalog.
pub const RULES: &[(&str, &str)] = &[
    ("E-SIM-0001", "money.conserved"),
    ("E-SIM-0002", "citizen.has_home"),
    ("E-SIM-0003", "vehicle.registry_consistent"),
    ("E-SIM-0004", "citizen.has_one_pending_event"),
    ("E-SIM-0005", "building.capacity_respected"),
];

impl Game {
    /// Run all self-checks now.
    pub fn check_invariants(&self) -> Vec<InvariantViolation> {
        let mut out = Vec::new();
        self.check_money(&mut out);
        self.check_homes(&mut out);
        self.check_vehicles(&mut out);
        self.check_schedule(&mut out);
        self.check_capacity(&mut out);
        for v in &out {
            tracing::error!(
                system = "sim",
                code = v.code,
                tick = v.tick,
                rule = v.rule,
                "{}",
                v.message
            );
        }
        out
    }

    fn violation(
        &self,
        out: &mut Vec<InvariantViolation>,
        code: &'static str,
        rule: &'static str,
        message: String,
    ) {
        out.push(InvariantViolation {
            code,
            rule,
            tick: self.state.tick.0,
            message,
        });
    }

    /// Money is only created by the mint: all balances plus the citizens'
    /// money add up to zero, and only the mint may be negative... except firms,
    /// which may be in debt.
    fn check_money(&self, out: &mut Vec<InvariantViolation>) {
        let accounts: i64 = self.state.ledger.balances.values().map(|c| c.0).sum();
        let citizens: i64 = self.state.citizens.wealth_cents.iter().sum();
        if accounts + citizens != 0 {
            self.violation(
                out,
                "E-SIM-0001",
                "money.conserved",
                format!("money supply is off by {} cents", accounts + citizens),
            );
        }
        for (account, amount) in &self.state.ledger.balances {
            if amount.0 < 0 && !matches!(account, Account::Mint | Account::Firm(_)) {
                self.violation(
                    out,
                    "E-SIM-0001",
                    "money.conserved",
                    format!("account {account:?} is negative ({})", amount.0),
                );
            }
        }
    }

    fn check_homes(&self, out: &mut Vec<InvariantViolation>) {
        let c = &self.state.citizens;
        let mut bad = 0usize;
        let mut first = None;
        for (i, &home) in c.home.iter().enumerate() {
            let ok = home != NO_BUILDING
                && self
                    .state
                    .buildings
                    .get(home as usize)
                    .is_some_and(|b| b.kind == BuildingKind::Home);
            if !ok {
                bad += 1;
                first.get_or_insert(i);
            }
        }
        if bad > 0 {
            self.violation(
                out,
                "E-SIM-0002",
                "citizen.has_home",
                format!("{bad} citizens without a valid home, first {first:?}"),
            );
        }
    }

    fn check_vehicles(&self, out: &mut Vec<InvariantViolation>) {
        let mut owned = BTreeSet::new();
        for firm in &self.state.firms {
            for v in &firm.vehicles {
                if !owned.insert(*v) {
                    self.violation(
                        out,
                        "E-SIM-0003",
                        "vehicle.registry_consistent",
                        format!("vehicle {v} is listed twice"),
                    );
                }
                match self.state.vehicles.get(v.index()) {
                    Some(r) if r.owner == firm.id => {}
                    _ => self.violation(
                        out,
                        "E-SIM-0003",
                        "vehicle.registry_consistent",
                        format!("vehicle {v} of firm {} has a wrong record", firm.id),
                    ),
                }
            }
        }
        for (i, r) in self.state.vehicles.iter().enumerate() {
            if r.id.index() != i {
                self.violation(
                    out,
                    "E-SIM-0003",
                    "vehicle.registry_consistent",
                    format!("vehicle record {i} has id {}", r.id),
                );
            }
            if !owned.contains(&r.id) {
                self.violation(
                    out,
                    "E-SIM-0003",
                    "vehicle.registry_consistent",
                    format!("vehicle {} disappeared from its owner", r.id),
                );
            }
        }
    }

    fn check_schedule(&self, out: &mut Vec<InvariantViolation>) {
        let c = &self.state.citizens;
        let now = self.state.tick.0;
        let stale = c.next_tick.iter().filter(|&&t| t <= now).count();
        if stale > 0 {
            self.violation(
                out,
                "E-SIM-0004",
                "citizen.has_one_pending_event",
                format!("{stale} citizens have no future event"),
            );
        }
        if self.queued_events() != c.len() {
            self.violation(
                out,
                "E-SIM-0004",
                "citizen.has_one_pending_event",
                format!(
                    "queue holds {} events for {} citizens",
                    self.queued_events(),
                    c.len()
                ),
            );
        }
    }

    fn check_capacity(&self, out: &mut Vec<InvariantViolation>) {
        let types: Vec<&content::Building> = self.content.buildings.values().collect();
        let mut residents = vec![0u32; self.state.buildings.len()];
        let mut workers = vec![0u32; self.state.buildings.len()];
        let c = &self.state.citizens;
        for i in 0..c.len() {
            if let Some(r) = residents.get_mut(c.home[i] as usize) {
                *r += 1;
            }
            if let Some(w) = workers.get_mut(c.work[i] as usize) {
                *w += 1;
            }
        }
        for (i, b) in self.state.buildings.iter().enumerate() {
            let ty = types[b.type_index as usize];
            if residents[i] != b.residents || workers[i] != b.workers {
                self.violation(
                    out,
                    "E-SIM-0005",
                    "building.capacity_respected",
                    format!("building {i} counts do not match its citizens"),
                );
            }
            if b.residents > ty.residents || b.workers > ty.jobs {
                self.violation(
                    out,
                    "E-SIM-0005",
                    "building.capacity_respected",
                    format!("building {i} is over capacity"),
                );
            }
        }
    }
}
