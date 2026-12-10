//! Measuring program of the flow crate (criteria D-55 to D-59 of track D).
//!
//! `cargo run --release -p flow --bin flow-bench [d55|d56|d57|all]`
//!
//! Builds plants of 100 segments each (two feeds, one merge, a chain of 80,
//! one branch onto 16 ends), keeps a fixed number of items in the network by
//! taking ripe items from the ends and offering new ones to the feeds, and
//! reports step times, memory and growth.

use std::time::Instant;

use flow::{ItemId, Network, Router, SegmentId, SegmentParams};

const PLANT: u32 = 100;
const CHAIN: u32 = 80;
const ENDS: u32 = 16;

fn params(capacity: u32, travel_steps: u32, rate_num: u32, rate_den: u32) -> SegmentParams {
    SegmentParams { capacity, travel_steps, rate_num, rate_den, staff_required: 0 }
}

/// Segment ids of one plant: feeds 0 and 1, merge 2, chain 3..83, branch 83,
/// ends 84..100.
struct Plants {
    net: Network,
    plants: u32,
    next_item: u64,
    buf: Vec<ItemId>,
}

impl Plants {
    fn new(plants: u32, per_segment: u32) -> Self {
        let mut net = Network::new();
        for k in 0..plants {
            let b = k * PLANT;
            let id = |i: u32| SegmentId(b + i);
            let cap = per_segment * 2;
            net.add_segment(id(0), params(cap * 10, 1, 25, 6)).unwrap();
            net.add_segment(id(1), params(cap * 10, 1, 25, 6)).unwrap();
            net.add_segment(id(2), params(cap, 1, 25, 3)).unwrap();
            for c in 0..CHAIN {
                net.add_segment(id(3 + c), params(cap, 1 + c % 3, 25, 3)).unwrap();
            }
            net.add_segment(id(3 + CHAIN), params(cap, 1, 25, 3)).unwrap();
            for e in 0..ENDS {
                net.add_segment(id(4 + CHAIN + e), params(cap * 4, 1, 1, 1)).unwrap();
            }
            net.connect(id(0), id(2)).unwrap();
            net.connect(id(1), id(2)).unwrap();
            for c in 0..=CHAIN {
                net.connect(id(2 + c), id(3 + c)).unwrap();
            }
            for e in 0..ENDS {
                net.connect(id(3 + CHAIN), id(4 + CHAIN + e)).unwrap();
            }
        }
        net.shrink_to_fit();
        Plants { net, plants, next_item: 0, buf: Vec::with_capacity(4096) }
    }

    /// Offers up to `n` new items, spread over the feeds of all plants.
    fn fill(&mut self, n: u64) -> u64 {
        let mut placed = 0;
        let mut misses = 0;
        let mut k = self.next_item;
        while placed < n && misses < u64::from(self.plants) * 2 {
            let plant = (k % u64::from(self.plants)) as u32;
            let feed = ((k / u64::from(self.plants)) % 2) as u32;
            k += 1;
            if self.net.offer(SegmentId(plant * PLANT + feed), ItemId(self.next_item)).is_ok() {
                self.next_item += 1;
                placed += 1;
                misses = 0;
            } else {
                misses += 1;
            }
        }
        placed
    }

    /// Takes every ripe item from the ends.
    fn drain(&mut self) -> u64 {
        let mut n = 0;
        for k in 0..self.plants {
            for e in 0..ENDS {
                self.buf.clear();
                n += self.net.take(SegmentId(k * PLANT + 4 + CHAIN + e), usize::MAX, &mut self.buf).unwrap() as u64;
            }
        }
        n
    }
}

/// Spreads items over the ends by item number.
struct Spread;

impl Router for Spread {
    fn route(&mut self, _: SegmentId, item: ItemId, exits: &[SegmentId]) -> SegmentId {
        exits[(det::mix(item.0) % exits.len() as u64) as usize]
    }
}

/// CPU seconds this process has used so far (user plus system), read from
/// `ps`; wall clock times are distorted when the machine is busy.
fn cpu_seconds() -> f64 {
    let out = std::process::Command::new("ps")
        .args(["-o", "cputime=", "-p", &std::process::id().to_string()])
        .output()
        .expect("ps");
    let text = String::from_utf8_lossy(&out.stdout);
    text.trim().split(':').fold(0.0, |acc, part| acc * 60.0 + part.parse::<f64>().unwrap_or(0.0))
}

struct Timing {
    /// CPU time per step, from the process CPU time and the share of wall
    /// time spent inside `step`.
    cpu_mean_ms: f64,
    mean_ms: f64,
    p99_ms: f64,
    max_ms: f64,
    total_s: f64,
}

fn timing(mut ns: Vec<u64>, cpu_s: f64, wall_s: f64) -> Timing {
    let total: u64 = ns.iter().sum();
    let share = (total as f64 / 1e9) / wall_s;
    let max = *ns.iter().max().unwrap();
    let at = ((ns.len() as f64 - 1.0) * 0.99) as usize;
    let p99 = *ns.select_nth_unstable(at).1;
    Timing {
        cpu_mean_ms: cpu_s * share / ns.len() as f64 * 1e3,
        mean_ms: total as f64 / ns.len() as f64 / 1e6,
        p99_ms: p99 as f64 / 1e6,
        max_ms: max as f64 / 1e6,
        total_s: total as f64 / 1e9,
    }
}

