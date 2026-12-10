//! Acceptance criteria D-01 to D-40 and D-45 to D-53 of track D
//! (`docs/specs/sendungskette-abnahme/spur-d.md`), one test per criterion.

mod common;

use common::*;
use flow::{Breach, FirstExit, FlowError, ItemId, Location, Move, Network, SegmentId};

// ---- Building and checking a network ----

/// D-01: three segments in a chain.
#[test]
fn d01_chain_of_three_segments() {
    let n = net(&[(A, p(5, 1, 1, 1, 0)), (B, p(5, 1, 1, 1, 0)), (C, p(5, 1, 1, 1, 0))], &[(A, B), (B, C)]);
    assert_eq!(n.segment_count(), 3);
    assert_eq!(n.connection_count(), 2);
    assert_eq!(n.item_count(), 0);
    assert_eq!(n.now(), 0);
    assert!(n.is_end(C).unwrap());
    assert!(!n.is_end(A).unwrap());
}

/// D-02: invalid parameters and unknown targets give distinct errors.
#[test]
fn d02_invalid_input_gives_distinct_errors_and_changes_nothing() {
    let mut n = Network::new();
    assert_eq!(n.add_segment(A, p(0, 1, 1, 1, 0)), Err(FlowError::ZeroCapacity));
    assert_eq!(n.add_segment(A, p(1, 0, 1, 1, 0)), Err(FlowError::ZeroTravel));
    assert_eq!(n.add_segment(A, p(1, 1, 1, 0, 0)), Err(FlowError::ZeroRateDenominator));
    assert_eq!(n.segment_count(), 0);
    n.add_segment(A, p(1, 1, 1, 1, 0)).unwrap();
    assert_eq!(n.connect(A, SegmentId(77)), Err(FlowError::UnknownSegment(SegmentId(77))));
    assert_eq!(n.connection_count(), 0);
}

/// D-52: the remaining error values, each triggered once.
#[test]
fn d52_duplicate_segment_and_connection_are_refused() {
    let mut n = net(&[(A, p(1, 1, 1, 1, 0)), (B, p(1, 1, 1, 1, 0))], &[(A, B)]);
    assert_eq!(n.add_segment(A, p(2, 2, 2, 2, 0)), Err(FlowError::DuplicateSegment(A)));
    assert_eq!(n.connect(A, B), Err(FlowError::DuplicateConnection { from: A, to: B }));
    assert_eq!(n.connection_count(), 1);
}

/// D-52: a tampered save breaks the count, and `check` says so.
#[test]
fn d52_check_reports_a_breach() {
    let mut n = net(&[(A, p(5, 1, 1, 1, 0))], &[]);
    n.offer(A, ItemId(1)).unwrap();
    let text = ron::to_string(&n).unwrap();
    let tampered = text.replace("accepted:1", "accepted:2");
    assert_ne!(text, tampered, "save text: {text}");
    let bad: Network = ron::from_str(&tampered).unwrap();
    assert_eq!(bad.check(), Err(FlowError::Inconsistent(Breach::CountMismatch)));
}

/// D-03: the same item twice is refused.
#[test]
fn d03_duplicate_item_is_refused() {
    let mut n = net(&[(A, p(5, 1, 1, 1, 0))], &[]);
    n.offer(A, ItemId(7)).unwrap();
    assert_eq!(n.offer(A, ItemId(7)), Err(FlowError::DuplicateItem(ItemId(7))));
    assert_eq!(n.item_count(), 1);
}

/// D-04: a full loop never moves and never hangs.
#[test]
fn d04_full_loop_stands_still() {
    let mut n = net(&[(A, p(2, 1, 1, 1, 0)), (B, p(2, 1, 1, 1, 0))], &[(A, B), (B, A)]);
    offer_many(&mut n, A, 0..2);
    offer_many(&mut n, B, 2..4);
    steps(&mut n, 100);
    assert_eq!(n.item_count(), 4);
    assert_eq!((items(&n, A), items(&n, B)), (2, 2));
}

