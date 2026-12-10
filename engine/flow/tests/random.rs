//! Property tests over 200 random networks with fixed seeds: D-08 to D-10,
//! D-18, D-42 to D-44 of track D.

mod common;

use std::collections::BTreeSet;

use common::{RandomRun, net, p};
use flow::{FirstExit, ItemId, Move, Network, SegmentId};

const STEPS: u64 = 500;

/// One run of a seed: state hash and moves after every step.
fn run(seed: u64) -> (Vec<u64>, Vec<Move>, RandomRun, Vec<ItemId>, u64) {
    let mut r = RandomRun::new(seed);
    let mut router = r.router();
    let (mut next, mut taken, mut hashes, mut moves) = (0, Vec::new(), Vec::new(), Vec::new());
    for t in 0..STEPS {
        r.inputs(t, &mut next, &mut taken);
        r.net.check().unwrap_or_else(|e| panic!("seed {seed} step {t}: {e:?}"));
        r.net.step(&mut router, &mut moves).unwrap();
        r.net.check().unwrap_or_else(|e| panic!("seed {seed} step {t}: {e:?}"));
        hashes.push(r.net.hash());
    }
    (hashes, moves, r, taken, next)
}

/// D-08, D-09, D-10, D-18 and D-44 over the seeds 1 to 200, in eight
/// parts so that every test stays under a second.
fn random_networks_keep_every_item(seeds: std::ops::RangeInclusive<u64>) {
    let mut total_moves = 0;
    for seed in seeds {
        let (hashes, moves, r, taken, offered) = run(seed);
        let net = &r.net;
        // D-08/D-09: count kept, nothing over capacity (check ran every step).
        assert_eq!(net.accepted(), net.item_count() + net.taken());
        for (i, pr) in r.params.iter().enumerate() {
            assert!(net.stats(SegmentId(i as u32)).unwrap().items <= pr.capacity);
        }
        // D-10: every taken item was offered once and taken once.
        let unique: BTreeSet<u64> = taken.iter().map(|i| i.0).collect();
        assert_eq!(unique.len(), taken.len(), "seed {seed}: item taken twice");
        assert!(unique.iter().all(|&i| i < offered), "seed {seed}: unknown item taken");
        // D-18: no segment ever beats its throughput in any window.
        for (i, pr) in r.params.iter().enumerate() {
            let mut per = vec![0u64; STEPS as usize];
            for m in moves.iter().filter(|m| m.from == SegmentId(i as u32)) {
                per[m.step as usize] += 1;
            }
            for k in [1usize, 2, 3, 5, 7, 10, 50] {
                let limit = (k as u64 * u64::from(pr.rate_num)).div_ceil(u64::from(pr.rate_den));
                for w in per.windows(k) {
                    assert!(w.iter().sum::<u64>() <= limit, "seed {seed} segment {i} window {k}");
                }
            }
        }
        // D-44: the same seed gives the same hashes and moves.
        let (hashes2, moves2, ..) = run(seed);
        assert_eq!(hashes, hashes2, "seed {seed}");
        assert_eq!(moves, moves2, "seed {seed}");
        total_moves += moves.len();
    }
    assert!(total_moves > 2_000, "the random networks must actually move items: {total_moves}");
}

#[test]
fn d09_random_networks_1_to_25() {
    random_networks_keep_every_item(1..=25);
}
#[test]
fn d09_random_networks_26_to_50() {
    random_networks_keep_every_item(26..=50);
}
#[test]
fn d09_random_networks_51_to_75() {
    random_networks_keep_every_item(51..=75);
}
#[test]
fn d09_random_networks_76_to_100() {
    random_networks_keep_every_item(76..=100);
}
#[test]
fn d09_random_networks_101_to_125() {
    random_networks_keep_every_item(101..=125);
}
#[test]
fn d09_random_networks_126_to_150() {
    random_networks_keep_every_item(126..=150);
}
#[test]
fn d09_random_networks_151_to_175() {
    random_networks_keep_every_item(151..=175);
}
#[test]
fn d09_random_networks_176_to_200() {
    random_networks_keep_every_item(176..=200);
}

/// D-42: computing step by step or in blocks gives the same state.
#[test]
fn d42_blocks_and_single_steps_agree() {
    for seed in 1..=20u64 {
        let input_at = |t: u64| det::roll_below(seed, t, 0, 9, 6) == 0;
        let mut one = RandomRun::new(seed);
        let mut two = RandomRun::new(seed);
        let (mut r1, mut r2) = (one.router(), two.router());
        let (mut n1, mut n2, mut t1, mut t2) = (0, 0, Vec::new(), Vec::new());
        let mut moves = Vec::new();
        let mut t = 0;
        while t < STEPS {
            assert_eq!(one.net.hash(), two.net.hash(), "seed {seed} step {t}");
            one.inputs(t, &mut n1, &mut t1);
            two.inputs(t, &mut n2, &mut t2);
            let mut end = t + 1;
            while end < STEPS && !input_at(end) {
                end += 1;
            }
            for _ in t..end {
                one.net.step(&mut r1, &mut moves).unwrap();
            }
            let mut ignored = Vec::new();
            two.net.advance(end - t, &mut r2, &mut ignored).unwrap();
            t = end;
        }
        assert_eq!(one.net.hash(), two.net.hash(), "seed {seed} end");
    }
}

