//! Tests of the timetable crate. The example networks N1 to N7 follow the
//! acceptance criteria of track F (docs/specs/sendungskette-abnahme/spur-f.md);
//! the criterion ids are given in the test names.

use super::*;
use det::rng::Xoshiro;

const DAY: Time = 1440;
const WEEK: Time = 7 * DAY;
const CLASS: ClassId = ClassId(0);
const A: NodeId = NodeId(1);
const B: NodeId = NodeId(2);
const C: NodeId = NodeId(3);
const D: NodeId = NodeId(4);
const X: NodeId = NodeId(9);
const Z: NodeId = NodeId(26);
const SEA: ModeId = ModeId(1);
const AIR: ModeId = ModeId(2);
const ROAD: ModeId = ModeId(3);
const RAIL: ModeId = ModeId(4);
const STD: ClassId = ClassId(10);
const FAST: ClassId = ClassId(11);

fn s(id: u32) -> LinkId {
    LinkId(id)
}

fn link(id: u32, from: NodeId, to: NodeId, deps: &[Time], duration: Time) -> Link {
    Link {
        id: LinkId(id),
        from,
        to,
        mode: ModeId(0),
        duration,
        cutoff: 0,
        cost: 0,
        departures: deps.to_vec(),
    }
}

fn base(period: Time, nodes: &[NodeId]) -> Network {
    let mut n = Network::new(period).unwrap();
    for &id in nodes {
        n.add_node(id, 0).unwrap();
    }
    n.set_class(CLASS, [ModeId(0)]);
    n
}

fn n1() -> Network {
    let mut n = base(DAY, &[A, B, C]);
    n.add_link(link(1, A, B, &[1320], 240)).unwrap();
    n.add_link(link(2, B, C, &[240], 180)).unwrap();
    n
}

fn n2() -> Network {
    let mut n = base(DAY, &[A, B, C, D]);
    n.add_link(link(1, A, B, &[100], 100)).unwrap();
    n.add_link(link(2, A, C, &[100], 100)).unwrap();
    n.add_link(link(3, B, D, &[300], 100)).unwrap();
    n.add_link(link(4, C, D, &[300], 100)).unwrap();
    n
}

fn n3_links() -> Vec<Link> {
    vec![
        link(1, A, B, &[100], 100),
        link(2, B, D, &[300], 600),
        link(3, A, D, &[500], 400),
    ]
}

fn n4() -> Network {
    let mut n = base(DAY, &[A, B, D]);
    n.add_link(link(1, A, D, &[100], 900)).unwrap();
    n.add_link(link(2, A, B, &[200], 100)).unwrap();
    n.add_link(link(3, B, D, &[400], 400)).unwrap();
    n
}

fn n6() -> Network {
    let mut n = Network::new(DAY).unwrap();
    n.add_node(A, 0).unwrap();
    n.add_node(Z, 0).unwrap();
    let l = |id, mode, dep, duration, cost| Link {
        id: LinkId(id),
        from: A,
        to: Z,
        mode,
        duration,
        cutoff: 0,
        cost,
        departures: vec![dep],
    };
    n.add_link(l(1, SEA, 0, 4320, 100)).unwrap();
    n.add_link(l(2, AIR, 600, 300, 900)).unwrap();
    n.add_link(l(3, ROAD, 60, 1940, 300)).unwrap();
    n.set_class(STD, [SEA, ROAD]);
    n.set_class(FAST, [SEA, ROAD, AIR]);
    n
}

fn n7() -> Network {
    let mut n = base(WEEK, &[A, B, C]);
    let s1: Vec<Time> = (0..7).map(|d| d * DAY + 1320).collect();
    let s2: Vec<Time> = (0..6).map(|d| d * DAY + 240).collect();
    n.add_link(link(1, A, B, &s1, 240)).unwrap();
    n.add_link(link(2, B, C, &s2, 180)).unwrap();
    n
}

fn req(from: NodeId, to: NodeId, start: Time) -> Request {
    Request {
        from,
        to,
        start,
        class: CLASS,
        objective: Objective::Earliest,
        blocked: Vec::new(),
    }
}

fn found(n: &Network, r: &Request) -> Journey {
    match n.journey(r).unwrap().value {
        Outcome::Found(j) => j,
        other => panic!("expected a journey, got {other:?}"),
    }
}

fn arrival(n: &Network, from: NodeId, to: NodeId, t: Time) -> Option<Time> {
    match n.journey(&req(from, to, t)).unwrap().value {
        Outcome::Found(j) => Some(j.arrival),
        _ => None,
    }
}

fn hop(n: &Network, at: NodeId, key: Key, t: Time) -> Step {
    n.next_hop(at, key, t, CLASS, Objective::Earliest)
        .unwrap()
        .value
        .step
}

// ---- timetable ----------------------------------------------------------

