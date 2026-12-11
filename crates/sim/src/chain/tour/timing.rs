//! How long a stop takes: its steps from getting out to getting back in,
//! each with its time from `balance/delivery.ron` and `balance/traffic.ron`
//! (C-17, C-27, C-29 to C-31, C-33, C-83).
//!
//! All times here are milliseconds of street time. The tour turns them
//! into ticks with `to_ticks`, which applies `stop_slowdown` of
//! `balance/delivery.ron` (Keith, 10.12.2026, question 29: an own, smaller
//! factor for the work at a stop).

use content::chain::delivery::{CarryLimit, StopTimes};
use serde::{Deserialize, Serialize};

/// A step of a stop.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    Alight,
    CargoDoorOpen,
    Search,
    Load,
    WalkThere,
    Ring,
    DoorWait,
    HandOver,
    Drop,
    Mailbox,
    Ramp,
    RollCage,
    Locker,
    Counter,
    PostboxEmpty,
    WalkBack,
    CargoDoorClose,
    Board,
}

/// What happens with one shipment at the door.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Handling {
    /// Handed over to someone at home.
    HandOver,
    /// Put on the doorstep (nobody at home).
    Drop,
    /// Carried to the door and back again (valuable, nobody at home).
    CarryBack,
    /// Handed over at a ramp.
    Ramp,
    /// Into a locker compartment.
    Locker,
    /// Handed over at a counter (pickup point or a valuable kept there).
    Counter,
    /// Taken from a counter or ramp into the vehicle (pickup tour).
    Collect,
}

/// One parcel carried at a stop: size in 125 mm cells, weight, handling.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Carried {
    pub cells: u32,
    pub grams: u32,
    pub handling: Handling,
}

/// Who opens the door at a residence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Door {
    /// Not a residence (ramp, locker, counter) or letters only: no ringing.
    NoRing,
    Opens,
    NobodyHome,
}

/// Everything that decides how long a stop takes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StopWork {
    /// One way from the parked vehicle to the door.
    pub walk_dm: u32,
    /// Cargo space sorted in tour order (track E).
    pub sorted: bool,
    pub door: Door,
    /// Letters of the stop: into the house mailbox, carried in the hand.
    pub letters: u32,
    /// Parcels, in carrying order.
    pub parcels: Vec<Carried>,
    /// A whole roll cage moved over the ramp, whatever is inside.
    pub roll_cage: bool,
    /// Emptying a mailbox at the street (pickup tour).
    pub postbox: bool,
    /// Traffic times of getting out of and into the vehicle.
    pub alight_ms: u32,
    pub board_ms: u32,
}

/// Group parcels into walks: in their order, as many as the limit allows;
/// a parcel bigger than the limit goes alone (C-30).
pub fn walks(parcels: &[Carried], limit: &CarryLimit) -> Vec<Vec<usize>> {
    let mut out: Vec<Vec<usize>> = Vec::new();
    let (mut cells, mut grams) = (0u32, 0u32);
    for (i, p) in parcels.iter().enumerate() {
        let fits = cells + p.cells <= limit.cells && grams + p.grams <= limit.grams;
        match out.last_mut() {
            Some(walk) if fits => {
                walk.push(i);
                cells += p.cells;
                grams += p.grams;
            }
            _ => {
                out.push(vec![i]);
                cells = p.cells;
                grams = p.grams;
            }
        }
    }
    out
}

