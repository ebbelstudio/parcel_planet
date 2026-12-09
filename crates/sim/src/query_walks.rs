//! Queries on sidewalks, traffic lights and citizens on foot
//! (`walkways`, `pedestrians`).

use crate::game::Game;
use crate::pedestrians::{Leg, LegKind, Walk};
use crate::query::QueryError;
use crate::roads::{P, RoadNet, cumulative, point_at};
use serde_json::{Value, json};

fn pts(v: &[P]) -> Vec<[i64; 2]> {
    v.iter().map(|p| [p.0, p.1]).collect()
}

/// The way a leg covers (empty for legs in one place).
fn leg_points(net: &RoadNet, l: &Leg) -> Vec<P> {
    match l.kind {
        LegKind::Path { from, to } => vec![from, to],
        LegKind::Walk {
            edge, from_s, to_s, ..
        }
        | LegKind::Cross {
            edge, from_s, to_s, ..
        } => net.walk.edges[edge as usize].part(from_s, to_s),
        LegKind::Wait { at, .. } | LegKind::AtStop { at, .. } => vec![at],
        _ => Vec::new(),
    }
}

/// Where someone is during a leg at `t`: evenly along its points.
fn leg_at(net: &RoadNet, l: &Leg, t: u64) -> Option<(P, P)> {
    let p = leg_points(net, l);
    let first = *p.first()?;
    if p.len() < 2 {
        return Some((first, (0, 0)));
    }
    let cum = cumulative(&p);
    let len = *cum.last().unwrap_or(&0);
    let d = (l.out_ms - l.in_ms).max(1);
    let s = len * (t.clamp(l.in_ms, l.out_ms) - l.in_ms) as i64 / d as i64;
    let at = point_at(&p, &cum, s);
    let ahead = point_at(&p, &cum, (s + 5).min(len));
    let back = point_at(&p, &cum, (s - 5).max(0));
    Some((at, (ahead.0 - back.0, ahead.1 - back.1)))
}

impl Game {
    fn walk_json(&self, c: u32, w: &Walk) -> Value {
        let net = &self.roads[usize::from(w.city)];
        let legs: Vec<Value> = w
            .legs
            .iter()
            .map(|l| {
                let mut v = json!({
                    "kind": l.kind.name(),
                    "in_ms": l.in_ms,
                    "out_ms": l.out_ms,
                });
                let o = v.as_object_mut().expect("object");
                match l.kind {
                    LegKind::Exit { building, door } | LegKind::Enter { building, door } => {
                        o.insert("building".into(), json!(building));
                        o.insert("door".into(), json!(door));
                    }
                    LegKind::Wait {
                        junction, signal, ..
                    } => {
                        o.insert("junction".into(), json!(junction));
                        o.insert("signal".into(), json!(signal));
                    }
                    LegKind::Cross { junction, edge, .. } => {
                        o.insert("junction".into(), json!(junction));
                        o.insert(
                            "zebra".into(),
                            json!(net.walk.edges[edge as usize].zebra),
                        );
                    }
                    LegKind::Walk { edge, .. } => {
                        o.insert(
                            "on".into(),
                            json!(net.walk.edges[edge as usize].kind.name()),
                        );
                    }
                    LegKind::Board { car } | LegKind::Drive { car } | LegKind::Alight { car } => {
                        o.insert("car".into(), json!(car));
                    }
                    LegKind::AtStop { stand, .. } => {
                        o.insert("stand".into(), json!(stand));
                    }
                    LegKind::Ride { bus } => {
                        o.insert("bus".into(), json!(bus));
                    }
                    LegKind::Path { .. } => {}
                }
                let p = leg_points(net, l);
                if !p.is_empty() {
                    o.insert("points".into(), json!(pts(&p)));
                }
                v
            })
            .collect();
        json!({
            "citizen": c,
            "city": w.city,
            "from": w.from,
            "to": w.to,
            "depart_ms": w.depart_ms,
            "arrive_ms": w.arrive_ms,
            "bag": w.bag,
            "now_ms": self.now_ms(),
            "slowdown": net.slow,
            "legs": legs,
        })
    }

    pub(crate) fn q_citizen_walk(&self, c: u64) -> Result<Value, QueryError> {
        if c >= self.state.citizens.len() as u64 {
            return Err(QueryError::NotFound {
                kind: "citizen",
                id: c,
            });
        }
        Ok(match self.state.walks.get(&(c as u32)) {
            Some(w) => json!({"on_the_way": true, "walk": self.walk_json(c as u32, w)}),
            None => json!({"on_the_way": false, "citizen": c}),
        })
    }

    pub(crate) fn q_city_walkers(&self, city: u16) -> Value {
        let net = &self.roads[usize::from(city)];
        let now = self.now_ms();
        let people: Vec<Value> = self
            .state
            .walks
            .iter()
            .filter(|(_, w)| w.city == city)
            .filter_map(|(&c, w)| {
                let l = w.legs.iter().find(|l| l.in_ms <= now && now < l.out_ms)?;
                let (at, dir) = leg_at(net, l, now).unwrap_or(((0, 0), (0, 0)));
                Some(json!({
                    "citizen": c,
                    "doing": l.kind.name(),
                    "x_dm": at.0,
                    "y_dm": at.1,
                    "heading_deg": crate::trig::angle_of(dir.0, dir.1),
                    "bag": w.bag,
                }))
            })
            .collect();
        json!({"city": city, "now_ms": now, "people": people})
    }

