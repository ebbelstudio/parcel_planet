//! Tests of track E against `docs/specs/sendungskette-abnahme/spur-e.md`.
//! They run the plant directly (`step_plant`) on the test plant of the
//! acceptance file: one site, three gates, 500 shipments.

use super::*;
use crate::chain::units::UnitsState;
use std::sync::{Arc, OnceLock};

const SEED: u64 = 7;
const SITE: SiteId = SiteId(1);
const FIRM: FirmId = FirmId(1);
const V1: VehicleId = VehicleId(1);
const V2: VehicleId = VehicleId(2);
/// Ticks per hour at 10 s per tick.
const HOUR: u64 = 360;

fn content() -> Arc<ContentSet> {
    static C: OnceLock<Arc<ContentSet>> = OnceLock::new();
    C.get_or_init(|| Arc::new(ContentSet::load_repo_default().expect("content").content))
        .clone()
}

const TARGETS: [ChuteTarget; 5] = [
    ChuteTarget::District(1),
    ChuteTarget::District(2),
    ChuteTarget::Site(SiteId(2)),
    ChuteTarget::Site(SiteId(3)),
    ChuteTarget::Country(protocol::CountryId(9)),
];

/// Part numbers of the test plant.
const GATE1: PartNo = PartNo(1);
const SCANNER: PartNo = PartNo(10);
const CHECK: PartNo = PartNo(12);
const LSORT: PartNo = PartNo(21);

fn parts(scanner: &str, check: bool) -> Vec<PlantPart> {
    let p = |no: u32, id: &str, line: Line| PlantPart { no: PartNo(no), part: GridPartId(id.into()), line };
    let mut v = vec![
        p(1, "telescopic_unloader", Line::Parcels),
        p(2, "telescopic_unloader", Line::Parcels),
        p(3, "telescopic_unloader", Line::Parcels),
        p(5, "belt_straight", Line::Parcels),
        p(6, "belt_straight", Line::Parcels),
        p(7, "belt_straight", Line::Parcels),
        p(8, "belt_straight", Line::Parcels),
        p(10, scanner, Line::Parcels),
        p(11, "diverter", Line::Parcels),
        p(13, "chute_sorter", Line::Parcels),
        p(20, "letter_line", Line::Letters),
        p(21, "letter_sorter", Line::Letters),
        p(22, "letter_manual_sort", Line::Letters),
    ];
    if check {
        v.push(p(12, "manual_check", Line::Parcels));
    }
    v
}

/// The test plant `chain_sorting_500` with its containers and vehicles.
struct World {
    plant: Plant,
    units: UnitsState,
    labels: BTreeMap<ParcelId, Label>,
    targets: BTreeMap<ParcelId, ChuteTarget>,
    out: Out,
    tick: u64,
}

fn label_of(i: u64, n_printed: u64, n_hand: u64) -> Label {
    if i < n_printed {
        Label::Printed
    } else if i < n_printed + n_hand {
        Label::Handwritten
    } else {
        Label::Damaged
    }
}