/// D-05: two items in a loop swap places every step.
#[test]
fn d05_two_items_swap_in_a_loop() {
    let mut n = net(&[(A, p(2, 1, 1, 1, 0)), (B, p(2, 1, 1, 1, 0))], &[(A, B), (B, A)]);
    n.offer(A, ItemId(1)).unwrap();
    n.offer(B, ItemId(2)).unwrap();
    assert!(step(&mut n).is_empty(), "nothing is ripe in step 0");
    for t in 1..=10 {
        let m = step(&mut n);
        assert_eq!(m.len(), 2, "step {t}");
    }
    assert_eq!(n.stats(A).unwrap().passed, 10);
    assert_eq!(n.stats(B).unwrap().passed, 10);
    assert_eq!((items(&n, A), items(&n, B)), (1, 1));
}

/// D-06: removing a segment returns its items in order.
#[test]
fn d06_removing_a_segment_returns_its_items() {
    let mut n = net(&[(A, p(5, 1, 1, 1, 0)), (B, p(5, 1, 1, 1, 0)), (C, p(5, 1, 1, 1, 0))], &[(A, B), (B, C)]);
    offer_many(&mut n, B, 10..15);
    let mut out = Vec::new();
    n.remove_segment(B, &mut out).unwrap();
    assert_eq!(out, (10..15).map(ItemId).collect::<Vec<_>>());
    assert!(n.is_end(A).unwrap());
    assert_eq!(n.connection_count(), 0);
    assert_eq!(n.item_count() + n.returned(), 5);
    n.check().unwrap();
    assert_eq!(n.stats(B), Err(FlowError::UnknownSegment(B)));
}

/// D-07: the order of building does not change the result.
#[test]
fn d07_building_order_does_not_matter() {
    let segs = [(A, p(4, 1, 2, 1, 0)), (B, p(3, 2, 1, 1, 0)), (C, p(6, 1, 1, 2, 0))];
    let mut one = net(&segs, &[(A, B), (B, C)]);
    let mut two = Network::new();
    for &(id, pr) in segs.iter().rev() {
        two.add_segment(id, pr).unwrap();
    }
    two.connect(A, B).unwrap();
    two.connect(B, C).unwrap();
    for t in 0..200u64 {
        for n in [&mut one, &mut two] {
            let _ = n.offer(A, ItemId(t));
            if t % 3 == 0 {
                n.take(C, 1, &mut Vec::new()).unwrap();
            }
        }
        step(&mut one);
        step(&mut two);
        assert_eq!(one.hash(), two.hash(), "step {t}");
        for i in 0..=t {
            assert_eq!(one.locate(ItemId(i)), two.locate(ItemId(i)));
        }
    }
}

// ---- Keeping the item count ----

/// D-11: a full segment refuses, the item can come back later.
#[test]
fn d11_full_segment_refuses_and_accepts_later() {
    let mut n = net(&[(A, p(3, 1, 1, 1, 0))], &[]);
    offer_many(&mut n, A, 0..3);
    assert_eq!(n.offer(A, ItemId(9)), Err(FlowError::Full(A)));
    assert_eq!(items(&n, A), 3);
    assert_eq!(n.locate(ItemId(9)), None);
    step(&mut n);
    assert_eq!(n.take(A, 1, &mut Vec::new()).unwrap(), 1);
    n.offer(A, ItemId(9)).unwrap();
    n.check().unwrap();
}

/// D-12: without staff nothing moves and nothing gets lost.
#[test]
fn d12_no_staff_keeps_everything_in_place() {
    let mut n = net(&[(A, p(20, 1, 5, 1, 2)), (X, p(20, 1, 1, 1, 0))], &[(A, X)]);
    offer_many(&mut n, A, 0..10);
    n.advance(1000, &mut FirstExit, &mut Vec::new()).unwrap();
    assert_eq!(ids(&n, A), (0..10).collect::<Vec<_>>());
    assert_eq!(items(&n, X), 0);
}

// ---- Throughput per step and travel time ----