    pub(crate) fn q_junction_signals(&self, city: u16) -> Value {
        let net = &self.roads[usize::from(city)];
        let now = self.now_ms();
        let lights: Vec<Value> = net
            .junctions
            .iter()
            .enumerate()
            .filter(|(_, j)| j.signal)
            .map(|(ji, j)| {
                let ji = ji as u32;
                let (signal, until) = net.signal_state(ji, now);
                let (green, clearing) = match signal {
                    crate::roads::Signal::Green(k) => (Some(k), None),
                    crate::roads::Signal::Clear(k) => (None, Some(k)),
                    crate::roads::Signal::Walk => (None, None),
                };
                let arms: Vec<Value> = j
                    .arms
                    .iter()
                    .enumerate()
                    .map(|(k, a)| {
                        let stop: Vec<[i64; 2]> = j
                            .ins
                            .iter()
                            .filter(|&&d| net.dirs[d as usize].to_arm == k as u32)
                            .map(|&d| {
                                let e = net.dirs[d as usize].end();
                                [e.0, e.1]
                            })
                            .collect();
                        json!({
                            "arm": k,
                            "way": a.way,
                            "heading_deg": crate::trig::angle_of(a.out.0, a.out.1),
                            "stop_line": stop,
                            "green_from_ms": k as u64 * net.arm_phase_ms(),
                            "clear_from_ms": k as u64 * net.arm_phase_ms() + net.car_green_ms,
                        })
                    })
                    .collect();
                json!({
                    "junction": ji,
                    "at": [j.at.0, j.at.1],
                    "cycle_ms": net.signal_cycle(ji),
                    "offset_ms": j.signal_offset_ms % net.signal_cycle(ji).max(1),
                    "car_green_ms": net.car_green_ms,
                    "car_clear_ms": net.car_clear_ms,
                    "walk_green_ms": net.walk_green_ms,
                    "walk_from_ms": j.arms.len() as u64 * net.arm_phase_ms(),
                    "arms": arms,
                    "now": {
                        "green_arm": green,
                        "clearing_arm": clearing,
                        "walk": signal == crate::roads::Signal::Walk,
                        "until_ms": until,
                    },
                })
            })
            .collect();
        json!({
            "city": city,
            "now_ms": now,
            "rule": "phase at t: (t + offset_ms) mod cycle_ms; arm k green from green_from_ms for car_green_ms, then amber and all red (cars clear the junction) for car_clear_ms; people from walk_from_ms for walk_green_ms",
            "signals": lights,
        })
    }

    pub(crate) fn q_city_parking(&self, city: u16) -> Value {
        let net = &self.roads[usize::from(city)];
        let base = self.stand_base_of(city);
        let mut counts: std::collections::BTreeMap<&str, (u32, u32)> = Default::default();
        let stands: Vec<Value> = net
            .stands
            .list
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let car = self.stand_car_at(base + i as u32);
                let c = counts.entry(s.kind.name()).or_default();
                c.0 += 1;
                c.1 += u32::from(car.is_some());
                json!({
                    "id": base + i as u32,
                    "kind": s.kind.name(),
                    "x_dm": s.at.0,
                    "y_dm": s.at.1,
                    "heading_deg": s.heading_deg,
                    "plot": (s.plot != crate::roads::NONE).then_some(s.plot),
                    "way": (s.way != crate::roads::NONE).then_some(s.way),
                    "car": car,
                })
            })
            .collect();
        let cars = &self.state.cars;
        let without = (0..cars.len())
            .filter(|&c| {
                cars.stand[c] == crate::cars::NO_STAND
                    && cars.parked_at[c] != crate::citizens::NO_BUILDING
                    && self.state.buildings[cars.parked_at[c] as usize].city.0 == city
            })
            .count();
        json!({
            "city": city,
            "counts": counts.iter().map(|(k, (n, used))| json!({"kind": k, "stands": n, "taken": used})).collect::<Vec<_>>(),
            "cars_without_stand": without,
            "stands": stands,
        })
    }

    pub(crate) fn q_city_sidewalks(&self, city: u16) -> Value {
        let net = &self.roads[usize::from(city)];
        let w = &net.walk;
        json!({
            "city": city,
            "edges": w.edges.iter().enumerate().map(|(i, e)| json!({
                "id": i,
                "kind": e.kind.name(),
                "way": (e.way != crate::roads::NONE).then_some(e.way),
                "junction": (e.junction != crate::roads::NONE).then_some(e.junction),
                "zebra": e.zebra,
                "squeezed": e.kind == crate::walkways::EdgeKind::Sidewalk
                    && net.ways[e.way as usize].squeezed[usize::from(w.side_edge[e.way as usize][1] == i as u32)],
                "signal": e.junction != crate::roads::NONE && net.junctions[e.junction as usize].signal,
                "points": pts(&e.pts),
            })).collect::<Vec<_>>(),
            "fronts": w.fronts.iter().enumerate().filter_map(|(p, f)| {
                let f = (*f)?;
                Some(json!({"plot": p, "edge": f.edge, "at": [f.at.0, f.at.1], "door": [f.door.0, f.door.1]}))
            }).collect::<Vec<_>>(),
        })
    }
}