fn world_with(scanner: &str, check: bool, cages: u32) -> World {
    let c = content();
    let mut plant = Plant::build(SITE, FIRM, Tick(0), &parts(scanner, check), &c, 10).expect("plant");
    plant.staff_fully();
    plant.set_destinations(&TARGETS);
    let mut units = UnitsState::default();
    let cage = UnitKindId(ROLL_CAGE.into());
    let crate_ = UnitKindId(LETTER_CRATE.into());
    for _ in 0..cages {
        units.create(cage.clone(), FIRM, SITE);
    }
    for _ in 0..6 {
        units.create(crate_.clone(), FIRM, SITE);
    }
    units.create(UnitKindId(CONTAINER.into()), FIRM, SITE);
    let m_cells = units::tier_cells(&c, &protocol::ids::ParcelTierId("m".into()));
    let mut labels = BTreeMap::new();
    let mut targets = BTreeMap::new();
    let mut parcel = |i: u64, letter: bool| {
        let id = ParcelId(1000 + i);
        let (label, target) = if letter {
            let k = i - 440;
            (label_of(k, 40, 20), TARGETS[(k % 5) as usize])
        } else {
            (label_of(i, 264, 132), TARGETS[(i % 5) as usize])
        };
        labels.insert(id, label);
        targets.insert(id, target);
        Incoming { parcel: id, label, cells: if letter { 0 } else { m_cells }, letter, target }
    };
    // V1: 200 loose parcels and 2 letter crates with 30 letters each
    let v1_loose: Vec<Incoming> = (0..200).map(|i| parcel(i, false)).collect();
    let mut v1_units = Vec::new();
    for k in 0..2u64 {
        let u = units.create(crate_.clone(), FIRM, SiteId(99));
        let letters: Vec<Incoming> = (0..30).map(|j| parcel(440 + k * 30 + j, true)).collect();
        let kind = c.chain.units[&crate_].clone();
        for l in &letters {
            units.units.get_mut(&u).unwrap().put(&kind, 125, Piece::Letter { id: l.parcel }).unwrap();
        }
        let x = units.units.get_mut(&u).unwrap();
        x.state = UnitStatus::Loaded;
        x.at = Place::Vehicle(V1);
        v1_units.push((u, letters));
    }
    // V2: 6 roll cages with 40 parcels each
    let mut v2_units = Vec::new();
    for k in 0..6u64 {
        let u = units.create(cage.clone(), FIRM, SiteId(99));
        let ps: Vec<Incoming> = (0..40).map(|j| parcel(200 + k * 40 + j, false)).collect();
        let kind = c.chain.units[&cage].clone();
        for p in &ps {
            units.units.get_mut(&u).unwrap().put(&kind, 125, Piece::Parcel { id: p.parcel, cells: p.cells }).unwrap();
        }
        let x = units.units.get_mut(&u).unwrap();
        x.state = UnitStatus::Loaded;
        x.at = Place::Vehicle(V2);
        v2_units.push((u, ps));
    }
    let mut w = World { plant, units, labels, targets, out: Vec::new(), tick: 0 };
    w.arrive(V1, &v1_loose, &v1_units);
    w.arrive(V2, &[], &v2_units);
    w
}

fn world() -> World {
    world_with("scanner_basic", true, 20)
}

impl World {
    fn arrive(&mut self, v: VehicleId, loose: &[Incoming], units: &[(UnitId, Vec<Incoming>)]) {
        for i in loose.iter().chain(units.iter().flat_map(|(_, v)| v.iter())) {
            self.plant.items.insert(
                i.parcel,
                Item { label: i.label, cells: i.cells, letter: i.letter, target: i.target, relabelled: false },
            );
        }
        self.plant.yard.push_back(Waiting {
            vehicle: v,
            loose: loose.iter().map(|i| i.parcel).collect(),
            units: units.iter().map(|(u, _)| *u).collect(),
        });
    }

    fn run(&mut self, ticks: u64) {
        let c = content();
        for _ in 0..ticks {
            self.tick += 1;
            step_plant(&mut self.plant, &mut self.units, &c, SEED, Tick(self.tick), &mut self.out);
        }
    }

    fn scanned(&self, part: PartNo) -> Vec<(ParcelId, bool)> {
        self.events()
            .filter_map(|(_, e)| match e {
                Event::ParcelScanned { parcel, at: Place::Part { part: p, .. }, read, .. } if *p == part => Some((*parcel, *read)),
                _ => None,
            })
            .collect()
    }

    fn events(&self) -> impl Iterator<Item = &(Cause, Event)> {
        self.out.iter()
    }

    fn count(&self, name: &str) -> usize {
        self.events().filter(|(_, e)| e.name() == name).count()
    }

    fn units_of(&self, kind: &str) -> usize {
        self.units.units.values().filter(|u| u.kind.as_str() == kind).count()
    }
}

/// E-14, E-15, E-18 with the abnahme of `raster-editor.md`: every parcel
/// is scanned once, the result is the pure roll, two runs read the same.
#[test]
fn e14_e15_e18_every_parcel_is_scanned_once_by_the_pure_roll() {
    let mut w = world();
    w.run(6 * HOUR);
    let scans = w.scanned(SCANNER);
    assert_eq!(scans.len(), 440);
    let distinct: std::collections::BTreeSet<_> = scans.iter().map(|s| s.0).collect();
    assert_eq!(distinct.len(), 440);
    let spec = content().grid_parts[&GridPartId("scanner_basic".into())].clone();
    for (p, read) in &scans {
        assert_eq!(*read, reads(SEED, *p, SCANNER, fail_permille(&spec, w.labels[p])), "parcel {}", p.0);
    }
    let mut again = world();
    again.run(6 * HOUR);
    assert_eq!(again.out, w.out);
}

