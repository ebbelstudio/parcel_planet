//! Parked cars of the shown city: the game says which car stands at which
//! building (`city.cars` parked_at); the view puts it on a place of that
//! building's plot (garage drive, parking bay) or at the kerb in front.
//! A car keeps its place while it stands there; when its owner drives off it
//! disappears here and drives as a traveller (`agents`), with the same model
//! and paint (`agents::car_model`). Display only.
//! At the kerb a car stands in a painted parking bay, one car per bay
//! ([`assign_bays`]); a street without a parking strip has no kerb places.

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

/// Gives each house its kerb bays: for every house (in order) the nearest
/// free bays within `reach` of its front, at most `count` of them. A bay
/// goes to one house only. `bays` and fronts in the same plane (scene x, z).
pub fn assign_bays(bays: &[[f32; 2]], houses: &[([f32; 2], usize)], reach: f32) -> Vec<Vec<usize>> {
    let cell = reach.max(1.0);
    let key = |p: [f32; 2]| ((p[0] / cell).floor() as i32, (p[1] / cell).floor() as i32);
    let mut grid: HashMap<(i32, i32), Vec<usize>> = HashMap::default();
    for (i, b) in bays.iter().enumerate() {
        grid.entry(key(*b)).or_default().push(i);
    }
    let mut taken = vec![false; bays.len()];
    houses
        .iter()
        .map(|&(front, count)| {
            let (cx, cz) = key(front);
            let mut near: Vec<(f32, usize)> = (-1..=1)
                .flat_map(|dx| (-1..=1).map(move |dz| (cx + dx, cz + dz)))
                .filter_map(|k| grid.get(&k))
                .flatten()
                .filter(|&&i| !taken[i])
                .map(|&i| ((bays[i][0] - front[0]).hypot(bays[i][1] - front[1]), i))
                .filter(|(d, _)| *d <= reach)
                .collect();
            near.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            near.truncate(count);
            near.into_iter()
                .map(|(_, i)| {
                    taken[i] = true;
                    i
                })
                .collect()
        })
        .collect()
}

/// Pairs of points closer than `length` to each other (cars that would
/// overlap there).
pub fn crowded_pairs(points: &[[f32; 2]], length: f32) -> usize {
    let cell = length.max(0.1);
    let key = |p: [f32; 2]| ((p[0] / cell).floor() as i32, (p[1] / cell).floor() as i32);
    let mut grid: HashMap<(i32, i32), Vec<usize>> = HashMap::default();
    for (i, p) in points.iter().enumerate() {
        grid.entry(key(*p)).or_default().push(i);
    }
    let mut n = 0;
    for (i, p) in points.iter().enumerate() {
        let (cx, cz) = key(*p);
        for dx in -1..=1 {
            for dz in -1..=1 {
                for &j in grid.get(&(cx + dx, cz + dz)).into_iter().flatten() {
                    if j > i && (points[j][0] - p[0]).hypot(points[j][1] - p[1]) < length {
                        n += 1;
                    }
                }
            }
        }
    }
    n
}

/// One car standing at a building.
struct Standing {
    entity: Entity,
    building: u64,
    place: usize,
}

#[derive(Resource)]
pub struct ParkedCars {
    places: Places,
    /// Taken places per building.
    taken: HashMap<u64, Vec<bool>>,
    by_car: HashMap<u64, Standing>,
    /// Cars whose building has no free place (or no plot) at the last reading.
    pub unplaced: usize,
    /// Car of each owner (a car keeps its owner), from every reading.
    pub car_of: HashMap<u64, u64>,
    since: f32,
}

impl ParkedCars {
    pub fn new(places: Places) -> Self {
        Self { places, taken: HashMap::default(), by_car: HashMap::default(), unplaced: 0, car_of: HashMap::default(), since: f32::MAX }
    }

    pub fn parked(&self) -> usize {
        self.by_car.len()
    }

    /// Frees the place of `car` and gives back its entity.
    fn leave(&mut self, car: u64) -> Option<Entity> {
        let s = self.by_car.remove(&car)?;
        if let Some(t) = self.taken.get_mut(&s.building).and_then(|t| t.get_mut(s.place)) {
            *t = false;
        }
        Some(s.entity)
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

/// A parked car on its place.
#[derive(Component)]
pub struct ParkedCar;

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
    if parked.since < READ_S {
        return;
    }
    parked.since = 0.0;
    let Ok(answer) = link.query("city.cars", &json!({"city": link.city})) else {
        return;
    };
    for c in answer["cars"].as_array().into_iter().flatten() {
        if let (Some(car), Some(owner)) = (c["car"].as_u64(), c["owner"].as_u64()) {
            parked.car_of.insert(owner, car);
        }
    }
    let now: HashMap<u64, (u64, u8, u64)> = standing(&answer).into_iter().map(|(car, owner, class, at)| (car, (owner, class, at))).collect();
    // gone or moved
    let stale: Vec<u64> = parked
        .by_car
        .iter()
        .filter(|(car, s)| now.get(*car).is_none_or(|n| n.2 != s.building))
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
        let Some((place, at)) = parked.take(building) else {
            unplaced += 1;
            continue;
        };
        let paint = style.car_colors.get(owner as usize % style.car_colors.len().max(1));
        let mut e = commands.spawn((at, Visibility::default(), WantsModel { id: car_model(owner, class) }, ParkedCar));
        if let Some(paint) = paint {
            e.insert(Tint { material: PAINT, color: palette.get(paint) });
        }
        let entity = e.id();
        parked.by_car.insert(car, Standing { entity, building, place });
    }
    parked.unplaced = unplaced;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cars_take_free_places_and_give_them_back() {
        let mut places = Places::default();
        places.by_building.insert(7, vec![Transform::from_xyz(1.0, 0.0, 0.0), Transform::from_xyz(2.0, 0.0, 0.0)]);
        let mut p = ParkedCars::new(places);
        assert_eq!(p.take(7).map(|t| t.0), Some(0));
        assert_eq!(p.take(7).map(|t| t.0), Some(1));
        assert!(p.take(7).is_none(), "two places only");
        assert!(p.take(8).is_none(), "no plot, no place");
        p.by_car.insert(3, Standing { entity: Entity::PLACEHOLDER, building: 7, place: 0 });
        assert!(p.leave(3).is_some());
        assert_eq!(p.take(7).map(|t| t.0), Some(0), "the freed place is taken again");
    }

    #[test]
    fn every_kerb_car_gets_a_bay_of_its_own_near_its_house() {
        let bays: Vec<[f32; 2]> = (0..10).map(|i| [i as f32 * 6.0, 0.0]).collect();
        // two houses want three bays each near x = 12 and x = 15; one far away
        let got = assign_bays(&bays, &[([12.0, 5.0], 3), ([15.0, 5.0], 3), ([500.0, 0.0], 2)], 20.0);
        assert_eq!(got[0], vec![2, 1, 3], "the nearest bays, nearest first");
        assert_eq!(got[1], vec![4, 0, 5], "the next free ones, no bay twice");
        assert!(got[2].is_empty(), "no bay within reach");
        let mut all: Vec<usize> = got.concat();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), 6);
        // bays 6 m apart hold 4.5 m cars without overlap; two at 3 m do not
        assert_eq!(crowded_pairs(&bays, 4.5), 0);
        assert_eq!(crowded_pairs(&[[0.0, 0.0], [3.0, 0.0], [20.0, 0.0]], 4.5), 1);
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