#[test]
fn f01_nodes_and_links_are_listed_as_given() {
    let n = n1();
    assert_eq!(n.nodes().map(|x| x.id).collect::<Vec<_>>(), vec![A, B, C]);
    let links: Vec<&Link> = n.links().collect();
    assert_eq!(links.len(), 2);
    assert_eq!(*links[0], link(1, A, B, &[1320], 240));
    assert_eq!(*links[1], link(2, B, C, &[240], 180));
}

#[test]
fn f02_f03_next_departure() {
    let n = n1();
    let got: Vec<Time> = [0, 1320, 1321, 3 * DAY]
        .iter()
        .map(|&t| n.next_departure(s(1), t).unwrap())
        .collect();
    assert_eq!(got, vec![1320, 1320, 2760, 5640]);
    let mut n = base(DAY, &[A, B]);
    n.add_link(link(1, A, B, &[1100, 300, 700], 10)).unwrap();
    assert_eq!(n.next_departure(s(1), 301).unwrap(), 700);
    assert_eq!(n.next_departure(s(1), 1101).unwrap(), 1740);
}

#[test]
fn f04_weekly_timetable_skips_a_day() {
    let n = n7();
    assert_eq!(n.next_departure(s(2), 5 * DAY + 241).unwrap(), 10_320);
    assert_eq!(n.next_departure(s(2), 6 * DAY).unwrap(), 10_320);
}

#[test]
fn f05_durations_longer_than_the_period() {
    let mut n = n1();
    n.replace_link(link(1, A, B, &[1320], 1500)).unwrap();
    let j = found(&n, &req(A, B, 0));
    assert_eq!(j.legs[0].departure, 1320);
    assert_eq!(j.arrival, 2820);
}

#[test]
fn f06_absolute_time_only() {
    let mut n = base(DAY, &[A, B]);
    n.add_link(link(1, A, B, &[1320], 10)).unwrap();
    n.add_link(link(2, B, A, &[1140], 10)).unwrap();
    assert_eq!(n.next_departure(s(1), 0).unwrap(), 1320);
    assert_eq!(n.next_departure(s(2), 0).unwrap(), 1140);
}

#[test]
fn f07_rejected_changes_leave_the_network_unchanged() {
    assert_eq!(Network::new(0).unwrap_err(), Error::ZeroPeriod);
    let mut n = n1();
    n.set_key(Key(1), C).unwrap();
    let sum = n.tables_checksum();
    let rev = n.revision();
    let bad = [
        (link(9, A, X, &[0], 10), Error::UnknownNode(X)),
        (link(9, A, A, &[0], 10), Error::SelfLoop(s(9))),
        (link(9, A, B, &[0], 0), Error::ZeroDuration(s(9))),
        (
            link(9, A, B, &[DAY], 10),
            Error::DepartureOutsidePeriod {
                link: s(9),
                departure: DAY,
            },
        ),
        (link(1, A, B, &[0], 10), Error::DuplicateLink(s(1))),
        (link(9, A, B, &[], 10), Error::EmptySchedule(s(9))),
    ];
    for (l, e) in bad {
        assert_eq!(n.add_link(l), Err(e));
    }
    let mut long = link(9, A, B, &[0], 10);
    long.cutoff = DAY + 1;
    assert_eq!(
        n.add_link(long),
        Err(Error::CutoffTooLong {
            link: s(9),
            cutoff: DAY + 1
        })
    );
    assert_eq!(n.add_node(A, 0), Err(Error::DuplicateNode(A)));
    assert_eq!(n.remove_node(B), Err(Error::NodeInUse(B)));
    assert_eq!(n.remove_link(s(7)), Err(Error::UnknownLink(s(7))));
    assert_eq!(n.set_key(Key(2), X), Err(Error::UnknownNode(X)));
    assert_eq!(n.revision(), rev);
    assert_eq!(n.tables_checksum(), sum);
}

#[test]
fn f08_no_overflow_near_the_end_of_time() {
    let mut n = n1();
    n.set_key(Key(1), C).unwrap();
    let t = Time::MAX - 10;
    assert_eq!(n.next_departure(s(1), t), Err(Error::TimeOverflow));
    assert!(matches!(
        n.journey(&req(A, C, t)),
        Err(Error::TimeOverflow)
            | Ok(Answer {
                value: Outcome::Unreachable,
                ..
            })
    ));
    assert!(matches!(
        n.next_hop(A, Key(1), t, CLASS, Objective::Earliest),
        Err(Error::TimeOverflow)
            | Ok(Answer {
                value: Row {
                    step: Step::Unreachable,
                    ..
                },
                ..
            })
    ));
}

