//! Tests of track K in the test world `chain_city` (criteria K-xx in
//! `docs/specs/sendungskette-abnahme/spur-k.md`).

use super::*;
use crate::chain::testkit::{self, World, CITY_FREE_LOT};
use protocol::{CityId, Command, CommandEnvelope, CommandOutcome, COMMAND_VERSION};
use std::sync::{Arc, OnceLock};

fn content() -> Arc<ContentSet> {
    static C: OnceLock<Arc<ContentSet>> = OnceLock::new();
    C.get_or_init(|| Arc::new(ContentSet::load_repo_default().expect("content loads").content))
        .clone()
}

use content::ContentSet;

/// T1: firm 1 with an empty lot, firm 2 without.
fn t1() -> (Game, LotId) {
    // Three firms, so that firm 2 exists but owns no ground.
    let mut g = World::City.game(3, content()).expect("world");
    let lot = testkit::with_lot(&mut g, FirmId(1), CityId(0), CITY_FREE_LOT).expect("lot");
    (g, lot)
}

fn send(g: &mut Game, firm: u32, command: Command) -> Result<Vec<Event>, Reject> {
    let env = CommandEnvelope {
        version: COMMAND_VERSION,
        tick: g.tick(),
        firm: FirmId(firm),
        seq: 0,
        command,
    };
    match g.apply(&env) {
        CommandOutcome::Accepted { events } => Ok(events.into_iter().map(|e| e.event).collect()),
        CommandOutcome::Rejected { reject } => Err(reject),
    }
}

fn wall(on: BuildOn, a: (i32, i32), b: (i32, i32)) -> Command {
    Command::BuildWall {
        on,
        floor: FloorNo(0),
        from: GridPoint { x_m: a.0, y_m: a.1 },
        to: GridPoint { x_m: b.0, y_m: b.1 },
        kind: WallKindId::new("exterior").unwrap(),
    }
}

fn room_8x6(g: &mut Game, lot: LotId) -> SiteId {
    let on = BuildOn::Lot(lot);
    for (a, b) in [((2, 2), (10, 2)), ((10, 2), (10, 8)), ((10, 8), (2, 8)), ((2, 8), (2, 2))] {
        send(g, 1, wall(on, a, b)).expect("wall");
    }
    g.state.chain.build.by_lot[&lot]
}

fn cash(g: &Game, firm: u32) -> Cents {
    g.state.ledger.balance(&Account::Firm(FirmId(firm)))
}

/// Test-only money for long build sessions; moves it from the upkeep account so the sum stays.
fn fund(g: &mut Game, firm: u32, amount: Cents) {
    let b = &mut g.state.ledger.balances;
    *b.entry(Account::Firm(FirmId(firm))).or_insert(Cents::ZERO) += amount;
    *b.entry(Account::Upkeep).or_insert(Cents::ZERO) += Cents(-amount.0);
}

#[test]
fn k01_k05_first_wall_makes_one_site() {
    let (mut g, lot) = t1();
    let ev = send(&mut g, 1, wall(BuildOn::Lot(lot), (0, 0), (10, 0))).unwrap();
    assert!(ev.iter().any(|e| matches!(e, Event::BuildWallBuilt { length_m: 10, .. })));
    send(&mut g, 1, wall(BuildOn::Lot(lot), (0, 5), (10, 5))).unwrap();
    let st = &g.state.chain.build;
    assert_eq!(st.sites.len(), 1);
    assert_eq!(st.sites.values().next().unwrap().walls.len(), 2);
}

#[test]
fn k02_k03_not_own_ground_and_not_owner() {
    let (mut g, lot) = t1();
    let before = cash(&g, 1);
    let e = send(&mut g, 1, wall(BuildOn::Lot(lot), (0, 0), (500, 0))).unwrap_err();
    assert_eq!(e.code, RejectCode::BuildWallNotOwnGround);
    let e = send(&mut g, 2, wall(BuildOn::Lot(lot), (0, 0), (5, 0))).unwrap_err();
    assert_eq!(e.code, RejectCode::NotOwner);
    let site = room_8x6(&mut g, lot);
    let sum = g.checksum();
    let room = *g.state.chain.build.sites[&site].rooms.keys().next().unwrap();
    let w = *g.state.chain.build.sites[&site].walls.keys().next().unwrap();
    for c in [
        wall(BuildOn::Site(site), (0, 0), (5, 0)),
        Command::BuildRemoveWall { wall: w },
        Command::BuildRoomKind { room, kind: RoomKindId::new("office").unwrap() },
        Command::BuildOpening { wall: w, at_m: 1, kind: OpeningKindId::new("door").unwrap() },
        Command::BuildFloor { site },
        Command::BuildFloorHeight { site, floor: FloorNo(0), height_m: 6 },
        Command::BuildConfirm { on: BuildOn::Site(site) },
        Command::BuildCancel { on: BuildOn::Site(site) },
    ] {
        let e = send(&mut g, 2, c).unwrap_err();
        assert_eq!(e.code, RejectCode::NotOwner);
    }
    assert_eq!(g.checksum(), sum);
    assert_eq!(cash(&g, 1), before);
}

#[test]
fn k07_bad_angle_and_zero_length() {
    let (mut g, lot) = t1();
    let e = send(&mut g, 1, wall(BuildOn::Lot(lot), (0, 0), (5, 2))).unwrap_err();
    assert_eq!(e.code, RejectCode::BuildWallBadAngle);
    let e = send(&mut g, 1, wall(BuildOn::Lot(lot), (3, 3), (3, 3))).unwrap_err();
    assert_eq!(e.code, RejectCode::BuildWallZeroLength);
    assert!(g.state.chain.build.sites.is_empty());
}

