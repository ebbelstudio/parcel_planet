//! Benchmark of the timetable crate on a large random network (slow tier).
//!
//! `cargo run --release -p timetable --bin timetable-bench [nodes links threads]`
//!
//! Prints one JSON object: build and full precompute, one million next-hop
//! queries, 100 single changes each followed by a query, 10,000 direct
//! searches, memory, checksum. Default size: 300 nodes, 1,500 links.

use det::rng::Xoshiro;
use std::time::Instant;
use timetable::{ClassId, Key, Link, LinkId, ModeId, Network, NodeId, Objective, Time};

const UNITS_PER_DAY: Time = 24 * 60;
const DAYS_PER_PERIOD: Time = 7;

fn build(nodes: u32, links: u32) -> Network {
    let period = UNITS_PER_DAY * DAYS_PER_PERIOD;
    let mut rng = Xoshiro::new(59);
    let mut n = Network::new(period).expect("period");
    n.set_cache_limit(1 << 30);
    for i in 0..nodes {
        n.add_node(NodeId(i), rng.below(120)).expect("node");
        n.set_key(Key(u64::from(i)), NodeId(i)).expect("key");
    }
    n.set_class(ClassId(0), [ModeId(0), ModeId(1), ModeId(2)]);
    n.set_class(ClassId(1), [ModeId(0), ModeId(1)]);
    for id in 0..links {
        let from = rng.below(u64::from(nodes)) as u32;
        let mut to = rng.below(u64::from(nodes)) as u32;
        if to == from {
            to = (to + 1) % nodes;
        }
        let per_day = 1 + rng.below(4);
        let mut deps = Vec::new();
        for _ in 0..per_day {
            let at = rng.below(UNITS_PER_DAY);
            for day in 0..DAYS_PER_PERIOD {
                deps.push(day * UNITS_PER_DAY + at);
            }
        }
        n.add_link(Link {
            id: LinkId(id),
            from: NodeId(from),
            to: NodeId(to),
            mode: ModeId(rng.below(3) as u32),
            duration: 30 + rng.below(3 * UNITS_PER_DAY),
            cutoff: rng.below(120),
            cost: rng.below(1000),
            departures: deps,
        })
        .expect("link");
    }
    n
}

fn ms(t: Instant) -> u128 {
    t.elapsed().as_millis()
}

fn main() {
    let args: Vec<u32> = std::env::args()
        .skip(1)
        .filter_map(|a| a.parse().ok())
        .collect();
    let nodes = args.first().copied().unwrap_or(300);
    let links = args.get(1).copied().unwrap_or(1500);
    let threads = args.get(2).copied().unwrap_or(1) as usize;

    let t = Instant::now();
    let net = build(nodes, links);
    for class in [ClassId(0), ClassId(1)] {
        net.warm(class, Objective::Earliest, threads).expect("warm");
    }
    let build_ms = ms(t);
    let work = net.work_done();
    let slots: usize = net.links().map(|l| l.departures.len()).sum();
    let memory = net.memory_bytes();

    let mut rng = Xoshiro::new(60);
    let t = Instant::now();
    let mut reachable = 0u64;
    for _ in 0..1_000_000 {
        let at = NodeId(rng.below(u64::from(nodes)) as u32);
        let key = Key(rng.below(u64::from(nodes)));
        let class = ClassId(rng.below(2) as u32);
        let row = net
            .next_hop(
                at,
                key,
                rng.below(4 * net.period()),
                class,
                Objective::Earliest,
            )
            .expect("query");
        if !matches!(row.value.step, timetable::Step::Unreachable) {
            reachable += 1;
        }
    }
    let query_ms = ms(t);

    let mut net = net;
    let mut worst = 0u128;
    let t = Instant::now();
    for i in 0..100u32 {
        let one = Instant::now();
        let id = LinkId(rng.below(u64::from(links)) as u32);
        let mut l = net.link(id).expect("link").clone();
        l.departures[0] = rng.below(net.period());
        net.replace_link(l).expect("change");
        let at = NodeId(rng.below(u64::from(nodes)) as u32);
        net.next_hop(
            at,
            Key(u64::from(i % nodes)),
            0,
            ClassId(0),
            Objective::Earliest,
        )
        .expect("query");
        worst = worst.max(one.elapsed().as_micros());
    }
    let change_avg_us = t.elapsed().as_micros() / 100;
    let t = Instant::now();
    for _ in 0..10_000 {
        let from = NodeId(rng.below(u64::from(nodes)) as u32);
        let to = NodeId(rng.below(u64::from(nodes)) as u32);
        net.journey(&timetable::Request {
            from,
            to,
            start: rng.below(net.period()),
            class: ClassId(0),
            objective: Objective::Earliest,
            blocked: Vec::new(),
        })
        .expect("journey");
    }
    let journey_us = t.elapsed().as_micros() / 10_000;
    let checksum = net.tables_checksum();
    let fresh = net.clone().tables_checksum();

    println!(
        "{{\"nodes\":{nodes},\"links\":{links},\"threads\":{threads},\
         \"build_and_precompute_ms\":{build_ms},\"queries\":1000000,\"query_ms\":{query_ms},\
         \"reachable\":{reachable},\"change_avg_us\":{change_avg_us},\"change_max_us\":{worst},\
         \"memory_bytes\":{memory},\"precompute_evaluations\":{work},\"timetable_entries\":{slots},\"journey_avg_us\":{journey_us},\"checksum_equal_after_changes\":{}}}",
        checksum == fresh
    );
}
