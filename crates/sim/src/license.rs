//! Postal licences in countries whose state post is gone.
//!
//! A firm always works in its home country. Abroad it needs a licence, and
//! only where the market is open (the state post is liquidated). A licence
//! costs a fee at regular intervals; breaches bring warnings. Two unpaid
//! fees in a row or too many warnings within the warning period revoke it.
//! After a revocation the licence is locked for a while, and buying it
//! again costs a surcharge for every earlier revocation in that country.
//! All values come from `balance/licenses.ron`.

use content::LicenseBalance;
use protocol::event::LicenseIssue;
use protocol::ids::{CountryId, FirmId};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// One firm's licence record in one foreign country. It stays after a
/// revocation: it remembers how often and until when.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct License {
    pub firm: FirmId,
    pub country: CountryId,
    pub active: bool,
    /// Day of the last purchase.
    pub bought_day: u32,
    /// Day the next fee is due.
    pub next_fee_day: u32,
    /// Fees in a row that could not be paid.
    pub missed_fees: u32,
    /// Warnings still counting: day and issue.
    pub warnings: Vec<(u32, LicenseIssue)>,
    /// Earlier revocations in this country.
    pub revocations: u32,
    /// First day the licence can be bought again after a revocation.
    pub locked_until_day: u32,
}

/// Open markets and all licence records.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Licensing {
    /// Countries whose state post is gone: licences are for sale there.
    pub open: BTreeSet<CountryId>,
    /// Sorted by (firm, country).
    pub licenses: Vec<License>,
}

/// What happened to a licence on a day.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LicenseChange {
    FeePaid,
    Warned {
        issue: LicenseIssue,
        warnings: u32,
    },
    Revoked {
        issue: LicenseIssue,
        locked_until_day: u32,
    },
}

/// Price of a licence after `revocations` earlier revocations.
pub fn price_cents(b: &LicenseBalance, revocations: u32) -> i64 {
    b.base_price_cents
        + b.base_price_cents
            * i64::from(b.surcharge_permille_per_revocation)
            * i64::from(revocations)
            / 1000
}

impl Licensing {
    pub fn get(&self, firm: FirmId, country: CountryId) -> Option<&License> {
        self.find(firm, country).ok().map(|i| &self.licenses[i])
    }

    fn find(&self, firm: FirmId, country: CountryId) -> Result<usize, usize> {
        self.licenses
            .binary_search_by_key(&(firm, country), |l| (l.firm, l.country))
    }

    /// Record a purchase on `day` (checks are the caller's).
    pub fn grant(&mut self, b: &LicenseBalance, firm: FirmId, country: CountryId, day: u32) {
        let next_fee_day = day + b.fee_interval_days;
        match self.find(firm, country) {
            Ok(i) => {
                let l = &mut self.licenses[i];
                l.active = true;
                l.bought_day = day;
                l.next_fee_day = next_fee_day;
                l.missed_fees = 0;
                l.warnings.clear();
            }
            Err(i) => self.licenses.insert(
                i,
                License {
                    firm,
                    country,
                    active: true,
                    bought_day: day,
                    next_fee_day,
                    missed_fees: 0,
                    warnings: Vec::new(),
                    revocations: 0,
                    locked_until_day: 0,
                },
            ),
        }
    }

    /// A breach on `day`: a warning, and the revocation if it is one too
    /// many. Returns the changes in order.
    pub fn warn(
        &mut self,
        b: &LicenseBalance,
        firm: FirmId,
        country: CountryId,
        day: u32,
        issue: LicenseIssue,
    ) -> Vec<LicenseChange> {
        let Ok(i) = self.find(firm, country) else {
            return Vec::new();
        };
        let l = &mut self.licenses[i];
        if !l.active {
            return Vec::new();
        }
        l.warnings.push((day, issue));
        let warnings = l.warnings.len() as u32;
        let mut out = vec![LicenseChange::Warned { issue, warnings }];
        if warnings >= b.warnings_to_revoke {
            out.push(revoke(l, b, day, LicenseIssue::Warnings));
        }
        out
    }