#[test]
fn k09_k36_wall_cost_is_face_times_price_booked_on_confirm() {
    let (mut g, lot) = t1();
    let before = cash(&g, 1);
    send(&mut g, 1, wall(BuildOn::Lot(lot), (0, 0), (10, 0))).unwrap();
    let site = g.state.chain.build.by_lot[&lot];
    let price = g.content().building.walls["exterior"].cost_cents_per_m2;
    // 10 m long, 3 m high
    assert_eq!(draft_cost(&g, site), Cents(30 * price));
    assert_eq!(cash(&g, 1), before, "nothing paid before confirm (K-37)");
    let ev = send(&mut g, 1, Command::BuildConfirm { on: BuildOn::Lot(lot) }).unwrap();
    assert!(ev.iter().any(|e| matches!(e, Event::MoneyTransferred { amount, reason: MoneyReason::Construction, .. } if *amount == Cents(30 * price))));
    assert_eq!(cash(&g, 1), Cents(before.0 - 30 * price));
    assert_eq!(draft_cost(&g, site), Cents::ZERO);
}

#[test]
fn k09_diagonal_uses_real_length() {
    let (mut g, lot) = t1();
    send(&mut g, 1, wall(BuildOn::Lot(lot), (0, 0), (10, 10))).unwrap();
    let site = g.state.chain.build.by_lot[&lot];
    let price = g.content().building.walls["exterior"].cost_cents_per_m2;
    let face_cm2 = 10 * buildkit::DIAGONAL_STEP_MM as i64 * 30;
    assert_eq!(draft_cost(&g, site), Cents(face_cm2 * price / 10_000));
}

#[test]
fn k13_k16_room_appears_with_area_and_kind_cost() {
    let (mut g, lot) = t1();
    let on = BuildOn::Lot(lot);
    for (a, b) in [((2, 2), (10, 2)), ((10, 2), (10, 8)), ((10, 8), (2, 8))] {
        send(&mut g, 1, wall(on, a, b)).unwrap();
    }
    let site = g.state.chain.build.by_lot[&lot];
    assert!(g.state.chain.build.sites[&site].rooms.is_empty());
    send(&mut g, 1, wall(on, (2, 8), (2, 2))).unwrap();
    let s = &g.state.chain.build.sites[&site];
    assert_eq!(s.rooms.len(), 1);
    let room = *s.rooms.keys().next().unwrap();
    let walls_only = draft_cost(&g, site);
    send(&mut g, 1, Command::BuildRoomKind { room, kind: RoomKindId::new("storage").unwrap() }).unwrap();
    let price = g.content().building.rooms["storage"].cost_cents_per_m2;
    assert_eq!(draft_cost(&g, site), Cents(walls_only.0 + 48 * price));
}

#[test]
fn k14_every_room_kind_is_accepted() {
    let (mut g, lot) = t1();
    let site = room_8x6(&mut g, lot);
    let room = *g.state.chain.build.sites[&site].rooms.keys().next().unwrap();
    let kinds: Vec<String> = g.content().building.rooms.keys().cloned().collect();
    assert_eq!(kinds.len(), 9);
    for k in kinds {
        send(&mut g, 1, Command::BuildRoomKind { room, kind: RoomKindId::new(&k).unwrap() }).unwrap();
    }
    let e = send(&mut g, 1, Command::BuildRoomKind { room: RoomId(999), kind: RoomKindId::new("office").unwrap() }).unwrap_err();
    assert_eq!(e.code, RejectCode::UnknownRoom);
}

#[test]
fn k17_changing_room_kind_never_raises_cash() {
    let (mut g, lot) = t1();
    fund(&mut g, 1, Cents(10_000_000));
    let site = room_8x6(&mut g, lot);
    let room = *g.state.chain.build.sites[&site].rooms.keys().next().unwrap();
    let kind = |k: &str| Command::BuildRoomKind { room, kind: RoomKindId::new(k).unwrap() };
    send(&mut g, 1, kind("storage")).unwrap();
    send(&mut g, 1, Command::BuildConfirm { on: BuildOn::Site(site) }).unwrap();
    let start = cash(&g, 1);
    send(&mut g, 1, kind("cold_room")).unwrap();
    send(&mut g, 1, kind("storage")).unwrap();
    assert_eq!(draft_cost(&g, site), Cents::ZERO, "back and forth in one session is free");
    send(&mut g, 1, kind("cold_room")).unwrap();
    send(&mut g, 1, Command::BuildConfirm { on: BuildOn::Site(site) }).unwrap();
    send(&mut g, 1, kind("storage")).unwrap();
    send(&mut g, 1, Command::BuildConfirm { on: BuildOn::Site(site) }).unwrap();
    assert!(cash(&g, 1) < start);
}

#[test]
fn k20_k22_floors_and_heights() {
    let (mut g, lot) = t1();
    let site = room_8x6(&mut g, lot);
    for _ in 0..3 {
        send(&mut g, 1, Command::BuildFloor { site }).unwrap();
    }
    let e = send(&mut g, 1, Command::BuildFloor { site }).unwrap_err();
    assert_eq!(e.code, RejectCode::BuildFloorTooManyFloors);
    let s = &g.state.chain.build.sites[&site];
    assert_eq!(s.shell.floors[1].height_dm, 30, "K-21 default height");
    for h in 3..=12 {
        send(&mut g, 1, Command::BuildFloorHeight { site, floor: FloorNo(0), height_m: h }).unwrap();
    }
    for h in [2, 13] {
        let e = send(&mut g, 1, Command::BuildFloorHeight { site, floor: FloorNo(0), height_m: h }).unwrap_err();
        assert_eq!(e.code, RejectCode::BuildFloorHeightOutOfRange);
    }
}

