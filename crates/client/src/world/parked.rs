//! Parked cars of the shown city: the game says which car stands at which
//! building (`city.cars` parked_at) and on which parking stand
//! (`city.parking`: bays in the parking strip, car parks, garages). A car in
//! a street bay is drawn there, a car in a garage is not drawn, and any other
//! car takes a place of its building's plot (garage drive, car park, yard).
//! A car keeps its place while it stands there; when its owner drives off it
//! disappears here and drives as a traveller (`agents`), with the same model
//! and paint (`agents::car_model`). Display only.

use super::agents::{car_model, PAINT};
use super::models::{Tint, WantsModel};
use super::style::{Palette, WorldStyle};
use super::GameLink;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use serde_json::{json, Value};

/// Parking places per building, in the scene.
#[derive(Default)]
pub struct Places {
    pub by_building: HashMap<u64, Vec<Transform>>,
}

/// A parking stand of the game: id, kind, middle of the car (face metres)
/// and heading (compass degrees), and the car standing there.
#[derive(Clone, Debug, PartialEq)]
pub struct GameStand {
    pub id: u64,
    pub kind: String,
    pub at: (f64, f64),
    pub heading_deg: f64,
    pub car: Option<u64>,
}

/// Reads a `city.parking` answer.
pub fn stands(v: &Value) -> Vec<GameStand> {
    v["stands"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| {
            Some(GameStand {
                id: s["id"].as_u64()?,
                kind: s["kind"].as_str()?.to_string(),
                at: (s["x_dm"].as_f64()? / 10.0, s["y_dm"].as_f64()? / 10.0),
                heading_deg: s["heading_deg"].as_f64()?,
                car: s["car"].as_u64(),
            })
        })
        .collect()
}

/// Kinds of stands whose cars are not seen: inside a garage.
pub const HIDDEN_KINDS: [&str; 1] = ["garage"];

/// Kinds of stands whose cars the view puts where the game says. Cars on
/// car parks (`lot`) take the places the yards draw for now.
pub const DRAWN_KINDS: [&str; 2] = ["street_bay", "bus_bay"];

/// Bevy yaw (model +Z forward) of a compass heading (0 = north = face +y =
/// scene -z, 90 = east = scene +x).
pub fn stand_yaw(heading_deg: f64) -> f32 {
    let h = heading_deg.to_radians();
    h.sin().atan2(-h.cos()) as f32
}

/// Pairs of cars that overlap: each a middle (scene x, z) and a yaw, all of
/// the same length and width (separating axes of the two rectangles).
pub fn crowded_pairs(cars: &[([f32; 2], f32)], length: f32, width: f32) -> usize {
    let cell = length.max(0.1);
    let key = |p: [f32; 2]| ((p[0] / cell).floor() as i32, (p[1] / cell).floor() as i32);
    let mut grid: HashMap<(i32, i32), Vec<usize>> = HashMap::default();
    for (i, c) in cars.iter().enumerate() {
        grid.entry(key(c.0)).or_default().push(i);
    }
    // forward and side of a yaw (model +Z forward) in the x, z plane
    let axes = |yaw: f32| [Vec2::new(yaw.sin(), yaw.cos()), Vec2::new(yaw.cos(), -yaw.sin())];
    let half = [length / 2.0, width / 2.0];
    let overlap = |a: &([f32; 2], f32), b: &([f32; 2], f32)| {
        let (ea, eb) = (axes(a.1), axes(b.1));
        let d = Vec2::from(b.0) - Vec2::from(a.0);
        ea.iter().chain(eb.iter()).all(|n| {
            let r = |e: [Vec2; 2]| half[0] * e[0].dot(*n).abs() + half[1] * e[1].dot(*n).abs();
            d.dot(*n).abs() < r(ea) + r(eb) - 1e-3
        })
    };
    let mut n = 0;
    for (i, c) in cars.iter().enumerate() {
        let (cx, cz) = key(c.0);
        for dx in -1..=1 {
            for dz in -1..=1 {
                for &j in grid.get(&(cx + dx, cz + dz)).into_iter().flatten() {
                    if j > i && overlap(c, &cars[j]) {
                        n += 1;
                    }
                }
            }
        }
    }
    n
}

/// Where a parked car is drawn: on a stand of the game, hidden in a garage,
/// or on a place of its building's plot.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Spot {
    Stand(u64),
    Hidden(u64),
    Yard(u64, usize),
}

/// One car standing.
struct Standing {
    entity: Option<Entity>,
    spot: Spot,
}

