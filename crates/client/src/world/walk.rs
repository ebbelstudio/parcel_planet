//! A citizen's way on foot (`citizen.walk`): out of the door, along the
//! sidewalks, waiting at signals, over the crossings, into and out of the
//! car, and in at the door at the end. The simulation plans every leg with
//! its time window; the view only places the figure where the plan says.

use super::trip::point_along;
use serde_json::Value;

/// One leg of the way, in face metres.
#[derive(Clone, Debug, PartialEq)]
pub struct Leg {
    /// `exit`, `path`, `walk`, `wait`, `cross`, `board`, `drive`, `alight`,
    /// `stop` (waiting for the bus), `ride` or `enter`, as the game names it.
    pub kind: String,
    pub in_ms: f64,
    pub out_ms: f64,
    pub points: Vec<(f64, f64)>,
    pub length: f64,
    /// The car of `board`, `drive` and `alight`.
    pub car: Option<u64>,
    /// The building and its door of `exit` and `enter`.
    pub building: Option<u64>,
    pub door: Option<u32>,
}

/// The whole way.
#[derive(Clone, Debug, PartialEq)]
pub struct Walk {
    pub legs: Vec<Leg>,
    pub bag: bool,
}

/// Where the figure is at one moment of its way.
#[derive(Clone, Debug, PartialEq)]
pub struct Pose {
    pub at: (f64, f64),
    /// Unit heading in face coordinates.
    pub heading: (f64, f64),
    /// Index of the current leg.
    pub leg: usize,
    pub ms_in_leg: f64,
    pub leg_ms: f64,
    /// Metres covered on the current leg.
    pub walked_m: f64,
    /// False while the citizen sits in the car.
    pub visible: bool,
}