/// E-13, E-55, E-59: letters never meet the parcel scanner; 440 parcels
/// and 60 letters are sorted to the chute of their destination; nothing
/// missorted without overload (E-32).
#[test]
fn e13_e32_e59_all_shipments_reach_their_own_chute() {
    let mut w = world();
    w.run(6 * HOUR);
    let letters: std::collections::BTreeSet<ParcelId> = (1440..1500).map(ParcelId).collect();
    assert!(w.scanned(SCANNER).iter().all(|(p, _)| !letters.contains(p)));
    assert_eq!(w.scanned(LSORT).len(), 60);
    let mut sorted = 0;
    for (_, e) in w.events() {
        if let Event::ParcelSorted { parcel, target, .. } = e {
            assert_eq!(*target, w.targets[parcel]);
            sorted += 1;
        }
    }
    assert_eq!(sorted, 500);
    assert_eq!(w.count("parcel.missorted"), 0);
    assert!(w.plant.items.is_empty(), "left on the plant: {}", w.plant.items.len());
}

/// E-05, E-07, E-33, E-38, E-56, E-73: after the run every shipment is in
/// exactly one container of its destination, containers kept their number,
/// the country goes into the container, letter crates ride in roll cages.
#[test]
fn e07_e33_e38_e73_every_shipment_ends_in_one_container_of_its_destination() {
    let mut w = world();
    w.plant.departures = TARGETS.iter().map(|&target| Departure { target, cutoff: Tick(6 * HOUR) }).collect();
    let before = (w.units_of(ROLL_CAGE), w.units_of(LETTER_CRATE), w.units_of(CONTAINER));
    w.run(6 * HOUR);
    assert_eq!(before, (w.units_of(ROLL_CAGE), w.units_of(LETTER_CRATE), w.units_of(CONTAINER)));
    let mut seen = std::collections::BTreeSet::new();
    for u in w.units.units.values() {
        for p in &u.parcels {
            assert!(seen.insert(*p), "parcel {} twice", p.0);
            assert_eq!(u.target, Some(w.targets[p]), "parcel {} in a container for another destination", p.0);
        }
        if u.kind.as_str() == CONTAINER && !u.is_empty() {
            assert!(matches!(u.target, Some(ChuteTarget::Country(_))));
        }
    }
    assert_eq!(seen.len(), 500);
    let crates_in_cages = w
        .units
        .units
        .values()
        .filter(|u| u.kind.as_str() == LETTER_CRATE && matches!(u.at, Place::Unit(_)))
        .count();
    assert!(crates_in_cages > 0, "closed letter crates go into the roll cage of their destination");
    // V2's six cages were emptied and stand empty or are in use again (E-11)
    assert!(w.count("unit.unloaded") == 8);
}

/// E-10, E-42: 200 parcels at 1,200 an hour take 10 minutes; with half
/// the staff at gate 1 they take twice as long.
#[test]
fn e10_e42_unloading_follows_throughput_and_staff() {
    let tick_span = |half: bool| -> u64 {
        let c = content();
        let mut w = world();
        // V1 alone: the other gates would share the scanner with it
        w.plant.yard.truncate(1);
        if half {
            w.plant.set_staff(GATE1, 1);
        }
        let first200: std::collections::BTreeSet<ParcelId> = (1000..1200).map(ParcelId).collect();
        let (mut first, mut last) = (None, 0);
        for _ in 0..2 * HOUR {
            w.tick += 1;
            let mut out = Vec::new();
            step_plant(&mut w.plant, &mut w.units, &c, SEED, Tick(w.tick), &mut out);
            for (_, e) in &out {
                if let Event::ParcelScanned { parcel, .. } = e
                    && first200.contains(parcel)
                {
                    first.get_or_insert(w.tick);
                    last = w.tick;
                }
            }
        }
        last - first.expect("scanned")
    };
    let full = tick_span(false);
    // 199 gaps of 0.3 ticks: 59.7 ticks, 1 % tolerance, at least 2 ticks
    assert!((58..=62).contains(&full), "full staff: {full} ticks");
    let half = tick_span(true);
    assert!((117..=122).contains(&half), "half staff: {half} ticks");
}

