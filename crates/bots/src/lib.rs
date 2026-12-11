//! AI firms: one decision logic for every AI firm, profiles as data
//! (`balance/state_post.ron`, section `profile`).
//!
//! The AI reads a [`FirmView`] and returns commands; it never writes to the
//! simulation. The simulation builds the view, calls [`decide`] at most
//! once per `decide_every_minutes` per firm and sends the commands through
//! the normal command path of the firm, so every change it makes stands in
//! the command history. Replays compute the AI's commands again and do not
//! record them. No floating point numbers: decisions lead to commands and
//! must be deterministic.
//!
//! There is no branch on "is the state post" here; a firm differs from
//! another only by its profile.

use content::chain::state_post::AiProfile;
use protocol::{Command, PriceTierId, ServiceRef};

/// What the AI knows about its firm when it decides. Built by the
/// simulation from queries any firm may ask about itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FirmView {
    /// Game day number.
    pub today: u32,
    /// Current price tier per service.
    pub prices: Vec<(ServiceRef, PriceTierId)>,
    /// The tier the firm aims for while nothing forces a change.
    pub home_tier: PriceTierId,
    /// Price tiers from dearest to cheapest (`content/parcels/price_tiers`).
    pub tiers_dear_to_cheap: Vec<PriceTierId>,
    /// State aid grants received so far.
    pub aid_grants: u8,
}

/// The tier the firm wants now: its home tier, one tier cheaper per aid
/// grant (decision 76), never below the cheapest.
pub fn wanted_tier(view: &FirmView) -> Option<PriceTierId> {
    let tiers = &view.tiers_dear_to_cheap;
    let home = tiers.iter().position(|t| *t == view.home_tier)?;
    let at = (home + usize::from(view.aid_grants)).min(tiers.len().checked_sub(1)?);
    tiers.get(at).cloned()
}

/// Decide the commands of one firm. Slow profiles wait `reaction_days`
/// before replacing staff or vehicles (filled in with tracks B and C).
pub fn decide(view: &FirmView, _profile: &AiProfile) -> Vec<Command> {
    let mut out = Vec::new();
    if let Some(tier) = wanted_tier(view) {
        for (service, current) in &view.prices {
            if *current != tier {
                out.push(Command::PriceSetTier {
                    service: service.clone(),
                    tier: tier.clone(),
                });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tier(s: &str) -> PriceTierId {
        serde_json::from_value(serde_json::json!(s)).expect("tier id")
    }

    fn service() -> ServiceRef {
        serde_json::from_value(serde_json::json!({"parcel": "standard"})).expect("service")
    }

    fn view(current: &str, grants: u8) -> FirmView {
        FirmView {
            today: 0,
            prices: vec![(service(), tier(current))],
            home_tier: tier("expensive"),
            tiers_dear_to_cheap: ["expensive", "normal", "cheap"].map(tier).to_vec(),
            aid_grants: grants,
        }
    }

    #[test]
    fn sets_home_tier_once_and_then_stays() {
        let p = AiProfile::default();
        assert_eq!(decide(&view("normal", 0), &p).len(), 1);
        assert!(decide(&view("expensive", 0), &p).is_empty(), "slow: no change without aid");
    }

    #[test]
    fn one_tier_cheaper_per_aid_and_never_below_cheapest() {
        assert_eq!(wanted_tier(&view("expensive", 1)), Some(tier("normal")));
        assert_eq!(wanted_tier(&view("expensive", 2)), Some(tier("cheap")));
        assert_eq!(wanted_tier(&view("cheap", 5)), Some(tier("cheap")));
        assert!(decide(&view("cheap", 5), &AiProfile::default()).is_empty(), "no loop on cheapest");
    }
}