impl Walk {
    /// Reads a `citizen.walk` answer; `None` when the citizen is not on the way.
    pub fn read(v: &Value) -> Option<Walk> {
        if v["on_the_way"] != true {
            return None;
        }
        let w = &v["walk"];
        let legs: Vec<Leg> = w["legs"]
            .as_array()?
            .iter()
            .filter_map(|l| {
                let points: Vec<(f64, f64)> = l["points"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|q| Some((q[0].as_f64()? / 10.0, q[1].as_f64()? / 10.0)))
                    .collect();
                let length = points.windows(2).map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1)).sum();
                Some(Leg {
                    kind: l["kind"].as_str()?.to_owned(),
                    in_ms: l["in_ms"].as_f64()?,
                    out_ms: l["out_ms"].as_f64()?,
                    points,
                    length,
                    car: l["car"].as_u64(),
                    building: l["building"].as_u64(),
                    door: l["door"].as_u64().and_then(|d| u32::try_from(d).ok()),
                })
            })
            .collect();
        if legs.is_empty() {
            return None;
        }
        Some(Walk { legs, bag: w["bag"] == true })
    }

    /// Nearest leg before (`back`) or after `i` that has points:
    /// its end or start, and the heading there.
    fn neighbour(&self, i: usize, back: bool) -> Option<((f64, f64), (f64, f64))> {
        let mut k = i;
        loop {
            k = if back { k.checked_sub(1)? } else { k + 1 };
            let l = self.legs.get(k)?;
            if l.points.is_empty() {
                continue;
            }
            return Some(if back { point_along(&l.points, l.length) } else { point_along(&l.points, 0.0) });
        }
    }

    /// The figure at `ms`. Before the way it stands at the start, after it
    /// at the end.
    pub fn at(&self, ms: f64) -> Pose {
        let i = self.legs.iter().position(|l| ms < l.out_ms).unwrap_or(self.legs.len() - 1);
        let l = &self.legs[i];
        let leg_ms = (l.out_ms - l.in_ms).max(1.0);
        let ms_in_leg = (ms - l.in_ms).clamp(0.0, leg_ms);
        let f = ms_in_leg / leg_ms;
        let moves = matches!(l.kind.as_str(), "path" | "walk" | "cross");
        let (at, heading, walked_m) = if l.points.len() >= 2 && moves {
            let d = l.length * f;
            let (p, h) = point_along(&l.points, d);
            (p, h, d)
        } else if let Some(&p) = l.points.first() {
            // standing (waiting at a signal): facing the crossing ahead
            let h = self.neighbour(i, false).map_or((0.0, 1.0), |n| n.1);
            (p, h, 0.0)
        } else if matches!(l.kind.as_str(), "exit" | "alight") {
            // at the start of what comes next, facing along it
            let (p, h) = self.neighbour(i, false).or_else(|| self.neighbour(i, true)).unwrap_or(((0.0, 0.0), (0.0, 1.0)));
            (p, h, 0.0)
        } else {
            // enter, board, drive: where the way so far ended
            let (p, h) = self.neighbour(i, true).or_else(|| self.neighbour(i, false)).unwrap_or(((0.0, 0.0), (0.0, 1.0)));
            (p, h, 0.0)
        };
        // in the car or the bus
        let visible = !matches!(l.kind.as_str(), "drive" | "ride");
        Pose { at, heading, leg: i, ms_in_leg, leg_ms, walked_m, visible }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn answer() -> Value {
        json!({"on_the_way": true, "walk": {"bag": true, "legs": [
            {"kind": "exit", "in_ms": 0, "out_ms": 1000, "building": 1, "door": 0},
            {"kind": "path", "in_ms": 1000, "out_ms": 2000, "points": [[0, 0], [0, 100]]},
            {"kind": "wait", "in_ms": 2000, "out_ms": 3000, "points": [[0, 100]], "junction": 4, "signal": true},
            {"kind": "cross", "in_ms": 3000, "out_ms": 4000, "points": [[0, 100], [200, 100]], "zebra": true},
            {"kind": "board", "in_ms": 4000, "out_ms": 5000, "car": 9},
            {"kind": "drive", "in_ms": 5000, "out_ms": 6000, "car": 9},
            {"kind": "alight", "in_ms": 6000, "out_ms": 7000, "car": 9},
            {"kind": "path", "in_ms": 7000, "out_ms": 8000, "points": [[500, 0], [500, -100]]},
            {"kind": "enter", "in_ms": 8000, "out_ms": 9000, "building": 2, "door": 0},
        ]}})
    }

    #[test]
    fn figures_follow_their_legs_and_wait_facing_the_crossing() {
        let w = Walk::read(&answer()).unwrap();
        assert_eq!(w.legs.len(), 9);
        assert!(w.bag);
        assert_eq!(w.legs[5].car, Some(9));
        assert_eq!((w.legs[0].building, w.legs[0].door, w.legs[8].building), (Some(1), Some(0), Some(2)));
        // out of the door: at the start of the path, facing along it
        let p = w.at(500.0);
        assert_eq!((p.at, p.heading, p.leg), ((0.0, 0.0), (0.0, 1.0), 0));
        // halfway along the 10 m path
        let p = w.at(1500.0);
        assert_eq!((p.at, p.walked_m), ((0.0, 5.0), 5.0));
        // waiting at the kerb, facing over the street (east)
        let p = w.at(2500.0);
        assert_eq!((p.at, p.heading, p.walked_m), ((0.0, 10.0), (1.0, 0.0), 0.0));
        assert!((p.ms_in_leg - 500.0).abs() < 1e-9 && (p.leg_ms - 1000.0).abs() < 1e-9);
        // on the crossing
        assert_eq!(w.at(3500.0).at, (10.0, 10.0));
        // boarding where the crossing ended, gone while driving
        assert_eq!(w.at(4500.0).at, (20.0, 10.0));
        assert!(!w.at(5500.0).visible && w.at(4500.0).visible);
        // out of the car at the start of the last path
        assert_eq!(w.at(6500.0).at, (50.0, 0.0));
        // in at the door where the way ends, and after it
        assert_eq!(w.at(8500.0).at, (50.0, -10.0));
        assert_eq!(w.at(1e9).at, (50.0, -10.0));
        assert_eq!(w.at(-5.0).at, (0.0, 0.0));
    }

    #[test]
    fn citizens_at_home_have_no_walk() {
        assert!(Walk::read(&json!({"on_the_way": false, "citizen": 3})).is_none());
    }
}