#[derive(Resource)]
pub struct ParkedCars {
    places: Places,
    /// Drawn stands of the game by id (garages excluded).
    stands: HashMap<u64, Transform>,
    /// Taken places per building.
    taken: HashMap<u64, Vec<bool>>,
    by_car: HashMap<u64, Standing>,
    /// Cars whose building has no free place (or no plot) at the last reading.
    pub unplaced: usize,
    /// Cars on a drawn stand and cars in a garage at the last reading.
    pub on_stands: usize,
    pub in_garages: usize,
    /// Read `city.cars` in this frame: a car was parked or left its stand,
    /// so the parked car takes over from the driving one without a gap.
    pub read_now: bool,
    /// Car of each owner (a car keeps its owner), from every reading.
    pub car_of: HashMap<u64, u64>,
    since: f32,
}

impl ParkedCars {
    pub fn new(places: Places, stands: HashMap<u64, Transform>) -> Self {
        Self { places, stands, taken: HashMap::default(), by_car: HashMap::default(), unplaced: 0, on_stands: 0, in_garages: 0, car_of: HashMap::default(), since: f32::MAX, read_now: false }
    }

    pub fn parked(&self) -> usize {
        self.by_car.len()
    }

    /// The drawn car of `owner` while it stands (none in a garage).
    pub fn entity_of_owner(&self, owner: u64) -> Option<Entity> {
        self.by_car.get(self.car_of.get(&owner)?)?.entity
    }

    /// Frees the place of `car` and gives back its entity.
    fn leave(&mut self, car: u64) -> Option<Entity> {
        let s = self.by_car.remove(&car)?;
        if let Spot::Yard(building, place) = s.spot
            && let Some(t) = self.taken.get_mut(&building).and_then(|t| t.get_mut(place))
        {
            *t = false;
        }
        s.entity
    }

    /// The first free place at `building`, taken.
    fn take(&mut self, building: u64) -> Option<(usize, Transform)> {
        let places = self.places.by_building.get(&building)?;
        let taken = self.taken.entry(building).or_insert_with(|| vec![false; places.len()]);
        let i = taken.iter().position(|t| !t)?;
        taken[i] = true;
        Some((i, places[i]))
    }
}

/// A parked car on its place, with its owner (picking selects them).
#[derive(Component, Clone, Copy, Debug)]
pub struct ParkedCar {
    pub owner: u64,
}

/// Seconds between two readings of `city.cars`.
const READ_S: f32 = 1.0;

/// Which car stands where, from one `city.cars` answer: car, owner, class
/// (0 poor, 1 middle, 2 wealthy) and building, for the parked ones.
pub fn standing(v: &Value) -> Vec<(u64, u64, u8, u64)> {
    v["cars"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| {
            let class = match c["class"].as_str()? {
                "wealthy" => 2,
                "middle" => 1,
                _ => 0,
            };
            Some((c["car"].as_u64()?, c["owner"].as_u64()?, class, c["parked_at"].as_u64()?))
        })
        .collect()
}