#[test]
fn k25_higher_floor_pays_the_difference() {
    let (mut g, lot) = t1();
    send(&mut g, 1, wall(BuildOn::Lot(lot), (0, 0), (10, 0))).unwrap();
    send(&mut g, 1, Command::BuildConfirm { on: BuildOn::Lot(lot) }).unwrap();
    let site = g.state.chain.build.by_lot[&lot];
    send(&mut g, 1, Command::BuildFloorHeight { site, floor: FloorNo(0), height_m: 6 }).unwrap();
    let price = g.content().building.walls["exterior"].cost_cents_per_m2;
    assert_eq!(draft_cost(&g, site), Cents(30 * price));
}

#[test]
fn k27_k29_openings_cost_their_width() {
    let (mut g, lot) = t1();
    send(&mut g, 1, wall(BuildOn::Lot(lot), (0, 0), (20, 0))).unwrap();
    send(&mut g, 1, Command::BuildConfirm { on: BuildOn::Lot(lot) }).unwrap();
    let site = g.state.chain.build.by_lot[&lot];
    let w = *g.state.chain.build.sites[&site].walls.keys().next().unwrap();
    let door = &g.content().building.openings["door"];
    let expect = i64::from(door.width_m) * door.cost_cents_per_m;
    let ev = send(&mut g, 1, Command::BuildOpening { wall: w, at_m: 2, kind: OpeningKindId::new("door").unwrap() }).unwrap();
    assert!(ev.iter().any(|e| matches!(e, Event::BuildOpeningBuilt { .. })));
    assert_eq!(draft_cost(&g, site), Cents(expect));
    let e = send(&mut g, 1, Command::BuildOpening { wall: w, at_m: 19, kind: OpeningKindId::new("roller_door").unwrap() }).unwrap_err();
    assert_eq!(e.code, RejectCode::BuildOpeningOutsideWall);
}

#[test]
fn k37_cancel_restores_and_pays_nothing() {
    let (mut g, lot) = t1();
    let before = cash(&g, 1);
    let site = room_8x6(&mut g, lot);
    send(&mut g, 1, Command::BuildConfirm { on: BuildOn::Site(site) }).unwrap();
    let built = g.state.chain.build.sites[&site].clone();
    let paid = cash(&g, 1);
    assert!(paid < before);
    send(&mut g, 1, wall(BuildOn::Site(site), (2, 5), (10, 5))).unwrap();
    let ev = send(&mut g, 1, Command::BuildCancel { on: BuildOn::Site(site) }).unwrap();
    assert!(!ev.iter().any(|e| matches!(e, Event::MoneyTransferred { .. })));
    assert_eq!(g.state.chain.build.sites[&site], built);
    assert_eq!(cash(&g, 1), paid);
    // a session that created the site removes it again
    let (mut g, lot) = t1();
    room_8x6(&mut g, lot);
    send(&mut g, 1, Command::BuildCancel { on: BuildOn::Lot(lot) }).unwrap();
    assert!(g.state.chain.build.sites.is_empty());
    assert!(g.state.chain.build.by_lot.is_empty());
}

#[test]
fn k38_confirm_without_money_is_refused() {
    let (mut g, lot) = t1();
    let site = room_8x6(&mut g, lot);
    let acc = Account::Firm(FirmId(1));
    let cash_now = g.state.ledger.balance(&acc);
    // move the money away for the test
    *g.state.ledger.balances.get_mut(&acc).unwrap() = Cents(1_000);
    *g.state.ledger.balances.entry(Account::Upkeep).or_insert(Cents::ZERO) += Cents(cash_now.0 - 1_000);
    let e = send(&mut g, 1, Command::BuildConfirm { on: BuildOn::Site(site) }).unwrap_err();
    assert_eq!(e.code, RejectCode::BuildConfirmInsufficientFunds);
    assert_eq!(cash(&g, 1), Cents(1_000));
    assert!(g.state.chain.build.drafts.contains_key(&site));
}

#[test]
fn k10_remove_wall_opens_the_room() {
    let (mut g, lot) = t1();
    let site = room_8x6(&mut g, lot);
    let w = *g.state.chain.build.sites[&site].walls.keys().next().unwrap();
    send(&mut g, 1, Command::BuildRemoveWall { wall: w }).unwrap();
    let s = &g.state.chain.build.sites[&site];
    assert!(!s.walls.contains_key(&w));
    assert!(s.rooms.is_empty());
    let e = send(&mut g, 1, Command::BuildRemoveWall { wall: w }).unwrap_err();
    assert_eq!(e.code, RejectCode::UnknownWall);
}

#[test]
fn k43_k44a_room_without_door_until_door() {
    let (mut g, lot) = t1();
    let site = room_8x6(&mut g, lot);
    let v = g.query("site.check", &serde_json::json!({"site": site.0})).unwrap();
    let view: SiteCheckView = serde_json::from_value(v).unwrap();
    assert!(view.implemented);
    assert_eq!(view.findings.len(), 1);
    assert_eq!(view.findings[0].finding, BuildFinding::RoomNoDoor);
    let w = *g.state.chain.build.sites[&site].walls.keys().next().unwrap();
    send(&mut g, 1, Command::BuildOpening { wall: w, at_m: 1, kind: OpeningKindId::new("door").unwrap() }).unwrap();
    assert!(findings(&g, &g.state.chain.build.sites[&site]).is_empty());
}

#[test]
fn k96_save_load_mid_session_keeps_everything() {
    let (mut g, lot) = t1();
    let site = room_8x6(&mut g, lot);
    let cost = draft_cost(&g, site);
    let sum = g.checksum();
    let g2 = Game::load(&g.save(), content()).expect("load");
    assert_eq!(g2.checksum(), sum);
    assert_eq!(draft_cost(&g2, site), cost);
}

// ----- parts on the building grid ------------------------------------------