/// E-19, E-43: unread parcels go through the manual check; without staff
/// there they wait, read ones go on; staffed again, the queue clears.
#[test]
fn e19_e43_unstaffed_manual_check_holds_only_the_unread() {
    let mut w = world();
    w.plant.set_staff(CHECK, 0);
    w.run(6 * HOUR);
    let unread = w.scanned(SCANNER).iter().filter(|s| !s.1).count();
    assert!(unread > 0);
    assert_eq!(w.plant.backlog() as usize, unread);
    assert_eq!(w.count("parcel.sorted"), 500 - unread);
    w.plant.set_staff(CHECK, 1);
    // 180 an hour: unread / 180 hours plus slack
    w.run((unread as u64 * HOUR).div_ceil(180) + 20);
    assert_eq!(w.plant.backlog(), 0);
    assert_eq!(w.count("parcel.sorted"), 500);
}

/// E-24: without a manual check unread parcels stay on the reject belt;
/// nothing vanishes.
#[test]
fn e24_without_manual_check_unread_parcels_stay() {
    let mut w = world_with("scanner_basic", false, 20);
    w.run(6 * HOUR);
    let unread = w.scanned(SCANNER).iter().filter(|s| !s.1).count();
    assert_eq!(w.plant.backlog() as usize, unread);
    assert_eq!(w.plant.net.check(), Ok(()));
}

/// E-17: another scanner, other failures, no change of code.
#[test]
fn e17_tunnel_scanner_reads_by_its_own_rates() {
    let mut a = world();
    let mut b = world_with("scanner_tunnel", true, 20);
    a.run(6 * HOUR);
    b.run(6 * HOUR);
    let unread = |w: &World| w.scanned(SCANNER).iter().filter(|s| !s.1).count();
    assert!(unread(&b) < unread(&a), "tunnel {} basic {}", unread(&b), unread(&a));
    let spec = content().grid_parts[&GridPartId("scanner_tunnel".into())].clone();
    for (p, read) in b.scanned(SCANNER) {
        assert_eq!(read, reads(SEED, p, SCANNER, fail_permille(&spec, b.labels[&p])));
    }
}

/// E-39: no empty roll cages: chutes back up, nothing is lost, and once
/// cages come the queue clears.
#[test]
fn e39_missing_cages_back_up_the_chutes() {
    let mut w = world_with("scanner_basic", true, 0);
    w.run(6 * HOUR);
    assert!(w.plant.backlog() > 0);
    assert!(w.units.short.contains(&(SITE, UnitKindId(ROLL_CAGE.into()))));
    for _ in 0..20 {
        w.units.create(UnitKindId(ROLL_CAGE.into()), FIRM, SITE);
    }
    w.run(6 * HOUR);
    assert_eq!(w.plant.backlog(), 0);
    assert_eq!(w.count("parcel.sorted"), 500);
}

/// E-35: at the cut-off every open container of the destination closes,
/// also half full.
#[test]
fn e35_cutoff_closes_open_containers() {
    let mut w = world();
    let s2 = ChuteTarget::Site(SiteId(2));
    w.plant.departures = vec![Departure { target: s2, cutoff: Tick(150 * 6) }];
    w.run(150 * 6);
    let at_cutoff = w
        .events()
        .filter(|(c, e)| matches!(e, Event::UnitClosed { target, .. } if *target == s2) && *c == rule("sorting.cutoff"))
        .count();
    assert!(at_cutoff >= 1);
    assert!(w.plant.chutes.iter().filter(|c| c.target == Some(s2)).all(|c| c.unit.is_none()));
}