/// Fixed item count: refill to `items` before every step.
fn steady(plants: u32, items: u64, steps: u64) -> (Timing, Plants, Vec<u64>, u64) {
    let mut p = Plants::new(plants, ((items / u64::from(plants * PLANT)) as u32).max(1));
    let mut moves = Vec::with_capacity(1 << 17);
    let mut ns = Vec::with_capacity(steps as usize);
    let mut memory = Vec::new();
    let mut growth_steps = 0;
    let mut moved = 0;
    let (cpu0, wall0) = (cpu_seconds(), Instant::now());
    for t in 0..steps {
        p.drain();
        let missing = items.saturating_sub(p.net.item_count());
        p.fill(missing);
        moves.clear();
        let before = p.net.memory_bytes();
        let start = Instant::now();
        moved += p.net.step(&mut Spread, &mut moves).unwrap();
        ns.push(start.elapsed().as_nanos() as u64);
        if t >= 1000 && p.net.memory_bytes() > before {
            growth_steps += 1;
        }
        if t == 1000 || t + 1 == steps {
            memory.push(p.net.memory_bytes());
        }
    }
    let (cpu, wall) = (cpu_seconds() - cpu0, wall0.elapsed().as_secs_f64());
    p.net.check().unwrap();
    eprintln!("  moves per step on average: {}", u64::from(moved) / steps);
    (timing(ns, cpu, wall), p, memory, growth_steps)
}

fn d55() {
    println!("## D-55, D-58, D-59: 10,000 segments, 100,000 items, 8,640 steps");
    let (t, p, mem, growth) = steady(100, 100_000, 8_640);
    println!(
        "step CPU mean {:.3} ms; wall mean {:.3} ms, p99 {:.3} ms, max {:.3} ms (limits 1.0 / 3.0 / 10 ms)",
        t.cpu_mean_ms, t.mean_ms, t.p99_ms, t.max_ms
    );
    let limit = 64 * 100_000 + 512 * 10_000;
    println!(
        "memory {} bytes at step 1000, {} at the end (limit {limit}), growth {:.2} % (limit 1 %)",
        mem[0],
        mem[1],
        (mem[1] as f64 / mem[0] as f64 - 1.0) * 100.0
    );
    println!("items {}, segments {}", p.net.item_count(), p.net.segment_count());
    println!("steps after warm-up whose step grew a buffer (allocations): {growth} of 7640");
}

fn d56() {
    println!("## D-56: 10,000 segments, 10,000 items per day, 30 days");
    let mut p = Plants::new(100, 10);
    let mut moves = Vec::with_capacity(4096);
    let mut ns = Vec::with_capacity(259_200);
    let (mut offered, mut taken) = (0u64, 0u64);
    let (cpu0, wall0) = (cpu_seconds(), Instant::now());
    for t in 0..259_200u64 {
        taken += p.drain();
        // 10,000 items per 8,640 steps, spread evenly.
        let due = (t + 1) * 10_000 / 8_640 - t * 10_000 / 8_640;
        offered += p.fill(due);
        moves.clear();
        let start = Instant::now();
        p.net.step(&mut Spread, &mut moves).unwrap();
        ns.push(start.elapsed().as_nanos() as u64);
    }
    let t = timing(ns, cpu_seconds() - cpu0, wall0.elapsed().as_secs_f64());
    p.net.check().unwrap();
    println!(
        "step CPU mean {:.4} ms, wall mean {:.4} ms (limit 0.05 ms), total {:.2} s (limit 15 s); offered {offered} = taken {taken} + held {}",
        t.cpu_mean_ms,
        t.mean_ms,
        t.total_s,
        p.net.item_count()
    );
    assert_eq!(offered, taken + p.net.item_count());
}

fn d57() {
    println!("## D-57: growth");
    let mut last = 0.0;
    for items in [25_000u64, 50_000, 100_000] {
        let (t, ..) = steady(100, items, 2_000);
        let factor = if last > 0.0 { t.cpu_mean_ms / last } else { 0.0 };
        println!("{items} items on 10,000 segments: CPU mean {:.3} ms, factor {:.2} (limit 2.3)", t.cpu_mean_ms, factor);
        last = t.cpu_mean_ms;
    }
    last = 0.0;
    for plants in [25u32, 50, 100] {
        let (t, ..) = steady(plants, u64::from(plants * PLANT) * 10, 2_000);
        let factor = if last > 0.0 { t.cpu_mean_ms / last } else { 0.0 };
        println!(
            "{} segments with 10 items each: CPU mean {:.3} ms, factor {:.2} (limit 2.3)",
            plants * PLANT,
            t.cpu_mean_ms,
            factor
        );
        last = t.cpu_mean_ms;
    }
}

fn main() {
    let which = std::env::args().nth(1).unwrap_or_else(|| "all".into());
    if which == "d55" || which == "all" {
        d55();
    }
    if which == "d56" || which == "all" {
        d56();
    }
    if which == "d57" || which == "all" {
        d57();
    }
}
