//! A car's planned drive through the town (`car.trip`): out of its plot,
//! piece by piece along the lanes and through the junctions, into the plot
//! at the end. The simulation plans every piece with its time window; the
//! view only places the car where the plan says at the current time.

use serde_json::Value;

/// One piece of the drive, in face metres.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub points: Vec<(f64, f64)>,
    pub length: f64,
    /// Front enters and leaves, game milliseconds.
    pub in_ms: f64,
    pub out_ms: f64,
    /// Metres per millisecond; `None`: the piece is crossed evenly between
    /// `in_ms` and `out_ms` (the way out of and into the plot).
    pub speed: Option<f64>,
}

impl Piece {
    fn new(points: Vec<(f64, f64)>, in_ms: f64, out_ms: f64, speed: Option<f64>) -> Self {
        let length = points.windows(2).map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1)).sum();
        Self { points, length, in_ms, out_ms, speed }
    }

    /// Distance along the piece at `ms`: with the piece's speed until its
    /// end, where the car waits until it leaves.
    fn distance(&self, ms: f64) -> f64 {
        let t = (ms - self.in_ms).max(0.0);
        match self.speed {
            Some(v) => (v * t).min(self.length),
            None => self.length * (t / (self.out_ms - self.in_ms).max(1.0)).min(1.0),
        }
    }
}

/// The whole drive.
#[derive(Clone, Debug, PartialEq)]
pub struct Trip {
    pub pieces: Vec<Piece>,
}

/// How long (game ms) the way out of the plot and into it take when the
/// plan leaves no time for them: the car rolls out just before its first
/// piece and in just after its last.
const PLOT_MS: f64 = 20_000.0;

impl Trip {
    /// Reads a `car.trip` answer; `None` when the car does not drive on the
    /// lanes (no street at its plot, or not driving).
    pub fn read(v: &Value) -> Option<Trip> {
        if v["driving"] != true {
            return None;
        }
        let t = &v["trip"];
        let points = |p: &Value| -> Vec<(f64, f64)> {
            p.as_array().into_iter().flatten().filter_map(|q| Some((q[0].as_f64()? / 10.0, q[1].as_f64()? / 10.0))).collect()
        };
        let hops = t["hops"].as_array()?;
        let mut pieces = Vec::with_capacity(hops.len() + 2);
        for h in hops {
            let kmh = h["speed_kmh"].as_f64()?;
            pieces.push(Piece::new(points(&h["points"]), h["in_ms"].as_f64()?, h["out_ms"].as_f64()?, Some(kmh / 3600.0)));
        }
        let (first, last) = (pieces.first()?.in_ms, pieces.last()?.out_ms);
        let depart = t["depart_ms"].as_f64().unwrap_or(first).min(first);
        let arrive = t["arrive_ms"].as_f64().unwrap_or(last).max(last);
        let out = points(&t["drive_out"]);
        let into = points(&t["drive_in"]);
        if out.len() >= 2 {
            let start = if first - depart >= 1.0 { depart } else { first - PLOT_MS };
            pieces.insert(0, Piece::new(out, start, first, None));
        }
        if into.len() >= 2 {
            let end = if arrive - last >= 1.0 { arrive } else { last + PLOT_MS };
            pieces.push(Piece::new(into, last, end, None));
        }
        Some(Trip { pieces })
    }

    /// Where the car's front is at `ms` and which way it heads (unit), in
    /// face metres. Before the start it stands at the start, after the end
    /// at the end.
    #[cfg(test)]
    pub fn at(&self, ms: f64) -> ((f64, f64), (f64, f64)) {
        self.behind_front(ms, 0.0)
    }

    /// Where the middle of a vehicle `length` long is at `ms`: half its
    /// length behind the front along the way it came (the game plans the
    /// front: a car waiting at a stop line has its front there).
    pub fn centre_at(&self, ms: f64, length: f64) -> ((f64, f64), (f64, f64)) {
        self.behind_front(ms, length / 2.0)
    }