#[test]
fn f09_random_operations_never_panic() {
    let mut rng = Xoshiro::new(9);
    let mut n = Network::new(DAY).unwrap();
    let node = |rng: &mut Xoshiro| NodeId(rng.below(8) as u32);
    for _ in 0..10_000 {
        let r = match rng.below(9) {
            0 => n.add_node(node(&mut rng), rng.below(100)),
            1 => n.remove_node(node(&mut rng)),
            2 | 3 => {
                let mut l = link(
                    rng.below(30) as u32,
                    node(&mut rng),
                    node(&mut rng),
                    &[rng.below(DAY + 50), rng.below(DAY)],
                    rng.below(3000),
                );
                l.cutoff = rng.below(DAY + 50);
                l.mode = ModeId(rng.below(2) as u32);
                if rng.below(2) == 0 {
                    n.add_link(l)
                } else {
                    n.replace_link(l)
                }
            }
            4 => n.remove_link(s(rng.below(30) as u32)),
            5 => n.set_key(Key(rng.below(5)), node(&mut rng)),
            6 => {
                n.set_class(ClassId(rng.below(2) as u32), [ModeId(rng.below(2) as u32)]);
                Ok(())
            }
            7 => n
                .journey(&Request {
                    from: node(&mut rng),
                    to: node(&mut rng),
                    start: rng.next_u64() >> rng.below(64),
                    class: ClassId(rng.below(3) as u32),
                    objective: Objective::ALL[rng.below(2) as usize],
                    blocked: Vec::new(),
                })
                .map(|_| ()),
            _ => n
                .table(
                    node(&mut rng),
                    rng.next_u64() >> rng.below(64),
                    ClassId(rng.below(3) as u32),
                    Objective::ALL[rng.below(2) as usize],
                )
                .map(|_| ()),
        };
        if let Err(e) = r {
            assert!(matches!(
                e,
                Error::UnknownNode(_)
                    | Error::UnknownLink(_)
                    | Error::UnknownClass(_)
                    | Error::UnknownKey(_)
                    | Error::DuplicateNode(_)
                    | Error::DuplicateLink(_)
                    | Error::SelfLoop(_)
                    | Error::ZeroDuration(_)
                    | Error::EmptySchedule(_)
                    | Error::DepartureOutsidePeriod { .. }
                    | Error::CutoffTooLong { .. }
                    | Error::NodeInUse(_)
                    | Error::TimeOverflow
            ));
        }
    }
}

// ---- cutoff and transfer --------------------------------------------------

fn n1_cutoff(cutoff: Time) -> Network {
    let mut n = n1();
    let mut l = link(1, A, B, &[1320], 240);
    l.cutoff = cutoff;
    n.replace_link(l).unwrap();
    n
}

#[test]
fn f10_f11_missed_cutoff_costs_one_period() {
    let n = n1_cutoff(60);
    assert_eq!(arrival(&n, A, C, 1260), Some(1860));
    let j = found(&n, &req(A, C, 1261));
    let times: Vec<(Time, Time)> = j.legs.iter().map(|l| (l.departure, l.arrival)).collect();
    assert_eq!(times, vec![(2760, 3000), (3120, 3300)]);
    assert_eq!(3300 - 1860, DAY);
}

#[test]
fn f12_table_gives_next_node_departure_and_cutoff() {
    let mut n = n1_cutoff(60);
    n.set_key(Key(100), C).unwrap();
    let Step::Next(h) = hop(&n, A, Key(100), 0) else {
        panic!()
    };
    assert_eq!((h.next_node, h.departure, h.cutoff), (B, 1320, 1260));
}

#[test]
fn f13_f14_f15_transfer_time() {
    let mut n = n1();
    n.set_transfer(B, 60).unwrap();
    let j = found(&n, &req(A, C, 600));
    assert_eq!((j.legs[1].departure, j.arrival), (1680, 1860));
    n.set_transfer(B, 180).unwrap();
    assert_eq!(arrival(&n, A, C, 600), Some(3300));
    n.set_transfer(B, 60).unwrap();
    let mut l = link(2, B, C, &[240], 180);
    l.cutoff = 60;
    n.replace_link(l).unwrap();
    assert_eq!(arrival(&n, A, C, 600), Some(1860));
    n.set_transfer(B, 61).unwrap();
    assert_eq!(arrival(&n, A, C, 600), Some(3300));
}

#[test]
fn f16_no_transfer_time_at_the_start() {
    let mut n = n1();
    n.set_transfer(A, 500).unwrap();
    n.set_key(Key(1), C).unwrap();
    assert_eq!(found(&n, &req(A, C, 1000)).legs[0].departure, 1320);
    let Step::Next(h) = hop(&n, A, Key(1), 1000) else {
        panic!()
    };
    assert_eq!(h.departure, 1320);
}

// ---- earliest arrival ----------------------------------------------------

#[test]
fn f17_full_journey() {
    let j = found(&n1(), &req(A, C, 600));
    assert_eq!(
        j.legs,
        vec![
            Leg {
                link: s(1),
                from: A,
                to: B,
                departure: 1320,
                arrival: 1560
            },
            Leg {
                link: s(2),
                from: B,
                to: C,
                departure: 1680,
                arrival: 1860
            },
        ]
    );
    assert_eq!(j.arrival, 1860);
}

#[test]
fn f18_earlier_arrival_beats_fewer_links() {
    let j = found(&n4(), &req(A, D, 0));
    assert_eq!(j.arrival, 800);
    assert_eq!(j.legs.len(), 2);
}

#[test]
fn f19_start_is_destination() {
    let j = found(&n1(), &req(A, A, 600));
    assert_eq!((j.arrival, j.legs.len()), (600, 0));
}