fn source_to_end(rate_num: u32, rate_den: u32, count: u64) -> Network {
    let mut n = net(&[(A, p(100, 1, rate_num, rate_den, 0)), (X, p(1000, 1, 1, 1, 0))], &[(A, X)]);
    offer_many(&mut n, A, 0..count);
    n
}

/// D-13: 25/3 items per step: 8 or 9 per step, 25 in three steps.
#[test]
fn d13_fractional_throughput() {
    let mut n = source_to_end(25, 3, 100);
    let per: Vec<usize> = (0..13).map(|_| step(&mut n).len()).collect();
    assert_eq!(per[0], 0);
    assert!(per[1..12].iter().all(|&m| m == 8 || m == 9), "{per:?}");
    for w in per[1..12].windows(3) {
        assert_eq!(w.iter().sum::<usize>(), 25, "{per:?}");
    }
    assert_eq!(per[..12].iter().sum::<usize>(), 92);
    assert_eq!(items(&n, X), 100);
}

/// D-14: half an item per step.
#[test]
fn d14_half_an_item_per_step() {
    let mut n = source_to_end(1, 2, 10);
    let per: Vec<usize> = (0..19).map(|_| step(&mut n).len()).collect();
    assert!(per.iter().all(|&m| m <= 1));
    assert_eq!(items(&n, X), 9);
    step(&mut n);
    assert_eq!(items(&n, X), 10);
}

/// D-15: unused whole items are dropped, credit does not pile up.
#[test]
fn d15_unused_throughput_is_dropped() {
    let mut n = source_to_end(3, 1, 7);
    let per: Vec<usize> = (0..5).map(|_| step(&mut n).len()).collect();
    assert_eq!(per, vec![0, 3, 3, 1, 0]);
    steps(&mut n, 50);
    offer_many(&mut n, A, 100..109);
    assert!(step(&mut n).is_empty());
    assert_eq!(step(&mut n).len(), 3);
}

/// D-16: travel time per segment; take only ripe items.
#[test]
fn d16_travel_time() {
    let mut n = net(&[(A, p(10, 2, 10, 1, 0)), (B, p(10, 2, 10, 1, 0)), (C, p(10, 2, 10, 1, 0))], &[(A, B), (B, C)]);
    n.offer(A, ItemId(1)).unwrap();
    let m = steps(&mut n, 5);
    assert_eq!(m, vec![
        Move { item: ItemId(1), from: A, to: B, step: 2 },
        Move { item: ItemId(1), from: B, to: C, step: 4 },
    ]);
    let mut out = Vec::new();
    assert_eq!(n.take(C, 1, &mut out).unwrap(), 0);
    step(&mut n);
    assert_eq!(n.take(C, 1, &mut out).unwrap(), 1);
    assert_eq!(out, vec![ItemId(1)]);
}

/// D-17: the slowest segment sets the pace of the chain.
#[test]
fn d17_bottleneck_sets_the_pace() {
    let mut n = net(
        &[(A, p(1000, 1, 10, 1, 0)), (B, p(1000, 1, 1, 2, 0)), (X, p(1000, 1, 1, 1, 0))],
        &[(A, B), (B, X)],
    );
    offer_many(&mut n, A, 0..100);
    let mut into_x = Vec::new();
    for t in 0..500u64 {
        let m = step(&mut n);
        into_x.push(m.iter().filter(|m| m.to == X).count());
        if items(&n, X) == 100 && into_x.iter().sum::<usize>() == 100 && m.iter().any(|m| m.to == X) {
            assert!((200..=203).contains(&t), "last arrival in step {t}");
        }
    }
    assert!(into_x.windows(2).all(|w| w[0] + w[1] <= 1));
    assert_eq!(items(&n, X), 100);
    assert_eq!(n.stats(B).unwrap().passed, 100);
}

/// D-19: huge rates and long runs do not overflow.
#[test]
fn d19_no_overflow() {
    let mut n = net(
        &[(A, p(u32::MAX, 1, u32::MAX, 1, 0)), (B, p(u32::MAX, 1, u32::MAX, u32::MAX, u32::MAX)), (X, p(u32::MAX, 1, 1, 1, 0))],
        &[(A, B), (B, X)],
    );
    n.set_staff(B, u32::MAX - 1).unwrap();
    offer_many(&mut n, A, 0..10);
    n.advance(1_000_000, &mut FirstExit, &mut Vec::new()).unwrap();
    n.check().unwrap();
    assert_eq!(n.now(), 1_000_000);
    assert_eq!(items(&n, X), 10);
}