fn part_at(site: SiteId, part: &str, x: i32, y: i32, level: u8) -> Command {
    Command::GridPlace {
        site,
        part: GridPartId::new(part).unwrap(),
        at: PartCell { x_m: x, y_m: y, floor: FloorNo(0), level },
        quarter_turns: 0,
    }
}

fn set_kind(g: &mut Game, site: SiteId, kind: &str) {
    let room = *g.state.chain.build.sites[&site].rooms.keys().next().unwrap();
    send(g, 1, Command::BuildRoomKind { room, kind: RoomKindId::new(kind).unwrap() }).unwrap();
}

#[test]
fn k19_part_in_unsuitable_room_is_a_finding() {
    let (mut g, lot) = t1();
    let site = room_8x6(&mut g, lot);
    set_kind(&mut g, site, "office");
    send(&mut g, 1, part_at(site, "scanner_basic", 4, 4, 0)).unwrap();
    let rows = findings(&g, &g.state.chain.build.sites[&site]);
    assert!(rows.iter().any(|r| r.finding == BuildFinding::PartWrongRoom));
    set_kind(&mut g, site, "hall");
    let rows = findings(&g, &g.state.chain.build.sites[&site]);
    assert!(!rows.iter().any(|r| r.finding == BuildFinding::PartWrongRoom));
}

#[test]
fn k23_levels_follow_floor_height() {
    let (mut g, lot) = t1();
    let site = room_8x6(&mut g, lot);
    let sum = g.checksum();
    let e = send(&mut g, 1, part_at(site, "belt_straight", 4, 4, 1)).unwrap_err();
    assert_eq!(e.code, RejectCode::GridPlaceLevel);
    assert_eq!(g.checksum(), sum, "a refusal changes nothing");
    send(&mut g, 1, Command::BuildFloorHeight { site, floor: FloorNo(0), height_m: 6 }).unwrap();
    send(&mut g, 1, part_at(site, "belt_straight", 4, 4, 1)).unwrap();
    // Back to 3 m would leave the belt hanging above the ceiling.
    let e = send(&mut g, 1, Command::BuildFloorHeight { site, floor: FloorNo(0), height_m: 3 }).unwrap_err();
    assert_eq!(e.code, RejectCode::BuildFloorHeightPartsTooHigh);
}

#[test]
fn parts_overlap_rotate_move_remove() {
    let (mut g, lot) = t1();
    let site = room_8x6(&mut g, lot);
    send(&mut g, 1, part_at(site, "telescopic_unloader", 3, 3, 0)).unwrap();
    let e = send(&mut g, 1, part_at(site, "belt_straight", 3, 5, 0)).unwrap_err();
    assert_eq!(e.code, RejectCode::GridPlaceBlocked);
    let first = PartNo(0);
    send(&mut g, 1, Command::GridRotate { site, part: first }).unwrap();
    send(&mut g, 1, part_at(site, "belt_straight", 3, 5, 0)).unwrap();
    let to = PartCell { x_m: 6, y_m: 6, floor: FloorNo(0), level: 0 };
    send(&mut g, 1, Command::GridMove { site, part: first, to }).unwrap();
    send(&mut g, 1, Command::GridRemove { site, part: first }).unwrap();
    let e = send(&mut g, 1, Command::GridRemove { site, part: first }).unwrap_err();
    assert_eq!(e.code, RejectCode::UnknownPart);
    assert_eq!(g.state.chain.build.sites[&site].parts.len(), 1);
}

#[test]
fn draw_line_places_one_belt_per_cell_or_nothing() {
    let (mut g, lot) = t1();
    let site = room_8x6(&mut g, lot);
    let c = |x, y| PartCell { x_m: x, y_m: y, floor: FloorNo(0), level: 0 };
    let belt = GridPartId::new("belt_straight").unwrap();
    let ev = send(&mut g, 1, Command::GridDrawLine { site, part: belt.clone(), from: c(3, 3), to: c(3, 7) }).unwrap();
    assert!(ev.iter().any(|e| matches!(e, Event::GridLineDrawn { parts: 5, .. })));
    // Crosses the first line at (3, 5): refused as a whole.
    let n = g.state.chain.build.sites[&site].parts.len();
    assert!(send(&mut g, 1, Command::GridDrawLine { site, part: belt.clone(), from: c(2, 5), to: c(6, 5) }).is_err());
    assert_eq!(g.state.chain.build.sites[&site].parts.len(), n);
    assert!(send(&mut g, 1, Command::GridDrawLine { site, part: belt, from: c(4, 3), to: c(6, 5) }).is_err());
}

#[test]
fn k_parts_cost_their_price_and_give_back_a_share() {
    let (mut g, lot) = t1();
    fund(&mut g, 1, Cents(100_000_000));
    let site = room_8x6(&mut g, lot);
    let walls = draft_cost(&g, site);
    send(&mut g, 1, part_at(site, "scanner_basic", 4, 4, 0)).unwrap();
    let price = g.content().grid_parts[&GridPartId::new("scanner_basic").unwrap()].price_cents;
    assert_eq!(draft_cost(&g, site), Cents(walls.0 + price));
    send(&mut g, 1, Command::GridRemove { site, part: PartNo(0) }).unwrap();
    assert_eq!(draft_cost(&g, site), walls, "inside the session all money comes back");
    send(&mut g, 1, part_at(site, "scanner_basic", 4, 4, 0)).unwrap();
    send(&mut g, 1, Command::BuildConfirm { on: BuildOn::Site(site) }).unwrap();
    let before = cash(&g, 1);
    send(&mut g, 1, Command::GridRemove { site, part: PartNo(1) }).unwrap();
    let share = i64::from(g.content().chain.build.balance.part_refund_permille);
    assert_eq!(draft_cost(&g, site), Cents(-price * share / 1000));
    send(&mut g, 1, Command::BuildConfirm { on: BuildOn::Site(site) }).unwrap();
    assert_eq!(cash(&g, 1), Cents(before.0 + price * share / 1000));
}