#[test]
fn f20_unreachable() {
    let mut n = base(DAY, &[A, B, X]);
    n.add_link(link(1, A, B, &[100], 100)).unwrap();
    n.set_key(Key(900), X).unwrap();
    assert_eq!(
        n.journey(&req(A, X, 0)).unwrap().value,
        Outcome::Unreachable
    );
    assert_eq!(
        n.journey(&req(B, A, 0)).unwrap().value,
        Outcome::Unreachable
    );
    assert_eq!(hop(&n, A, Key(900), 0), Step::Unreachable);
}

#[test]
fn f21_weekly_journey() {
    let j = found(&n7(), &req(A, C, 5 * DAY + 600));
    let times: Vec<(Time, Time)> = j.legs.iter().map(|l| (l.departure, l.arrival)).collect();
    assert_eq!(times, vec![(8520, 8760), (10_320, 10_500)]);
}

#[test]
fn f22_cycles_are_not_followed() {
    let mut n = base(DAY, &[A, B, C, D]);
    let hourly: Vec<Time> = (0..24).map(|h| h * 60).collect();
    n.add_link(link(1, A, B, &hourly, 30)).unwrap();
    n.add_link(link(2, B, C, &hourly, 30)).unwrap();
    n.add_link(link(3, C, A, &hourly, 30)).unwrap();
    n.add_link(link(4, C, D, &hourly, 30)).unwrap();
    let j = found(&n, &req(A, D, 0));
    let mut seen: Vec<NodeId> = vec![A];
    seen.extend(j.legs.iter().map(|l| l.to));
    assert_eq!(seen, vec![A, B, C, D]);
}

/// A random network for comparisons, with one key per node (key = node id).
fn random_net(rng: &mut Xoshiro, nodes: u64, links: u64, period: Time) -> Network {
    let mut n = Network::new(period).unwrap();
    for i in 0..nodes {
        n.add_node(NodeId(i as u32), rng.below(120)).unwrap();
        n.set_key(Key(i), NodeId(i as u32)).unwrap();
    }
    n.set_class(CLASS, [ModeId(0), ModeId(1)]);
    n.set_class(ClassId(1), [ModeId(0)]);
    let mut id = 0;
    for _ in 0..links {
        let from = rng.below(nodes) as u32;
        let to = rng.below(nodes) as u32;
        if from == to {
            continue;
        }
        let deps: Vec<Time> = (0..1 + rng.below(3)).map(|_| rng.below(period)).collect();
        let l = Link {
            id: LinkId(id),
            from: NodeId(from),
            to: NodeId(to),
            mode: ModeId(rng.below(2) as u32),
            duration: 1 + rng.below(2 * period),
            cutoff: rng.below(period / 4),
            cost: rng.below(1000),
            departures: deps,
        };
        n.add_link(l).unwrap();
        id += 1;
    }
    n
}

/// Reference: try every simple path, board greedily on each.
fn brute_force(n: &Network, from: NodeId, to: NodeId, t: Time, class: ClassId) -> Option<Time> {
    let modes: Vec<ModeId> = n
        .classes()
        .find(|(c, _)| *c == class)
        .map(|(_, m)| m.iter().copied().collect())
        .unwrap_or_default();
    let transfer = |id: NodeId| n.nodes().find(|x| x.id == id).map_or(0, |x| x.transfer);
    #[allow(clippy::too_many_arguments)]
    fn go(
        n: &Network,
        at: NodeId,
        to: NodeId,
        ready: Time,
        visited: &mut Vec<NodeId>,
        modes: &[ModeId],
        transfer: &dyn Fn(NodeId) -> Time,
        best: &mut Option<Time>,
    ) {
        for l in n
            .links()
            .filter(|l| l.from == at && modes.contains(&l.mode))
        {
            if visited.contains(&l.to) {
                continue;
            }
            let dep = n.next_departure(l.id, ready + l.cutoff).unwrap();
            let arr = dep + l.duration;
            if l.to == to {
                if best.is_none_or(|b| arr < b) {
                    *best = Some(arr);
                }
                continue;
            }
            visited.push(l.to);
            go(
                n,
                l.to,
                to,
                arr + transfer(l.to),
                visited,
                modes,
                transfer,
                best,
            );
            visited.pop();
        }
    }
    if from == to {
        return Some(t);
    }
    let mut best = None;
    go(
        n,
        from,
        to,
        t,
        &mut vec![from],
        &modes,
        &transfer,
        &mut best,
    );
    best
}