/// D-20: first in, first out.
#[test]
fn d20_first_in_first_out() {
    let mut n = net(&[(A, p(100, 1, 3, 2, 0)), (X, p(100, 1, 1, 1, 0))], &[(A, X)]);
    offer_many(&mut n, A, 1..51);
    steps(&mut n, 60);
    let mut out = Vec::new();
    n.take(X, 100, &mut out).unwrap();
    assert_eq!(out, (1..51).map(ItemId).collect::<Vec<_>>());
}

// ---- Back pressure ----

/// Network of D-21: A(3) -> B(2) -> X(1), one offer before every step.
fn backed_up() -> Network {
    let mut n = net(&[(A, p(3, 1, 1, 1, 0)), (B, p(2, 1, 1, 1, 0)), (X, p(1, 1, 1, 1, 0))], &[(A, B), (B, X)]);
    for t in 0..6u64 {
        n.offer(A, ItemId(t + 1)).unwrap();
        step(&mut n);
    }
    n
}

/// D-21: offers are accepted until the chain is full.
#[test]
fn d21_chain_fills_up() {
    let mut n = backed_up();
    assert_eq!(n.offer(A, ItemId(7)), Err(FlowError::Full(A)));
    assert_eq!((items(&n, A), items(&n, B), items(&n, X)), (3, 2, 1));
    assert_eq!(ids(&n, X), vec![1]);
}

/// D-22: a gap travels upstream one segment per step.
#[test]
fn d22_gap_travels_upstream() {
    let mut n = backed_up();
    let mut out = Vec::new();
    n.take(X, 1, &mut out).unwrap();
    assert_eq!(out, vec![ItemId(1)]);
    assert_eq!(n.offer(A, ItemId(7)), Err(FlowError::Full(A)));
    step(&mut n);
    assert_eq!(ids(&n, X), vec![2]);
    assert_eq!(n.offer(A, ItemId(7)), Err(FlowError::Full(A)));
    step(&mut n);
    n.offer(A, ItemId(7)).unwrap();
}

/// D-23: a jam holds without loss and counts its steps.
#[test]
fn d23_jam_holds_and_counts() {
    let mut n = backed_up();
    let before = (n.stats(A).unwrap().blocked_steps, n.stats(B).unwrap().blocked_steps);
    let order = (ids(&n, A), ids(&n, B), ids(&n, X));
    n.advance(1000, &mut FirstExit, &mut Vec::new()).unwrap();
    assert_eq!((ids(&n, A), ids(&n, B), ids(&n, X)), order);
    assert_eq!(n.stats(A).unwrap().blocked_steps, before.0 + 1000);
    assert_eq!(n.stats(B).unwrap().blocked_steps, before.1 + 1000);
}

const J: SegmentId = SegmentId(3);
const L: SegmentId = SegmentId(4);
const R: SegmentId = SegmentId(5);

/// D-24: a front item for a full exit holds back the items behind it.
#[test]
fn d24_front_item_blocks_the_branch() {
    let mut n = net(&[(J, p(10, 1, 1, 1, 0)), (L, p(100, 1, 1, 1, 0)), (R, p(1, 1, 1, 1, 0))], &[(J, L), (J, R)]);
    offer_many(&mut n, J, 1..5);
    let mut router = |_: SegmentId, i: ItemId, _: &[SegmentId]| if i.0 <= 2 { R } else { L };
    for _ in 0..3 {
        step_with(&mut n, &mut router);
    }
    assert_eq!(ids(&n, R), vec![1]);
    assert_eq!(ids(&n, J), vec![2, 3, 4]);
    assert_eq!(n.blocked_by(J).unwrap(), Some(R));
    n.take(R, 1, &mut Vec::new()).unwrap();
    step_with(&mut n, &mut router);
    step_with(&mut n, &mut router);
    assert_eq!(items(&n, L), 1);
    step_with(&mut n, &mut router);
    assert_eq!(ids(&n, L), vec![3, 4]);
}

