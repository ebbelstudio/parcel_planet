//! The game: state, fixed time step, command execution.

use crate::cars::{Cars, NO_CAR, NO_STAND};
use crate::citizens::{self, Citizens, NextKind, State as CitizenState};
use crate::clock::Clock;
use crate::land::Land;
use crate::license::{self, LicenseChange, Licensing};
use crate::localtime::{self, LocalTime};
use crate::pedestrians::{LegKind, Planner, Walk};
use crate::queue::Queue;
use crate::rng::{Rng, roll_below};
use crate::roads::{Access, RoadNet};
use crate::score::FirmStats;
use crate::terrain::{Coast, Terrain};
use crate::town::{CityStreets, RoadClass};
use crate::traffic::{self, Occupancy, Trip};
use crate::world::{self, Building, City, Country, Port, River};
use content::ContentSet;
use protocol::ids::*;
use protocol::{
    Account, COMMAND_VERSION, Cause, Cents, CitizenActivity, Command, CommandEnvelope,
    CommandOutcome, Event, EventEnvelope, EventId, GameSettings, MoneyReason, Reject, RejectCode,
    ServiceRef, Tick, TravelMode,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// Format version of save games. Bump with a converter when `State` changes.
/// The tracks of the shipment chain raise their own part (`chain::FORMAT_VERSION`).
pub const SAVE_FORMAT_VERSION: u16 = 15 + crate::chain::FORMAT_VERSION;

// Keys for stateless citizen rolls.
const ROLL_WORK_START: u64 = 1;
const ROLL_ERRAND: u64 = 2;
const ROLL_ERRAND_TIME: u64 = 3;
const ROLL_SHOP_AFTER_WORK: u64 = 4;

#[derive(Debug, thiserror::Error)]
pub enum GameError {
    #[error("unknown setup {0}")]
    UnknownSetup(String),
    #[error("invalid settings: {0}")]
    InvalidSettings(String),
    #[error("world generation failed: {0}")]
    World(#[from] world::WorldError),
    #[error(
        "save game was made with content checksum {expected:016x}, loaded content has {found:016x}"
    )]
    ContentMismatch { expected: u64, found: u64 },
    #[error(
        "save game was made on planet {expected:016x}, the world generator now builds {found:016x}"
    )]
    PlanetMismatch { expected: u64, found: u64 },
    #[error("save game format {0} is not supported")]
    UnsupportedFormat(u16),
    #[error("cannot decode save game: {0}")]
    Decode(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Firm {
    pub id: FirmId,
    pub name: String,
    pub home_city: CityId,
    pub prices: BTreeMap<ServiceRef, PriceTierId>,
    pub vehicles: Vec<VehicleId>,
    /// Deliveries for the ranking (`score`).
    pub stats: FirmStats,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VehicleRecord {
    pub id: VehicleId,
    pub owner: FirmId,
    pub model: VehicleModelId,
    pub purchased: Tick,
}

/// All money outside citizens' pockets. Citizens keep their money in the
/// column `Citizens::wealth_cents`. `Mint` is negative by the amount created.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ledger {
    pub balances: BTreeMap<Account, Cents>,
}

impl Ledger {
    pub fn balance(&self, account: &Account) -> Cents {
        self.balances.get(account).copied().unwrap_or(Cents::ZERO)
    }

    fn add(&mut self, account: Account, amount: Cents) {
        *self.balances.entry(account).or_insert(Cents::ZERO) += amount;
    }

    fn transfer(&mut self, from: &Account, to: &Account, amount: Cents) {
        self.add(from.clone(), -amount);
        self.add(to.clone(), amount);
    }
}

/// Complete simulation state. Saved, hashed and compared in replays.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    pub content_checksum: u64,
    /// Fingerprint of the planet the seed gave when the game began.
    pub planet_checksum: u64,
    /// Attempt of the world generator that gave this planet.
    pub planet_attempt: u32,
    pub settings: GameSettings,
    pub world_wealth: u32,
    pub tick: Tick,
    pub next_event_id: u64,
    pub countries: Vec<Country>,
    pub rivers: Vec<River>,
    pub ports: Vec<Port>,
    /// Streets and plots per city (index = city id).
    pub streets: Vec<CityStreets>,
    pub cities: Vec<City>,
    pub buildings: Vec<Building>,
    pub citizens: Citizens,
    /// Private cars, each with its owner (`Citizens::car`).
    pub cars: Cars,
    /// Citizens on their way with their planned legs (`pedestrians`): on
    /// foot, or walking to and from their car.
    pub walks: BTreeMap<u32, Walk>,
    /// Buses on their lines (`buses`).
    pub buses: crate::buses::Buses,
    pub firms: Vec<Firm>,
    pub vehicles: Vec<VehicleRecord>,
    pub ledger: Ledger,
    /// Open markets and postal licences abroad.
    pub licensing: Licensing,
    /// Land bought with the lot tool (`estate`), by id.
    pub lots: Vec<crate::estate::Lot>,
    /// The shipment chain, one part per track (`chain`).
    pub chain: crate::chain::ChainState,
}

#[derive(Serialize, Deserialize)]
struct SaveFile {
    format_version: u16,
    state: State,
}

/// Values derived from content once per game, not saved.
pub(crate) struct Rules {
    pub clock: Clock,
    pub modes: [u8; 3],
    pub speed_kmh: [u64; 3],
    pub work_start_earliest: u64,
    pub work_start_spread: u64,
    pub shift_ticks: u64,
    pub shopping_permille: [u64; 3],
    pub shop_stay_ticks: u64,
    pub errand_earliest: u64,
    pub errand_spread: u64,
    /// Game milliseconds per tick.
    pub tick_ms: u64,
    /// Time a vehicle keeps an element after its front left it.
    pub headway_ms: u64,
    /// Street time: movements in the cities take this many times longer
    /// on the clock (`TrafficBalance::street_slowdown`).
    pub slow: u64,
    /// Time on the clock for getting out of and into buildings and cars on
    /// a way on foot and by car.
    pub overhead_ms: [u64; 3],
}

impl Rules {
    fn new(content: &ContentSet) -> Self {
        let clock = Clock::new(&content.balance.time);
        let b = &content.balance.citizens;
        Self {
            modes: b.travel_mode,
            speed_kmh: [
                u64::from(b.walk_speed_kmh),
                u64::from(b.bus_speed_kmh),
                u64::from(b.car_speed_kmh),
            ],
            work_start_earliest: u64::from(b.work_start_earliest_minute),
            work_start_spread: u64::from(b.work_start_spread_minutes),
            shift_ticks: clock.minutes_to_ticks(u64::from(b.shift_minutes)),
            shopping_permille: b.shopping_permille.map(u64::from),
            shop_stay_ticks: clock.minutes_to_ticks(u64::from(b.shopping_stay_minutes)),
            errand_earliest: u64::from(b.errand_earliest_minute),
            errand_spread: u64::from(b.errand_spread_minutes),
            tick_ms: clock.seconds_per_tick * 1000,
            headway_ms: crate::roads::ms(
                i64::from(content.balance.traffic.spacing_dm()),
                content.balance.traffic.junction_speed_kmh,
            ) * u64::from(content.balance.traffic.street_slowdown.max(1)),
            slow: u64::from(content.balance.traffic.street_slowdown.max(1)),
            overhead_ms: {
                let t = &content.balance.traffic;
                let slow = u64::from(t.street_slowdown.max(1));
                let doors = 2 * u64::from(t.door_ms) * slow;
                [
                    doors,
                    doors,
                    doors + u64::from(t.board_ms + t.alight_ms) * slow,
                ]
            },
            clock,
        }
    }

    /// Travel time in ticks for a distance in street time, at least 1.
    pub fn travel_ticks(&self, dist_m: u64, mode: TravelMode) -> u64 {
        let divisor = self.speed_kmh[mode.index()] * 1000 * self.clock.seconds_per_tick;
        (dist_m * 3600 * self.slow).div_ceil(divisor).max(1)
    }

    /// Expected time of a way in ticks: travel plus doors and getting in
    /// and out.
    pub fn way_ticks(&self, dist_m: u64, mode: TravelMode) -> u64 {
        self.travel_ticks(dist_m, mode) + self.overhead_ms[mode.index()].div_ceil(self.tick_ms)
    }
}

/// Which citizens emit their internal events. Runtime option, not game state.
#[derive(Default)]
struct Watch {
    all: bool,
    citizens: BTreeSet<u32>,
}

/// A running game.
pub struct Game {
    pub(crate) content: Arc<ContentSet>,
    pub(crate) rules: Rules,
    pub(crate) state: State,
    /// The planet and the ground of the cities: computed, never saved.
    pub(crate) land: Arc<Land>,
    /// Local time of the cities, from the planet: computed, never saved.
    pub(crate) local: LocalTime,
    /// Lanes and junctions per city, from the streets: computed, never saved.
    pub(crate) roads: Arc<Vec<RoadNet>>,
    /// Street names and house numbers per city: computed, never saved.
    pub(crate) addresses: Arc<Vec<crate::town::address::Addresses>>,
    /// Time windows of the cars on the road per city, from their trips.
    pub(crate) occupancy: Vec<Occupancy>,
    /// Bus lines per city, from the road net: computed, never saved.
    pub(crate) bus_lines: Vec<Vec<crate::buses::Line>>,
    route_scratch: crate::roads::Scratch,
    walk_scratch: crate::walkways::WalkScratch,
    /// Estimated way times in ticks; derived from the fixed road net,
    /// never saved.
    way_estimates: std::collections::HashMap<WayKey, u64>,
    /// First global stand number of each city, and the car on each stand
    /// (derived from `Cars::stand`).
    stand_base: Vec<u32>,
    stand_car: Vec<u32>,
    /// Free street stands per grid cell of each city's stands (derived).
    cell_free: Vec<Vec<u16>>,
    queue: Queue,
    watch: Watch,
    due: Vec<u32>,
    /// Citizen events handled since start (performance counter).
    pub(crate) handled_citizen_events: u64,
    /// Ways since start per mode: planned on streets and sidewalks, and
    /// without a plan (plain travel time; the view has no way to show).
    pub(crate) ways_planned: [u64; 3],
    pub(crate) ways_plain: [u64; 3],
}

