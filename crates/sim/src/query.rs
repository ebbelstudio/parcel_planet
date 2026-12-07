//! Named queries. They return views with a fixed JSON structure, never the
//! internal data. With a `viewer` firm only what that firm may see is returned.

use crate::citizens::{NextKind, State as CitizenState, purpose_from_u8};
use crate::game::Game;
use content::BuildingKind;
use protocol::{Account, Cents, FirmId};
use serde_json::{Value, json};

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum QueryError {
    #[error("unknown query {0}")]
    Unknown(String),
    #[error("invalid argument {name}: {message}")]
    InvalidArgument { name: String, message: String },
    #[error("not visible for firm {0}")]
    NotVisible(u32),
    #[error("{kind} {id} does not exist")]
    NotFound { kind: &'static str, id: u64 },
}

fn arg_u64(args: &Value, name: &str) -> Result<u64, QueryError> {
    args.get(name)
        .and_then(Value::as_u64)
        .ok_or_else(|| QueryError::InvalidArgument {
            name: name.into(),
            message: "expected a non-negative integer".into(),
        })
}

impl Game {
    /// Run a named query (`firm.finances` or `query.firm.finances`).
    pub fn query(&self, name: &str, args: &Value) -> Result<Value, QueryError> {
        let name = name.strip_prefix("query.").unwrap_or(name);
        let viewer = self.viewer(args)?;
        match name {
            "world.summary" => Ok(self.q_world_summary()),
            "firm.finances" => {
                let firm = self.firm_arg(args)?;
                if viewer.is_some_and(|v| v != firm) {
                    return Err(QueryError::NotVisible(viewer.map_or(0, |v| v.0)));
                }
                Ok(self.q_firm_finances(firm))
            }
            "firm.vehicles" => {
                let firm = self.firm_arg(args)?;
                let vehicles: Vec<Value> = self.state.firms[firm.index()]
                    .vehicles
                    .iter()
                    .map(|v| {
                        let r = &self.state.vehicles[v.index()];
                        json!({"vehicle": r.id, "model": r.model, "purchased_tick": r.purchased})
                    })
                    .collect();
                Ok(json!({"firm": firm, "vehicles": vehicles}))
            }
            "firm.prices" => {
                let firm = self.firm_arg(args)?;
                let prices: Vec<Value> = self.state.firms[firm.index()]
                    .prices
                    .iter()
                    .map(|(service, tier)| json!({"service": service, "tier": tier}))
                    .collect();
                Ok(json!({"firm": firm, "prices": prices}))
            }
            "city.list" => Ok(json!({
                "cities": self.state.cities.iter().map(|c| json!({
                    "city": c.id, "name": c.name, "population": c.population, "face": c.center.face,
                })).collect::<Vec<_>>()
            })),
            "city.overview" => self.q_city_overview(arg_u64(args, "city")?),
            "citizen.get" => self.q_citizen(arg_u64(args, "citizen")?),
            "money.supply" => Ok(self.q_money_supply()),
            "perf.counts" => Ok(json!({
                "tick": self.state.tick,
                "cities": self.state.cities.len(),
                "buildings": self.state.buildings.len(),
                "citizens": self.state.citizens.len(),
                "firms": self.state.firms.len(),
                "vehicles": self.state.vehicles.len(),
                "queued_citizen_events": self.queued_events(),
                "handled_citizen_events": self.handled_citizen_events(),
                "sim_memory_bytes": self.memory_estimate(),
            })),
            other => Err(QueryError::Unknown(other.to_string())),
        }
    }

    fn firm_arg(&self, args: &Value) -> Result<FirmId, QueryError> {
        self.existing_firm(arg_u64(args, "firm")?)
    }

    /// Optional `viewer`: the firm asking. Visibility rule: finances are
    /// private to their firm; vehicles and prices are public because every
    /// firm can see them in the world (vans on the road, price boards).
    /// A viewer that does not exist is rejected, never treated as "nobody".
    fn viewer(&self, args: &Value) -> Result<Option<FirmId>, QueryError> {
        match args.get("viewer") {
            None | Some(Value::Null) => Ok(None),
            Some(v) => {
                let id = v.as_u64().ok_or_else(|| QueryError::InvalidArgument {
                    name: "viewer".into(),
                    message: "expected a firm id".into(),
                })?;
                self.existing_firm(id).map(Some)
            }
        }
    }

    fn existing_firm(&self, id: u64) -> Result<FirmId, QueryError> {
        if id >= self.state.firms.len() as u64 {
            return Err(QueryError::NotFound { kind: "firm", id });
        }
        Ok(FirmId(id as u32))
    }

    fn q_world_summary(&self) -> Value {
        let t = self.rules.clock.time(self.state.tick);
        json!({
            "tick": self.state.tick,
            "day": t.day,
            "weekday": t.weekday,
            "hour": t.hour,
            "minute": t.minute,
            "ticks_per_day": self.rules.clock.ticks_per_day,
            "seed": self.state.settings.seed,
            "content_checksum": format!("{:016x}", self.state.content_checksum),
            "cities": self.state.cities.len(),
            "citizens": self.state.citizens.len(),
            "firms": self.state.firms.len(),
        })
    }

    fn q_firm_finances(&self, firm: FirmId) -> Value {
        let f = &self.state.firms[firm.index()];
        let daily: i64 = f
            .vehicles
            .iter()
            .map(|v| {
                self.content.vehicles[&self.state.vehicles[v.index()].model]
                    .maintenance_cents_per_day
            })
            .sum();
        json!({
            "firm": firm,
            "name": f.name,
            "home_city": f.home_city,
            "cash_cents": self.state.ledger.balance(&Account::Firm(firm)),
            "daily_costs_cents": daily,
        })
    }

    fn q_city_overview(&self, id: u64) -> Result<Value, QueryError> {
        let city = self
            .state
            .cities
            .get(id as usize)
            .ok_or(QueryError::NotFound { kind: "city", id })?;
        let mut counts = [0u32; 5];
        let (mut flats, mut jobs, mut workers) = (0u64, 0u64, 0u64);
        for b in self.state.buildings.iter().filter(|b| b.city == city.id) {
            let ty = self
                .content
                .buildings
                .values()
                .nth(b.type_index as usize)
                .expect("type index valid");
            counts[match b.kind {
                BuildingKind::Home => 0,
                BuildingKind::Workplace => 1,
                BuildingKind::Shop => 2,
                BuildingKind::Authority => 3,
                BuildingKind::PickupPoint => 4,
            }] += 1;
            flats += u64::from(ty.residents);
            jobs += u64::from(ty.jobs);
            workers += u64::from(b.workers);
        }
        Ok(json!({
            "city": city.id,
            "name": city.name,
            "population": city.population,
            "flats": flats,
            "jobs": jobs,
            "employed": workers,
            "buildings": {"homes": counts[0], "workplaces": counts[1], "shops": counts[2], "authorities": counts[3], "pickup_points": counts[4]},
            "trips_today": {"walk": city.trips_today[0], "bus": city.trips_today[1], "car": city.trips_today[2]},
            "trips_yesterday": {"walk": city.trips_yesterday[0], "bus": city.trips_yesterday[1], "car": city.trips_yesterday[2]},
            "shop_visits_today": city.shop_visits_today,
            "shop_visits_yesterday": city.shop_visits_yesterday,
        }))
    }

    fn q_citizen(&self, id: u64) -> Result<Value, QueryError> {
        let c = &self.state.citizens;
        let i = id as usize;
        if i >= c.len() {
            return Err(QueryError::NotFound {
                kind: "citizen",
                id,
            });
        }
        let state = match CitizenState::from_u8(c.state[i]) {
            CitizenState::AtHome => "at_home",
            CitizenState::AtWork => "at_work",
            CitizenState::AtShop => "at_shop",
            CitizenState::Travelling => "travelling",
        };
        let next = match NextKind::from_u8(c.next_kind[i]) {
            NextKind::PlanDay => "plan_day",
            NextKind::LeaveHome => "leave_home",
            NextKind::Arrive => "arrive",
            NextKind::Leave => "leave",
        };
        let class = ["poor", "middle", "wealthy"][c.class[i] as usize];
        Ok(json!({
            "citizen": id,
            "city": c.city[i],
            "home": c.home[i],
            "work": c.work_of(id as u32),
            "class": class,
            "wealth_cents": c.wealth_cents[i],
            "state": state,
            "location": c.location[i],
            "purpose": purpose_from_u8(c.purpose[i]),
            "travel_mode": c.travel_mode(id as u32, &self.rules.modes),
            "next_event": {"tick": c.next_tick[i], "kind": next},
        }))
    }

    fn q_money_supply(&self) -> Value {
        let mut firms = Cents::ZERO;
        let mut manufacturers = Cents::ZERO;
        let mut upkeep = Cents::ZERO;
        let mut mint = Cents::ZERO;
        for (account, amount) in &self.state.ledger.balances {
            match account {
                Account::Firm(_) => firms += *amount,
                Account::Manufacturer(_) => manufacturers += *amount,
                Account::Upkeep => upkeep += *amount,
                Account::Mint => mint += *amount,
                Account::Citizen(_) => {}
            }
        }
        let citizens: i64 = self.state.citizens.wealth_cents.iter().sum();
        json!({
            "created_cents": -mint.0,
            "firms_cents": firms,
            "manufacturers_cents": manufacturers,
            "upkeep_cents": upkeep,
            "citizens_cents": citizens,
            "balance_cents": firms.0 + manufacturers.0 + upkeep.0 + citizens + mint.0,
        })
    }
}