fn merge() -> Network {
    let mut n = net(
        &[(A, p(10, 1, 5, 1, 0)), (B, p(10, 1, 5, 1, 0)), (C, p(1, 1, 1, 1, 0)), (X, p(100, 1, 1, 1, 0))],
        &[(A, C), (B, C), (C, X)],
    );
    offer_many(&mut n, A, 0..10);
    offer_many(&mut n, B, 100..110);
    n
}

/// D-25: a merge takes turns, starting with the smallest id.
#[test]
fn d25_merge_takes_turns() {
    let mut n = merge();
    let m = steps(&mut n, 20);
    assert_eq!((items(&n, A), items(&n, B), items(&n, C), items(&n, X)), (5, 5, 1, 9));
    let into_c: Vec<SegmentId> = m.iter().filter(|m| m.to == C).map(|m| m.from).collect();
    assert_eq!(into_c, vec![A, B, A, B, A, B, A, B, A, B]);
}

/// D-26: no feeder of a merge starves.
#[test]
fn d26_no_feeder_starves() {
    let mut n = merge();
    let mut next = 1000;
    let (mut from_a, mut from_b) = (0i64, 0i64);
    for _ in 0..1000 {
        for s in [A, B] {
            while n.offer(s, ItemId(next)).is_ok() {
                next += 1;
            }
        }
        n.take(X, 100, &mut Vec::new()).unwrap();
        for m in step(&mut n) {
            match (m.from, m.to) {
                (A, C) => from_a += 1,
                (B, C) => from_b += 1,
                _ => {}
            }
        }
        assert!((from_a - from_b).abs() <= 1);
    }
    assert!(from_a >= 249, "C passes one item every second step");
}

/// D-27: the router decides, order within each exit is kept.
#[test]
fn d27_router_decides_the_exit() {
    let mut n = net(&[(J, p(100, 1, 3, 1, 0)), (L, p(100, 1, 1, 1, 0)), (R, p(100, 1, 1, 1, 0))], &[(J, L), (J, R)]);
    offer_many(&mut n, J, 0..100);
    let mut router = |_: SegmentId, i: ItemId, _: &[SegmentId]| if i.0.is_multiple_of(2) { L } else { R };
    for _ in 0..40 {
        step_with(&mut n, &mut router);
    }
    assert_eq!(ids(&n, L), (0..100).step_by(2).collect::<Vec<_>>());
    assert_eq!(ids(&n, R), (1..100).step_by(2).collect::<Vec<_>>());
}

/// D-28: an exit the segment does not have is an error, not a crash.
#[test]
fn d28_unknown_exit_is_an_error() {
    let mut n = net(&[(J, p(10, 1, 1, 1, 0)), (L, p(10, 1, 1, 1, 0)), (R, p(10, 1, 1, 1, 0))], &[(J, L), (J, R)]);
    n.offer(J, ItemId(5)).unwrap();
    let mut wrong = |_: SegmentId, _: ItemId, _: &[SegmentId]| X;
    let mut m = Vec::new();
    n.step(&mut wrong, &mut m).unwrap();
    assert_eq!(
        n.step(&mut wrong, &mut m),
        Err(FlowError::InvalidExit { segment: J, item: ItemId(5), exit: X })
    );
    assert_eq!(ids(&n, J), vec![5]);
    n.check().unwrap();
    // The item is tried again in the next step.
    step(&mut n);
    assert_eq!(ids(&n, L), vec![5]);
}