/// Collects events with running ids for one tick.
/// Add a firm with default prices and its start capital from the mint.
#[allow(clippy::too_many_arguments)]
fn push_firm(
    firms: &mut Vec<Firm>,
    ledger: &mut Ledger,
    content: &ContentSet,
    services: &[ServiceRef],
    default_tier: &PriceTierId,
    name: String,
    home_city: CityId,
    capital: Cents,
) -> FirmId {
    let id = FirmId(firms.len() as u32);
    firms.push(Firm {
        id,
        name,
        home_city,
        prices: services
            .iter()
            .map(|s| (s.clone(), default_tier.clone()))
            .collect(),
        vehicles: Vec::new(),
        stats: FirmStats::new(content.balance.ranking.window_days),
    });
    ledger.transfer(&Account::Mint, &Account::Firm(id), capital);
    id
}

struct Emitter<'a> {
    next_id: &'a mut u64,
    tick: Tick,
    out: &'a mut Vec<EventEnvelope>,
}

impl Emitter<'_> {
    fn emit(&mut self, cause: Cause, event: Event) -> EventId {
        let id = EventId(*self.next_id);
        *self.next_id += 1;
        self.out.push(EventEnvelope {
            id,
            tick: self.tick,
            cause,
            event,
        });
        id
    }
}

impl Game {
    /// Create a new game. Returns the game and the events of world generation.
    pub fn new(
        settings: GameSettings,
        content: Arc<ContentSet>,
    ) -> Result<(Game, Vec<EventEnvelope>), GameError> {
        let setup = content
            .setups
            .get(&settings.setup)
            .ok_or_else(|| GameError::UnknownSetup(settings.setup.to_string()))?
            .clone();
        if settings.firms == 0 {
            return Err(GameError::InvalidSettings(
                "at least one firm is needed".into(),
            ));
        }
        let population = settings.citizens.unwrap_or(setup.citizens);
        let cities = settings.cities.unwrap_or(setup.cities);
        if population == 0 || cities == 0 {
            return Err(GameError::InvalidSettings(
                "citizens and cities must be at least 1".into(),
            ));
        }
        let rules = Rules::new(&content);
        let generated = world::generate(settings.seed, &content, &setup, cities, population)?;
        let content_checksum = content.checksum();

        let land = generated.land;
        let mut state = State {
            content_checksum,
            planet_checksum: land.world.checksum(),
            planet_attempt: land.world.attempt,
            settings: settings.clone(),
            world_wealth: setup.world_wealth,
            tick: Tick::ZERO,
            next_event_id: 0,
            countries: generated.countries,
            rivers: generated.rivers,
            ports: generated.ports,
            streets: generated.streets,
            cities: generated.cities,
            buildings: generated.buildings,
            citizens: generated.citizens,
            cars: Cars::default(),
            walks: BTreeMap::new(),
            buses: Default::default(),
            firms: Vec::new(),
            vehicles: Vec::new(),
            ledger: Ledger::default(),
            licensing: Licensing::default(),
            lots: Vec::new(),
            chain: Default::default(),
        };
        state.cars = Cars::assign(
            &mut state.citizens,
            settings.seed,
            &content.balance.citizens.car_owner_permille,
        );
        if setup.open_markets {
            state.licensing.open = state.countries.iter().map(|c| c.id).collect();
        }

        // Citizens' starting money comes from the mint.
        let citizen_money: i64 = state.citizens.wealth_cents.iter().sum();
        state.ledger.add(Account::Mint, Cents(-citizen_money));

        let mut events = Vec::new();
        let mut em = Emitter {
            next_id: &mut state.next_event_id,
            tick: Tick::ZERO,
            out: &mut events,
        };
        em.emit(
            Cause::WorldGen,
            Event::GameStarted {
                seed: settings.seed,
                cities: state.cities.len() as u16,
                citizens: state.citizens.len() as u32,
                firms: settings.firms,
            },
        );

        let wg = &content.worldgen[&setup.worldgen];
        let mut name_rng = Rng::stream(settings.seed, 2);
        let default_tier = content.balance.prices.default_tier.clone();
        let services: Vec<ServiceRef> = content
            .parcel_tiers
            .keys()
            .cloned()
            .map(ServiceRef::Parcel)
            .chain(content.add_ons.keys().cloned().map(ServiceRef::AddOn))
            .collect();
        for f in 0..settings.firms {
            let home_city = CityId((f % u32::from(cities)) as u16);
            let name = world::generate_name(&mut name_rng, wg);
            let capital = Cents(setup.start_capital_cents);
            let id = push_firm(
                &mut state.firms,
                &mut state.ledger,
                &content,
                &services,
                &default_tier,
                name.clone(),
                home_city,
                capital,
            );
            let founded = em.emit(
                Cause::WorldGen,
                Event::FirmFounded {
                    firm: id,
                    home_city,
                    name,
                },
            );
            em.emit(
                Cause::Event { id: founded },
                Event::MoneyTransferred {
                    from: Account::Mint,
                    to: Account::Firm(id),
                    amount: capital,
                    reason: MoneyReason::StartCapital,
                },
            );
        }

        let mut game = Game::assemble(content, rules, state, land);
        // every car stands on a parking stand at its owner's home
        for car in 0..game.state.cars.len() as u32 {
            let (owner, at) = (
                game.state.cars.owner[car as usize],
                game.state.cars.parked_at[car as usize],
            );
            if at != crate::citizens::NO_BUILDING {
                game.take_stand(car, owner, at);
            }
        }
        for c in 0..game.state.citizens.len() as u32 {
            let city = usize::from(game.state.citizens.city[c as usize]);
            let day = game.local.day(city, Tick::ZERO);
            game.schedule_day(c, day, Tick::ZERO);
        }
        let mut chain_out = Vec::new();
        crate::chain::world_generated(&mut game, &mut chain_out);
        game.emit_chain(Tick::ZERO, chain_out, &mut events);
        Ok((game, events))
    }

    fn assemble(content: Arc<ContentSet>, rules: Rules, state: State, land: Arc<Land>) -> Game {
        // Horizon of two days: every citizen event lies within that.
        let queue = Queue::new(rules.clock.ticks_per_day * 2);
        let (zero_deg, offsets) =
            localtime::city_offsets(&land, content.balance.time.time_zone_step_minutes);
        let local = LocalTime::new(&rules.clock, zero_deg, offsets);
        let roads = {
            let setup = &content.setups[&state.settings.setup];
            let sg = &content.worldgen[&setup.worldgen].streets;
            let widths = [RoadClass::Lane, RoadClass::Street, RoadClass::Main]
                .map(|c| CityStreets::width_dm(sg, c));
            Arc::new(
                state
                    .streets
                    .iter()
                    .enumerate()
                    .map(|(ci, st)| {
                        // east-west length of a grid decimetre at the city's
                        // origin (docs/konzepte/bauraster-umstellung.md)
                        let east_ppm = land.grid.row_factor_ppm(land.grid.row_of(land.origin(ci as u8)));
                        RoadNet::build(st, widths, &content.balance.traffic, east_ppm)
                    })
                    .collect::<Vec<_>>(),
            )
        };
        let addresses = {
            let setup = &content.setups[&state.settings.setup];
            let wg = &content.worldgen[&setup.worldgen];
            let seed = state.settings.seed;
            Arc::new(
                state
                    .streets
                    .iter()
                    .map(|st| crate::town::address::Addresses::build(st, seed, &wg.syllables, (wg.name_syllables_min, wg.name_syllables_max)))
                    .collect::<Vec<_>>(),
            )
        };
        let mut stand_base = Vec::with_capacity(roads.len());
        let mut total = 0u32;
        for net in roads.iter() {
            stand_base.push(total);
            total += net.stands.list.len() as u32;
        }
        let mut stand_car = vec![NO_CAR; total as usize];
        for (car, &st) in state.cars.stand.iter().enumerate() {
            if st != NO_STAND {
                stand_car[st as usize] = car as u32;
            }
        }
        let cell_free = roads
            .iter()
            .zip(&stand_base)
            .map(|(net, &base)| {
                net.stands
                    .cells
                    .iter()
                    .map(|c| c.iter().filter(|&&i| stand_car[(base + i) as usize] == NO_CAR).count() as u16)
                    .collect()
            })
            .collect();
        let mut occupancy: Vec<Occupancy> = vec![Occupancy::default(); roads.len()];
        for (&car, trip) in &state.cars.trips {
            occupancy[usize::from(trip.city)].add(
                &roads[usize::from(trip.city)],
                trip,
                car,
                rules.headway_ms,
            );
        }
        let cover = content.balance.traffic.bus_cells.saturating_sub(1) as usize;
        for (&id, run) in &state.buses.runs {
            for leg in &run.legs {
                occupancy[usize::from(run.city)].add_long(&roads[usize::from(run.city)], leg, id, rules.headway_ms, cover);
            }
            let dwell = u64::from(content.balance.traffic.bus_dwell_ms) * rules.slow;
            crate::buses::take_bays(&mut occupancy[usize::from(run.city)], run, id, dwell, rules.headway_ms);
        }
        let bus_lines: Vec<Vec<crate::buses::Line>> = {
            let mut sc = crate::roads::Scratch::default();
            roads.iter().map(|net| crate::buses::lines(net, &content.balance.traffic, &mut sc)).collect()
        };
        for w in state.walks.values() {
            let net = &roads[usize::from(w.city)];
            for (j, a, b) in w.crossings() {
                if !net.junctions[j as usize].signal {
                    occupancy[usize::from(w.city)].add_walker(j, a, b);
                }
            }
        }
        let mut game = Game {
            content,
            rules,
            state,
            land,
            local,
            roads,
            addresses,
            occupancy,
            bus_lines,
            route_scratch: Default::default(),
            walk_scratch: Default::default(),
            way_estimates: Default::default(),
            stand_base,
            stand_car,
            cell_free,
            queue,
            watch: Watch::default(),
            due: Vec::new(),
            handled_citizen_events: 0,
            ways_planned: [0; 3],
            ways_plain: [0; 3],
        };
        game.warm_way_estimates();
        game
    }

