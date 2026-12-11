//! Track O (Spur O), section S8: the state post as AI firm: profile, start network, timetable, state aid, liquidation.
//!
//! Owned by track O. Only this file, its data and its texts change when
//! the track fills its bodies; names and fields are the contract of track 0
//! (`protocol::chain::OWNERS`, `docs/katalog.md`).

use super::Out;
use crate::game::Game;
use crate::invariants::InvariantViolation;
use protocol::{CountryId, FirmId};
use protocol::{EventId, Tick};
use crate::query::QueryError;
use protocol::chain::{FirmProfileView, FirmStatus};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// Save format of this track's state. Raise it by one whenever
/// `StatePostState` changes shape; the save format of the game follows.
pub const FORMAT: u16 = 0;

/// State of track O. Part of the save game and the checksum.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatePostState {
    /// The state post of each country.
    pub state_posts: BTreeMap<CountryId, FirmId>,
}

/// The state post of `country`, if it has one (none after its liquidation,
/// none in a state without a state post). Lookup for other tracks
/// (`handover.rs`, `border.rs`, `contract.rs`); no track branches on it in
/// its own chain logic.
pub fn state_post_of(g: &Game, country: CountryId) -> Option<FirmId> {
    g.state.chain.state_post.state_posts.get(&country).copied()
}

/// The country whose state post `firm` is, if it is one.
pub fn country_of_state_post(g: &Game, firm: FirmId) -> Option<CountryId> {
    g.state
        .chain
        .state_post
        .state_posts
        .iter()
        .find_map(|(c, f)| (*f == firm).then_some(*c))
}

/// `firm.profile`: how a firm appears and whether it is still in business.
/// The same answer for every firm; the state post differs only in
/// `state_post_of` (O-01).
pub(crate) fn query_firm_profile(g: &Game, args: &Value) -> Result<Value, QueryError> {
    let id = crate::query::arg_u64(args, "firm")?;
    let firm = u32::try_from(id)
        .ok()
        .map(FirmId)
        .filter(|f| g.state.firms.iter().any(|x| x.id == *f))
        .ok_or(QueryError::NotFound { kind: "firm", id })?;
    let brand = g.state.chain.site.brands.get(&firm);
    let status = if super::insolvency::is_liquidated(g, firm) {
        FirmStatus::Liquidated
    } else {
        FirmStatus::Active
    };
    let view = FirmProfileView {
        implemented: true,
        firm: Some(firm),
        brand: brand.map(|b| b.style),
        color_rgb: brand.map(|b| b.color_rgb),
        status: Some(status),
        state_post_of: country_of_state_post(g, firm),
    };
    Ok(serde_json::to_value(view).expect("views serialize"))
}

/// Every tick.
pub(crate) fn step(_g: &mut Game, _tick: Tick, _out: &mut Out) {}

/// At the start of each day, after `day.started` (`day_event`).
pub(crate) fn start_day(_g: &mut Game, _tick: Tick, _day_event: EventId, _out: &mut Out) {}

/// Self-checks of this track (codes in `crate::invariants::RULES`).
pub(crate) fn check(_g: &Game, _out: &mut Vec<InvariantViolation>) {}

/// Once at world generation: state posts and their start networks.
pub(crate) fn world_generated(_g: &mut Game, _out: &mut Out) {}

/// What the start network puts into one town (spec "Startnetz je Staat").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TownPlan {
    /// A site with sorting at the edge of town.
    pub sorting_site: bool,
    /// A small site for delivery only (towns below the sorting size).
    pub delivery_site: bool,
    /// A post office at the market.
    pub post_office: bool,
    /// Counters in rented shops.
    pub counters: u32,
    /// Street mailboxes.
    pub mailboxes: u32,
}