/// D-29: figures per segment as integers.
#[test]
fn d29_stats_per_segment() {
    let mut n = net(&[(A, p(3, 1, 1, 1, 0)), (B, p(2, 1, 1, 1, 0)), (X, p(1, 1, 1, 1, 0))], &[(A, B), (B, X)]);
    for t in 0..6u64 {
        n.offer(A, ItemId(t + 1)).unwrap();
        step(&mut n);
        let a = n.stats(A).unwrap();
        assert!(a.items <= a.capacity);
        if t == 2 {
            assert_eq!(n.stats(B).unwrap().utilization_permille, 1000, "B moved one of one");
        }
    }
    let (a, b) = (n.stats(A).unwrap(), n.stats(B).unwrap());
    assert_eq!((a.items, a.capacity, b.items, b.capacity), (3, 3, 2, 2));
    assert_eq!(a.utilization_permille, 0);
    assert_eq!(b.passed, 1);
    assert_eq!(b.blocked_steps, 3);
}

/// D-30: the cause of a jam can be followed downstream.
#[test]
fn d30_blocked_by_names_the_cause() {
    let n = backed_up();
    assert_eq!(n.blocked_by(A).unwrap(), Some(B));
    assert_eq!(n.blocked_by(B).unwrap(), Some(X));
    assert_eq!(n.blocked_by(X).unwrap(), None);
}

// ---- Staff from none to full ----

fn staffed(staff: u32) -> Network {
    let mut n = net(&[(A, p(100, 1, 10, 3, 2)), (X, p(1000, 1, 1, 1, 0))], &[(A, X)]);
    n.set_staff(A, staff).unwrap();
    offer_many(&mut n, A, 0..100);
    n
}

/// D-31 to D-34: throughput follows the share of staff present.
#[test]
fn d31_to_d34_throughput_follows_staff() {
    for (staff, expected) in [(2, 40), (1, 20), (0, 0), (3, 40)] {
        let mut n = staffed(staff);
        steps(&mut n, 13);
        assert_eq!(items(&n, X), expected, "staff {staff}");
    }
    let mut n = staffed(1);
    let per: Vec<usize> = (0..13).map(|_| step(&mut n).len()).collect();
    assert!(per[1..].iter().all(|&m| m == 1 || m == 2), "{per:?}");
    for w in per[1..].windows(3) {
        assert_eq!(w.iter().sum::<usize>(), 5);
    }
    let mut n = staffed(0);
    n.advance(1000, &mut FirstExit, &mut Vec::new()).unwrap();
    assert_eq!((items(&n, A), items(&n, X)), (100, 0));
}

/// D-35: a segment without staff need ignores the staff count.
#[test]
fn d35_no_staff_need_ignores_staff() {
    let run = |staff: Option<u32>| {
        let mut n = source_to_end(25, 3, 100);
        if let Some(s) = staff {
            n.set_staff(A, s).unwrap();
        }
        steps(&mut n, 7);
        n.stats(X).unwrap().items
    };
    assert_eq!(run(None), run(Some(0)));
    assert_eq!(run(None), run(Some(5)));
}

/// D-36: each person adds an exact share.
#[test]
fn d36_staff_share_without_rounding_loss() {
    for staff in 0..=4u32 {
        let mut n = net(&[(A, p(1000, 1, 4, 1, 4)), (X, p(1000, 1, 1, 1, 0))], &[(A, X)]);
        n.set_staff(A, staff).unwrap();
        offer_many(&mut n, A, 0..1000);
        step(&mut n);
        steps(&mut n, 100);
        assert_eq!(n.stats(A).unwrap().passed, 100 * u64::from(staff));
    }
}

/// D-37: no credit piles up during a shift without staff.
#[test]
fn d37_staff_gap_earns_nothing() {
    let mut n = staffed(2);
    steps(&mut n, 6);
    n.set_staff(A, 0).unwrap();
    assert!(steps(&mut n, 10).is_empty());
    n.set_staff(A, 2).unwrap();
    assert!(step(&mut n).len() <= 4);
}

/// D-38: one missing person limits the whole chain.
#[test]
fn d38_missing_staff_limits_the_chain() {
    let mut n = net(
        &[(A, p(1000, 1, 10, 3, 2)), (B, p(1000, 1, 25, 3, 0)), (X, p(1000, 1, 1, 1, 0))],
        &[(A, B), (B, X)],
    );
    n.set_staff(A, 1).unwrap();
    offer_many(&mut n, A, 0..1000);
    n.advance(301, &mut FirstExit, &mut Vec::new()).unwrap();
    assert_eq!(n.stats(A).unwrap().passed, 500);
}