    /// Load a save game made with the same content data.
    pub fn load(bytes: &[u8], content: Arc<ContentSet>) -> Result<Game, GameError> {
        let save: SaveFile =
            postcard::from_bytes(bytes).map_err(|e| GameError::Decode(e.to_string()))?;
        if save.format_version != SAVE_FORMAT_VERSION {
            return Err(GameError::UnsupportedFormat(save.format_version));
        }
        let found = content.checksum();
        if save.state.content_checksum != found {
            return Err(GameError::ContentMismatch {
                expected: save.state.content_checksum,
                found,
            });
        }
        let rules = Rules::new(&content);
        // The planet is not in the save game: build it again from the seed.
        let setup = content
            .setups
            .get(&save.state.settings.setup)
            .ok_or_else(|| GameError::UnknownSetup(save.state.settings.setup.to_string()))?;
        let land = Arc::new(Land::build(
            save.state.settings.seed,
            &content,
            &setup.worldgen,
            &setup.planet,
            save.state.cities.len() as u16,
            setup.countries,
            Some(save.state.planet_attempt),
        )?);
        let found = land.world.checksum();
        if save.state.planet_checksum != found {
            return Err(GameError::PlanetMismatch {
                expected: save.state.planet_checksum,
                found,
            });
        }
        let mut game = Game::assemble(content, rules, save.state, land);
        let now = game.state.tick.0;
        for c in 0..game.state.citizens.len() {
            let at = game.state.citizens.next_tick[c];
            if at > now {
                game.queue.push(now, at, c as u32);
            }
        }
        Ok(game)
    }