/// The steps of a stop with their times, in order. The sum is the time of
/// the stop.
pub fn plan(work: &StopWork, t: &StopTimes, limit: &CarryLimit) -> Vec<(Step, u64)> {
    let ms = u64::from;
    let walk_ms = u64::from(work.walk_dm) * 1000 / u64::from(t.carry_walk_dm_per_s.max(1));
    let mut s = vec![(Step::Alight, ms(work.alight_ms)), (Step::CargoDoorOpen, ms(t.cargo_door_ms))];
    let delivers = work.letters > 0 || !work.parcels.is_empty();
    if delivers {
        let search = ms(t.search_ms) + if work.sorted { 0 } else { ms(t.search_unsorted_ms) };
        s.push((Step::Search, search));
    }
    let mut groups: Vec<Vec<usize>> = if work.roll_cage { Vec::new() } else { walks(&work.parcels, limit) };
    if groups.is_empty() && (work.letters > 0 || work.roll_cage || work.postbox) {
        groups.push(Vec::new());
    }
    let mut rang = false;
    for (n, group) in groups.iter().enumerate() {
        s.push((Step::WalkThere, walk_ms));
        if n == 0 && work.letters > 0 {
            s.push((Step::Mailbox, ms(t.mailbox_ms)));
        }
        if n == 0 && work.roll_cage {
            s.push((Step::RollCage, ms(t.rollcage_move_ms)));
        }
        if n == 0 && work.postbox {
            s.push((Step::PostboxEmpty, ms(t.postbox_empty_ms)));
        }
        let rings = group.iter().any(|&i| {
            matches!(
                work.parcels[i].handling,
                Handling::HandOver | Handling::Drop | Handling::CarryBack
            )
        });
        if rings && !rang && work.door != Door::NoRing {
            rang = true;
            s.push((Step::Ring, ms(t.ring_ms)));
            if work.door == Door::NobodyHome {
                s.push((Step::DoorWait, ms(t.door_wait_ms)));
            }
        }
        for &i in group {
            match work.parcels[i].handling {
                Handling::HandOver => s.push((Step::HandOver, ms(t.hand_over_ms))),
                Handling::Drop => s.push((Step::Drop, ms(t.drop_ms))),
                Handling::CarryBack => {}
                Handling::Ramp => s.push((Step::Ramp, ms(t.ramp_ms_per_parcel))),
                Handling::Locker => s.push((Step::Locker, ms(t.locker_ms_per_parcel))),
                Handling::Counter | Handling::Collect => {
                    s.push((Step::Counter, ms(t.counter_ms_per_parcel)))
                }
            }
        }
        s.push((Step::WalkBack, walk_ms));
        let collected = group
            .iter()
            .filter(|&&i| work.parcels[i].handling == Handling::Collect)
            .count() as u64;
        if collected > 0 {
            s.push((Step::Load, collected * ms(t.load_ms_per_parcel)));
        }
    }
    s.push((Step::CargoDoorClose, ms(t.cargo_door_ms)));
    s.push((Step::Board, ms(work.board_ms)));
    s
}

/// Total of a plan.
pub fn total(plan: &[(Step, u64)]) -> u64 {
    plan.iter().map(|(_, ms)| ms).sum()
}