/// D-43: an empty network skips a million steps and stays equal to one that
/// computed every single step.
#[test]
fn d43_empty_network_skips_steps() {
    let build = || net(&[(SegmentId(0), p(5, 1, 1, 3, 0)), (SegmentId(1), p(5, 1, 1, 1, 0))], &[(SegmentId(0), SegmentId(1))]);
    let mut jumped = build();
    let mut walked = build();
    let mut m = Vec::new();
    jumped.advance(1_000_000, &mut FirstExit, &mut m).unwrap();
    for _ in 0..1_000_000 {
        walked.step(&mut FirstExit, &mut m).unwrap();
    }
    assert_eq!(jumped.now(), 1_000_000);
    assert_eq!(jumped.hash(), walked.hash());
    assert_eq!((jumped.work_units(), walked.work_units()), (0, 0));
    for n in [&mut jumped, &mut walked] {
        for i in 0..5 {
            n.offer(SegmentId(0), ItemId(i)).unwrap();
        }
        n.advance(20, &mut FirstExit, &mut m).unwrap();
    }
    assert_eq!(jumped.hash(), walked.hash());
    assert_eq!(jumped.stats(SegmentId(1)).unwrap().items, 5);
}

/// D-63: work per step follows the moves, not the size of the network.
#[test]
fn d63_work_follows_activity() {
    let mut n = Network::new();
    // 100 chains of 10 segments, the last one of each an end.
    for c in 0..100u32 {
        for k in 0..10u32 {
            let id = SegmentId(c * 10 + k);
            n.add_segment(id, p(20, 1 + k % 3, 3, 2, 0)).unwrap();
            if k > 0 {
                n.connect(SegmentId(c * 10 + k - 1), id).unwrap();
            }
        }
    }
    let mut item = 0;
    for c in 0..100u32 {
        for k in 0..9u32 {
            for _ in 0..11 {
                n.offer(SegmentId(c * 10 + k), ItemId(item)).unwrap();
                item += 1;
            }
        }
    }
    let travel = |s: u32| u64::from(1 + (s % 10) % 3);
    let mut moves = Vec::new();
    for _ in 0..100 {
        let now = n.now();
        let ripe_fronts = (0..1000u32)
            .filter(|&s| {
                n.items_in(SegmentId(s)).unwrap().next().is_some_and(|i| {
                    let l = n.locate(i).unwrap();
                    l.entered + travel(s) <= now
                })
            })
            .count() as u64;
        let before = n.work_units();
        moves.clear();
        let moved = u64::from(n.step(&mut FirstExit, &mut moves).unwrap());
        let work = n.work_units() - before;
        assert!(work <= 2 * moved + ripe_fronts + 100, "work {work}, moved {moved}, ripe {ripe_fronts}");
    }
    assert!(n.item_count() >= 9_000);
}

/// R8: a segment that is the only feeder of its target gets all its places
/// in one go. This must equal going round by round: the same networks with
/// an extra, always empty feeder on every segment (which forces the round
/// by round path) give the same moves. Only the order of the move log
/// within a step may differ, so each step is compared as a set.
#[test]
fn single_feeder_shortcut_equals_round_by_round() {
    for seed in 1..=60u64 {
        let mut plain = RandomRun::new(seed);
        let mut forced = RandomRun::new(seed);
        let dummy = SegmentId(1000);
        forced.net.add_segment(dummy, p(1, 1, 1, 1, 0)).unwrap();
        for i in 0..forced.params.len() as u32 {
            forced.net.connect(dummy, SegmentId(i)).unwrap();
        }
        let (mut r1, mut r2) = (plain.router(), forced.router());
        let (mut n1, mut n2, mut t1, mut t2) = (0, 0, Vec::new(), Vec::new());
        let (mut m1, mut m2) = (Vec::new(), Vec::new());
        for t in 0..300 {
            plain.inputs(t, &mut n1, &mut t1);
            forced.inputs(t, &mut n2, &mut t2);
            m1.clear();
            m2.clear();
            plain.net.step(&mut r1, &mut m1).unwrap();
            forced.net.step(&mut r2, &mut m2).unwrap();
            let set = |m: &[Move]| m.iter().map(|m| (m.item, m.from, m.to, m.step)).collect::<BTreeSet<_>>();
            assert_eq!(set(&m1), set(&m2), "seed {seed} step {t}");
            for s in 0..plain.params.len() as u32 {
                let a: Vec<ItemId> = plain.net.items_in(SegmentId(s)).unwrap().collect();
                let b: Vec<ItemId> = forced.net.items_in(SegmentId(s)).unwrap().collect();
                assert_eq!(a, b, "seed {seed} step {t} segment {s}");
            }
        }
        assert_eq!(t1, t2);
    }
}