    /// Save game: full state in the compact binary format.
    pub fn save(&self) -> Vec<u8> {
        #[derive(Serialize)]
        struct SaveRef<'a> {
            format_version: u16,
            state: &'a State,
        }
        postcard::to_stdvec(&SaveRef {
            format_version: SAVE_FORMAT_VERSION,
            state: &self.state,
        })
        .expect("state always serializes")
    }

    /// Stable checksum over the complete state.
    pub fn checksum(&self) -> u64 {
        protocol::hash::stable_hash(&self.save())
    }

    /// World generation settings of this game's setup.
    pub fn worldgen(&self) -> &content::WorldGen {
        let setup = &self.content.setups[&self.state.settings.setup];
        &self.content.worldgen[&setup.worldgen]
    }

    /// Terrain lookups (height, ground, scatter) for this world.
    pub fn terrain(&self) -> Terrain<'_> {
        let wg = self.worldgen();
        let seed = self.state.settings.seed;
        Terrain {
            seed,
            content: &self.content,
            params: &wg.terrain,
            weather: &wg.weather,
            coast: Coast::new(&self.land, &wg.ocean),
            cities: &self.state.cities,
            countries: &self.state.countries,
            rivers: &self.state.rivers,
            land: &self.land,
        }
    }

    /// Game time in seconds since the start.
    pub fn game_second(&self) -> u64 {
        self.state.tick.0 * self.rules.clock.seconds_per_tick
    }

    pub fn tick(&self) -> Tick {
        self.state.tick
    }

    pub fn settings(&self) -> &GameSettings {
        &self.state.settings
    }

    pub fn content(&self) -> &Arc<ContentSet> {
        &self.content
    }

    pub fn clock(&self) -> &Clock {
        &self.rules.clock
    }

    /// The planet and the fine ground of the cities.
    pub fn land(&self) -> &Land {
        &self.land
    }

    pub fn state(&self) -> &State {
        &self.state
    }

    /// Emit `citizen.*` events for these citizens (or all with `watch_all`).
    pub fn watch_citizens(&mut self, citizens: impl IntoIterator<Item = CitizenId>) {
        self.watch
            .citizens
            .extend(citizens.into_iter().map(|c| c.0));
    }

    pub fn watch_all_citizens(&mut self, all: bool) {
        self.watch.all = all;
    }

    fn watched(&self, c: u32) -> bool {
        self.watch.all || self.watch.citizens.contains(&c)
    }

    // ----- commands -----

    /// Execute a command at the start of the next tick. The caller (server)
    /// is responsible for the order (tick, firm, arrival number).
    pub fn apply(&mut self, env: &CommandEnvelope) -> CommandOutcome {
        match self.try_apply(env) {
            Ok(events) => CommandOutcome::Accepted { events },
            Err(reject) => {
                tracing::info!(
                    system = "sim",
                    tick = self.state.tick.0,
                    firm = env.firm.0,
                    command = env.command.name(),
                    reject = reject.code.code(),
                    "command rejected"
                );
                CommandOutcome::Rejected { reject }
            }
        }
    }

    fn try_apply(&mut self, env: &CommandEnvelope) -> Result<Vec<EventEnvelope>, Reject> {
        if env.version != COMMAND_VERSION {
            return Err(
                Reject::new(RejectCode::UnsupportedVersion).arg("version", i64::from(env.version))
            );
        }
        let firm = env.firm;
        if firm.index() >= self.state.firms.len() {
            return Err(Reject::new(RejectCode::UnknownFirm).arg("firm", i64::from(firm.0)));
        }
        if crate::chain::is_liquidated(self, firm) {
            return Err(Reject::new(RejectCode::CommandFirmLiquidated).arg("firm", i64::from(firm.0)));
        }
        let cause = Cause::Command { firm, seq: env.seq };
        let mut events = Vec::new();
        let tick = self.state.tick;
        match &env.command {
            Command::VehicleBuy { model } => {
                let Some(vehicle) = self.content.vehicles.get(model) else {
                    return Err(Reject::new(RejectCode::VehicleBuyUnknownModel)
                        .arg("model", model.as_str()));
                };
                if vehicle.available.min_world_wealth > self.state.world_wealth {
                    return Err(Reject::new(RejectCode::VehicleBuyNotAvailable)
                        .arg("model", model.as_str()));
                }
                let price = Cents(vehicle.price_cents);
                let cash = self.state.ledger.balance(&Account::Firm(firm));
                if cash < price {
                    return Err(Reject::new(RejectCode::VehicleBuyInsufficientFunds)
                        .arg("needed", price.0)
                        .arg("available", cash.0));
                }
                let id = VehicleId(self.state.vehicles.len() as u32);
                let seller = Account::Manufacturer(vehicle.manufacturer.clone());
                self.state
                    .ledger
                    .transfer(&Account::Firm(firm), &seller, price);
                self.state.vehicles.push(VehicleRecord {
                    id,
                    owner: firm,
                    model: model.clone(),
                    purchased: tick,
                });
                self.state.firms[firm.index()].vehicles.push(id);
                let mut em = Emitter {
                    next_id: &mut self.state.next_event_id,
                    tick,
                    out: &mut events,
                };
                em.emit(
                    cause.clone(),
                    Event::MoneyTransferred {
                        from: Account::Firm(firm),
                        to: seller,
                        amount: price,
                        reason: MoneyReason::VehiclePurchase,
                    },
                );
                em.emit(
                    cause,
                    Event::VehiclePurchased {
                        firm,
                        vehicle: id,
                        model: model.clone(),
                        price,
                    },
                );
            }
            Command::PriceSetTier { service, tier } => {
                let known = match service {
                    ServiceRef::Parcel(p) => self.content.parcel_tiers.contains_key(p),
                    ServiceRef::AddOn(a) => self.content.add_ons.contains_key(a),
                };
                if !known {
                    return Err(Reject::new(RejectCode::PriceSetTierUnknownService));
                }
                if !self.content.price_tiers.contains_key(tier) {
                    return Err(
                        Reject::new(RejectCode::PriceSetTierUnknownTier).arg("tier", tier.as_str())
                    );
                }
                self.state.firms[firm.index()]
                    .prices
                    .insert(service.clone(), tier.clone());
                let mut em = Emitter {
                    next_id: &mut self.state.next_event_id,
                    tick,
                    out: &mut events,
                };
                em.emit(
                    cause,
                    Event::PriceTierChanged {
                        firm,
                        service: service.clone(),
                        tier: tier.clone(),
                    },
                );
            }
            Command::LicenseBuy { country } => {
                let country = *country;
                if country.index() >= self.state.countries.len() {
                    return Err(Reject::new(RejectCode::LicenseBuyUnknownCountry)
                        .arg("country", i64::from(country.0)));
                }
                if country == self.home_country(firm) {
                    return Err(Reject::new(RejectCode::LicenseBuyHomeCountry)
                        .arg("country", i64::from(country.0)));
                }
                if !self.state.licensing.open.contains(&country) {
                    return Err(Reject::new(RejectCode::LicenseBuyMarketClosed)
                        .arg("country", i64::from(country.0)));
                }
                let day = self.rules.clock.day(tick) as u32;
                let revocations = match self.state.licensing.get(firm, country) {
                    Some(l) if l.active => {
                        return Err(Reject::new(RejectCode::LicenseBuyAlreadyLicensed)
                            .arg("country", i64::from(country.0)));
                    }
                    Some(l) if l.locked_until_day > day => {
                        return Err(Reject::new(RejectCode::LicenseBuyLocked)
                            .arg("day", i64::from(l.locked_until_day)));
                    }
                    Some(l) => l.revocations,
                    None => 0,
                };
                let b = &self.content.balance.licenses;
                let price = Cents(license::price_cents(b, revocations));
                let cash = self.state.ledger.balance(&Account::Firm(firm));
                if cash < price {
                    return Err(Reject::new(RejectCode::LicenseBuyInsufficientFunds)
                        .arg("needed", price.0)
                        .arg("available", cash.0));
                }
                let treasury = Account::Country(country);
                self.state
                    .ledger
                    .transfer(&Account::Firm(firm), &treasury, price);
                self.state.licensing.grant(b, firm, country, day);
                let mut em = Emitter {
                    next_id: &mut self.state.next_event_id,
                    tick,
                    out: &mut events,
                };
                em.emit(
                    cause.clone(),
                    Event::MoneyTransferred {
                        from: Account::Firm(firm),
                        to: treasury,
                        amount: price,
                        reason: MoneyReason::LicensePurchase,
                    },
                );
                em.emit(
                    cause,
                    Event::LicenseBought {
                        firm,
                        country,
                        price,
                    },
                );
            }
            Command::LotBuy { city, rects } => {
                if city.index() >= self.state.cities.len() {
                    return Err(Reject::new(RejectCode::LotBuyUnknownCity)
                        .arg("city", i64::from(city.0)));
                }
                let (lot, _) = self.buy_lot(firm, city.index(), rects.clone(), tick)?;
                let treasury = Account::Country(lot.country);
                self.state
                    .ledger
                    .transfer(&Account::Firm(firm), &treasury, lot.price);
                let mut em = Emitter {
                    next_id: &mut self.state.next_event_id,
                    tick,
                    out: &mut events,
                };
                em.emit(
                    cause.clone(),
                    Event::MoneyTransferred {
                        from: Account::Firm(firm),
                        to: treasury,
                        amount: lot.price,
                        reason: MoneyReason::LandPurchase,
                    },
                );
                em.emit(
                    cause,
                    Event::LotBought {
                        firm,
                        lot: lot.id,
                        city: lot.city,
                        country: lot.country,
                        area_m2: lot.area_m2,
                        price: lot.price,
                    },
                );
            }
            chain => {
                let out = crate::chain::apply(self, firm, cause, chain)?;
                self.emit_chain(tick, out, &mut events);
            }
        }
        Ok(events)
    }

    /// Book money from one account to another and report it with
    /// `money.transferred`. A citizen's money is their column
    /// `Citizens::wealth_cents`, everything else the ledger. Checks nothing:
    /// the caller has refused what the payer cannot afford.
    #[allow(dead_code, reason = "the interface of the chain's tracks (B, H, I, K, O)")]
    pub(crate) fn book(
        &mut self,
        from: Account,
        to: Account,
        amount: Cents,
        reason: MoneyReason,
        cause: Cause,
        out: &mut crate::chain::Out,
    ) {
        for (account, sign) in [(&from, -1), (&to, 1)] {
            match account {
                Account::Citizen(c) => {
                    self.state.citizens.wealth_cents[c.0 as usize] += sign * amount.0
                }
                other => self.state.ledger.add(other.clone(), Cents(sign * amount.0)),
            }
        }
        out.push((
            cause,
            Event::MoneyTransferred {
                from,
                to,
                amount,
                reason,
            },
        ));
    }

    /// Found a new firm while the game runs (track O: a new state post);
    /// start capital from the mint.
    #[allow(dead_code, reason = "the interface of track O")]
    pub(crate) fn found_firm(
        &mut self,
        name: String,
        home_city: CityId,
        capital: Cents,
        cause: Cause,
    ) -> (FirmId, crate::chain::Out) {
        let content = self.content.clone();
        let services: Vec<ServiceRef> = content
            .parcel_tiers
            .keys()
            .cloned()
            .map(ServiceRef::Parcel)
            .chain(content.add_ons.keys().cloned().map(ServiceRef::AddOn))
            .collect();
        let default_tier = content.balance.prices.default_tier.clone();
        let id = push_firm(
            &mut self.state.firms,
            &mut self.state.ledger,
            &content,
            &services,
            &default_tier,
            name.clone(),
            home_city,
            capital,
        );
        let out = vec![
            (
                cause.clone(),
                Event::FirmFounded {
                    firm: id,
                    home_city,
                    name,
                },
            ),
            (
                cause,
                Event::MoneyTransferred {
                    from: Account::Mint,
                    to: Account::Firm(id),
                    amount: capital,
                    reason: MoneyReason::StartCapital,
                },
            ),
        ];
        (id, out)
    }

    /// Country of a firm's home city: its licence there is never at risk.
    pub(crate) fn home_country(&self, firm: FirmId) -> CountryId {
        self.state.cities[self.state.firms[firm.index()].home_city.index()].country
    }

    // ----- time step -----

    /// Advance by one fixed tick and return the events of that tick.
    pub fn step(&mut self) -> Vec<EventEnvelope> {
        let tick = self.state.tick.next();
        self.state.tick = tick;
        let mut events = Vec::new();

        if self.rules.clock.is_day_start(tick) {
            self.start_day(tick, &mut events);
        }
        self.weather_step(tick, &mut events);
        self.bus_step(tick);

        let mut due = std::mem::take(&mut self.due);
        self.queue.pop_due(tick.0, &mut due);
        for &c in &due {
            self.handle_citizen(c, tick, &mut events);
        }
        self.handled_citizen_events += due.len() as u64;
        self.due = due;

        let mut chain_out = Vec::new();
        crate::chain::step(self, tick, &mut chain_out);
        self.emit_chain(tick, chain_out, &mut events);
        events
    }

    /// Buses leave the first stop of their line on the interval and leave
    /// the road after the last stop.
    fn bus_step(&mut self, tick: Tick) {
        let now = tick.0 * self.rules.tick_ms;
        let done: Vec<u32> = self.state.buses.runs.iter().filter(|(_, r)| r.end_ms() <= now).map(|(&id, _)| id).collect();
        for id in done {
            if let Some(run) = self.state.buses.runs.remove(&id) {
                let net = &self.roads[usize::from(run.city)];
                let dwell = u64::from(self.content.balance.traffic.bus_dwell_ms) * self.rules.slow;
                crate::buses::release(net, &mut self.occupancy[usize::from(run.city)], &run, id, dwell, self.rules.headway_ms);
            }
        }
        let t = &self.content.balance.traffic;
        let day_ms = self.rules.clock.ticks_per_day * self.rules.tick_ms;
        // planned ahead, so passengers can meet them at a stop
        let ahead = now + u64::from(t.bus_plan_ahead_minutes) * 60_000;
        let starts = crate::buses::departures(t, day_ms, ahead.saturating_sub(self.rules.tick_ms), ahead);
        if starts.is_empty() {
            return;
        }
        for (ci, lines) in self.bus_lines.iter().enumerate() {
            let net = &self.roads[ci];
            for (li, line) in lines.iter().enumerate() {
                for &s in &starts {
                    let id = crate::buses::BUS_ID_BASE + self.state.buses.next_id;
                    if let Some(run) = crate::buses::plan_run(net, &mut self.occupancy[ci], id, line, ci as u16, li as u16, s, t, self.rules.headway_ms) {
                        self.state.buses.next_id += 1;
                        self.state.buses.runs.insert(id, run);
                    }
                }
            }
        }
    }

    /// Bus lines of a city (stops and routes).
    pub fn bus_lines(&self, city: u16) -> &[crate::buses::Line] {
        &self.bus_lines[usize::from(city)]
    }

    fn start_day(&mut self, tick: Tick, events: &mut Vec<EventEnvelope>) {
        let day = self.rules.clock.day(tick);
        for city in &mut self.state.cities {
            city.trips_yesterday = city.trips_today;
            city.trips_today = [0; 3];
            city.shop_visits_yesterday = city.shop_visits_today;
            city.shop_visits_today = 0;
        }
        let land_taxes = self.land_taxes();
        let mut em = Emitter {
            next_id: &mut self.state.next_event_id,
            tick,
            out: events,
        };
        let day_event = em.emit(
            Cause::Rule {
                rule: "time.day_start".into(),
            },
            Event::DayStarted {
                day: day as u32,
                weekday: self.rules.clock.weekday(day),
            },
        );

        // Daily vehicle maintenance. Firms may go below zero; credit and
        // bankruptcy follow with the finance system.
        for firm in &self.state.firms {
            let cost: i64 = firm
                .vehicles
                .iter()
                .map(|v| {
                    self.content.vehicles[&self.state.vehicles[v.index()].model]
                        .maintenance_cents_per_day
                })
                .sum();
            if cost > 0 {
                let amount = Cents(cost);
                self.state
                    .ledger
                    .transfer(&Account::Firm(firm.id), &Account::Upkeep, amount);
                em.emit(
                    Cause::Event { id: day_event },
                    Event::MoneyTransferred {
                        from: Account::Firm(firm.id),
                        to: Account::Upkeep,
                        amount,
                        reason: MoneyReason::VehicleMaintenance,
                    },
                );
            }
        }

        // Land tax to the country of each lot. Like maintenance it may take
        // a firm below zero.
        for (firm, country, amount) in land_taxes {
            self.state
                .ledger
                .transfer(&Account::Firm(firm), &Account::Country(country), amount);
            em.emit(
                Cause::Event { id: day_event },
                Event::MoneyTransferred {
                    from: Account::Firm(firm),
                    to: Account::Country(country),
                    amount,
                    reason: MoneyReason::LandTax,
                },
            );
        }

        // Licence fees and expiring warnings. A fee is only taken when the
        // firm can pay it; otherwise the licence is warned.
        let b = &self.content.balance.licenses;
        let fee = Cents(b.fee_cents);
        let ledger = &mut self.state.ledger;
        let changes = self.state.licensing.day(b, day as u32, |firm, country| {
            if ledger.balance(&Account::Firm(firm)) < fee {
                return false;
            }
            ledger.transfer(&Account::Firm(firm), &Account::Country(country), fee);
            true
        });
        for (firm, country, change) in changes {
            let cause = Cause::Event { id: day_event };
            match change {
                LicenseChange::FeePaid => em.emit(
                    cause,
                    Event::MoneyTransferred {
                        from: Account::Firm(firm),
                        to: Account::Country(country),
                        amount: fee,
                        reason: MoneyReason::LicenseFee,
                    },
                ),
                LicenseChange::Warned { issue, warnings } => em.emit(
                    cause,
                    Event::LicenseWarned {
                        firm,
                        country,
                        issue,
                        warnings,
                    },
                ),
                LicenseChange::Revoked {
                    issue,
                    locked_until_day,
                } => em.emit(
                    cause,
                    Event::LicenseRevoked {
                        firm,
                        country,
                        issue,
                        locked_until_day,
                    },
                ),
            };
        }

        let mut chain_out = Vec::new();
        crate::chain::start_day(self, tick, day_event, &mut chain_out);
        self.emit_chain(tick, chain_out, events);
    }

    /// Give the events of the shipment chain their ids and tick.
    fn emit_chain(&mut self, tick: Tick, out: crate::chain::Out, events: &mut Vec<EventEnvelope>) {
        let mut em = Emitter {
            next_id: &mut self.state.next_event_id,
            tick,
            out: events,
        };
        for (cause, event) in out {
            em.emit(cause, event);
        }
    }

    /// At each weather change boundary, report every country whose weather
    /// at its capital noticeably differs from the step before. Weather is a pure
    /// function of time, so the previous value is recomputed, not stored.
    fn weather_step(&mut self, tick: Tick, events: &mut Vec<EventEnvelope>) {
        let spt = self.rules.clock.seconds_per_tick;
        let second = self.game_second();
        let setup = &self.content.setups[&self.state.settings.setup];
        let change = u64::from(
            self.content.worldgen[&setup.worldgen]
                .weather
                .change_minutes
                .max(1),
        ) * 60;
        if second % change >= spt || second < change {
            return;
        }
        let terrain = self.terrain();
        let mut changed = Vec::new();
        for country in &self.state.countries {
            let Some(capital) = self.state.cities.iter().find(|c| c.country == country.id) else {
                continue;
            };
            let p = capital.center;
            let (x, y) = (i64::from(p.x_m), i64::from(p.y_m));
            let now = terrain.weather_at(p.face, x, y, second - second % change);
            if !now.same_as(&terrain.weather_at(p.face, x, y, second - second % change - change)) {
                changed.push((country.id, now));
            }
        }
        let mut em = Emitter {
            next_id: &mut self.state.next_event_id,
            tick,
            out: events,
        };
        for (country, w) in changed {
            em.emit(
                Cause::Rule {
                    rule: "weather.change".into(),
                },
                Event::WeatherChanged {
                    country,
                    wind_bft: w.wind_bft,
                    wind_dir_deg: w.wind_dir_deg,
                    precipitation: w.precipitation,
                },
            );
        }
    }

    // ----- citizens -----

    fn schedule(&mut self, c: u32, now: Tick, at: Tick, kind: NextKind) {
        let at = at.max(now.next());
        self.state.citizens.next_tick[c as usize] = at.0;
        self.state.citizens.next_kind[c as usize] = kind as u8;
        self.queue.push(now.0, at.0, c);
    }

    fn seed(&self) -> u64 {
        self.state.settings.seed
    }

    /// Local day of a citizen's city at `tick`.
    fn citizen_day(&self, c: u32, tick: Tick) -> u64 {
        let city = usize::from(self.state.citizens.city[c as usize]);
        self.local.day(city, tick)
    }

    /// Plan `day` (local to the citizen's city) for a citizen who is at home.
    fn schedule_day(&mut self, c: u32, day: u64, now: Tick) {
        let clock = &self.rules.clock;
        let cit = &self.state.citizens;
        let city = usize::from(cit.city[c as usize]);
        let local = &self.local;
        let class = cit.class[c as usize] as usize;
        let home = cit.home[c as usize];
        if let Some(work) = cit.work_of(c).filter(|_| clock.is_workday(day)) {
            let start_minute = self.rules.work_start_earliest
                + roll_below(
                    self.seed(),
                    u64::from(c),
                    0,
                    ROLL_WORK_START,
                    self.rules.work_start_spread + 1,
                );
            let arrive = local.at(clock, city, day, start_minute);
            let travel = self.expected_way_ticks(c, home, work);
            let leave = Tick(arrive.0.saturating_sub(travel));
            self.schedule(c, now, leave, NextKind::LeaveHome);
        } else if self.errand_today(c, day, class) {
            let minute = self.rules.errand_earliest
                + roll_below(
                    self.seed(),
                    u64::from(c),
                    day,
                    ROLL_ERRAND_TIME,
                    self.rules.errand_spread + 1,
                );
            let at = local.at(clock, city, day, minute);
            self.schedule(c, now, at, NextKind::LeaveHome);
        } else {
            let at = local.at(clock, city, day + 1, 0);
            self.schedule(c, now, at, NextKind::PlanDay);
        }
    }

    pub(crate) fn stand_base_of(&self, city: u16) -> u32 {
        self.stand_base.get(usize::from(city)).copied().unwrap_or(0)
    }

    /// The car on global stand `st`.
    pub(crate) fn stand_car_at(&self, st: u32) -> Option<u32> {
        self.stand_car.get(st as usize).copied().filter(|&c| c != NO_CAR)
    }

    /// Index of global stand `st` in the stands of `city`, if it lies there.
    fn local_stand(&self, city: u16, st: u32) -> Option<u32> {
        let base = *self.stand_base.get(usize::from(city))?;
        let n = self.roads[usize::from(city)].stands.list.len() as u32;
        (st != NO_STAND && st >= base && st < base + n).then(|| st - base)
    }

    /// Move car `car` of citizen `owner` from its stand to a free stand at
    /// building `to`: the owner's own yard or garage at home, a car park
    /// of the plot, else the nearest free bay in the street; none if all
    /// are taken (the car then stands at the plot front).
    fn take_stand(&mut self, car: u32, owner: u32, to: u32) {
        let old = self.state.cars.stand[car as usize];
        if old != NO_STAND {
            self.set_stand(old, NO_CAR);
        }
        let b = &self.state.buildings[to as usize];
        let city = b.city.0;
        let net = &self.roads[usize::from(city)];
        let base = self.stand_base[usize::from(city)];
        let home = self.state.citizens.home[owner as usize] == to;
        let own = net.stands.on_plot.get(b.plot as usize).map_or(&[][..], |v| &v[..]);
        let taken = |i: u32| self.stand_car[(base + i) as usize] != NO_CAR;
        let found = own
            .iter()
            .copied()
            .find(|&i| (home || !net.stands.list[i as usize].kind.private()) && !taken(i))
            .or_else(|| {
                let front = net.access.get(b.plot as usize).copied().flatten()?.front;
                let open = &self.cell_free[usize::from(city)];
                net.stands
                    .nearest_street(front, |k| open[k as usize] > 0, |i| !taken(i))
            })
            .map(|i| base + i);
        let new = found.unwrap_or(NO_STAND);
        if new != NO_STAND {
            self.set_stand(new, car);
        }
        self.state.cars.stand[car as usize] = new;
    }

    /// Put `car` (or NO_CAR) on global stand `st`, keeping the free count
    /// of its grid cell.
    fn set_stand(&mut self, st: u32, car: u32) {
        let was = self.stand_car[st as usize];
        self.stand_car[st as usize] = car;
        let city = self.stand_base.partition_point(|&b| b <= st) - 1;
        let i = (st - self.stand_base[city]) as usize;
        let k = self.roads[city].stands.cell_of[i];
        if k != crate::roads::NONE {
            let free = &mut self.cell_free[city][k as usize];
            match (was == NO_CAR, car == NO_CAR) {
                (true, false) => *free -= 1,
                (false, true) => *free += 1,
                _ => {}
            }
        }
    }

    /// Self-check `parking.stand`: what is wrong with the parking stands,
    /// first finding.
    pub(crate) fn parking_faults(&self) -> (usize, String) {
        use crate::parking::StandKind;
        let (mut bad, mut first) = (0usize, String::new());
        let mut note = |bad: &mut usize, msg: String| {
            *bad += 1;
            if first.is_empty() {
                first = msg;
            }
        };
        let car_half = i64::from(self.content.balance.traffic.car_width_dm) / 2;
        for (city, net) in self.roads.iter().enumerate() {
            for (i, st) in net.stands.list.iter().enumerate() {
                if st.way != crate::roads::NONE {
                    let way = &net.ways[st.way as usize];
                    let (d, _) = crate::roads::lateral(&way.centre, st.at);
                    if d - car_half < way.half_road_dm - 1 {
                        note(&mut bad, format!("stand {i} in city {city} lies on the carriageway"));
                    }
                }
                let g = self.stand_base[city] + i as u32;
                let car = self.stand_car[g as usize];
                if car == NO_CAR {
                    continue;
                }
                if self.state.cars.stand.get(car as usize) != Some(&g) {
                    note(&mut bad, format!("stand {g} names car {car}, which stands elsewhere"));
                }
                if st.kind == StandKind::BusBay {
                    note(&mut bad, format!("car {car} on a bus bay"));
                }
                if st.kind.private() {
                    let home = self.state.citizens.home[self.state.cars.owner[car as usize] as usize];
                    let b = &self.state.buildings[home as usize];
                    if usize::from(b.city.0) != city || b.plot != st.plot {
                        note(&mut bad, format!("car {car} in the yard or garage of another house"));
                    }
                }
            }
        }
        for (city, net) in self.roads.iter().enumerate() {
            let base = self.stand_base[city];
            for (k, cell) in net.stands.cells.iter().enumerate() {
                let free = cell.iter().filter(|&&i| self.stand_car[(base + i) as usize] == NO_CAR).count();
                if self.cell_free[city][k] as usize != free {
                    note(&mut bad, format!("city {city} cell {k} counts the wrong number of free stands"));
                }
            }
        }
        for (car, &g) in self.state.cars.stand.iter().enumerate() {
            if g != NO_STAND && self.stand_car.get(g as usize) != Some(&(car as u32)) {
                note(&mut bad, format!("car {car} on stand {g}, which names another car"));
            }
        }
        (bad, first)
    }

    /// Mode of a citizen's ways: by car if they own one, else by the mode
    /// of their class; by bus only where their town has a bus line.
    pub(crate) fn way_mode(&self, c: u32) -> TravelMode {
        match self.state.citizens.travel_mode(c, &self.rules.modes) {
            TravelMode::Bus => {
                let home = self.state.citizens.home_id(c);
                let city = self.state.buildings[home.0 as usize].city;
                if self.bus_lines.get(usize::from(city.0)).is_some_and(|l| !l.is_empty()) {
                    TravelMode::Bus
                } else {
                    TravelMode::Walk
                }
            }
            m => m,
        }
    }

    /// Expected time of a citizen's way between two buildings in ticks:
    /// by the free road or the sidewalks where there are some, else by
    /// distance; with doors and getting in and out.
    fn expected_way_ticks(&mut self, c: u32, from: u32, to: u32) -> u64 {
        let mode = self.way_mode(c);
        let key = (mode as u8, from, to);
        if let Some(&t) = self.way_estimates.get(&key) {
            return t;
        }
        let scratch = (&mut self.route_scratch, &mut self.walk_scratch);
        let t = way_estimate(&self.rules, &self.state, &self.roads, scratch, key);
        self.way_estimates.insert(key, t);
        t
    }

    /// Fill the way estimates of every commute at once, spread over the
    /// cores, so that the first morning does not stall. Each estimate
    /// depends only on the fixed road net, so the order does not matter.
    fn warm_way_estimates(&mut self) {
        let cit = &self.state.citizens;
        let mut keys: Vec<WayKey> = (0..cit.len() as u32)
            .filter_map(|c| {
                let work = cit.work_of(c)?;
                Some((self.way_mode(c) as u8, cit.home[c as usize], work))
            })
            .collect();
        keys.sort_unstable();
        keys.dedup();
        let threads = std::thread::available_parallelism()
            .map_or(1, |n| n.get())
            .clamp(1, 8);
        let chunk = keys.len().div_ceil(threads).max(1);
        let (rules, state, roads) = (&self.rules, &self.state, &self.roads);
        let found: Vec<Vec<(WayKey, u64)>> = std::thread::scope(|s| {
            let jobs: Vec<_> = keys
                .chunks(chunk)
                .map(|part| {
                    s.spawn(move || {
                        let mut rs = crate::roads::Scratch::default();
                        let mut ws = crate::walkways::WalkScratch::default();
                        part.iter()
                            .map(|&k| (k, way_estimate(rules, state, roads, (&mut rs, &mut ws), k)))
                            .collect()
                    })
                })
                .collect();
            jobs.into_iter()
                .map(|j| j.join().expect("estimate thread"))
                .collect()
        });
        self.way_estimates.extend(found.into_iter().flatten());
    }

    fn errand_today(&self, c: u32, day: u64, class: usize) -> bool {
        roll_below(self.seed(), u64::from(c), day, ROLL_ERRAND, 1000)
            < self.rules.shopping_permille[class]
    }

    fn building_distance(&self, a: u32, b: u32) -> u64 {
        self.state.buildings[a as usize]
            .pos
            .manhattan_m(self.state.buildings[b as usize].pos)
    }

    fn handle_citizen(&mut self, c: u32, tick: Tick, events: &mut Vec<EventEnvelope>) {
        let i = c as usize;
        let day = self.citizen_day(c, tick);
        match NextKind::from_u8(self.state.citizens.next_kind[i]) {
            NextKind::PlanDay => self.schedule_day(c, day, tick),
            NextKind::LeaveHome => {
                let home = self.state.citizens.home[i];
                match self
                    .state
                    .citizens
                    .work_of(c)
                    .filter(|_| self.rules.clock.is_workday(day))
                {
                    Some(work) => self.travel(c, home, work, CitizenActivity::Work, tick, events),
                    None => {
                        let shop = self.state.buildings[home as usize].nearest_shop;
                        self.travel(c, home, shop, CitizenActivity::Shopping, tick, events);
                    }
                }
            }
            NextKind::Arrive => {
                let at = self.state.citizens.location[i];
                let purpose = citizens::purpose_from_u8(self.state.citizens.purpose[i]);
                let state = match purpose {
                    CitizenActivity::Home => CitizenState::AtHome,
                    CitizenActivity::Work => CitizenState::AtWork,
                    CitizenActivity::Shopping => CitizenState::AtShop,
                };
                self.state.citizens.state[i] = state as u8;
                if let Some(car) = self.state.citizens.car_of(c) {
                    self.state.cars.park(car, at);
                    if let Some(trip) = self.state.cars.trips.remove(&car) {
                        self.occupancy[usize::from(trip.city)]
                            .release(&self.roads[usize::from(trip.city)], &trip, car);
                    }
                }
                if let Some(w) = self.state.walks.remove(&c) {
                    let occ = &mut self.occupancy[usize::from(w.city)];
                    for (j, a, b) in w.crossings() {
                        occ.release_walker(j, a, b);
                    }
                }
                if self.watched(c) {
                    let mut em = Emitter {
                        next_id: &mut self.state.next_event_id,
                        tick,
                        out: events,
                    };
                    em.emit(
                        Cause::Rule {
                            rule: "citizen.schedule".into(),
                        },
                        Event::CitizenArrived {
                            citizen: CitizenId(c),
                            at: BuildingId(at),
                            purpose,
                        },
                    );
                }
                let mut chain_out = Vec::new();
                crate::chain::citizen_arrived(
                    self,
                    CitizenId(c),
                    BuildingId(at),
                    tick,
                    &mut chain_out,
                );
                if !chain_out.is_empty() {
                    self.emit_chain(tick, chain_out, events);
                }
                match purpose {
                    CitizenActivity::Work => {
                        self.schedule(c, tick, tick.plus(self.rules.shift_ticks), NextKind::Leave)
                    }
                    CitizenActivity::Shopping => {
                        let city = self.state.citizens.city[i] as usize;
                        self.state.cities[city].shop_visits_today += 1;
                        self.schedule(
                            c,
                            tick,
                            tick.plus(self.rules.shop_stay_ticks),
                            NextKind::Leave,
                        );
                    }
                    CitizenActivity::Home => self.schedule_day(c, day + 1, tick),
                }
            }
            NextKind::Leave => {
                let from = self.state.citizens.location[i];
                let home = self.state.citizens.home[i];
                let was_working = self.state.citizens.state[i] == CitizenState::AtWork as u8;
                let class = self.state.citizens.class[i] as usize;
                let shop_after_work = was_working
                    && roll_below(self.seed(), u64::from(c), day, ROLL_SHOP_AFTER_WORK, 1000)
                        < self.rules.shopping_permille[class];
                if shop_after_work {
                    let shop = self.state.buildings[from as usize].nearest_shop;
                    self.travel(c, from, shop, CitizenActivity::Shopping, tick, events);
                } else {
                    self.travel(c, from, home, CitizenActivity::Home, tick, events);
                }
            }
        }
    }

    fn travel(
        &mut self,
        c: u32,
        from: u32,
        to: u32,
        purpose: CitizenActivity,
        tick: Tick,
        events: &mut Vec<EventEnvelope>,
    ) {
        let i = c as usize;
        let mode = self.way_mode(c);
        let bag = self.state.citizens.state[i] == CitizenState::AtShop as u8;
        let start = tick.0 * self.rules.tick_ms;
        let mut walk = match self.state.citizens.car_of(c) {
            Some(car) => {
                let origin = self.state.cars.stand[car as usize];
                self.take_stand(car, c, to);
                self.drive(car, from, to, start, bag, origin)
            }
            None if mode == TravelMode::Walk => self.walk(from, to, start, bag),
            // by bus where a line takes them nearer, else on foot
            None => self.bus_walk(from, to, start, bag).or_else(|| self.walk(from, to, start, bag)),
        };
        // no way lasts longer than a day (the queue looks two days ahead):
        // such a way takes the plain travel time (Keith, 09.12.2026: cars
        // must not vanish, so this was raised from half a day; in the rush
        // hour street time lets some commutes run past 12 hours)
        let one_day = self.rules.clock.ticks_per_day * self.rules.tick_ms;
        if walk.as_ref().is_some_and(|w| w.arrive_ms - start > one_day)
            && let Some(w) = walk.take()
        {
            self.forget(&w);
        }
        if walk.is_some() {
            self.ways_planned[mode.index()] += 1;
        } else {
            self.ways_plain[mode.index()] += 1;
        }
        let arrival = match &walk {
            Some(w) => Tick(w.arrive_ms.div_ceil(self.rules.tick_ms).max(tick.0 + 1)),
            None => {
                let ticks = self
                    .rules
                    .way_ticks(self.building_distance(from, to), mode);
                tick.plus(ticks)
            }
        };
        if let Some(car) = self.state.citizens.car_of(c) {
            self.state.cars.depart(car, from, tick.0);
        }
        if let Some(w) = walk {
            self.state.walks.insert(c, w);
        }
        let cit = &mut self.state.citizens;
        cit.state[i] = CitizenState::Travelling as u8;
        cit.location[i] = to;
        cit.purpose[i] = citizens::purpose_to_u8(purpose);
        let city = cit.city[i] as usize;
        self.state.cities[city].trips_today[mode.index()] += 1;
        if self.watched(c) {
            let mut em = Emitter {
                next_id: &mut self.state.next_event_id,
                tick,
                out: events,
            };
            em.emit(
                Cause::Rule {
                    rule: "citizen.schedule".into(),
                },
                Event::CitizenDeparted {
                    citizen: CitizenId(c),
                    from: BuildingId(from),
                    to: BuildingId(to),
                    purpose,
                    mode,
                    arrival,
                },
            );
        }
        self.schedule(c, tick, arrival, NextKind::Arrive);
    }

    /// Plan a car trip with the walks to and from the car: out of the
    /// door, to the car, get in, drive (the car's time windows are taken),
    /// get out, to the door and in. None without a road route (the trip
    /// then takes the plain travel time).
    fn drive(
        &mut self,
        car: u32,
        from: u32,
        to: u32,
        start: u64,
        bag: bool,
        origin: u32,
    ) -> Option<Walk> {
        let (a, b) = (
            &self.state.buildings[from as usize],
            &self.state.buildings[to as usize],
        );
        if a.city != b.city {
            return None;
        }
        let (city, pa, pb) = (a.city.0, a.plot, b.plot);
        let roads = Arc::clone(&self.roads);
        let net = &roads[usize::from(city)];
        // from the stand the car stands on to the one it parks on, else
        // from plot front to plot front
        // the driver gets in and out where the car stands
        let (from_stand, to_stand) = (
            self.local_stand(city, origin).unwrap_or(crate::roads::NONE),
            self.local_stand(city, self.state.cars.stand[car as usize])
                .unwrap_or(crate::roads::NONE),
        );
        let place = |st: u32, plot: u32| -> Option<(Access, crate::roads::P)> {
            match net.stands.list.get(st as usize) {
                Some(s) => Some((s.access, s.at)),
                None => net.access.get(plot as usize)?.map(|a| (a, a.front)),
            }
        };
        let ((acc_a, spot_a), (acc_b, spot_b)) = (place(from_stand, pa)?, place(to_stand, pb)?);
        // to a car in the street or on another plot the driver walks on
        // the sidewalk (and on that plot round its house)
        let street_walk = |st: u32, plot: u32, sc: &mut crate::walkways::WalkScratch, out: bool| {
            let stand = net.stands.list.get(st as usize)?;
            let sf = match stand.walk {
                Some(f) => f,
                None if stand.plot != plot => net.walk.fronts.get(stand.plot as usize).copied().flatten()?,
                None => return None,
            };
            let pf = net.walk.fronts.get(plot as usize).copied().flatten()?;
            let steps = if out {
                net.walk.route(sc, pf, sf)?
            } else {
                net.walk.route(sc, sf, pf)?
            };
            Some((pf, sf, steps))
        };
        let walk_a = street_walk(from_stand, pa, &mut self.walk_scratch, true);
        let walk_b = street_walk(to_stand, pb, &mut self.walk_scratch, false);
        let route = net.route_between(&mut self.route_scratch, acc_a, acc_b)?;
        let door = |p: u32, spot| net.walk.fronts[p as usize].map_or(spot, |f| f.door);
        let (door_a, door_b) = (door(pa, spot_a), door(pb, spot_b));
        let tb = &self.content.balance.traffic;
        let (door_ms, board_ms, alight_ms) = (
            u64::from(tb.door_ms) * net.slow,
            u64::from(tb.board_ms) * net.slow,
            u64::from(tb.alight_ms) * net.slow,
        );
        let headway = self.rules.headway_ms;
        let mut p = Planner {
            net,
            occ: &mut self.occupancy[usize::from(city)],
            walk_kmh: self.rules.speed_kmh[TravelMode::Walk.index()] as u32,
            t: start,
            legs: Vec::new(),
        };
        p.push(
            LegKind::Exit {
                building: from,
                door: 0,
            },
            door_ms,
        );
        match &walk_a {
            Some((pf, sf, steps)) => {
                p.path(pf.door, pf.at);
                p.steps(steps);
                let mut at = sf.at;
                for &v in &net.stands.list[from_stand as usize].via {
                    p.path(at, v);
                    at = v;
                }
                p.path(at, spot_a);
            }
            None => {
                let mut at = door_a;
                for &v in net.stands.list.get(from_stand as usize).map_or(&[][..], |s| &s.via[..]) {
                    p.path(at, v);
                    at = v;
                }
                p.path(at, spot_a);
            }
        }
        p.push(LegKind::Board { car }, board_ms);
        let depart = p.t;
        let (behind, hops) = traffic::plan(net, p.occ, &route, depart, headway)?;
        let last = hops.last()?.out_ms;
        let trip = Trip {
            city,
            from,
            to,
            depart_ms: depart,
            arrive_ms: last + headway,
            behind,
            hops,
            from_stand,
            to_stand,
        };
        p.occ.add(net, &trip, car, headway);
        p.push(LegKind::Drive { car }, trip.arrive_ms - depart);
        p.push(LegKind::Alight { car }, alight_ms);
        match &walk_b {
            Some((pf, sf, steps)) => {
                let mut at = spot_b;
                for &v in net.stands.list[to_stand as usize].via.iter().rev() {
                    p.path(at, v);
                    at = v;
                }
                p.path(at, sf.at);
                p.steps(steps);
                p.path(pf.at, pf.door);
            }
            None => {
                let mut at = spot_b;
                for &v in net.stands.list.get(to_stand as usize).map_or(&[][..], |s| &s.via[..]).iter().rev() {
                    p.path(at, v);
                    at = v;
                }
                p.path(at, door_b);
            }
        }
        p.push(
            LegKind::Enter {
                building: to,
                door: 0,
            },
            door_ms,
        );
        let legs = std::mem::take(&mut p.legs);
        let arrive = p.t;
        self.state.cars.trips.insert(car, trip);
        Some(Walk {
            city,
            from,
            to,
            depart_ms: start,
            arrive_ms: arrive,
            bag,
            legs,
        })
    }

    /// Give back the time windows of a way that is not taken.
    fn forget(&mut self, w: &Walk) {
        let occ = &mut self.occupancy[usize::from(w.city)];
        for (j, a, b) in w.crossings() {
            occ.release_walker(j, a, b);
        }
        for l in &w.legs {
            if let LegKind::Drive { car } = l.kind
                && let Some(trip) = self.state.cars.trips.remove(&car)
            {
                occ.release(&self.roads[usize::from(w.city)], &trip, car);
            }
        }
    }

    /// Plan a walk on the sidewalks. None without a way (the trip then
    /// takes the plain travel time).
    fn walk(&mut self, from: u32, to: u32, start: u64, bag: bool) -> Option<Walk> {
        let (a, b) = (
            &self.state.buildings[from as usize],
            &self.state.buildings[to as usize],
        );
        if a.city != b.city {
            return None;
        }
        let (city, pa, pb) = (a.city.0, a.plot, b.plot);
        let roads = Arc::clone(&self.roads);
        let net = &roads[usize::from(city)];
        let (fa, fb) = (net.walk.fronts[pa as usize]?, net.walk.fronts[pb as usize]?);
        let steps = net.walk.route(&mut self.walk_scratch, fa, fb)?;
        let door_ms = u64::from(self.content.balance.traffic.door_ms) * net.slow;
        let mut p = Planner {
            net,
            occ: &mut self.occupancy[usize::from(city)],
            walk_kmh: self.rules.speed_kmh[TravelMode::Walk.index()] as u32,
            t: start,
            legs: Vec::new(),
        };
        p.push(
            LegKind::Exit {
                building: from,
                door: 0,
            },
            door_ms,
        );
        p.path(fa.door, fa.at);
        p.steps(&steps);
        p.path(fb.at, fb.door);
        p.push(
            LegKind::Enter {
                building: to,
                door: 0,
            },
            door_ms,
        );
        Some(Walk {
            city,
            from,
            to,
            depart_ms: start,
            arrive_ms: p.t,
            bag,
            legs: p.legs,
        })
    }

    /// A way by bus: on foot to the stop of a line nearest the start, wait
    /// for the first bus of that line leaving after one is there, ride to
    /// the stop nearest the goal, on foot to the door. None where no line
    /// shortens the way on foot or no bus comes.
    fn bus_walk(&mut self, from: u32, to: u32, start: u64, bag: bool) -> Option<Walk> {
        let (a, b) = (&self.state.buildings[from as usize], &self.state.buildings[to as usize]);
        if a.city != b.city {
            return None;
        }
        let (city, pa, pb) = (a.city.0, a.plot, b.plot);
        let roads = Arc::clone(&self.roads);
        let net = &roads[usize::from(city)];
        let (fa, fb) = (net.walk.fronts[pa as usize]?, net.walk.fronts[pb as usize]?);
        let front = |s: u32| net.stands.list[s as usize].walk;
        // the line and stops that leave the least to walk (straight)
        let mut best: Option<(i64, u16, usize, usize)> = None;
        for (li, l) in self.bus_lines[usize::from(city)].iter().enumerate() {
            for i in 0..l.stops.len() {
                let Some(si) = front(l.stops[i]) else { continue };
                for (j, &stop) in l.stops.iter().enumerate().skip(i + 1) {
                    let Some(sj) = front(stop) else { continue };
                    let cost = crate::roads::dist(fa.at, si.at) + crate::roads::dist(sj.at, fb.at);
                    if best.is_none_or(|x| cost < x.0) {
                        best = Some((cost, li as u16, i, j));
                    }
                }
            }
        }
        let (cost, line, i, j) = best?;
        if cost >= crate::roads::dist(fa.at, fb.at) {
            return None;
        }
        let stops = &self.bus_lines[usize::from(city)][usize::from(line)].stops;
        let (stand_i, stand_j) = (stops[i], stops[j]);
        let (si, sj) = (front(stand_i)?, front(stand_j)?);
        let to_stop = net.walk.route(&mut self.walk_scratch, fa, si)?;
        let from_stop = net.walk.route(&mut self.walk_scratch, sj, fb)?;
        let door_ms = u64::from(self.content.balance.traffic.door_ms) * net.slow;
        let walk_kmh = self.rules.speed_kmh[TravelMode::Walk.index()] as u32;
        let mut p = Planner {
            net,
            occ: &mut self.occupancy[usize::from(city)],
            walk_kmh,
            t: start,
            legs: Vec::new(),
        };
        p.push(LegKind::Exit { building: from, door: 0 }, door_ms);
        p.path(fa.door, fa.at);
        p.steps(&to_stop);
        let at_stop = p.t;
        // the first bus of the line that leaves the stop after that
        let Some((bus, leave, arrive)) = self
            .state
            .buses
            .runs
            .iter()
            .filter(|(_, r)| r.city == city && r.line == line && r.legs.len() >= j)
            .filter(|(_, r)| r.legs[i].from_stand == stand_i && r.legs[j - 1].to_stand == stand_j)
            .filter(|(_, r)| r.legs[i].depart_ms >= at_stop)
            .map(|(&id, r)| (id, r.legs[i].depart_ms, r.legs[j - 1].arrive_ms))
            .min_by_key(|x| (x.1, x.0))
        else {
            // give back the crossings already taken on the way to the stop
            let legs = std::mem::take(&mut p.legs);
            for l in &legs {
                if let LegKind::Cross { junction, .. } = l.kind
                    && !net.junctions[junction as usize].signal
                {
                    p.occ.release_walker(junction, l.in_ms, l.out_ms);
                }
            }
            return None;
        };
        p.push(LegKind::AtStop { at: si.at, stand: stand_i }, leave - at_stop);
        p.push(LegKind::Ride { bus }, arrive.saturating_sub(p.t));
        p.path(sj.door, sj.at);
        p.steps(&from_stop);
        p.path(fb.at, fb.door);
        p.push(LegKind::Enter { building: to, door: 0 }, door_ms);
        Some(Walk {
            city,
            from,
            to,
            depart_ms: start,
            arrive_ms: p.t,
            bag,
            legs: p.legs,
        })
    }

    /// Citizens on their way with their legs.
    pub fn walks(&self) -> &BTreeMap<u32, Walk> {
        &self.state.walks
    }

    /// Road net of a city.
    pub fn roads(&self, city: u16) -> &RoadNet {
        &self.roads[usize::from(city)]
    }

    /// Time windows of the cars on the roads of a city.
    pub fn occupancy(&self, city: u16) -> &Occupancy {
        &self.occupancy[usize::from(city)]
    }

    /// Cars on the road with their trips.
    pub fn trips(&self) -> &BTreeMap<u32, Trip> {
        &self.state.cars.trips
    }

    /// Game time now in milliseconds.
    pub fn now_ms(&self) -> u64 {
        self.state.tick.0 * self.rules.tick_ms
    }

    // ----- counters -----

    /// Number of pending citizen events in the queue.
    pub fn queued_events(&self) -> usize {
        self.queue.len()
    }

    /// Citizen events handled since this game object was created.
    pub fn handled_citizen_events(&self) -> u64 {
        self.handled_citizen_events
    }

    /// Estimated memory of the simulation state in bytes.
    pub fn memory_estimate(&self) -> usize {
        self.state.citizens.memory_bytes()
            + self.state.cars.memory_bytes()
            + self.state.buildings.capacity() * std::mem::size_of::<Building>()
            + self.state.cities.capacity() * std::mem::size_of::<City>()
            + self.state.vehicles.capacity() * std::mem::size_of::<VehicleRecord>()
            + self.queue.memory_bytes()
            + self
                .state
                .walks
                .values()
                .map(|w| 96 + w.legs.capacity() * std::mem::size_of::<crate::pedestrians::Leg>())
                .sum::<usize>()
            + self
                .occupancy
                .iter()
                .map(Occupancy::memory_bytes)
                .sum::<usize>()
    }
}