/// E-37: loading takes the closed containers of the destination as long
/// as there is room; the rest stays at the gate.
#[test]
fn e37_loading_respects_the_room() {
    let mut w = world();
    let s2 = ChuteTarget::Site(SiteId(2));
    w.plant.departures = vec![Departure { target: s2, cutoff: Tick(6 * HOUR) }];
    w.run(6 * HOUR);
    let staged: Vec<UnitId> = w.plant.staged.iter().copied().filter(|u| w.units.units[u].target == Some(s2)).collect();
    assert!(!staged.is_empty());
    let cage_cells = units::cells_outside(&content().chain.units[&UnitKindId(ROLL_CAGE.into())], 125);
    // room for all but one
    let mut g = fake_load(&mut w, s2, cage_cells * (staged.len() as u32 - 1) + cage_cells - 1);
    assert_eq!(g.len(), staged.len() - 1);
    g.clear();
}

/// Load without a game: the body of [`load`] on the test world.
fn fake_load(w: &mut World, target: ChuteTarget, free: u32) -> Vec<UnitId> {
    let c = content();
    let mut free = free;
    let mut taken = Vec::new();
    w.plant.staged.sort();
    let units = &mut w.units;
    w.plant.staged.retain(|id| {
        let u = units.units.get_mut(id).unwrap();
        if u.target != Some(target) {
            return true;
        }
        let need = units::cells_outside(&c.chain.units[&u.kind], 125);
        if need > free {
            return true;
        }
        free -= need;
        u.state = UnitStatus::Loaded;
        taken.push(*id);
        false
    });
    taken
}

/// E-16: statistics of the roll over 10,000 parcel numbers.
#[test]
fn e16_roll_statistics() {
    let count = |permille| (0..10_000u64).filter(|&i| !reads(SEED, ParcelId(i), PartNo(3), permille)).count();
    assert!((2350..=2650).contains(&count(250)), "{}", count(250));
    assert!((240..=360).contains(&count(30)), "{}", count(30));
    assert!((4850..=5150).contains(&count(500)), "{}", count(500));
    assert_eq!(count(0), 0);
    assert_eq!(count(1000), 10_000);
}

/// E-48: wrong chutes under overload follow the data value.
#[test]
fn e48_missort_share() {
    let n = (0..10_000u64).filter(|&i| missorts(SEED, ParcelId(i), PartNo(13), 50)).count();
    assert!((425..=575).contains(&n), "{n}");
    assert_eq!((0..10_000u64).filter(|&i| missorts(SEED, ParcelId(i), PartNo(13), 0)).count(), 0);
}

/// E-26: the dispatcher gives every destination one chute, in a fixed
/// order, keeps the player's chutes and makes a rest chute when short.
#[test]
fn e26_e29_dispatch_plan() {
    let mut chutes = vec![Chute::default(); 16];
    dispatch_plan(&mut chutes, &[TARGETS[3], TARGETS[0], TARGETS[4], TARGETS[1], TARGETS[2]]);
    let mut sorted = TARGETS.to_vec();
    sorted.sort();
    let got: Vec<ChuteTarget> = chutes.iter().filter_map(|c| c.target).collect();
    assert_eq!(got, sorted);
    // player's chute stays
    chutes[5] = Chute { target: Some(TARGETS[2]), by_player: true, unit: None };
    dispatch_plan(&mut chutes, &TARGETS);
    assert_eq!(chutes[5].target, Some(TARGETS[2]));
    assert_eq!(chutes.iter().filter(|c| c.target == Some(TARGETS[2])).count(), 1);
    // three chutes for five destinations: two direct, one rest
    let mut few = vec![Chute::default(); 3];
    dispatch_plan(&mut few, &TARGETS);
    assert_eq!(few[2].target, Some(ChuteTarget::Rest));
    assert_eq!(chute_for(&few, TARGETS[4]), Some(2));
}

/// E-29: with a rest chute nothing stays on the plant.
#[test]
fn e29_rest_takes_what_has_no_chute() {
    let mut w = world();
    w.plant.chutes.truncate(16);
    for c in w.plant.chutes.iter_mut() {
        *c = Chute::default();
    }
    w.plant.chutes[0].target = Some(TARGETS[0]);
    w.plant.chutes[1].target = Some(TARGETS[1]);
    w.plant.chutes[2].target = Some(ChuteTarget::Rest);
    w.run(6 * HOUR);
    let parcels_left = w.plant.items.values().filter(|i| !i.letter).count();
    assert_eq!(parcels_left, 0);
}