#[test]
fn k86_wall_of_a_room_with_parts_stays() {
    let (mut g, lot) = t1();
    let site = room_8x6(&mut g, lot);
    send(&mut g, 1, part_at(site, "belt_straight", 4, 4, 0)).unwrap();
    let w = *g.state.chain.build.sites[&site].walls.keys().next().unwrap();
    let e = send(&mut g, 1, Command::BuildRemoveWall { wall: w }).unwrap_err();
    assert_eq!(e.code, RejectCode::BuildRemoveWallRoomInUse);
    send(&mut g, 1, Command::GridRemove { site, part: PartNo(0) }).unwrap();
    send(&mut g, 1, Command::BuildRemoveWall { wall: w }).unwrap();
}

// ----- yards ----------------------------------------------------------------

fn yard(on: BuildOn, kind: &str, x: i32, y: i32, w: u32, h: u32) -> Command {
    Command::BuildYard { on, rect: LotRect { x_m: x, y_m: y, w_m: w, h_m: h }, kind: YardKindId::new(kind).unwrap() }
}

#[test]
fn yards_lie_beside_the_building_and_cost_area_or_length() {
    let (mut g, lot) = t1();
    let site = room_8x6(&mut g, lot);
    let on = BuildOn::Site(site);
    let walls = draft_cost(&g, site);
    let e = send(&mut g, 1, yard(on, "yard", 4, 4, 2, 2)).unwrap_err();
    assert_eq!(e.code, RejectCode::BuildYardOccupied, "not inside the building");
    send(&mut g, 1, yard(on, "yard", 12, 2, 5, 4)).unwrap();
    let e = send(&mut g, 1, yard(on, "parking", 14, 3, 5, 4)).unwrap_err();
    assert_eq!(e.code, RejectCode::BuildYardOccupied);
    // A fence may run over the yard's edge.
    send(&mut g, 1, yard(on, "fence", 12, 2, 5, 1)).unwrap();
    let e = send(&mut g, 1, yard(on, "yard", 0, 0, 500, 1)).unwrap_err();
    assert_eq!(e.code, RejectCode::BuildYardNotOwnGround);
    let e = send(&mut g, 1, yard(on, "moat", 0, 0, 1, 1)).unwrap_err();
    assert_eq!(e.code, RejectCode::BuildYardUnknownKind);
    let y = &g.content().chain.build.yards;
    let area = y[&YardKindId::new("yard").unwrap()].cost_cents_per_m2 * 20;
    let fence = y[&YardKindId::new("fence").unwrap()].cost_cents_per_m * 5;
    assert_eq!(draft_cost(&g, site), Cents(walls.0 + area + fence));
}

#[test]
fn preview_tells_what_a_wall_would_do_without_doing_it() {
    let (mut g, lot) = t1();
    let on = BuildOn::Lot(lot);
    for (a, b) in [((2, 2), (10, 2)), ((10, 2), (10, 8)), ((10, 8), (2, 8))] {
        send(&mut g, 1, wall(on, a, b)).unwrap();
    }
    let sum = g.checksum();
    let args = serde_json::json!({
        "firm": 1, "on": {"lot": lot.0}, "floor": 0,
        "from": {"x_m": 2, "y_m": 8}, "to": {"x_m": 2, "y_m": 2}, "kind": "exterior",
    });
    let v: BuildPreviewView = serde_json::from_value(query_build_preview(&g, &args).unwrap()).unwrap();
    assert_eq!(g.checksum(), sum);
    assert_eq!((v.length_m, v.room_area_m2), (6, 48));
    let site = g.state.chain.build.by_lot[&lot];
    let before = draft_cost(&g, site);
    send(&mut g, 1, wall(on, (2, 8), (2, 2))).unwrap();
    assert_eq!(draft_cost(&g, site), Cents(before.0 + v.cost.0));
}

// ----- blueprints and templates -----------------------------------------------

/// A second empty lot of the same size, south of the first.
const SECOND_LOT: [i64; 4] = [-128, -176, -80, -144];

fn cx(g: &Game, firm: u32) -> Cx {
    Cx { tick: g.tick(), firm: FirmId(firm), cause: protocol::Cause::Command { firm: FirmId(firm), seq: 0 }, out: Vec::new() }
}

/// Room with kind and door, a belt, a yard; confirmed.
fn small_depot(g: &mut Game, lot: LotId) -> SiteId {
    let site = room_8x6(g, lot);
    set_kind(g, site, "storage");
    let w = *g.state.chain.build.sites[&site].walls.keys().next().unwrap();
    send(g, 1, Command::BuildOpening { wall: w, at_m: 1, kind: OpeningKindId::new("door").unwrap() }).unwrap();
    send(g, 1, part_at(site, "belt_straight", 4, 4, 0)).unwrap();
    send(g, 1, yard(BuildOn::Site(site), "yard", 12, 2, 5, 4)).unwrap();
    site
}