/// Plan of the start network for a town of `citizens` (O-09, O-10). Pure:
/// all thresholds come from `balance/state_post.ron`.
pub fn plan_town(citizens: u32, b: &content::chain::state_post::StatePostBalance) -> TownPlan {
    let n = &b.start_network;
    let sorting_site = citizens >= n.sorting_from_citizens;
    TownPlan {
        sorting_site,
        delivery_site: !sorting_site && citizens < n.delivery_site_below_citizens,
        post_office: citizens >= n.post_office_from_citizens,
        counters: rounded_share(citizens, b.citizens_per_counter),
        mailboxes: rounded_share(citizens, b.citizens_per_mailbox),
    }
}

/// `citizens / per`, rounded half up, at least 1.
fn rounded_share(citizens: u32, per: u32) -> u32 {
    if per == 0 {
        return 1;
    }
    ((u64::from(citizens) * 2 + u64::from(per)) / (u64::from(per) * 2)).max(1) as u32
}

/// Record of the state aid a state post received.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AidRecord {
    pub grants: u8,
    /// Day number of the last grant.
    pub last_day: Option<u32>,
}

/// Amount of state aid due today (O-44, O-46, O-47, O-48), or `None`.
/// `cash` is the state post's balance, `treasury` the state's. Never more
/// than the treasury holds; nothing when the treasury is empty.
pub fn aid_due(
    cash: i64,
    treasury: i64,
    today: u32,
    record: &AidRecord,
    rules: &content::chain::state_post::StateAid,
) -> Option<i64> {
    if cash >= rules.below_cents || record.grants >= rules.max_grants {
        return None;
    }
    if let Some(last) = record.last_day
        && today < last.saturating_add(u32::from(rules.min_days_between))
    {
        return None;
    }
    let amount = rules.amount_cents.min(treasury);
    (amount > 0).then_some(amount)
}

/// Minimum bid of an auction lot: per mille of its book value, rounded
/// down, at least one cent (decision 79).
pub fn min_bid(book_value: i64, rules: &content::chain::state_post::Liquidation) -> i64 {
    (i128::from(book_value.max(0)) * i128::from(rules.min_bid_permille) / 1000).max(1) as i64
}

/// One bid on a lot: bidder and amount, in the order the bids came in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bid {
    pub firm: FirmId,
    pub amount: i64,
}