/// Ticks on the clock for street milliseconds, rounded up.
pub fn to_ticks(street_ms: u64, slowdown: u64, tick_ms: u64) -> u64 {
    (street_ms * slowdown.max(1)).div_ceil(tick_ms.max(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn times() -> StopTimes {
        crate::chain::tour::test_content().chain.delivery.times.clone()
    }

    fn limit() -> CarryLimit {
        crate::chain::tour::test_content().chain.delivery.carry.clone()
    }

    fn parcel(cells: u32, handling: Handling) -> Carried {
        Carried { cells, grams: 1000, handling }
    }

    fn work(parcels: Vec<Carried>, door: Door) -> StopWork {
        StopWork {
            walk_dm: 200,
            sorted: true,
            door,
            letters: 0,
            parcels,
            roll_cage: false,
            postbox: false,
            alight_ms: 2000,
            board_ms: 2000,
        }
    }

    fn count(plan: &[(Step, u64)], step: Step) -> usize {
        plan.iter().filter(|(s, _)| *s == step).count()
    }

    /// C-30: walks = n / k rounded up; each walk adds there and back.
    #[test]
    fn walks_follow_the_carry_limit() {
        let l = limit();
        let k = (l.cells / 8) as usize; // S parcels of 8 cells
        for n in [1, k, k + 1, 3 * k] {
            let p = vec![parcel(8, Handling::HandOver); n];
            assert_eq!(walks(&p, &l).len(), n.div_ceil(k), "n = {n}");
            let plan = plan(&work(p, Door::Opens), &times(), &l);
            assert_eq!(count(&plan, Step::WalkThere), n.div_ceil(k));
            assert_eq!(count(&plan, Step::WalkBack), n.div_ceil(k));
        }
        // a parcel above the limit goes alone
        let big = vec![parcel(64, Handling::HandOver), parcel(4, Handling::HandOver)];
        assert_eq!(walks(&big, &l), vec![vec![0], vec![1]]);
    }

    /// C-31: more parcels take longer; same work, same time.
    #[test]
    fn time_follows_the_amount() {
        let (t, l) = (times(), limit());
        let one = total(&plan(&work(vec![parcel(8, Handling::HandOver)], Door::Opens), &t, &l));
        let six = total(&plan(&work(vec![parcel(8, Handling::HandOver); 6], Door::Opens), &t, &l));
        assert!(six > one);
        let again = total(&plan(&work(vec![parcel(8, Handling::HandOver); 6], Door::Opens), &t, &l));
        assert_eq!(six, again);
    }

    /// C-17: without tour order the stop takes exactly `search_unsorted_ms`
    /// longer.
    #[test]
    fn unsorted_cargo_adds_search_time() {
        let (t, l) = (times(), limit());
        let mut w = work(vec![parcel(8, Handling::HandOver)], Door::Opens);
        let sorted = total(&plan(&w, &t, &l));
        w.sorted = false;
        assert_eq!(total(&plan(&w, &t, &l)), sorted + u64::from(t.search_unsorted_ms));
    }

    /// C-41: letters only: no ringing, no waiting, whoever is at home.
    #[test]
    fn letters_need_no_ringing() {
        let (t, l) = (times(), limit());
        for door in [Door::NoRing, Door::Opens, Door::NobodyHome] {
            let mut w = work(Vec::new(), door);
            w.letters = 3;
            let p = plan(&w, &t, &l);
            assert_eq!(count(&p, Step::Ring), 0);
            assert_eq!(count(&p, Step::DoorWait), 0);
            assert_eq!(count(&p, Step::Mailbox), 1);
        }
    }

    /// C-42, C-43: at home the parcel is handed over, otherwise the driver
    /// waits and drops it.
    #[test]
    fn nobody_home_waits_and_drops() {
        let (t, l) = (times(), limit());
        let home = plan(&work(vec![parcel(8, Handling::HandOver)], Door::Opens), &t, &l);
        assert_eq!(count(&home, Step::Ring), 1);
        assert_eq!(count(&home, Step::HandOver), 1);
        assert_eq!(count(&home, Step::DoorWait), 0);
        let away = plan(&work(vec![parcel(8, Handling::Drop)], Door::NobodyHome), &t, &l);
        assert_eq!(count(&away, Step::DoorWait), 1);
        assert_eq!(count(&away, Step::Drop), 1);
    }

    /// C-33: a roll cage is one walk whatever it holds.
    #[test]
    fn roll_cage_is_one_move() {
        let (t, l) = (times(), limit());
        let mut few = work(vec![parcel(8, Handling::Ramp); 2], Door::NoRing);
        few.roll_cage = true;
        let mut many = few.clone();
        many.parcels = vec![parcel(8, Handling::Ramp); 40];
        let (a, b) = (plan(&few, &t, &l), plan(&many, &t, &l));
        assert_eq!(total(&a), total(&b));
        assert_eq!(count(&a, Step::RollCage), 1);
        assert_eq!(count(&a, Step::WalkThere), 1);
    }

    /// C-83: doubling the handover time makes a stop with one handover
    /// exactly that much longer.
    #[test]
    fn times_come_from_the_data() {
        let (mut t, l) = (times(), limit());
        let w = work(vec![parcel(8, Handling::HandOver)], Door::Opens);
        let before = total(&plan(&w, &t, &l));
        t.hand_over_ms *= 2;
        assert_eq!(total(&plan(&w, &t, &l)), before + u64::from(t.hand_over_ms / 2));
    }

    /// C-27: street time doubles with the slowdown (30 against 15).
    #[test]
    fn street_time_scales_with_the_slowdown() {
        let (t, l) = (times(), limit());
        let p = plan(&work(vec![parcel(8, Handling::HandOver)], Door::Opens), &t, &l);
        for (_, ms) in &p {
            let a = to_ticks(*ms, 30, 10_000);
            let b = to_ticks(*ms, 15, 10_000);
            assert!(a.abs_diff(2 * b) <= 1, "{ms}: {a} vs {b}");
        }
    }
}
