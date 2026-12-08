//! Queries on lanes, routes and road traffic (`roads`, `traffic`).

use crate::game::Game;
use crate::query::QueryError;
use crate::roads::{Elem, P, RoadNet};
use crate::traffic::{self, Trip, hop_elem, hop_kmh};
use serde_json::{Value, json};

/// A number given in millionths as a JSON decimal (no float arithmetic).
fn decimal(millionths: u64) -> Value {
    format!("{}.{:06}", millionths / 1_000_000, millionths % 1_000_000)
        .parse::<f64>()
        .map_or(Value::Null, Value::from)
}

fn pts(v: &[P]) -> Vec<[i64; 2]> {
    v.iter().map(|p| [p.0, p.1]).collect()
}

impl Game {
    fn building_plot(&self, b: u64) -> Result<(u16, u32), QueryError> {
        let bd = self
            .state
            .buildings
            .get(b as usize)
            .ok_or(QueryError::NotFound {
                kind: "building",
                id: b,
            })?;
        Ok((bd.city.0, bd.plot))
    }

    /// House (or plot front) of a building's plot.
    fn house_point(&self, city: u16, plot: u32) -> P {
        let p = &self.state.streets[usize::from(city)].plots[plot as usize];
        p.house.map_or((i64::from(p.x_dm), i64::from(p.y_dm)), |h| {
            (i64::from(h.x_dm), i64::from(h.y_dm))
        })
    }

    pub(crate) fn q_city_route(&self, from: u64, to: u64) -> Result<Value, QueryError> {
        let (ca, pa) = self.building_plot(from)?;
        let (cb, pb) = self.building_plot(to)?;
        if ca != cb {
            return Ok(json!({"found": false, "reason": "different cities"}));
        }
        let net = &self.roads[usize::from(ca)];
        let Some(r) = net.route(pa, pb) else {
            return Ok(json!({"found": false, "reason": "no road between the drives"}));
        };
        let mut line: Vec<P> = Vec::new();
        for (e, _, _) in net.elems(&r) {
            let p = net.elem_points(e);
            let skip = usize::from(line.last() == p.first());
            line.extend_from_slice(&p[skip..]);
        }
        Ok(json!({
            "found": true,
            "city": ca,
            "len_dm": r.len_dm,
            "free_ms": r.ms,
            "lanes": r.dirs,
            "points": pts(&line),
        }))
    }

    fn trip_json(&self, car: u32, trip: &Trip) -> Value {
        let net = &self.roads[usize::from(trip.city)];
        let hops: Vec<Value> = (0..trip.hops.len())
            .map(|i| {
                let h = trip.hops[i];
                let e = hop_elem(net, trip, i);
                let kind = match e {
                    Elem::Cell { .. } => "cell",
                    Elem::Junction { .. } => "junction",
                };
                json!({
                    "kind": kind,
                    "elem": h.elem,
                    "in_ms": h.in_ms,
                    "out_ms": h.out_ms,
                    // on the game clock (street time runs `slowdown` times
                    // slower); `street_kmh` is the speed as seen
                    "speed_kmh": decimal(u64::from(hop_kmh(net, e)) * 1_000_000 / net.slow.max(1)),
                    "street_kmh": hop_kmh(net, e),
                    "points": pts(&net.elem_points(e)),
                })
            })
            .collect();
        let (pa, pb) = (
            self.state.buildings[trip.from as usize].plot,
            self.state.buildings[trip.to as usize].plot,
        );
        let lane_start = match trip.hops.first().map(|_| hop_elem(net, trip, 0)) {
            Some(Elem::Cell { dir, k }) => Some(net.bound_point(dir, k)),
            _ => None,
        };
        let lane_end = match trip
            .hops
            .last()
            .map(|_| hop_elem(net, trip, trip.hops.len() - 1))
        {
            Some(Elem::Cell { dir, k }) => Some(net.bound_point(dir, k + 1)),
            _ => None,
        };
        let drive = |plot: u32, lane: Option<P>, out: bool| -> Vec<[i64; 2]> {
            let mut v = vec![self.house_point(trip.city, plot)];
            if let Some(a) = net.access.get(plot as usize).copied().flatten() {
                v.push(a.front);
            }
            v.extend(lane);
            if !out {
                v.reverse();
            }
            pts(&v)
        };
        json!({
            "car": car,
            "owner": self.state.cars.owner[car as usize],
            "city": trip.city,
            "from": trip.from,
            "to": trip.to,
            "depart_ms": trip.depart_ms,
            "arrive_ms": trip.arrive_ms,
            "now_ms": self.now_ms(),
            "slowdown": net.slow,
            "drive_out": drive(pa, lane_start, true),
            "drive_in": drive(pb, lane_end, false),
            "hops": hops,
        })
    }

    pub(crate) fn q_car_trip(&self, car: u64) -> Result<Value, QueryError> {
        if car >= self.state.cars.len() as u64 {
            return Err(QueryError::NotFound {
                kind: "car",
                id: car,
            });
        }
        Ok(match self.state.cars.trips.get(&(car as u32)) {
            Some(t) => json!({"driving": true, "trip": self.trip_json(car as u32, t)}),
            None => json!({"driving": false, "car": car}),
        })
    }

    pub(crate) fn q_city_traffic(&self, city: u16) -> Value {
        let net = &self.roads[usize::from(city)];
        let now = self.now_ms();
        let cars: Vec<Value> = self
            .state
            .cars
            .trips
            .iter()
            .filter(|(_, t)| t.city == city)
            .filter_map(|(&car, t)| {
                let at = traffic::locate(net, t, now)?;
                let kind = match hop_elem(net, t, at.hop.unwrap_or(0)) {
                    Elem::Cell { .. } => "lane",
                    Elem::Junction { .. } => "junction",
                };
                Some(json!({
                    "car": car,
                    "owner": self.state.cars.owner[car as usize],
                    "x_dm": at.at.0,
                    "y_dm": at.at.1,
                    "heading_deg": crate::trig::angle_of(at.heading.0, at.heading.1),
                    "on": kind,
                }))
            })
            .collect();
        json!({"city": city, "now_ms": now, "cars": cars})
    }

    pub(crate) fn q_city_lanes(&self, city: u16) -> Value {
        let net: &RoadNet = &self.roads[usize::from(city)];
        json!({
            "city": city,
            "ways": net.ways.iter().map(|w| json!({
                "class": w.class,
                "half_road_dm": w.half_road_dm,
                "kerb_dm": w.kerb_dm,
                "centre": pts(&w.centre),
                "lanes": w.dirs,
            })).collect::<Vec<_>>(),
            "lanes": net.dirs.iter().enumerate().map(|(i, d)| json!({
                "id": i,
                "way": d.way,
                "forward": d.forward,
                "speed_kmh": d.speed_kmh,
                "from_junction": d.from_j,
                "to_junction": d.to_j,
                "points": pts(&d.lane),
                "cell_bounds_dm": d.bounds,
            })).collect::<Vec<_>>(),
            "junctions": net.junctions.iter().map(|j| json!({
                "node": j.node,
                "at": [j.at.0, j.at.1],
                "trim_dm": j.trim_dm,
                "turning_circle": j.turn.map(|(c, r)| json!({"centre": [c.0, c.1], "radius_dm": r})),
                "in_lanes": j.ins,
                "out_lanes": j.outs,
            })).collect::<Vec<_>>(),
        })
    }
}