/// Follows the routing tables hop by hop; returns arrival and hop count.
fn follow(n: &Network, from: NodeId, key: Key, t: Time, class: ClassId) -> Option<(Time, usize)> {
    let mut at = from;
    let mut ready = t;
    let mut hops = 0;
    let mut visited = vec![from];
    loop {
        let row = n
            .next_hop(at, key, ready, class, Objective::Earliest)
            .unwrap();
        match row.value.step {
            Step::Here => return Some((ready, hops)),
            Step::Unreachable => return None,
            Step::Next(h) => {
                assert!(h.cutoff >= ready, "table hop not boardable");
                let l = n.link(h.link).unwrap();
                let arr = h.departure + l.duration;
                hops += 1;
                at = h.next_node;
                assert!(!visited.contains(&at), "tables run in a circle");
                visited.push(at);
                if at == row.value.target {
                    assert_eq!(arr, h.arrival);
                    return Some((arr, hops));
                }
                ready = arr + n.nodes().find(|x| x.id == at).unwrap().transfer;
            }
        }
    }
}

#[test]
fn f23_f24_f41_search_and_tables_match_brute_force() {
    let mut rng = Xoshiro::new(23);
    for _ in 0..500 {
        let nodes = 3 + rng.below(6);
        let links = rng.below(21);
        let net = random_net(&mut rng, nodes, links, DAY);
        let starts: Vec<Time> = (0..5).map(|_| rng.below(3 * DAY)).collect();
        for class in [CLASS, ClassId(1)] {
            for a in 0..nodes as u32 {
                for b in 0..nodes as u32 {
                    let mut last: Option<(Time, Option<Time>)> = None;
                    let mut sorted = starts.clone();
                    sorted.sort_unstable();
                    for &t in &sorted {
                        let want = brute_force(&net, NodeId(a), NodeId(b), t, class);
                        let mut r = req(NodeId(a), NodeId(b), t);
                        r.class = class;
                        let got = match net.journey(&r).unwrap().value {
                            Outcome::Found(j) => Some(j.arrival),
                            _ => None,
                        };
                        assert_eq!(got, want, "search {a}->{b} at {t}");
                        let table = follow(&net, NodeId(a), Key(u64::from(b)), t, class);
                        assert_eq!(table.map(|x| x.0), want, "tables {a}->{b} at {t}");
                        if let Some((_, hops)) = table {
                            assert!(hops < nodes as usize);
                        }
                        // f24: who starts later never arrives earlier.
                        if let (Some((_, Some(prev))), Some(now)) = (last, got) {
                            assert!(prev <= now);
                        }
                        last = Some((t, got));
                    }
                }
            }
        }
    }
}

#[test]
fn f25_any_node_any_time() {
    assert_eq!(arrival(&n1(), B, C, 1560), Some(1860));
}

// ---- ties -----------------------------------------------------------------

#[test]
fn f26_tie_goes_to_smaller_first_link() {
    let j = found(&n2(), &req(A, D, 0));
    assert_eq!(j.arrival, 400);
    assert_eq!(j.legs[0].link, s(1));
}

#[test]
fn f27_tie_goes_to_fewer_links() {
    let mut n = base(DAY, &[A, B, D]);
    for l in n3_links() {
        n.add_link(l).unwrap();
    }
    let j = found(&n, &req(A, D, 0));
    assert_eq!((j.arrival, j.legs.len(), j.legs[0].link), (900, 1, s(3)));
}

fn permutations(items: &[NodeId]) -> Vec<Vec<NodeId>> {
    if items.len() <= 1 {
        return vec![items.to_vec()];
    }
    let mut out = Vec::new();
    for i in 0..items.len() {
        let mut rest = items.to_vec();
        let first = rest.remove(i);
        for mut p in permutations(&rest) {
            p.insert(0, first);
            out.push(p);
        }
    }
    out
}

#[test]
fn f28_building_order_does_not_matter() {
    let n2_links: Vec<Link> = n2().links().cloned().collect();
    for (links, target, first) in [(n2_links, D, s(1)), (n3_links(), D, s(3))] {
        let mut sums = BTreeSet::new();
        let nodes = [A, B, C, D];
        for order in permutations(&nodes) {
            for reverse in [false, true] {
                let mut n = Network::new(DAY).unwrap();
                n.set_class(CLASS, [ModeId(0)]);
                for &id in &order {
                    n.add_node(id, 0).unwrap();
                }
                let mut ls = links.clone();
                if reverse {
                    ls.reverse();
                }
                for l in ls {
                    n.add_link(l).unwrap();
                }
                for &id in &nodes {
                    n.set_key(Key(u64::from(id.0)), id).unwrap();
                }
                assert_eq!(found(&n, &req(A, target, 0)).legs[0].link, first);
                sums.insert(n.tables_checksum());
            }
        }
        assert_eq!(sums.len(), 1);
    }
}

fn big_net() -> Network {
    random_net(&mut Xoshiro::new(29), 200, 1000, DAY)
}

/// Fixed checksum of all tables of [`big_net`]. Change only together with a
/// deliberate change of the rules, and say so in the report.
const BIG_NET_CHECKSUM: u64 = 12_440_243_662_056_711_481;

#[test]
fn f29_f58_checksum_is_fixed() {
    let first = big_net().tables_checksum();
    for _ in 0..1 {
        assert_eq!(big_net().tables_checksum(), first);
    }
    assert_eq!(first, BIG_NET_CHECKSUM, "checksum is {first}");
}

// ---- classes, modes, presets ------------------------------------------------

