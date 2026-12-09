//! Queries on lanes, routes and road traffic (`roads`, `traffic`).

use crate::game::Game;
use crate::query::QueryError;
use crate::roads::{Elem, P, RoadNet, dist, point_at, smooth, unit};

/// Points of the curve between a parking place and the lane.
const DRIVE_STEPS: i64 = 8;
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

    /// The hops of a trip with their waypoints and windows.
    fn hops_json(net: &RoadNet, trip: &Trip) -> Vec<Value> {
        (0..trip.hops.len())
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
            .collect()
    }

    /// A bus's run along its line, all legs as one drive (it stands at
    /// each stop until its next hop begins), in the form of `car.trip`.
    pub(crate) fn q_bus_trip(&self, bus: u64) -> Result<Value, QueryError> {
        let Some(run) = u32::try_from(bus).ok().and_then(|b| self.state.buses.runs.get(&b)) else {
            return Ok(json!({"driving": false, "bus": bus}));
        };
        let net = &self.roads[usize::from(run.city)];
        let hops: Vec<Value> = run.legs.iter().flat_map(|l| Self::hops_json(net, l)).collect();
        Ok(json!({
            "driving": true,
            "bus": bus,
            "line": run.line,
            "trip": {
                "depart_ms": run.legs.first().map_or(0, |l| l.depart_ms),
                "arrive_ms": run.end_ms(),
                "stops_ms": run.legs.iter().map(|l| l.arrive_ms).collect::<Vec<_>>(),
                "hops": hops,
            },
        }))
    }

    fn trip_json(&self, car: u32, trip: &Trip) -> Value {
        let net = &self.roads[usize::from(trip.city)];
        let hops = Self::hops_json(net, trip);
        let (pa, pb) = (
            self.state.buildings[trip.from as usize].plot,
            self.state.buildings[trip.to as usize].plot,
        );
        // where the drive joins the lanes, with the lane's heading
        let on_lane = |i: usize, end: bool| -> Option<(P, P)> {
            let Elem::Cell { dir, k } = hop_elem(net, trip, i) else {
                return None;
            };
            let d = &net.dirs[dir as usize];
            let s = d.bounds[(k + u32::from(end)) as usize];
            let len = d.cum.last().copied().unwrap_or(0);
            let u = unit(
                point_at(&d.lane, &d.cum, (s - 10).max(0)),
                point_at(&d.lane, &d.cum, (s + 10).min(len)),
            );
            Some((net.bound_point(dir, k + u32::from(end)), u))
        };
        let lane_start = trip.hops.first().and_then(|_| on_lane(0, false));
        let lane_end = trip.hops.last().and_then(|_| on_lane(trip.hops.len() - 1, true));
        // from the stand (or the house) to the lane in a curve, never with
        // a corner: a street stand pulls out in an S, a car on a plot rolls
        // to the plot front and turns into the lane
        let drive = |plot: u32, stand: u32, lane: Option<(P, P)>, out: bool| -> Vec<[i64; 2]> {
            // heading on the plot: from the car to the front, unless that
            // is too short to tell or points away from the lane
            let toward = |a: P, b: P, lane: P| {
                let u = unit(a, b);
                let to_lane = unit(b, lane);
                if dist(a, b) < 30 || u.0 * to_lane.0 + u.1 * to_lane.1 < 0 {
                    to_lane
                } else {
                    u
                }
            };
            let mut v = match net.stands.list.get(stand as usize) {
                // in the street, or on a plot without a drive (stalls before
                // the house): straight from the lane in a curve
                Some(st)
                    if st.way != crate::roads::NONE
                        || self.state.streets[usize::from(trip.city)].plots[st.plot as usize].access
                            == crate::town::Access::None =>
                {
                    let (sn, cs) = crate::trig::dir(st.heading_deg);
                    let mut h = (sn * crate::roads::S / 1024, cs * crate::roads::S / 1024);
                    // a car stands either way round: it drives in nose first
                    if let Some((l, _)) = lane {
                        let u = if out { unit(st.at, l) } else { unit(l, st.at) };
                        if h.0 * u.0 + h.1 * u.1 < 0 {
                            h = (-h.0, -h.1);
                        }
                    }
                    match lane {
                        Some((l, ul)) if out => smooth(st.at, h, l, ul, DRIVE_STEPS),
                        Some((l, ul)) => {
                            let mut v = smooth(l, ul, st.at, h, DRIVE_STEPS);
                            v.reverse();
                            v
                        }
                        None => vec![st.at],
                    }
                }
                found => {
                    // without a stand the car stands at the plot front
                    let front = net.access.get(plot as usize).copied().flatten().map(|a| a.front);
                    let park = found
                        .map(|st| st.at)
                        .or(front)
                        .unwrap_or_else(|| self.house_point(trip.city, plot));
                    let mut v = vec![park];
                    // a stand at the plot front or nearer to the lane: the
                    // car drives to it in one curve, not past it to the
                    // front and back
                    let before_front = |a: &crate::roads::Access, l: P| {
                        let u = unit(park, a.front);
                        let to_lane = unit(a.front, l);
                        dist(park, a.front) < 30 || u.0 * to_lane.0 + u.1 * to_lane.1 < 0
                    };
                    if let (Some(a), Some((l, ul))) = (net.access.get(plot as usize).copied().flatten(), lane)
                        && before_front(&a, l)
                    {
                        if out {
                            v.extend(smooth(park, unit(park, l), l, ul, DRIVE_STEPS));
                        } else {
                            let mut c = smooth(l, ul, park, unit(l, park), DRIVE_STEPS);
                            c.reverse();
                            v = c;
                        }
                    } else if let Some(a) = net.access.get(plot as usize).copied().flatten() {
                        match lane {
                            Some((l, ul)) if out => {
                                v.extend(smooth(a.front, toward(park, a.front, l), l, ul, DRIVE_STEPS))
                            }
                            Some((l, ul)) => {
                                let back = toward(park, a.front, l);
                                let mut c = smooth(l, ul, a.front, (-back.0, -back.1), DRIVE_STEPS);
                                c.reverse();
                                v.extend(c);
                            }
                            None => v.push(a.front),
                        }
                    } else {
                        v.extend(lane.map(|(l, _)| l));
                    }
                    v
                }
            };
            v.dedup();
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
            "drive_out": drive(pa, trip.from_stand, lane_start, true),
            "drive_in": drive(pb, trip.to_stand, lane_end, false),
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

    pub(crate) fn q_city_buses(&self, city: u16) -> Value {
        let net = &self.roads[usize::from(city)];
        let now = self.now_ms();
        let stand = |i: u32| &net.stands.list[i as usize];
        let lines: Vec<Value> = self
            .bus_lines(city)
            .iter()
            .enumerate()
            .map(|(i, l)| {
                json!({
                    "line": i,
                    "stops": l.stops.iter().map(|&s| json!({"stand": s, "x_dm": stand(s).at.0, "y_dm": stand(s).at.1})).collect::<Vec<_>>(),
                    "len_dm": l.routes.iter().map(|r| r.len_dm).sum::<i64>(),
                })
            })
            .collect();
        let buses: Vec<Value> = self
            .state
            .buses
            .runs
            .iter()
            .filter(|(_, r)| r.city == city)
            .filter_map(|(&id, r)| {
                let first = r.legs.first()?;
                if now < first.depart_ms {
                    return None;
                }
                let (at, heading, state) = match r.legs.iter().find(|l| l.depart_ms <= now && now < l.arrive_ms) {
                    Some(leg) => {
                        let at = traffic::locate(net, leg, now)?;
                        (at.at, crate::trig::angle_of(at.heading.0, at.heading.1), "driving")
                    }
                    None => {
                        // standing at the stop of the last leg arrived
                        let leg = r.legs.iter().rev().find(|l| l.arrive_ms <= now)?;
                        let s = stand(leg.to_stand);
                        (s.at, s.heading_deg, "at_stop")
                    }
                };
                Some(json!({
                    "bus": id,
                    "line": r.line,
                    "x_dm": at.0,
                    "y_dm": at.1,
                    "heading_deg": heading,
                    "state": state,
                }))
            })
            .collect();
        json!({"city": city, "now_ms": now, "lines": lines, "buses": buses})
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