/// The winning bid of a lot at its close (O-56): the highest bid at or
/// above the minimum that the bidder can still pay; on a tie the earlier
/// bid wins. `cash` gives a firm's balance at the close.
pub fn winning_bid(bids: &[Bid], min_bid: i64, cash: impl Fn(FirmId) -> i64) -> Option<Bid> {
    let mut best: Option<Bid> = None;
    for b in bids {
        if b.amount < min_bid || b.amount > cash(b.firm) {
            continue;
        }
        if best.is_none_or(|w| b.amount > w.amount) {
            best = Some(*b);
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use content::chain::state_post::{StartNetwork, StateAid, StatePostBalance};

    fn balance(sorting: u32, office: u32, counter: u32) -> StatePostBalance {
        StatePostBalance {
            citizens_per_counter: counter,
            citizens_per_mailbox: 500,
            start_network: StartNetwork {
                sorting_from_citizens: sorting,
                post_office_from_citizens: office,
                delivery_site_below_citizens: sorting,
            },
            ..Default::default()
        }
    }

    #[test]
    fn start_network_follows_the_thresholds() {
        let b = balance(8000, 4000, 1500);
        let plans: Vec<_> = [300, 3999, 4000, 7999, 8000, 20_000]
            .map(|c| plan_town(c, &b))
            .to_vec();
        assert_eq!(plans.iter().map(|p| p.sorting_site).collect::<Vec<_>>(), [false, false, false, false, true, true]);
        assert_eq!(plans.iter().map(|p| p.delivery_site).collect::<Vec<_>>(), [true, true, true, true, false, false]);
        assert_eq!(plans.iter().map(|p| p.post_office).collect::<Vec<_>>(), [false, false, true, true, true, true]);
        assert_eq!(plans.iter().map(|p| p.counters).collect::<Vec<_>>(), [1, 3, 3, 5, 5, 13]);
        assert_eq!(plans.iter().map(|p| p.mailboxes).collect::<Vec<_>>(), [1, 8, 8, 16, 16, 40]);
    }

    #[test]
    fn start_network_follows_changed_balance() {
        let b = balance(5000, 2000, 1000);
        let p = plan_town(4000, &b);
        assert!(!p.sorting_site && p.delivery_site && p.post_office);
        assert_eq!(p.counters, 4);
        assert!(plan_town(5000, &b).sorting_site);
    }

    fn rules() -> StateAid {
        StateAid { below_cents: 500, amount_cents: 1000, max_grants: 2, min_days_between: 30 }
    }

    #[test]
    fn aid_only_below_threshold_with_limits() {
        let r = rules();
        let none = AidRecord::default();
        assert_eq!(aid_due(500, 10_000, 0, &none, &r), None, "not below");
        assert_eq!(aid_due(499, 10_000, 0, &none, &r), Some(1000));
        let once = AidRecord { grants: 1, last_day: Some(10) };
        assert_eq!(aid_due(0, 10_000, 39, &once, &r), None, "too soon");
        assert_eq!(aid_due(0, 10_000, 40, &once, &r), Some(1000));
        let twice = AidRecord { grants: 2, last_day: Some(40) };
        assert_eq!(aid_due(0, 10_000, 400, &twice, &r), None, "max grants");
    }

    #[test]
    fn firm_profile_is_the_same_for_every_firm() {
        let mut s = protocol::GameSettings::new(11, protocol::SetupId::new("small_test").unwrap());
        s.firms = 2;
        let content = std::sync::Arc::new(content::ContentSet::load_repo_default().expect("content").content);
        let mut g = Game::new(s, content).expect("game starts").0;
        let f = g.state.firms[0].id;
        g.state.chain.state_post.state_posts.insert(CountryId(0), f);
        let v: FirmProfileView =
            serde_json::from_value(query_firm_profile(&g, &serde_json::json!({ "firm": f.0 })).unwrap()).unwrap();
        assert!(v.implemented);
        assert_eq!(v.status, Some(FirmStatus::Active));
        assert_eq!(v.state_post_of, Some(CountryId(0)));
        let other = g.state.firms[1].id;
        let w: FirmProfileView =
            serde_json::from_value(query_firm_profile(&g, &serde_json::json!({ "firm": other.0 })).unwrap()).unwrap();
        assert_eq!(w.state_post_of, None);
        assert!(query_firm_profile(&g, &serde_json::json!({ "firm": 999 })).is_err());
    }

    #[test]
    fn auction_minimum_and_winner() {
        let rules = content::chain::state_post::Liquidation {
            wind_down_days: 3,
            auction_days: 3,
            min_bid_permille: 300,
        };
        assert_eq!(min_bid(10_000, &rules), 3000);
        assert_eq!(min_bid(0, &rules), 1);
        let (a, b) = (FirmId(1), FirmId(2));
        let bids = [
            Bid { firm: a, amount: 2999 },
            Bid { firm: b, amount: 5000 },
            Bid { firm: a, amount: 5000 },
            Bid { firm: a, amount: 9000 },
        ];
        let cash = |f: FirmId| if f == a { 8000 } else { 100_000 };
        assert_eq!(winning_bid(&bids, 3000, cash), Some(Bid { firm: b, amount: 5000 }), "over cash and tie");
        assert_eq!(winning_bid(&bids[..1], 3000, cash), None, "below minimum");
    }

    #[test]
    fn aid_never_more_than_the_treasury() {
        let r = rules();
        let none = AidRecord::default();
        assert_eq!(aid_due(0, 300, 0, &none, &r), Some(300));
        assert_eq!(aid_due(0, 0, 0, &none, &r), None);
        assert_eq!(aid_due(0, -5, 0, &none, &r), None);
    }
}