fn rq(class: ClassId, objective: Objective, start: Time) -> Request {
    Request {
        from: A,
        to: Z,
        start,
        class,
        objective,
        blocked: Vec::new(),
    }
}

#[test]
fn f30_f31_classes_use_their_modes() {
    let mut n = n6();
    let e = found(&n, &rq(FAST, Objective::Earliest, 0));
    assert_eq!((e.legs[0].link, e.arrival), (s(2), 900));
    let st = found(&n, &rq(STD, Objective::Earliest, 0));
    assert_eq!((st.legs[0].link, st.arrival), (s(3), 2000));
    n.set_class(STD, [SEA]);
    assert_eq!(found(&n, &rq(STD, Objective::Earliest, 0)).arrival, 4320);
    assert_eq!(found(&n, &rq(STD, Objective::Earliest, 1)).arrival, 5760);
}

#[test]
fn f32_f33_presets() {
    let mut n = n6();
    n.set_preset(A, Z, [SEA]).unwrap();
    let j = found(&n, &rq(FAST, Objective::Earliest, 0));
    assert_eq!((j.legs[0].link, j.arrival), (s(1), 4320));
    assert!(n.clear_preset(A, Z));
    assert_eq!(found(&n, &rq(FAST, Objective::Earliest, 0)).arrival, 900);
    n.set_preset(A, Z, [RAIL]).unwrap();
    assert_eq!(
        n.journey(&rq(FAST, Objective::Earliest, 0)).unwrap().value,
        Outcome::BlockedByPreset { from: A, to: Z }
    );
}

#[test]
fn f34_preset_applies_to_its_pair_only() {
    let mut n = Network::new(DAY).unwrap();
    for id in [A, B, Z] {
        n.add_node(id, 0).unwrap();
    }
    n.set_class(FAST, [SEA, AIR, ROAD]);
    let mut ab = link(1, A, B, &[0], 100);
    ab.mode = ROAD;
    n.add_link(ab).unwrap();
    for (id, mode, duration) in [(2, SEA, 4320), (3, AIR, 300)] {
        let mut l = link(id, B, Z, &[340], duration);
        l.mode = mode;
        n.add_link(l).unwrap();
    }
    n.set_preset(B, Z, [SEA]).unwrap();
    n.set_key(Key(1), Z).unwrap();
    let r = Request {
        from: A,
        to: Z,
        start: 0,
        class: FAST,
        objective: Objective::Earliest,
        blocked: Vec::new(),
    };
    let links: Vec<LinkId> = found(&n, &r).legs.iter().map(|l| l.link).collect();
    assert_eq!(links, vec![s(1), s(2)]);
    let row = n.next_hop(B, Key(1), 0, FAST, Objective::Earliest).unwrap();
    assert!(matches!(row.value.step, Step::Next(h) if h.link == s(2)));
}

#[test]
fn f35_cheapest_route() {
    let n = n6();
    let j = found(&n, &rq(STD, Objective::Cheapest, 0));
    assert_eq!((j.legs[0].link, j.cost, j.arrival), (s(1), 100, 4320));
}

#[test]
fn f36_any_number_of_classes_and_modes() {
    let mut n = Network::new(DAY).unwrap();
    n.add_node(A, 0).unwrap();
    n.add_node(Z, 0).unwrap();
    for m in 0..7u32 {
        let mut l = link(m, A, Z, &[u64::from(m) * 100], 1000 - u64::from(m) * 101);
        l.mode = ModeId(100 + m);
        n.add_link(l).unwrap();
    }
    for c in 0..5u32 {
        n.set_class(ClassId(50 + c), (0..=c).map(|m| ModeId(100 + m)));
    }
    for c in 0..5u32 {
        let r = Request {
            from: A,
            to: Z,
            start: 0,
            class: ClassId(50 + c),
            objective: Objective::Earliest,
            blocked: Vec::new(),
        };
        assert_eq!(found(&n, &r).arrival, 1000 - u64::from(c));
        assert_eq!(found(&n, &r).legs[0].link, s(c));
    }
}

// ---- routing tables -------------------------------------------------------

fn next(step: Step) -> Hop {
    match step {
        Step::Next(h) => h,
        other => panic!("expected a hop, got {other:?}"),
    }
}

#[test]
fn f37_table_rows() {
    let mut n = n1();
    n.set_key(Key(100), C).unwrap();
    n.set_key(Key(200), B).unwrap();
    n.set_key(Key(300), A).unwrap();
    let rows = n.table(A, 600, CLASS, Objective::Earliest).unwrap().value;
    assert_eq!(
        rows.iter().map(|r| r.key).collect::<Vec<_>>(),
        vec![Key(100), Key(200), Key(300)]
    );
    let h = next(rows[0].step);
    assert_eq!(
        (h.next_node, h.departure, h.cutoff, h.arrival),
        (B, 1320, 1320, 1860)
    );
    let h = next(rows[1].step);
    assert_eq!(
        (h.next_node, h.departure, h.cutoff, h.arrival),
        (B, 1320, 1320, 1560)
    );
    assert_eq!(rows[2].step, Step::Here);
}