// ---- Times per item ----

/// D-39: the move log rebuilds every item's path (example of D-16).
#[test]
fn d39_move_log_rebuilds_the_path() {
    let mut n = net(&[(A, p(10, 2, 10, 1, 0)), (B, p(10, 2, 10, 1, 0)), (C, p(10, 2, 10, 1, 0))], &[(A, B), (B, C)]);
    n.offer(A, ItemId(3)).unwrap();
    let mut log = Vec::new();
    n.advance(10, &mut FirstExit, &mut log).unwrap();
    let path: Vec<(SegmentId, SegmentId, u64)> = log.iter().map(|m| (m.from, m.to, m.step)).collect();
    assert_eq!(path, vec![(A, B, 2), (B, C, 4)]);
}

/// D-40: an item can be located with its place in the queue.
#[test]
fn d40_locate_an_item() {
    let n = backed_up();
    assert_eq!(n.locate(ItemId(4)), Some(Location { segment: A, entered: 3, place: 0 }));
    assert_eq!(n.locate(ItemId(6)).map(|l| (l.segment, l.place)), Some((A, 2)));
    assert_eq!(n.locate(ItemId(99)), None);
}

// ---- Determinism, saving and loading ----

/// D-45: the state hash of the merge example is pinned. If this value
/// changes, the rules of the crate changed.
#[test]
fn d45_state_hash_is_pinned() {
    let mut n = merge();
    steps(&mut n, 20);
    assert_eq!(n.hash(), 696_259_990_045_121_009);
}

/// D-46: a saved network runs on exactly like the original.
#[test]
fn d46_save_and_load_continue_identically() {
    let mut n = merge();
    steps(&mut n, 7);
    let from_ron: Network = ron::from_str(&ron::to_string(&n).unwrap()).unwrap();
    let from_bin: Network = postcard::from_bytes(&postcard::to_stdvec(&n).unwrap()).unwrap();
    for mut loaded in [from_ron, from_bin] {
        assert_eq!(loaded.hash(), n.hash());
        let mut original = n.clone();
        steps(&mut loaded, 13);
        steps(&mut original, 13);
        assert_eq!(loaded.hash(), original.hash());
        assert_eq!((items(&loaded, A), items(&loaded, B), items(&loaded, C), items(&loaded, X)), (5, 5, 1, 9));
    }
}

// ---- A second, unrelated use ----

/// D-53: a waiting line in front of two service desks.
#[test]
fn d53_waiting_line_with_two_desks() {
    let line = SegmentId(0);
    let desks = [SegmentId(1), SegmentId(2)];
    let out = SegmentId(3);
    let mut n = net(
        &[(line, p(30, 1, 1, 1, 0)), (desks[0], p(1, 1, 1, 3, 0)), (desks[1], p(1, 1, 1, 3, 0)), (out, p(30, 1, 1, 1, 0))],
        &[(line, desks[0]), (line, desks[1]), (desks[0], out), (desks[1], out)],
    );
    offer_many(&mut n, line, 0..30);
    let mut alternate = |_: SegmentId, i: ItemId, exits: &[SegmentId]| exits[(i.0 % 2) as usize];
    let mut log = Vec::new();
    for _ in 0..60 {
        n.step(&mut alternate, &mut log).unwrap();
    }
    assert_eq!(n.stats(out).unwrap().items, 30);
    for d in desks {
        assert_eq!(log.iter().filter(|m| m.from == d).count(), 15);
    }
}

/// D-58: releasing spare capacity changes no result and no hash.
#[test]
fn shrink_to_fit_keeps_the_state() {
    let mut a = merge();
    let mut b = merge();
    let before = b.memory_bytes();
    b.shrink_to_fit();
    assert!(b.memory_bytes() <= before);
    assert_eq!(a.hash(), b.hash());
    steps(&mut a, 20);
    steps(&mut b, 20);
    assert_eq!(a.hash(), b.hash());
}