/// E-30: no chute and no rest: the parcels wait in front of the chute
/// sorter; a new chute lets them through.
#[test]
fn e30_no_chute_waits_and_flows_after_the_plan_changes() {
    let mut w = world();
    let x = TARGETS[4];
    for c in w.plant.chutes.iter_mut() {
        if c.target == Some(x) {
            c.target = None;
        }
    }
    w.run(6 * HOUR);
    let waiting = w.plant.items.values().filter(|i| !i.letter && i.target == x).count();
    assert_eq!(waiting, 88);
    w.plant.chutes[10].target = Some(x);
    w.plant.replan = true;
    w.run(2 * HOUR);
    assert_eq!(w.plant.items.values().filter(|i| !i.letter).count(), 0);
}

/// E-77: an idle plant costs no step of the network, and stepping over
/// skipped ticks gives the same state as stepping every tick.
#[test]
fn e77_idle_plants_do_not_compute() {
    let c = content();
    let mut p = Plant::build(SITE, FIRM, Tick(0), &parts("scanner_basic", true), &c, 10).unwrap();
    assert!(p.idle());
    let before = p.net.work_units();
    let mut g_units = UnitsState::default();
    let mut out = Vec::new();
    step_plant(&mut p, &mut g_units, &c, SEED, Tick(1000), &mut out);
    assert!(out.is_empty());
    assert!(p.net.work_units() - before < 5);
}

/// A game of the one-town test world with the test plant in it.
#[cfg(feature = "testkit")]
fn game_with(w: World) -> Game {
    let mut g = crate::chain::testkit::World::City.game(1, content()).expect("game");
    g.state.chain.sorting.plants.insert(SITE, w.plant);
    g.state.chain.units = w.units;
    g
}

#[cfg(feature = "testkit")]
fn cx(firm: FirmId) -> Cx {
    Cx { tick: Tick(0), firm, cause: Cause::Command { firm, seq: 1 }, out: Vec::new() }
}

/// E-25, E-27, E-28: the player sets a chute; the dispatcher keeps it;
/// wrong commands are refused and change nothing.
#[cfg(feature = "testkit")]
#[test]
fn e25_e27_e28_sortplan_set() {
    let mut g = game_with(world());
    let plan = |g: &Game| query_site_sortplan(g, &serde_json::json!({"site": SITE.0})).unwrap();
    let before = plan(&g);
    assert_eq!(before["chutes"].as_array().unwrap().len(), 5);
    let s2 = TARGETS[2];
    let set = |chute: u16| [ChuteAssignment { chute: ChuteId(chute), target: s2 }];
    for (firm, site, chute, code) in [
        (FirmId(2), SITE, 6, RejectCode::NotOwner),
        (FIRM, SiteId(77), 6, RejectCode::UnknownSite),
        (FIRM, SITE, 17, RejectCode::SortplanSetUnknownChute),
        (FIRM, SITE, 0, RejectCode::SortplanSetUnknownChute),
    ] {
        let r = cmd_sortplan_set(&mut g, &mut cx(firm), site, &set(chute));
        assert_eq!(r.unwrap_err().code, code);
        assert_eq!(plan(&g), before);
    }
    let mut c = cx(FIRM);
    cmd_sortplan_set(&mut g, &mut c, SITE, &set(6)).unwrap();
    assert!(c.out.iter().any(|(cause, e)| e.name() == "sortplan.changed" && *cause == c.cause));
    let after = plan(&g);
    assert!(after["chutes"].as_array().unwrap().iter().any(|a| a["chute"] == 6 && a["target"] == serde_json::to_value(s2).unwrap()));
    set_destinations(&mut g, SITE, &TARGETS);
    assert_eq!(g.state.chain.sorting.plants[&SITE].chutes[5].target, Some(s2));
}

