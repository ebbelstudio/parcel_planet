//! Private cars (Keith, 08.12.2026): every car belongs to one citizen and
//! goes where its owner goes. A car in a back yard stands there because its
//! owner lives there; when the owner drives to work, the car is parked at
//! work, and it comes home with them. There are no cars without an owner.
//!
//! Who owns a car is rolled once when the game begins, from the seed and
//! the citizen's wealth class (`car_owner_permille`). Owners always drive;
//! everybody else walks or takes the bus (`travel_mode`).

use crate::citizens::{Citizens, NO_BUILDING};
use crate::rng::roll_below;
use crate::traffic::Trip;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// No car.
pub const NO_CAR: u32 = u32::MAX;

/// No parking stand.
pub const NO_STAND: u32 = u32::MAX;

/// Roll topic for car ownership.
const ROLL_CAR_OWNER: u64 = 5;

/// Column storage of all private cars. Index = car id.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cars {
    /// Citizen who owns and drives the car.
    pub owner: Vec<u32>,
    /// Building the car is parked at, `NO_BUILDING` while it is driven.
    pub parked_at: Vec<u32>,
    /// While driven: where the trip began and when.
    pub from: Vec<u32>,
    pub depart_tick: Vec<u64>,
    /// Parking stand the car stands on or drives to (`parking`, counted
    /// over all cities), `NO_STAND` without one.
    pub stand: Vec<u32>,
    /// Cars on the road with their planned trip (`traffic`); cars on a
    /// trip without a road route are not in here.
    pub trips: BTreeMap<u32, Trip>,
}

impl Cars {
    /// Give cars to citizens by the share of owners per wealth class. Each
    /// car stands at its owner's home.
    pub fn assign(citizens: &mut Citizens, seed: u64, owner_permille: &[u32; 3]) -> Cars {
        let mut cars = Cars::default();
        for c in 0..citizens.len() {
            let class = usize::from(citizens.class[c]);
            if roll_below(seed, c as u64, 0, ROLL_CAR_OWNER, 1000)
                >= u64::from(owner_permille[class])
            {
                continue;
            }
            citizens.car[c] = cars.owner.len() as u32;
            cars.owner.push(c as u32);
            cars.parked_at.push(citizens.location[c]);
            cars.from.push(NO_BUILDING);
            cars.depart_tick.push(0);
            cars.stand.push(NO_STAND);
        }
        cars
    }

    pub fn len(&self) -> usize {
        self.owner.len()
    }

    pub fn is_empty(&self) -> bool {
        self.owner.is_empty()
    }

    /// The owner drives off from `from`.
    pub fn depart(&mut self, car: u32, from: u32, tick: u64) {
        let i = car as usize;
        self.parked_at[i] = NO_BUILDING;
        self.from[i] = from;
        self.depart_tick[i] = tick;
    }

    /// The owner parks at `at`.
    pub fn park(&mut self, car: u32, at: u32) {
        let i = car as usize;
        self.parked_at[i] = at;
        self.from[i] = NO_BUILDING;
    }

    pub fn memory_bytes(&self) -> usize {
        self.owner.capacity() * 4
            + self.parked_at.capacity() * 4
            + self.from.capacity() * 4
            + self.depart_tick.capacity() * 8
            + self.stand.capacity() * 4
            + self
                .trips
                .values()
                .map(|t| 64 + t.hops.capacity() * std::mem::size_of::<crate::traffic::Hop>())
                .sum::<usize>()
    }
}