    /// Daily upkeep of every active licence: expire old warnings, collect
    /// due fees. `pay` tries to take the fee from the firm and says whether
    /// it could. Returns the changes per licence.
    pub fn day(
        &mut self,
        b: &LicenseBalance,
        day: u32,
        mut pay: impl FnMut(FirmId, CountryId) -> bool,
    ) -> Vec<(FirmId, CountryId, LicenseChange)> {
        let mut out = Vec::new();
        for l in self.licenses.iter_mut().filter(|l| l.active) {
            l.warnings.retain(|&(d, _)| d + b.warning_days > day);
            while l.active && l.next_fee_day <= day {
                l.next_fee_day += b.fee_interval_days;
                if pay(l.firm, l.country) {
                    l.missed_fees = 0;
                    out.push((l.firm, l.country, LicenseChange::FeePaid));
                    continue;
                }
                l.missed_fees += 1;
                l.warnings.push((day, LicenseIssue::UnpaidFee));
                let warnings = l.warnings.len() as u32;
                out.push((
                    l.firm,
                    l.country,
                    LicenseChange::Warned {
                        issue: LicenseIssue::UnpaidFee,
                        warnings,
                    },
                ));
                if l.missed_fees >= b.missed_fees_to_revoke {
                    let r = revoke(l, b, day, LicenseIssue::UnpaidFee);
                    out.push((l.firm, l.country, r));
                } else if warnings >= b.warnings_to_revoke {
                    let r = revoke(l, b, day, LicenseIssue::Warnings);
                    out.push((l.firm, l.country, r));
                }
            }
        }
        out
    }
}

fn revoke(l: &mut License, b: &LicenseBalance, day: u32, issue: LicenseIssue) -> LicenseChange {
    l.active = false;
    l.revocations += 1;
    l.locked_until_day = day + b.lockout_days;
    l.missed_fees = 0;
    l.warnings.clear();
    LicenseChange::Revoked {
        issue,
        locked_until_day: l.locked_until_day,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bal() -> LicenseBalance {
        LicenseBalance {
            base_price_cents: 1000,
            surcharge_permille_per_revocation: 500,
            fee_cents: 10,
            fee_interval_days: 7,
            missed_fees_to_revoke: 2,
            warnings_to_revoke: 3,
            warning_days: 90,
            lockout_days: 30,
        }
    }

    #[test]
    fn price_rises_with_revocations() {
        let b = bal();
        assert_eq!(price_cents(&b, 0), 1000);
        assert_eq!(price_cents(&b, 1), 1500);
        assert_eq!(price_cents(&b, 3), 2500);
    }

    #[test]
    fn two_unpaid_fees_in_a_row_revoke_and_lock() {
        let b = bal();
        let mut l = Licensing::default();
        let (f, c) = (FirmId(0), CountryId(1));
        l.grant(&b, f, c, 1);
        assert!(
            l.day(&b, 7, |_, _| false).is_empty(),
            "nothing due before day 8"
        );
        let first = l.day(&b, 8, |_, _| false);
        assert!(matches!(
            first[..],
            [(
                _,
                _,
                LicenseChange::Warned {
                    issue: LicenseIssue::UnpaidFee,
                    warnings: 1
                }
            )]
        ));
        // A paid fee in between resets the count.
        assert_eq!(l.day(&b, 15, |_, _| true)[0].2, LicenseChange::FeePaid);
        l.day(&b, 22, |_, _| false);
        let out = l.day(&b, 29, |_, _| false);
        assert_eq!(
            out.last().unwrap().2,
            LicenseChange::Revoked {
                issue: LicenseIssue::UnpaidFee,
                locked_until_day: 59
            }
        );
        let rec = l.get(f, c).unwrap();
        assert!(!rec.active);
        assert_eq!(rec.revocations, 1);
        // Revoked licences cost nothing and warn no more.
        assert!(
            l.day(&b, 36, |_, _| panic!("no fee after revocation"))
                .is_empty()
        );
        assert!(l.warn(&b, f, c, 36, LicenseIssue::Quality).is_empty());
    }

    #[test]
    fn three_warnings_within_the_period_revoke_but_old_ones_expire() {
        let b = bal();
        let mut l = Licensing::default();
        let (f, c) = (FirmId(2), CountryId(0));
        l.grant(&b, f, c, 0);
        l.warn(&b, f, c, 1, LicenseIssue::Quality);
        l.warn(&b, f, c, 2, LicenseIssue::Coverage);
        // Day 91: the first warning (day 1) has expired, the second still counts.
        l.day(&b, 91, |_, _| true);
        let out = l.warn(&b, f, c, 91, LicenseIssue::Quality);
        assert_eq!(
            out,
            vec![LicenseChange::Warned {
                issue: LicenseIssue::Quality,
                warnings: 2
            }]
        );
        let out = l.warn(&b, f, c, 91, LicenseIssue::Quality);
        assert!(matches!(
            out[..],
            [
                LicenseChange::Warned { warnings: 3, .. },
                LicenseChange::Revoked {
                    issue: LicenseIssue::Warnings,
                    ..
                }
            ]
        ));
    }
}