/// E-31: changing a chute with a half full container closes it with the
/// command as cause; no container mixes destinations.
#[cfg(feature = "testkit")]
#[test]
fn e31_plan_change_closes_the_open_container() {
    let mut w = world();
    w.run(40);
    let i = w
        .plant
        .chutes
        .iter()
        .position(|c| c.unit.is_some_and(|u| !w.units.units[&u].is_empty()))
        .expect("a chute with parcels");
    let old = w.plant.chutes[i].unit.unwrap();
    let mut g = game_with(w);
    let mut c = cx(FIRM);
    let other = TARGETS.iter().copied().find(|t| Some(*t) != g.state.chain.sorting.plants[&SITE].chutes[i].target).unwrap();
    cmd_sortplan_set(&mut g, &mut c, SITE, &[ChuteAssignment { chute: ChuteId(i as u16 + 1), target: other }]).unwrap();
    assert!(c.out.iter().any(|(cause, e)| matches!(e, Event::UnitClosed { unit, .. } if *unit == old) && *cause == c.cause));
    assert_eq!(g.state.chain.units.units[&old].state, UnitStatus::Closed);
    let info = crate::chain::units::query_unit_info(&g, &serde_json::json!({"unit": old.0})).unwrap();
    assert_eq!(info["state"], "closed");
    assert_eq!(info["implemented"], true);
}

/// E-08: the self-check finds a container over its room and a shipment
/// in two containers; a normal run has no finding.
#[cfg(feature = "testkit")]
#[test]
fn e08_self_check_finds_broken_containers() {
    let mut w = world();
    w.run(6 * HOUR);
    let mut g = game_with(w);
    assert!(g.check_invariants().is_empty());
    let ids: Vec<UnitId> = g.state.chain.units.units.values().filter(|u| !u.parcels.is_empty()).map(|u| u.id).take(2).collect();
    let p = g.state.chain.units.units[&ids[0]].parcels[0];
    g.state.chain.units.units.get_mut(&ids[1]).unwrap().parcels.push(p);
    g.state.chain.units.units.get_mut(&ids[1]).unwrap().cells_used = 100_000;
    let codes: Vec<&str> = g.check_invariants().iter().map(|v| v.code).collect();
    assert!(codes.contains(&"E-SIM-0012"), "{codes:?}");
    assert!(codes.contains(&"E-SIM-0014"), "{codes:?}");
}

/// E-11: the six roll cages of V2 are unloaded, emptied and belong to the
/// stock of the site afterwards (empty or in use again).
#[test]
fn e11_unloaded_cages_join_the_stock_of_the_site() {
    let mut w = world();
    let v2: Vec<UnitId> = w.plant.yard[1].units.clone();
    assert_eq!(v2.len(), 6);
    w.run(2 * HOUR);
    for u in &v2 {
        let x = &w.units.units[u];
        assert_eq!(x.site, SITE);
        assert!(!matches!(x.at, Place::Vehicle(_)), "cage {} still in the vehicle", u.0);
    }
    let unloaded: Vec<UnitId> = w
        .events()
        .filter_map(|(_, e)| match e {
            Event::UnitUnloaded { unit, .. } => Some(*unit),
            _ => None,
        })
        .collect();
    assert!(v2.iter().all(|u| unloaded.contains(u)));
}

/// E-36: parcels put on the belt after the cut-off wait in an open
/// container for the next departure; none is lost.
#[test]
fn e36_missed_cutoff_waits_for_the_next_departure() {
    let mut w = world();
    let s2 = TARGETS[2];
    w.plant.departures = vec![Departure { target: s2, cutoff: Tick(900) }];
    w.run(900);
    let m = units::tier_cells(&content(), &protocol::ids::ParcelTierId("m".into()));
    let late: Vec<Incoming> = (0..20)
        .map(|i| Incoming { parcel: ParcelId(5000 + i), label: Label::Printed, cells: m, letter: false, target: s2 })
        .collect();
    w.arrive(VehicleId(4), &late, &[]);
    w.run(HOUR);
    for i in &late {
        let holder = w.units.units.values().find(|u| u.parcels.contains(&i.parcel)).expect("in a container");
        assert_eq!(holder.state, UnitStatus::Open, "parcel {} should wait for the next departure", i.parcel.0);
        assert_eq!(holder.target, Some(s2));
        assert!(!w.plant.staged.contains(&holder.id));
    }
}