#[test]
fn k57_k60_k68_template_builds_the_same_for_the_same_money() {
    let (mut g, lot) = t1();
    fund(&mut g, 1, Cents(100_000_000));
    let site = small_depot(&mut g, lot);
    let cost_single = draft_cost(&g, site);
    send(&mut g, 1, Command::BuildConfirm { on: BuildOn::Site(site) }).unwrap();
    let ev = send(&mut g, 1, Command::SiteSaveTemplate { site, name: "Depot".into() }).unwrap();
    let template = ev.iter().find_map(|e| match e { Event::SiteTemplateSaved { template, .. } => Some(*template), _ => None }).unwrap();
    assert_eq!(templates_of(&g, FirmId(1)).len(), 1);
    assert!(templates_of(&g, FirmId(2)).is_empty(), "firm 2 does not see it");

    let lot2 = testkit::with_lot(&mut g, FirmId(1), CityId(0), SECOND_LOT).expect("second lot");
    let mut c = cx(&g, 1);
    let (site2, applied) = apply_template(&mut g, &mut c, BuildOn::Lot(lot2), template, (0, 0), 0, false).unwrap();
    assert!(applied.skipped.is_empty(), "{:?}", applied.skipped);
    assert_eq!(draft_cost(&g, site2), cost_single, "K-60: the same as single commands");
    let a = site_blueprint_text(&g, FirmId(1), site).unwrap().replace(&format!("site-{}", site.0), "x");
    let b = site_blueprint_text(&g, FirmId(1), site2).unwrap().replace(&format!("site-{}", site2.0), "x");
    let strip = |t: &str| t.lines().filter(|l| !l.trim_start().starts_with("check:")).collect::<Vec<_>>().join("\n");
    assert_eq!(strip(&a), strip(&b), "K-58: same text up to name");
}

#[test]
fn k59_turned_and_mirrored_cost_the_same() {
    let (mut g, lot) = t1();
    fund(&mut g, 1, Cents(100_000_000));
    let site = small_depot(&mut g, lot);
    let cost = draft_cost(&g, site);
    let bp = plan::site_blueprint(&g.state.chain.build.sites[&site], "x");
    let kit = g.content().build_kit();
    // An empty 100 × 100 m site: every turn of the 48 × 32 m plan fits at (10, 10).
    let base = &g.state.chain.build.sites[&site];
    let empty = BuiltSite {
        shell: buildkit::Shell::new(&kit, vec![buildkit::Rect::new(0, 0, 100, 100)]).to_data(),
        walls: BTreeMap::new(),
        rooms: BTreeMap::new(),
        openings: BTreeMap::new(),
        parts: buildkit::Parts::new(),
        yards: BTreeMap::new(),
        ..base.clone()
    };
    for turns in 0..4 {
        for mirror in [false, true] {
            let mut s = empty.clone();
            let applied = plan::apply(g.content(), &kit, &mut s, &mut Ids::default(), &bp, plan::Pose { at: (10, 10), turns, mirror })
                .unwrap_or_else(|e| panic!("turns {turns} mirror {mirror}: {e:?}"));
            assert!(applied.skipped.is_empty(), "turns {turns} mirror {mirror}: {:?}", applied.skipped);
            assert_eq!(cost::draft_cost(g.content(), None, &s), cost, "turns {turns} mirror {mirror}");
        }
    }
}

#[test]
fn k61_k62_conflicts_and_unknown_kinds() {
    let (mut g, lot) = t1();
    let site = small_depot(&mut g, lot);
    let bp = plan::site_blueprint(&g.state.chain.build.sites[&site], "x");
    let kit = g.content().build_kit();
    let s = g.state.chain.build.sites[&site].clone();
    // Shifted by 40 m east the hull leaves the 48 m lot: refused as a whole, every wall listed.
    let c = plan::conflicts(g.content(), &kit, &s, &bp, plan::Pose { at: (40, 0), ..Default::default() }).unwrap();
    assert!(c.iter().any(|c| matches!(c, plan::Conflict::Wall { .. })));
    let mut bad = bp.clone();
    bad.items[0].kind = "teleporter".into();
    bad.check = bad.checksum();
    let mut t = s.clone();
    let e = plan::apply(g.content(), &kit, &mut t, &mut Ids::default(), &bad, plan::Pose::default()).unwrap_err();
    assert_eq!(e, plan::ApplyError::UnknownKind { kind: "teleporter".into() });
    assert_eq!(t, s, "nothing built");
}

// ----- site.auto_fit ------------------------------------------------------------

#[test]
fn k80_counts_follow_the_data_and_never_shrink() {
    let cfg = &content().chain.build.balance.auto_fit;
    let mut last = (0, 0);
    for area in [8, 16, 24, 48, 120, 400] {
        let (c, s) = autofit::counts(cfg, area);
        assert_eq!(c, area.div_ceil(cfg.m2_per_counter).max(1));
        assert_eq!(s, area.div_ceil(cfg.m2_per_shelf).max(1));
        assert!(c >= last.0 && s >= last.1, "area {area}");
        last = (c, s);
    }
}

#[test]
fn k83_k86_auto_fit_refusals() {
    let (mut g, lot) = t1();
    let site = room_8x6(&mut g, lot);
    // No door yet.
    let e = send(&mut g, 1, Command::SiteAutoFit { site, room: None }).unwrap_err();
    // No door, a storage room, or (until track B brings counter and shelf) no parts.
    let fit = [RejectCode::SiteAutoFitNoDoor, RejectCode::SiteAutoFitRoomKind, RejectCode::SiteAutoFitTooSmall];
    assert!(fit.contains(&e.code), "{e:?}");
    // A site that sorts is never fitted out as a shop.
    set_kind(&mut g, site, "hall");
    send(&mut g, 1, part_at(site, "scanner_basic", 4, 4, 0)).unwrap();
    let e = send(&mut g, 1, Command::SiteAutoFit { site, room: None }).unwrap_err();
    assert_eq!(e.code, RejectCode::SiteAutoFitHasSorting);
}

// ----- addendum 1: removing, templates as commands, plan queries ---------------