#[test]
fn f38_unreachable_rows_stay() {
    let mut n = base(DAY, &[A, B, X]);
    n.add_link(link(1, A, B, &[100], 100)).unwrap();
    n.set_key(Key(900), X).unwrap();
    n.set_key(Key(5), B).unwrap();
    let rows = n.table(A, 0, CLASS, Objective::Earliest).unwrap().value;
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[1].step, Step::Unreachable);
}

#[test]
fn f39_table_follows_the_clock() {
    let mut n = n1();
    n.set_key(Key(100), C).unwrap();
    let deps: Vec<Time> = [600, 1320, 1321]
        .iter()
        .map(|&t| next(hop(&n, A, Key(100), t)).departure)
        .collect();
    assert_eq!(deps, vec![1320, 1320, 2760]);
}

#[test]
fn f40_table_per_class() {
    let mut n = n6();
    n.set_key(Key(500), Z).unwrap();
    let e = n
        .next_hop(A, Key(500), 0, FAST, Objective::Earliest)
        .unwrap();
    let st = n
        .next_hop(A, Key(500), 0, STD, Objective::Earliest)
        .unwrap();
    assert_eq!(
        (next(e.value.step).departure, next(e.value.step).link),
        (600, s(2))
    );
    assert_eq!(
        (next(st.value.step).departure, next(st.value.step).link),
        (60, s(3))
    );
}

#[test]
fn f42_moving_a_key() {
    let mut n = n1();
    n.set_key(Key(1), C).unwrap();
    n.set_key(Key(2), C).unwrap();
    let rows = n.table(A, 0, CLASS, Objective::Earliest).unwrap().value;
    assert_eq!(rows[0].step, rows[1].step);
    n.set_key(Key(2), B).unwrap();
    let rows = n.table(A, 0, CLASS, Objective::Earliest).unwrap().value;
    assert_eq!(rows[1].target, B);
    assert_eq!(next(rows[1].step).arrival, 1560);
    assert_eq!(n.set_key(Key(3), X), Err(Error::UnknownNode(X)));
}

#[test]
fn f43_save_and_load_gives_the_same_tables() {
    let n = big_net();
    let text = ron::to_string(&n).unwrap();
    let back: Network = ron::from_str(&text).unwrap();
    assert_eq!(back.tables_checksum(), n.tables_checksum());
}

// ---- recomputing after changes ---------------------------------------------

#[test]
fn f44_f45_changes_take_effect() {
    let mut n = n1();
    n.set_key(Key(1), C).unwrap();
    n.replace_link(link(2, B, C, &[100], 180)).unwrap();
    assert_eq!(arrival(&n, A, C, 600), Some(3160));
    n.replace_link(link(2, B, C, &[100, 300], 180)).unwrap();
    assert_eq!(arrival(&n, A, C, 600), Some(1920));
    n.remove_link(s(2)).unwrap();
    assert_eq!(arrival(&n, A, C, 600), None);
    assert_eq!(arrival(&n, B, C, 600), None);
    assert_eq!(hop(&n, A, Key(1), 600), Step::Unreachable);
    assert_eq!(hop(&n, B, Key(1), 600), Step::Unreachable);
    assert_eq!(hop(&n, C, Key(1), 600), Step::Here);
    n.add_link(link(2, B, C, &[240], 180)).unwrap();
    assert_eq!(arrival(&n, A, C, 600), Some(1860));
}

#[test]
fn f46_changes_equal_a_fresh_build() {
    let mut rng = Xoshiro::new(46);
    let mut n = random_net(&mut rng, 25, 100, DAY);
    for step in 0..200 {
        let node = NodeId(rng.below(25) as u32);
        let id = LinkId(rng.below(110) as u32);
        let _ = match rng.below(7) {
            0 => n.add_link(Link {
                id,
                from: node,
                to: NodeId(rng.below(25) as u32),
                mode: ModeId(rng.below(2) as u32),
                duration: 1 + rng.below(DAY),
                cutoff: rng.below(300),
                cost: rng.below(100),
                departures: vec![rng.below(DAY)],
            }),
            1 => n.remove_link(id),
            2 => match n.link(id).cloned() {
                Some(mut l) => {
                    l.departures = vec![rng.below(DAY), rng.below(DAY)];
                    n.replace_link(l)
                }
                None => Ok(()),
            },
            3 => match n.link(id).cloned() {
                Some(mut l) => {
                    l.cutoff = rng.below(DAY);
                    n.replace_link(l)
                }
                None => Ok(()),
            },
            4 => n.set_transfer(node, rng.below(200)),
            5 => n.set_preset(
                node,
                NodeId(rng.below(25) as u32),
                [ModeId(rng.below(2) as u32)],
            ),
            _ => n.set_key(Key(rng.below(25)), node),
        };
        if step % 4 == 0 {
            // Warm part of the cache so that stale entries would show.
            let _ = n.table(node, rng.below(DAY), CLASS, Objective::Earliest);
        }
        let fresh = n.clone();
        assert_eq!(n.tables_checksum(), fresh.tables_checksum(), "step {step}");
    }
}