    fn behind_front(&self, ms: f64, back: f64) -> ((f64, f64), (f64, f64)) {
        let i = self.pieces.iter().position(|p| ms < p.out_ms).unwrap_or(self.pieces.len().saturating_sub(1));
        let Some(p) = self.pieces.get(i) else {
            return ((0.0, 0.0), (0.0, 1.0));
        };
        let mut d = (if ms >= p.out_ms { p.length } else { p.distance(ms) }) - back;
        // back over the pieces before; before the first, at its start
        let mut k = i;
        while d < 0.0 && k > 0 {
            k -= 1;
            d += self.pieces[k].length;
        }
        point_along(&self.pieces[k].points, d.max(0.0))
    }
}

/// Point and heading at distance `d` along a polyline.
pub fn point_along(points: &[(f64, f64)], d: f64) -> ((f64, f64), (f64, f64)) {
    let mut rest = d.max(0.0);
    let mut heading = (0.0, 1.0);
    for w in points.windows(2) {
        let (dx, dy) = (w[1].0 - w[0].0, w[1].1 - w[0].1);
        let seg = dx.hypot(dy);
        if seg <= 1e-9 {
            continue;
        }
        heading = (dx / seg, dy / seg);
        if rest <= seg {
            let t = rest / seg;
            return ((w[0].0 + dx * t, w[0].1 + dy * t), heading);
        }
        rest -= seg;
    }
    (points.last().copied().unwrap_or((0.0, 0.0)), heading)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn answer() -> Value {
        json!({"driving": true, "trip": {
            "depart_ms": 0, "arrive_ms": 100_000,
            "drive_out": [[0, -100], [0, 0]],
            "drive_in": [[1000, 0], [1000, 100]],
            "hops": [
                {"kind": "cell", "points": [[0, 0], [500, 0]], "speed_kmh": 36.0, "in_ms": 10_000, "out_ms": 30_000},
                {"kind": "junction", "points": [[500, 0], [1000, 0]], "speed_kmh": 36.0, "in_ms": 30_000, "out_ms": 40_000},
            ],
        }})
    }

    #[test]
    fn cars_follow_their_planned_pieces_and_wait_at_the_end() {
        let t = Trip::read(&answer()).unwrap();
        assert_eq!(t.pieces.len(), 4, "way out, two hops, way in");
        // 36 km/h is 10 m/s: 5 s into the first lane piece, 50 m along
        let ((x, y), h) = t.at(15_000.0);
        assert!((x - 50.0).abs() < 1e-6 && y.abs() < 1e-6 && h == (1.0, 0.0));
        // the piece is 50 m long: from 15 s on the car waits at its end
        assert_eq!(t.at(25_000.0).0, (50.0, 0.0));
        // out of the plot evenly before the first piece
        assert_eq!(t.at(5_000.0).0, (0.0, -5.0));
        // into the plot after the last
        assert_eq!(t.at(70_000.0).0, (100.0, 5.0));
        assert_eq!(t.at(1e9).0, (100.0, 10.0));
        assert_eq!(t.at(-1.0).0, (0.0, -10.0));
    }

    #[test]
    fn the_middle_of_a_car_stays_half_its_length_behind_the_planned_front() {
        let t = Trip::read(&answer()).unwrap();
        // front 50 m along the first lane piece: middle 2.25 m behind it
        assert_eq!(t.centre_at(15_000.0, 4.5).0, (47.75, 0.0));
        // front 1 m into the second piece: the middle is back on the first
        let ((x, y), h) = t.centre_at(30_000.0 + 100.0, 4.5);
        assert!((x - (50.0 + 1.0 - 2.25)).abs() < 1e-6 && y.abs() < 1e-6 && h == (1.0, 0.0), "{x} {y}");
        // front just out of the plot: the middle is still in the plot way
        assert_eq!(t.centre_at(10_000.0, 4.5).0, (0.0, -2.25));
    }

    #[test]
    fn cars_without_a_lane_have_no_trip() {
        assert!(Trip::read(&json!({"driving": false, "car": 3})).is_none());
    }
}