#[test]
fn remove_opening_yard_and_top_floor() {
    let (mut g, lot) = t1();
    let site = small_depot(&mut g, lot);
    let (opening, yard) = {
        let s = &g.state.chain.build.sites[&site];
        (*s.openings.keys().next().unwrap(), *s.yards.keys().next().unwrap())
    };
    send(&mut g, 1, Command::BuildRemoveOpening { site, opening }).unwrap();
    let e = send(&mut g, 1, Command::BuildRemoveOpening { site, opening }).unwrap_err();
    assert_eq!(e.code, RejectCode::CommandUnknownOpening);
    send(&mut g, 1, Command::BuildRemoveYard { site, yard }).unwrap();
    let e = send(&mut g, 1, Command::BuildRemoveYard { site, yard }).unwrap_err();
    assert_eq!(e.code, RejectCode::CommandUnknownYard);
    // The ground floor stays.
    assert!(send(&mut g, 1, Command::BuildRemoveFloor { site }).is_err());
    send(&mut g, 1, Command::BuildFloor { site }).unwrap();
    assert_eq!(g.state.chain.build.sites[&site].floor_count(), 2);
    send(&mut g, 1, Command::BuildRemoveFloor { site }).unwrap();
    assert_eq!(g.state.chain.build.sites[&site].floor_count(), 1);
}

#[test]
fn k67_k68_template_commands_and_queries() {
    let (mut g, lot) = t1();
    fund(&mut g, 1, Cents(100_000_000));
    let site = small_depot(&mut g, lot);
    send(&mut g, 1, Command::BuildConfirm { on: BuildOn::Site(site) }).unwrap();
    send(&mut g, 1, Command::SiteSaveTemplate { site, name: "Depot".into() }).unwrap();
    let list: TemplateListView =
        serde_json::from_value(query_template_list(&g, &serde_json::json!({"firm": 1})).unwrap()).unwrap();
    assert_eq!(list.templates.len(), 1);
    assert_eq!((list.templates[0].name.as_str(), list.templates[0].parts), ("Depot", 1));
    let other: TemplateListView =
        serde_json::from_value(query_template_list(&g, &serde_json::json!({"firm": 2})).unwrap()).unwrap();
    assert!(other.templates.is_empty());
    let template = list.templates[0].template;

    let lot2 = testkit::with_lot(&mut g, FirmId(1), CityId(0), SECOND_LOT).expect("second lot");
    let at = PartCell { x_m: 0, y_m: 0, floor: FloorNo(0), level: 0 };
    let ev = send(&mut g, 1, Command::TemplateApply { on: BuildOn::Lot(lot2), template, at, quarter_turns: 0, mirror: false }).unwrap();
    assert!(ev.iter().any(|e| matches!(e, Event::TemplateApplied { parts: 1, .. })));
    // Firm 2 cannot use or delete it.
    let e = send(&mut g, 2, Command::TemplateDelete { template }).unwrap_err();
    assert_eq!(e.code, RejectCode::CommandUnknownTemplate);
    send(&mut g, 1, Command::TemplateDelete { template }).unwrap();
    assert!(templates_of(&g, FirmId(1)).is_empty());

    let plan: BuildPlanView =
        serde_json::from_value(query_build_plan(&g, &serde_json::json!({"firm": 1, "on": {"lot": lot2.0}})).unwrap()).unwrap();
    assert_eq!((plan.walls.len(), plan.rooms.len(), plan.openings.len(), plan.yards.len(), plan.parts.len()), (4, 1, 1, 1, 1));
    assert!(plan.walls.iter().all(|w| w.draft), "everything is new in the session");
    assert!(plan.draft_cost > Cents::ZERO);
    let old: BuildPlanView =
        serde_json::from_value(query_build_plan(&g, &serde_json::json!({"firm": 1, "on": {"site": site.0}})).unwrap()).unwrap();
    assert!(old.walls.iter().all(|w| !w.draft) && old.draft_cost == Cents::ZERO);

    let bp: BlueprintSiteView =
        serde_json::from_value(query_blueprint_site(&g, &serde_json::json!({"firm": 1, "site": site.0})).unwrap()).unwrap();
    assert!(bp.blueprint.is_some_and(|t| blueprint::Blueprint::from_text(&t, plan::CELL_M).is_ok()));
}

// ----- the register of track B and rented shops ---------------------------------