#[test]
fn f47_f48_revision() {
    let mut n = n1();
    n.set_key(Key(1), C).unwrap();
    let before = n.journey(&req(A, C, 600)).unwrap();
    let r0 = n.revision();
    n.replace_link(link(2, B, C, &[100], 180)).unwrap();
    assert_eq!(n.revision(), r0 + 1);
    assert!(n.add_link(link(2, B, C, &[100], 180)).is_err());
    assert_eq!(n.revision(), r0 + 1);
    let after = n.journey(&req(A, C, 600)).unwrap();
    assert_eq!(before.revision, r0);
    assert_eq!(after.revision, r0 + 1);
    assert_ne!(before.value, after.value);
    assert_eq!(
        n.next_hop(A, Key(1), 600, CLASS, Objective::Earliest)
            .unwrap()
            .revision,
        r0 + 1
    );
}

// ---- capacity ----------------------------------------------------------

#[test]
fn f49_next_departure_after_a_full_one() {
    let mut n = n1();
    n.set_key(Key(1), C).unwrap();
    assert_eq!(n.next_departure_after(s(1), 1320).unwrap(), 2760);
    let h = next(hop(&n, A, Key(1), 1321));
    assert_eq!((h.next_node, h.departure, h.arrival), (B, 2760, 3300));
}

#[test]
fn f50_blocked_departures() {
    let n = n4();
    let mut r = req(A, D, 0);
    assert_eq!(found(&n, &r).arrival, 800);
    r.blocked = vec![(s(3), 400)];
    let j = found(&n, &r);
    assert_eq!((j.arrival, j.legs[0].link), (1000, s(1)));
    assert_eq!(n.revision(), n4().revision());
}

// ---- the crate knows no game ----------------------------------------------

const SOURCES: [(&str, &str); 4] = [
    ("lib.rs", include_str!("lib.rs")),
    ("profile.rs", include_str!("profile.rs")),
    ("search.rs", include_str!("search.rs")),
    ("tests.rs", include_str!("tests.rs")),
];
const BENCH: &str = include_str!("bin/timetable-bench.rs");

/// Source text with the contents of string literals removed.
fn without_strings(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let mut in_str = false;
    let mut escaped = false;
    for ch in src.chars() {
        if in_str {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_str = false;
                out.push(ch);
            }
        } else {
            if ch == '"' {
                in_str = true;
            }
            out.push(ch);
        }
    }
    out
}

fn words(src: &str) -> Vec<String> {
    src.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_ascii_lowercase)
        .collect()
}

#[test]
fn f53_no_game_words() {
    let banned = [
        "parcel", "post", "postal", "customs", "firm", "coin", "coins", "cent", "cents", "truck",
        "ship", "express",
    ];
    for (name, src) in SOURCES.iter().copied().chain([("bench", BENCH)]) {
        let clean = without_strings(src);
        for w in words(&clean) {
            assert!(!banned.contains(&w.as_str()), "{name} uses the word {w}");
        }
        for path in ["content/", "balance/", "locales/"] {
            assert!(!clean.contains(path), "{name} names {path}");
        }
    }
}

#[test]
fn f52_f54_f56_integers_only_and_no_fixed_values() {
    for (name, src) in SOURCES.iter().copied().chain([("bench", BENCH)]) {
        let clean = without_strings(src);
        let idents = clean.split(|c: char| !c.is_ascii_alphanumeric() && c != '_');
        for w in idents {
            assert!(w != "f32" && w != "f64", "{name} uses a float type");
        }
    }
    for (name, src) in SOURCES.iter().copied().filter(|(n, _)| *n != "tests.rs") {
        let clean = without_strings(src);
        for lit in ["1440", "10080", "86400"] {
            assert!(!clean.contains(lit), "{name} contains {lit}");
        }
        for api in ["std::time", "SystemTime", "rand::", "std::fs", "unsafe"] {
            assert!(!clean.contains(api), "{name} uses {api}");
        }
    }
}

#[test]
fn f55_errors_compare_without_text() {
    assert_eq!(Error::UnknownNode(A), Error::UnknownNode(A));
    assert_ne!(Error::UnknownNode(A), Error::UnknownNode(B));
}

// ---- work counter -----------------------------------------------------------

/// Upper bound of timetable entries evaluated for all tables of
/// [`big_net`] plus 10,000 queries. Rises only with a deliberate change.
const BIG_NET_WORK: u64 = 3_131_616;

#[test]
fn f63_work_does_not_grow() {
    let n = big_net();
    n.tables_checksum();
    let mut rng = Xoshiro::new(63);
    for _ in 0..10_000 {
        let at = NodeId(rng.below(200) as u32);
        let key = Key(rng.below(200));
        n.next_hop(at, key, rng.below(WEEK), CLASS, Objective::Earliest)
            .unwrap();
    }
    let work = n.work_done();
    assert!(work <= BIG_NET_WORK, "work is {work}");
}