/// Mode (`TravelMode as u8`), from and to building of a way.
type WayKey = (u8, u32, u32);

/// Expected time of a way between two buildings in ticks (see
/// `Game::expected_way_ticks`).
fn way_estimate(
    rules: &Rules,
    state: &State,
    roads: &[RoadNet],
    (rs, ws): (&mut crate::roads::Scratch, &mut crate::walkways::WalkScratch),
    (mode, from, to): WayKey,
) -> u64 {
    let mode = TravelMode::ALL
        .into_iter()
        .find(|m| *m as u8 == mode)
        .unwrap_or(TravelMode::Walk);
    let (a, b) = (
        &state.buildings[from as usize],
        &state.buildings[to as usize],
    );
    let plain = rules.way_ticks(a.pos.manhattan_m(b.pos), mode);
    if a.city != b.city {
        return plain;
    }
    let car = mode == TravelMode::Car;
    let net = &roads[usize::from(a.city.0)];
    let (pa, pb) = (a.plot, b.plot);
    let walk_kmh = rules.speed_kmh[TravelMode::Walk.index()] as u32;
    let paths = || -> i64 {
        [pa, pb]
            .iter()
            .filter_map(|&p| {
                let f = net.walk.fronts[p as usize]?;
                let spot = net.access[p as usize]?.front;
                Some(crate::roads::dist(f.door, if car { spot } else { f.at }))
            })
            .sum()
    };
    let ms = match mode {
        TravelMode::Car => net
            .route_with(rs, pa, pb)
            .map(|r| r.ms + net.street_ms(paths(), walk_kmh)),
        TravelMode::Walk => match (net.walk.fronts[pa as usize], net.walk.fronts[pb as usize]) {
            (Some(fa), Some(fb)) => net.walk.route(ws, fa, fb).map(|steps| {
                let len: i64 = steps.iter().map(|s| (s.to_s - s.from_s).abs()).sum();
                net.street_ms(len + paths(), walk_kmh)
            }),
            _ => None,
        },
        TravelMode::Bus => None,
    };
    match ms {
        Some(ms) => (ms + rules.overhead_ms[mode.index()]).div_ceil(rules.tick_ms),
        None => plain,
    }
}