/// A rented empty shop of firm 1 (TB in track B's words).
fn t2() -> (Game, SiteId) {
    let (mut g, _) = t1();
    let v = g.query("city.buildings", &serde_json::json!({"city": 0})).unwrap();
    let b = v["buildings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["type"].as_str().is_some_and(|t| t.starts_with("shop_") && t != "shop_kiosk"))
        .map(|b| protocol::BuildingId(b["building"].as_u64().unwrap() as u32))
        .expect("a shop in town 0");
    crate::chain::site::testkit::with_vacant_shop(&mut g, b);
    let ev = send(&mut g, 1, Command::SiteRent { building: b, kind: protocol::chain::RentKind::Shop }).unwrap();
    let site = ev.iter().find_map(|e| match e { Event::SiteRented { site, .. } => Some(*site), _ => None }).unwrap();
    (g, site)
}

#[test]
fn k01_k37_the_register_gives_and_takes_the_site() {
    let (mut g, lot) = t1();
    let site = room_8x6(&mut g, lot);
    assert!(crate::chain::site::site(&g, site).is_some(), "the first wall opens a site in the register");
    send(&mut g, 1, Command::BuildCancel { on: BuildOn::Lot(lot) }).unwrap();
    assert!(crate::chain::site::site(&g, site).is_none(), "a cancelled first session leaves no site");
    assert!(g.check_invariants().is_empty());
}

#[test]
fn k74_k76_a_rented_shop_keeps_its_hull() {
    let (mut g, site) = t2();
    let on = BuildOn::Site(site);
    let sum = g.checksum();
    let e = send(&mut g, 1, wall(on, (1, 1), (3, 1))).unwrap_err();
    assert_eq!(e.code, RejectCode::BuildWallRentedHull);
    assert!(send(&mut g, 1, Command::BuildFloor { site }).is_err());
    assert!(send(&mut g, 1, Command::BuildFloorHeight { site, floor: FloorNo(0), height_m: 6 }).is_err());
    assert!(send(&mut g, 1, yard(on, "yard", 0, 0, 1, 1)).is_err());
    assert_eq!(g.checksum(), sum, "refusals change nothing");
}

#[test]
fn k75_k77_k92_parts_in_a_rented_shop_cost_only_their_price() {
    let (mut g, site) = t2();
    fund(&mut g, 1, Cents(100_000_000));
    let before = cash(&g, 1);
    send(&mut g, 1, part_at(site, "counter", 1, 2, 0)).unwrap();
    let e = send(&mut g, 1, part_at(site, "counter", 1, 2, 1)).unwrap_err();
    assert_eq!(e.code, RejectCode::GridPlaceLevel);
    let e = send(&mut g, 1, part_at(site, "counter", -1, 2, 0)).unwrap_err();
    assert_eq!(e.code, RejectCode::GridPlaceOutside);
    let price = g.content().grid_parts[&GridPartId::new("counter").unwrap()].price_cents;
    assert_eq!(draft_cost(&g, site), Cents(price), "no walls, rooms or ground to pay");
    send(&mut g, 1, Command::BuildConfirm { on: BuildOn::Site(site) }).unwrap();
    assert_eq!(cash(&g, 1), Cents(before.0 - price));
    let roles = crate::chain::site::roles(&g, site);
    assert!(roles.contains(&protocol::chain::SiteRole::Acceptance), "{roles:?}");
}

#[test]
fn k78_k81_k84_auto_fit_a_rented_shop() {
    let run = || {
        let (mut g, site) = t2();
        fund(&mut g, 1, Cents(100_000_000));
        let ev = send(&mut g, 1, Command::SiteAutoFit { site, room: None }).unwrap();
        assert!(ev.iter().any(|e| matches!(e, Event::SiteFitted { parts, .. } if *parts >= 2)), "{ev:?}");
        send(&mut g, 1, Command::BuildConfirm { on: BuildOn::Site(site) }).unwrap();
        (g, site)
    };
    let (mut g, site) = run();
    let s = &g.state.chain.build.sites[&site];
    let kinds: Vec<&str> = s.parts.iter().map(|p| p.kind.as_str()).collect();
    assert!(kinds.contains(&"counter") && kinds.contains(&"shelf"), "{kinds:?}");
    assert!(findings(&g, s).is_empty(), "{:?}", findings(&g, s));
    assert!(crate::chain::site::has_role(&g, site, protocol::chain::SiteRole::Acceptance));
    // Deterministic (K-81).
    let (g2, _) = run();
    assert_eq!(g.checksum(), g2.checksum());
    // Fitted again: refused (decision 91); by hand still changeable (K-84).
    let e = send(&mut g, 1, Command::SiteAutoFit { site, room: None }).unwrap_err();
    assert_eq!(e.code, RejectCode::SiteAutoFitNotEmpty);
    let shelf = g.state.chain.build.sites[&site].parts.iter().find(|p| p.kind == "shelf").unwrap().id;
    send(&mut g, 1, Command::GridRemove { site, part: PartNo(shelf.0) }).unwrap();
}

// ----- standard blueprints -----------------------------------------------------

#[test]
fn standard_plans_match_their_files() {
    let c = content();
    let kit = c.build_kit();
    let write = std::env::var_os("PP_WRITE_PLANS").is_some();
    let root = content::repo_root();
    for (id, b) in &c.chain.blueprints {
        let site = standard::build(&c, &kit, id.as_str()).unwrap_or_else(|| panic!("no plan for {id}"));
        let text = plan::site_blueprint(&site, id.as_str()).to_text();
        let file = root.join(content::chain::blueprints::PLANS_DIR).join(format!("{}.ron", id.as_str()));
        if write {
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(&file, &text).unwrap();
            continue;
        }
        let stored = b.plan.as_ref().unwrap_or_else(|| panic!("{id}: no file {}, run with PP_WRITE_PLANS=1", file.display()));
        assert_eq!(stored.to_text(), text, "{id}: plan file is out of date, run with PP_WRITE_PLANS=1");
    }
}

#[test]
fn standard_plans_give_their_roles_without_findings() {
    let (g, _) = t1();
    let c = g.content();
    let kit = c.build_kit();
    for (id, b) in &c.chain.blueprints {
        let site = standard::build(c, &kit, id.as_str()).unwrap();
        let rows = findings(&g, &site);
        // Gates have no road access until the lot knows its access points.
        let real: Vec<_> = rows.iter().filter(|r| r.finding != BuildFinding::DockNoAccess).collect();
        assert!(real.is_empty(), "{id}: {real:?}");
        let mut contents = contents::tally(c, &kit, &site).into_contents();
        contents.delivery_vehicles = 1; // the fleet brings the vans
        let roles = crate::chain::site::roles_of(&g, &contents);
        for r in &b.roles {
            assert!(roles.contains(r), "{id}: {r:?} missing in {roles:?}");
        }
    }
}

#[test]
fn k93_post_shop_from_blueprint_and_by_hand_alike() {
    let (mut g, lot) = t1();
    fund(&mut g, 1, Cents(100_000_000));
    let on = BuildOn::Lot(lot);
    // `grid.apply_blueprint` names a site; on a bare lot the body is called
    // directly until the command takes a lot (wish to track 0).
    let bp = g.content().chain.blueprints[&BlueprintId::new("post_shop").unwrap()].plan.clone().unwrap();
    let mut c = cx(&g, 1);
    let (site, applied) = apply_plan(&mut g, &mut c, on, &bp, (0, 0), 0, false).unwrap();
    assert!(applied.parts >= 2);
    send(&mut g, 1, Command::BuildConfirm { on }).unwrap();
    assert!(findings(&g, &g.state.chain.build.sites[&site]).is_empty());
    assert!(crate::chain::site::has_role(&g, site, protocol::chain::SiteRole::Acceptance));
}