/// Follows `city.cars`: cars that drove off leave their place, cars that
/// arrived take a free place at their building.
pub fn follow(
    mut commands: Commands,
    time: Res<Time>,
    link: Option<Res<GameLink>>,
    parked: Option<ResMut<ParkedCars>>,
    style: Res<WorldStyle>,
    palette: Res<Palette>,
) {
    let (Some(link), Some(mut parked)) = (link, parked) else {
        return;
    };
    parked.since += time.delta_secs();
    if parked.since < READ_S && !parked.read_now {
        return;
    }
    parked.since = 0.0;
    parked.read_now = false;
    let Ok(answer) = link.query("city.cars", &json!({"city": link.city})) else {
        return;
    };
    for c in answer["cars"].as_array().into_iter().flatten() {
        if let (Some(car), Some(owner)) = (c["car"].as_u64(), c["owner"].as_u64()) {
            parked.car_of.insert(owner, car);
        }
    }
    let on_stand: HashMap<u64, (u64, bool)> = link
        .query("city.parking", &json!({"city": link.city}))
        .map(|v| stands(&v))
        .unwrap_or_default()
        .into_iter()
        .filter_map(|s| Some((s.car?, (s.id, HIDDEN_KINDS.contains(&s.kind.as_str())))))
        .collect();
    let now: HashMap<u64, (u64, u8, u64)> = standing(&answer).into_iter().map(|(car, owner, class, at)| (car, (owner, class, at))).collect();
    // the stand of a car, if the view draws it or hides it
    let stand_spot = |parked: &ParkedCars, car: u64| {
        on_stand.get(&car).and_then(|&(id, hidden)| {
            if hidden {
                Some(Spot::Hidden(id))
            } else {
                parked.stands.contains_key(&id).then_some(Spot::Stand(id))
            }
        })
    };
    // gone, moved to another building, or onto or off a stand
    let stale: Vec<u64> = parked
        .by_car
        .iter()
        .filter(|(car, s)| match (now.get(*car), s.spot) {
            (None, _) => true,
            (Some(n), Spot::Yard(building, _)) => n.2 != building || stand_spot(&parked, **car).is_some(),
            (Some(_), spot) => stand_spot(&parked, **car) != Some(spot),
        })
        .map(|(car, _)| *car)
        .collect();
    for car in stale {
        if let Some(e) = parked.leave(car) {
            commands.entity(e).despawn();
        }
    }
    let mut unplaced = 0;
    let mut arriving: Vec<_> = now.iter().filter(|(car, _)| !parked.by_car.contains_key(*car)).collect();
    arriving.sort_by_key(|(car, _)| **car);
    for (&car, &(owner, class, building)) in arriving {
        let (spot, at) = match stand_spot(&parked, car) {
            Some(Spot::Hidden(id)) => {
                parked.by_car.insert(car, Standing { entity: None, spot: Spot::Hidden(id) });
                continue;
            }
            Some(Spot::Stand(id)) => (Spot::Stand(id), parked.stands[&id]),
            _ => match parked.take(building) {
                Some((place, at)) => (Spot::Yard(building, place), at),
                None => {
                    unplaced += 1;
                    continue;
                }
            },
        };
        let paint = style.car_colors.get(owner as usize % style.car_colors.len().max(1));
        let mut e = commands.spawn((at, Visibility::default(), WantsModel { id: car_model(owner, class) }, ParkedCar { owner }));
        if let Some(paint) = paint {
            e.insert(Tint { material: PAINT, color: palette.get(paint) });
        }
        let entity = Some(e.id());
        parked.by_car.insert(car, Standing { entity, spot });
    }
    parked.unplaced = unplaced;
    parked.on_stands = parked.by_car.values().filter(|s| matches!(s.spot, Spot::Stand(_))).count();
    parked.in_garages = parked.by_car.values().filter(|s| matches!(s.spot, Spot::Hidden(_))).count();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cars_take_free_places_and_give_them_back() {
        let mut places = Places::default();
        places.by_building.insert(7, vec![Transform::from_xyz(1.0, 0.0, 0.0), Transform::from_xyz(2.0, 0.0, 0.0)]);
        let mut p = ParkedCars::new(places, HashMap::default());
        assert_eq!(p.take(7).map(|t| t.0), Some(0));
        assert_eq!(p.take(7).map(|t| t.0), Some(1));
        assert!(p.take(7).is_none(), "two places only");
        assert!(p.take(8).is_none(), "no plot, no place");
        p.by_car.insert(3, Standing { entity: Some(Entity::PLACEHOLDER), spot: Spot::Yard(7, 0) });
        assert!(p.leave(3).is_some());
        assert_eq!(p.take(7).map(|t| t.0), Some(0), "the freed place is taken again");
    }

    #[test]
    fn parked_cars_stand_on_the_stands_of_the_game_facing_their_heading() {
        let v = json!({"stands": [
            {"id": 4, "kind": "street_bay", "x_dm": 120, "y_dm": -35, "heading_deg": 90, "car": 7},
            {"id": 5, "kind": "garage", "x_dm": 0, "y_dm": 0, "heading_deg": 0, "car": null},
        ]});
        let s = stands(&v);
        assert_eq!(s[0], GameStand { id: 4, kind: "street_bay".into(), at: (12.0, -3.5), heading_deg: 90.0, car: Some(7) });
        assert_eq!(s[1].car, None);
        // a car heading east (+x) faces scene +x, north faces scene -z
        let fwd = |h: f64| Quat::from_rotation_y(stand_yaw(h)) * Vec3::Z;
        assert!(fwd(90.0).distance(Vec3::X) < 1e-5);
        assert!(fwd(0.0).distance(-Vec3::Z) < 1e-5);
        assert!(fwd(180.0).distance(Vec3::Z) < 1e-5);
        // in a row 6 m apart 4.5 m cars do not overlap, at 3 m they do;
        // side by side 2.5 m apart they do not
        let east = stand_yaw(90.0);
        let row: Vec<([f32; 2], f32)> = (0..10).map(|i| ([i as f32 * 6.0, 0.0], east)).collect();
        assert_eq!(crowded_pairs(&row, 4.5, 1.8), 0);
        assert_eq!(crowded_pairs(&[([0.0, 0.0], east), ([3.0, 0.0], east), ([20.0, 0.0], east)], 4.5, 1.8), 1);
        let side: Vec<([f32; 2], f32)> = (0..5).map(|i| ([0.0, i as f32 * 2.5], east)).collect();
        assert_eq!(crowded_pairs(&side, 4.5, 1.8), 0);
        // one turned across the other's nose
        assert_eq!(crowded_pairs(&[([0.0, 0.0], east), ([3.0, 0.0], stand_yaw(0.0))], 4.5, 1.8), 1);
    }

    #[test]
    fn only_parked_cars_stand() {
        let v = json!({"cars": [
            {"car": 1, "owner": 10, "class": "middle", "parked_at": 5},
            {"car": 2, "owner": 11, "class": "poor", "driving": {"from": 5, "to": 6, "depart_tick": 1, "arrival_tick": 9}},
        ]});
        assert_eq!(standing(&v), vec![(1, 10, 1, 5)]);
    }
}
