//! Citizens in compact column storage (one vector per field) and their
//! daily plan, driven by the event queue.
//!
//! Every citizen always has exactly one pending event (`next_tick`,
//! `next_kind`). The queue only indexes these values and is rebuilt from them
//! after loading a save game.

use protocol::ids::{BuildingId, CityId};
use protocol::{CitizenActivity, TravelMode};
use serde::{Deserialize, Serialize};

pub const NO_BUILDING: u32 = u32::MAX;

/// Where a citizen is or what they are doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum State {
    AtHome = 0,
    AtWork = 1,
    AtShop = 2,
    Travelling = 3,
}

impl State {
    pub fn from_u8(v: u8) -> State {
        match v {
            0 => State::AtHome,
            1 => State::AtWork,
            2 => State::AtShop,
            _ => State::Travelling,
        }
    }
}

/// Kind of the pending event of a citizen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum NextKind {
    /// Start of a day: plan it.
    PlanDay = 0,
    /// Leave home for the day's first destination.
    LeaveHome = 1,
    /// Arrive at the travel destination.
    Arrive = 2,
    /// Leave work or shop.
    Leave = 3,
}

impl NextKind {
    pub fn from_u8(v: u8) -> NextKind {
        match v {
            0 => NextKind::PlanDay,
            1 => NextKind::LeaveHome,
            2 => NextKind::Arrive,
            _ => NextKind::Leave,
        }
    }
}

pub fn purpose_to_u8(p: CitizenActivity) -> u8 {
    match p {
        CitizenActivity::Home => 0,
        CitizenActivity::Work => 1,
        CitizenActivity::Shopping => 2,
    }
}

pub fn purpose_from_u8(v: u8) -> CitizenActivity {
    match v {
        0 => CitizenActivity::Home,
        1 => CitizenActivity::Work,
        _ => CitizenActivity::Shopping,
    }
}

/// Sex of a citizen, fixed by the id: even ids are women, odd ids men
/// (the client picks the figure model by the same rule).
pub fn is_female(citizen: u32) -> bool {
    citizen.is_multiple_of(2)
}

/// Stream of the name rolls (`det::roll`), apart from every other stream.
const NAME_STREAM: u64 = 0x4E41_4D45;

/// Given and family name of a citizen. Rolled from the seed and the id
/// whenever asked, so names cost no memory and no save game space.
pub fn name_of(seed: u64, wg: &content::WorldGen, citizen: u32) -> (String, String) {
    let id = u64::from(citizen);
    let given = if is_female(citizen) { &wg.given_names.female } else { &wg.given_names.male };
    let first = given[crate::rng::roll_below(seed, NAME_STREAM, id, 0, given.len() as u64) as usize].clone();
    let span = u64::from(wg.name_syllables_max - wg.name_syllables_min) + 1;
    let n = u64::from(wg.name_syllables_min) + crate::rng::roll_below(seed, NAME_STREAM, id, 1, span);
    let mut family = String::new();
    for k in 0..n {
        let s = crate::rng::roll_below(seed, NAME_STREAM, id, 2 + k, wg.syllables.len() as u64);
        family.push_str(&wg.syllables[s as usize]);
    }
    let mut chars = family.chars();
    let family = match chars.next() {
        Some(c) => c.to_uppercase().chain(chars).collect(),
        None => family,
    };
    (first, family)
}

/// Column storage of all citizens. Index = `CitizenId`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Citizens {
    pub home: Vec<u32>,
    pub work: Vec<u32>,
    pub city: Vec<u16>,
    /// 0 = poor, 1 = middle, 2 = wealthy.
    pub class: Vec<u8>,
    pub wealth_cents: Vec<i64>,
    pub state: Vec<u8>,
    /// Current building, or the destination while travelling.
    pub location: Vec<u32>,
    /// Purpose of the current stay or trip.
    pub purpose: Vec<u8>,
    pub next_tick: Vec<u64>,
    pub next_kind: Vec<u8>,
    /// Own car (index into `Cars`), `NO_CAR` without.
    pub car: Vec<u32>,
}

impl Citizens {
    pub fn with_capacity(n: usize) -> Self {
        Self {
            home: Vec::with_capacity(n),
            work: Vec::with_capacity(n),
            city: Vec::with_capacity(n),
            class: Vec::with_capacity(n),
            wealth_cents: Vec::with_capacity(n),
            state: Vec::with_capacity(n),
            location: Vec::with_capacity(n),
            purpose: Vec::with_capacity(n),
            next_tick: Vec::with_capacity(n),
            next_kind: Vec::with_capacity(n),
            car: Vec::with_capacity(n),
        }
    }

    pub fn len(&self) -> usize {
        self.home.len()
    }

    pub fn is_empty(&self) -> bool {
        self.home.is_empty()
    }

    pub fn push(&mut self, home: u32, work: Option<u32>, class: u8, wealth: i64, city: CityId) {
        self.home.push(home);
        self.work.push(work.unwrap_or(NO_BUILDING));
        self.city.push(city.0);
        self.class.push(class);
        self.wealth_cents.push(wealth);
        self.state.push(State::AtHome as u8);
        self.location.push(home);
        self.purpose.push(purpose_to_u8(CitizenActivity::Home));
        self.next_tick.push(0);
        self.next_kind.push(NextKind::PlanDay as u8);
        self.car.push(crate::cars::NO_CAR);
    }

    pub fn set_work(&mut self, citizen: u32, work: Option<u32>) {
        self.work[citizen as usize] = work.unwrap_or(NO_BUILDING);
    }

    pub fn work_of(&self, citizen: u32) -> Option<u32> {
        let w = self.work[citizen as usize];
        (w != NO_BUILDING).then_some(w)
    }

    /// Car owners always drive their car; everybody else goes by the mode
    /// of their wealth class (walk or bus).
    pub fn travel_mode(&self, citizen: u32, modes: &[u8; 3]) -> TravelMode {
        if self.car_of(citizen).is_some() {
            return TravelMode::Car;
        }
        TravelMode::from_index(modes[self.class[citizen as usize] as usize])
    }

    pub fn car_of(&self, citizen: u32) -> Option<u32> {
        let car = self.car[citizen as usize];
        (car != crate::cars::NO_CAR).then_some(car)
    }

    pub fn home_id(&self, citizen: u32) -> BuildingId {
        BuildingId(self.home[citizen as usize])
    }

    /// Bytes used by the column vectors.
    pub fn memory_bytes(&self) -> usize {
        self.home.capacity() * 4
            + self.work.capacity() * 4
            + self.city.capacity() * 2
            + self.class.capacity()
            + self.wealth_cents.capacity() * 8
            + self.state.capacity()
            + self.location.capacity() * 4
            + self.purpose.capacity()
            + self.next_tick.capacity() * 8
            + self.next_kind.capacity()
            + self.car.capacity() * 4
    }
}
