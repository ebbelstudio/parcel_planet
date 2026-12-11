//! Named queries. They return views with a fixed JSON structure, never the
//! internal data. With a `viewer` firm only what that firm may see is returned.

use crate::citizens::{NextKind, State as CitizenState, purpose_from_u8};
use crate::customs::{self, Mode};
use crate::game::{Game, VehicleRecord};
use crate::score::{self, Score, WindowStats};
use crate::town::{CityStreets, RoadClass};
use content::BuildingKind;
use protocol::{Account, Cents, CityId, CountryId, FirmId};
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

pub(crate) fn arg_i64(args: &Value, name: &str) -> Result<i64, QueryError> {
    args.get(name)
        .and_then(Value::as_i64)
        .ok_or_else(|| QueryError::InvalidArgument {
            name: name.into(),
            message: "expected an integer".into(),
        })
}

pub(crate) fn arg_u64(args: &Value, name: &str) -> Result<u64, QueryError> {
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
            "firm.balance_sheet" => {
                let firm = self.firm_arg(args)?;
                if viewer.is_some_and(|v| v != firm) {
                    return Err(QueryError::NotVisible(viewer.map_or(0, |v| v.0)));
                }
                Ok(self.q_balance_sheet(firm))
            }
            "firm.ranking" => self.q_ranking(viewer, args),
            "firm.licenses" => {
                let firm = self.firm_arg(args)?;
                if viewer.is_some_and(|v| v != firm) {
                    return Err(QueryError::NotVisible(viewer.map_or(0, |v| v.0)));
                }
                Ok(self.q_firm_licenses(firm))
            }
            "firm.rights" => {
                let firm = self.firm_arg(args)?;
                if viewer.is_some_and(|v| v != firm) {
                    return Err(QueryError::NotVisible(viewer.map_or(0, |v| v.0)));
                }
                Ok(self.q_firm_rights(firm))
            }
            "customs.rates" => Ok(self.q_customs_rates()),
            "lot.preview" => self.q_lot_preview(viewer, args),
            "firm.lots" => {
                let firm = self.firm_arg(args)?;
                Ok(self.q_firm_lots(firm))
            }
            "customs.plan" => self.q_customs_plan(args),
            "city.list" => Ok(json!({
                "cities": self.state.cities.iter().map(|c| {
                    let ci = c.id.index();
                    let t = self.local.time(&self.rules.clock, ci, self.state.tick);
                    json!({
                        "city": c.id, "country": c.country, "name": c.name,
                        "population": c.population, "face": c.center.face,
                        "x": c.center.x_m, "y": c.center.y_m,
                        "utc_offset_minutes": self.local.offset_minutes(ci),
                        "grid_origin": {
                            "x_dm": self.land.origin(ci as u8).x_dm,
                            "y_dm": self.land.origin(ci as u8).y_dm,
                        },
                        "local": { "day": t.day, "weekday": t.weekday, "hour": t.hour, "minute": t.minute },
                        "local_minute": u32::from(t.hour) * 60 + u32::from(t.minute),
                    })
                }).collect::<Vec<_>>()
            })),
            "country.list" => Ok(self.q_countries()),
            "terrain.sample" => {
                let (face, x, y) = self.point_args(args)?;
                let terrain = self.terrain();
                let s = terrain.sample(face, x, y);
                let inland = terrain.coast.inland_m(face, x, y);
                Ok(json!({
                    "height_dm": s.height_dm,
                    "water_dm": s.water_dm,
                    "ground": s.ground.as_str(),
                    "biome": terrain.biome_at(face, x, y).id,
                    "sea": inland <= 0,
                    "inland_m": inland.clamp(-1_000_000, 1_000_000),
                }))
            }
            "world.globe" => self.q_globe(args),
            "grid.info" => Ok(self.q_grid_info()),
            "grid.cell" => self.q_grid_cell(args),
            "blueprint.parcels" => Ok(self.q_blueprint_parcels()),
            "blueprint.lots" => self.q_blueprint_lots(viewer, args),
            "blueprint.check" => self.q_blueprint_check(viewer, args),
            "world.countries" => Ok(self.q_world_countries()),
            "world.borders" => self.q_borders(args),
            "world.network" => self.q_network(args),
            "world.route" => self.q_route(args),
            "world.facilities" => self.q_facilities(args),
            "world.charts" => Ok(self.q_charts()),
            "world.locate" => self.q_locate(args),
            "world.tile" => self.q_tile(args),
            "terrain.patch" => self.q_terrain_patch(args),
            "terrain.scatter" => self.q_terrain_scatter(args),
            "terrain.rivers" => {
                let city = match args.get("city") {
                    None | Some(Value::Null) => None,
                    Some(_) => Some(self.city_arg(args)?),
                };
                Ok(json!({
                    "rivers": self.state.rivers.iter()
                        .filter(|r| city.is_none_or(|c| r.city.0 == c))
                        .map(|r| json!({
                            "city": r.city, "face": r.face, "width_m": r.width_m, "points": r.points,
                        }))
                        .collect::<Vec<_>>()
                }))
            }
            "city.streets" => {
                let city = self.city_arg(args)?;
                let st = &self.state.streets[city as usize];
                let sg = &self.worldgen().streets;
                let widths: Vec<u32> = [RoadClass::Lane, RoadClass::Street, RoadClass::Main]
                    .iter()
                    .map(|&c| CityStreets::width_dm(sg, c))
                    .collect();
                Ok(json!({
                    "city": city,
                    "face": st.face,
                    "square": st.square,
                    "centre_radius_dm": st.centre_radius_dm,
                    "parks": st.parks,
                    "width_dm": {"lane": widths[0], "street": widths[1], "main": widths[2]},
                    "nodes": st.nodes.iter().map(|n| [n.x_dm, n.y_dm]).collect::<Vec<_>>(),
                    "segments": st.segments,
                }))
            }
            "city.plots" => {
                let city = self.city_arg(args)?;
                let st = &self.state.streets[city as usize];
                Ok(json!({
                    "city": city,
                    "face": st.face,
                    "plots": st.plots.iter().enumerate().map(|(i, p)| {
                        let mut v = json!(p);
                        v["id"] = json!(i);
                        v["outline"] = json!(p.corners());
                        v
                    }).collect::<Vec<_>>(),
                }))
            }
            "city.blocks" => {
                let city = self.city_arg(args)?;
                let st = &self.state.streets[city as usize];
                Ok(json!({
                    "city": city,
                    "face": st.face,
                    "blocks": st.blocks.iter().enumerate().map(|(i, b)| {
                        let mut v = json!(b);
                        v["id"] = json!(i);
                        let wg = self.worldgen();
                        let seed = self.state.settings.seed;
                        if let Some(park) =
                            b.park(seed, u32::from(city), i as u32, &wg.streets, wg.build_grid.module_m)
                        {
                            v["park"] = json!(park);
                        }
                        v
                    }).collect::<Vec<_>>(),
                }))
            }
            "port.list" => Ok(json!({ "ports": self.state.ports })),
            "weather.at" => {
                let (face, x, y) = self.point_args(args)?;
                Ok(json!(self.terrain().weather_at(
                    face,
                    x,
                    y,
                    self.game_second()
                )))
            }
            "weather.storms" => {
                let (face, _, _) =
                    self.point_args(&json!({"face": args.get("face"), "x": 0, "y": 0}))?;
                Ok(json!({ "storms": self.terrain().storms_at(face, self.game_second()) }))
            }
            "city.overview" => self.q_city_overview(arg_u64(args, "city")?),
            "city.buildings" => {
                let city = self.city_arg(args)?;
                let types: Vec<_> = self.content.buildings.keys().collect();
                Ok(json!({
                    "city": city,
                    "buildings": self.state.buildings.iter().enumerate()
                        .filter(|(_, b)| b.city.0 == city)
                        .map(|(id, b)| json!({
                            "building": id,
                            "type": types[b.type_index as usize],
                            "kind": b.kind,
                            "face": b.pos.face,
                            "x": b.pos.x_m,
                            "y": b.pos.y_m,
                            "residents": b.residents,
                            "workers": b.workers,
                        }))
                        .collect::<Vec<_>>()
                }))
            }
            "citizen.get" => self.q_citizen(arg_u64(args, "citizen")?),
            "citizen.profile" => self.q_citizen_profile(arg_u64(args, "citizen")?),
            "building.profile" => self.q_building_profile(arg_u64(args, "building")?),
            "city.cars" => self.q_city_cars(arg_u64(args, "city")?),
            "city.route" => self.q_city_route(arg_u64(args, "from")?, arg_u64(args, "to")?),
            "car.trip" => self.q_car_trip(arg_u64(args, "car")?),
            "city.traffic" => Ok(self.q_city_traffic(self.city_arg(args)?)),
            "bus.trip" => self.q_bus_trip(arg_u64(args, "bus")?),
            "city.buses" => Ok(self.q_city_buses(self.city_arg(args)?)),
            "city.lanes" => Ok(self.q_city_lanes(self.city_arg(args)?)),
            "city.sidewalks" => Ok(self.q_city_sidewalks(self.city_arg(args)?)),
            "city.parking" => Ok(self.q_city_parking(self.city_arg(args)?)),
            "city.walkers" => Ok(self.q_city_walkers(self.city_arg(args)?)),
            "junction.signals" => Ok(self.q_junction_signals(self.city_arg(args)?)),
            "citizen.walk" => self.q_citizen_walk(arg_u64(args, "citizen")?),
            "money.supply" => Ok(self.q_money_supply()),
            "perf.counts" => Ok(json!({
                "tick": self.state.tick,
                "ways_planned": {"walk": self.ways_planned[0], "bus": self.ways_planned[1], "car": self.ways_planned[2]},
                "ways_plain": {"walk": self.ways_plain[0], "bus": self.ways_plain[1], "car": self.ways_plain[2]},
                "cities": self.state.cities.len(),
                "buildings": self.state.buildings.len(),
                "citizens": self.state.citizens.len(),
                "firms": self.state.firms.len(),
                "vehicles": self.state.vehicles.len(),
                "queued_citizen_events": self.queued_events(),
                "handled_citizen_events": self.handled_citizen_events(),
                "sim_memory_bytes": self.memory_estimate(),
                "chain_sites": crate::chain::counter::counts(self),
            })),
            chain if protocol::chain::is_chain_query(chain) => {
                crate::chain::query(self, chain, viewer, args)
            }
            other => Err(QueryError::Unknown(other.to_string())),
        }
    }

    fn city_arg(&self, args: &Value) -> Result<u16, QueryError> {
        let id = arg_u64(args, "city")?;
        if id >= self.state.cities.len() as u64 {
            return Err(QueryError::NotFound { kind: "city", id });
        }
        Ok(id as u16)
    }

    fn point_args(&self, args: &Value) -> Result<(u8, i64, i64), QueryError> {
        let face = arg_u64(args, "face")?;
        if face >= self.state.cities.len() as u64 {
            return Err(QueryError::InvalidArgument {
                name: "face".into(),
                message: "face is the chart of a city: its index".into(),
            });
        }
        Ok((face as u8, arg_i64(args, "x")?, arg_i64(args, "y")?))
    }

    /// Rectangle `x, y, w, h` in metres, limited by `max_query_area_m2`.
    fn rect_args(&self, args: &Value) -> Result<(u8, i64, i64, i64, i64), QueryError> {
        let (face, x, y) = self.point_args(args)?;
        let (w, h) = (arg_u64(args, "w")?, arg_u64(args, "h")?);
        let max = self.terrain().params.max_query_area_m2;
        if w == 0 || h == 0 || w.saturating_mul(h) > max {
            return Err(QueryError::InvalidArgument {
                name: "w".into(),
                message: format!("area must be between 1 and {max} square metres"),
            });
        }
        Ok((face, x, y, w as i64, h as i64))
    }

    fn q_countries(&self) -> Value {
        json!({
            "countries": self.state.countries.iter().map(|c| {
                let biome = &self.content.biomes[&c.biome];
                json!({
                    "country": c.id,
                    "name": c.name,
                    "biome": c.biome,
                    "resources": biome.resources,
                    "favoured_industry": c.favoured_industry,
                    "cities": self.state.cities.iter().filter(|city| city.country == c.id)
                        .map(|city| city.id).collect::<Vec<_>>(),
                })
            }).collect::<Vec<_>>()
        })
    }

    /// Game country of each country of the planet; `None` where no city
    /// of the country is in this game.
    pub(crate) fn planet_countries(&self) -> Vec<Option<CountryId>> {
        let world = &self.land.world;
        let mut map = vec![None; world.lead_biome.len()];
        for c in &self.state.cities {
            let town = &world.cities[usize::from(self.land.towns[c.id.index()])];
            map[usize::from(town.country)] = Some(c.country);
        }
        map
    }

    /// Three letters per country, unique: the start of the name, then
    /// later letters in place of the third.
    fn country_codes(&self) -> Vec<String> {
        let mut codes: Vec<String> = Vec::new();
        for c in &self.state.countries {
            let letters: Vec<char> = c
                .name
                .chars()
                .filter(|ch| ch.is_alphabetic())
                .flat_map(char::to_uppercase)
                .collect();
            let pick = |third: usize| -> String {
                [0, 1, third]
                    .iter()
                    .map(|&i| letters.get(i).copied().unwrap_or('X'))
                    .collect()
            };
            let code = (2..letters.len().max(3))
                .map(pick)
                .find(|code| !codes.contains(code))
                .unwrap_or_else(|| format!("C{:02}", c.id.0 % 100));
            codes.push(code);
        }
        codes
    }

    /// Countries as the map shows them: code, colour, capital, neighbours,
    /// area, people and the postal districts of their cities.
    fn q_world_countries(&self) -> Value {
        let world = &self.land.world;
        let map = self.planet_countries();
        let codes = self.country_codes();
        let count = world.lead_biome.len().max(1) as u64;
        // Colours are dealt from the seed; every country has its own.
        let shift = crate::rng::splitmix64(self.state.settings.seed ^ 0xC0_10) % count;
        let mut area_km2 = vec![0u64; world.lead_biome.len()];
        let mut masses: Vec<std::collections::BTreeSet<u32>> =
            vec![Default::default(); world.lead_biome.len()];
        for c in 0..world.grid.cells() {
            let pc = world.country[c];
            if pc != planet::generate::NO_COUNTRY {
                area_km2[usize::from(pc)] += u64::from(world.grid.area[c]);
                masses[usize::from(pc)].insert(world.landmass[c]);
            }
        }
        let countries: Vec<Value> = self
            .state
            .countries
            .iter()
            .map(|c| {
                let pc = map
                    .iter()
                    .position(|m| *m == Some(c.id))
                    .expect("every game country is on the planet");
                let mut rank = 0;
                let mut cities = Vec::new();
                let mut capital = None;
                for (t, town) in world.cities.iter().enumerate() {
                    if usize::from(town.country) != pc {
                        continue;
                    }
                    rank += 1;
                    if let Some(city) = self.land.towns.iter().position(|&x| usize::from(x) == t) {
                        if town.capital {
                            capital = Some(city);
                        }
                        cities.push(json!({"city": city, "district": rank}));
                    }
                }
                let population: u64 = self
                    .state
                    .cities
                    .iter()
                    .filter(|city| city.country == c.id)
                    .map(|city| u64::from(city.population))
                    .sum();
                json!({
                    "country": c.id,
                    "name": c.name,
                    "code": codes[c.id.index()],
                    "colour": (pc as u64 + shift) % count,
                    "biome": c.biome,
                    "capital": capital,
                    "neighbours": world.neighbours[pc].iter()
                        .filter_map(|&n| map[usize::from(n)]).collect::<Vec<_>>(),
                    "land_masses": masses[pc].len(),
                    "area_km2": area_km2[pc] / 1000,
                    "population": population,
                    "cities": cities,
                })
            })
            .collect();
        json!({"colours": count, "countries": countries})
    }

    /// Border lines of the countries as smoothed lines on the globe.
    fn q_borders(&self, args: &Value) -> Result<Value, QueryError> {
        let level = match args.get("level") {
            None | Some(Value::Null) => 0,
            Some(_) => arg_u64(args, "level")?,
        };
        if level > 4 {
            return Err(QueryError::InvalidArgument {
                name: "level".into(),
                message: "0 (every point) to 4 (every sixteenth)".into(),
            });
        }
        let coast = args.get("coast").and_then(Value::as_bool).unwrap_or(false);
        let only = match args.get("country") {
            None | Some(Value::Null) => None,
            Some(_) => {
                let id = arg_u64(args, "country")?;
                if id >= self.state.countries.len() as u64 {
                    return Err(QueryError::NotFound {
                        kind: "country",
                        id,
                    });
                }
                Some(CountryId(id as u16))
            }
        };
        let map = self.planet_countries();
        let side = |pc: u8| match pc {
            planet::borders::SEA => json!("sea"),
            planet::borders::WILDERNESS => json!("wilderness"),
            pc => json!(map[usize::from(pc)]),
        };
        let game = |pc: u8| map.get(usize::from(pc)).copied().flatten();
        let millionths = |v: i64| v * 1_000_000 / planet::UNIT;
        let lines: Vec<Value> =
            planet::borders::border_lines(&self.land.world, level as u32, coast)
                .iter()
                .filter(|l| {
                    only.is_none_or(|c| game(l.country) == Some(c) || game(l.other) == Some(c))
                })
                .map(|l| {
                    json!({
                        "country": side(l.country),
                        "other": side(l.other),
                        "closed": l.closed,
                        "length_m": l.length_m,
                        "sections": l.sections.iter().map(|s| json!({
                            "kind": s.kind.name(),
                            "points": s.points.iter()
                                .map(|p| [millionths(p[0]), millionths(p[1]), millionths(p[2])])
                                .collect::<Vec<_>>(),
                        })).collect::<Vec<_>>(),
                    })
                })
                .collect();
        Ok(json!({"radius_m": self.land.world.grid.radius_m, "level": level, "lines": lines}))
    }

    fn mode_arg(args: &Value) -> Result<Option<planet::network::Mode>, QueryError> {
        match args.get("mode") {
            None | Some(Value::Null) => Ok(None),
            Some(v) => v
                .as_str()
                .and_then(planet::network::Mode::parse)
                .map(Some)
                .ok_or(QueryError::InvalidArgument {
                    name: "mode".into(),
                    message: "road, rail, sea or air".into(),
                }),
        }
    }

    /// A country of the planet as the game names it.
    fn net_country(&self, map: &[Option<CountryId>], pc: u8) -> Value {
        if pc == planet::generate::NO_COUNTRY {
            json!("wilderness")
        } else {
            json!(map[usize::from(pc)])
        }
    }

    /// City of the game per town of the planet.
    fn town_cities(&self) -> Vec<Option<CityId>> {
        let mut map = vec![None; self.land.world.cities.len()];
        for c in &self.state.cities {
            map[usize::from(self.land.towns[c.id.index()])] = Some(c.id);
        }
        map
    }

    fn net_node(&self, id: usize, map: &[Option<CountryId>], cities: &[Option<CityId>]) -> Value {
        use planet::network::NodeKind;
        let world = &self.land.world;
        let node = &self.land.network().nodes[id];
        let millionths = |v: i64| v * 1_000_000 / planet::UNIT;
        let d = world.grid.dirs[node.cell as usize];
        let (town, crossing) = match node.kind {
            NodeKind::Town(t) | NodeKind::Airport(t) => (Some(t), None),
            NodeKind::Crossing(x) => (None, Some(x)),
            NodeKind::Junction => (None, None),
        };
        json!({
            "id": id,
            "kind": node.kind.name(),
            "city": town.and_then(|t| cities[usize::from(t)]),
            "crossing": crossing,
            "country": self.net_country(map, node.country),
            "other": crossing.map(|x| {
                let pair = world.crossings[usize::from(x)].countries;
                self.net_country(map, if pair.0 == node.country { pair.1 } else { pair.0 })
            }),
            "wilderness": crossing.map(|x| world.crossings[usize::from(x)].wild),
            "dir": [millionths(d[0]), millionths(d[1]), millionths(d[2])],
        })
    }

    /// The public long-distance network: nodes and edges of all modes.
    fn q_network(&self, args: &Value) -> Result<Value, QueryError> {
        let mode = Self::mode_arg(args)?;
        let only = match args.get("country") {
            None | Some(Value::Null) => None,
            Some(_) => {
                let id = arg_u64(args, "country")?;
                if id >= self.state.countries.len() as u64 {
                    return Err(QueryError::NotFound {
                        kind: "country",
                        id,
                    });
                }
                Some(CountryId(id as u16))
            }
        };
        let with_points = args.get("points").and_then(Value::as_bool).unwrap_or(true);
        let world = &self.land.world;
        let net = self.land.network();
        let map = self.planet_countries();
        let cities = self.town_cities();
        let game = |pc: u8| map.get(usize::from(pc)).copied().flatten();
        let millionths = |v: i64| v * 1_000_000 / planet::UNIT;
        let mut used = vec![false; net.nodes.len()];
        let edges: Vec<Value> = net
            .edges
            .iter()
            .enumerate()
            .filter(|(_, e)| mode.is_none_or(|m| m == e.mode))
            .filter(|(_, e)| only.is_none_or(|c| e.countries.iter().any(|&pc| game(pc) == Some(c))))
            .map(|(i, e)| {
                used[usize::from(e.from)] = true;
                used[usize::from(e.to)] = true;
                let class = (e.mode == planet::network::Mode::Road).then_some(if e.expressway {
                    "expressway"
                } else {
                    "highway"
                });
                let mut edge = json!({
                    "id": i,
                    "mode": e.mode.name(),
                    "class": class,
                    "from": e.from,
                    "to": e.to,
                    "length_m": e.length_m,
                    "minutes": (net.seconds(e) + 59) / 60,
                    "crosses_border": e.countries.len() > 1,
                    "countries": e.countries.iter()
                        .map(|&pc| self.net_country(&map, pc)).collect::<Vec<_>>(),
                });
                if with_points {
                    edge["points"] = e
                        .path
                        .iter()
                        .map(|&c| {
                            let d = world.grid.dirs[c as usize];
                            json!([millionths(d[0]), millionths(d[1]), millionths(d[2])])
                        })
                        .collect();
                }
                edge
            })
            .collect();
        let nodes: Vec<Value> = (0..net.nodes.len())
            .filter(|&i| used[i])
            .map(|i| self.net_node(i, &map, &cities))
            .collect();
        let checks: serde_json::Map<String, Value> = net
            .checks
            .list()
            .into_iter()
            .map(|(name, ok)| (name.to_string(), json!(ok)))
            .collect();
        Ok(json!({
            "radius_m": world.grid.radius_m,
            "nodes": nodes,
            "edges": edges,
            "promises": checks,
        }))
    }

    /// Fastest route between two cities over the public network.
    fn q_route(&self, args: &Value) -> Result<Value, QueryError> {
        let mode = Self::mode_arg(args)?;
        let mut ends = [0u16; 2];
        for (end, name) in ends.iter_mut().zip(["from", "to"]) {
            let id = arg_u64(args, name)?;
            if id >= self.state.cities.len() as u64 {
                return Err(QueryError::NotFound { kind: "city", id });
            }
            *end = self.land.towns[id as usize];
        }
        let world = &self.land.world;
        let net = self.land.network();
        let Some(route) = net.route(world, ends[0], ends[1], mode) else {
            return Ok(json!({"found": false}));
        };
        let map = self.planet_countries();
        let cities = self.town_cities();
        let legs: Vec<Value> = route
            .legs
            .iter()
            .map(|&(ei, forward)| {
                let e = &net.edges[ei as usize];
                let (from, to) = if forward {
                    (e.from, e.to)
                } else {
                    (e.to, e.from)
                };
                json!({
                    "edge": ei,
                    "mode": e.mode.name(),
                    "from": from,
                    "to": to,
                    "length_m": e.length_m,
                    "minutes": (net.seconds(e) + 59) / 60,
                })
            })
            .collect();
        let borders: Vec<Value> = route
            .borders
            .iter()
            .map(|b| {
                json!({
                    "from": self.net_country(&map, b.from),
                    "to": self.net_country(&map, b.to),
                    "at": self.net_node(usize::from(b.node), &map, &cities),
                    "customs": b.customs,
                })
            })
            .collect();
        let customs = route
            .borders
            .iter()
            .find(|b| b.customs)
            .map(|b| self.net_node(usize::from(b.node), &map, &cities));
        // Expected customs along the way: checks and the one clearance
        // without a queue; the fee with a tier, the firm's shorter time and
        // its way of delivery with a firm.
        let home = self.state.cities[arg_u64(args, "from")? as usize].country;
        let path: Vec<CountryId> = std::iter::once(home)
            .chain(
                route
                    .borders
                    .iter()
                    .filter_map(|b| map.get(usize::from(b.to)).copied().flatten()),
            )
            .collect();
        let post =
            route
                .borders
                .iter()
                .find(|b| b.customs)
                .map_or(Mode::Road, |b| match net.nodes[usize::from(b.node)].kind {
                    planet::network::NodeKind::Crossing(_)
                    | planet::network::NodeKind::Junction => Mode::Road,
                    planet::network::NodeKind::Airport(_) => Mode::Air,
                    planet::network::NodeKind::Town(_) => {
                        let sea = route.legs.iter().any(|&(e, _)| {
                            net.edges[e as usize].mode == planet::network::Mode::Sea
                        });
                        if sea { Mode::Sea } else { Mode::Rail }
                    }
                });
        let tier = match args.get("tier") {
            None | Some(Value::Null) => None,
            Some(v) => Some(
                v.as_str()
                    .and_then(|t| self.content.parcel_tiers.keys().find(|k| k.as_str() == t))
                    .ok_or(QueryError::InvalidArgument {
                        name: "tier".into(),
                        message: "expected a parcel tier".into(),
                    })?,
            ),
        };
        let rights = match args.get("firm") {
            None | Some(Value::Null) => None,
            Some(_) => {
                let firm = self.firm_arg(args)?;
                Some(customs::rights(
                    &self.state.licensing,
                    firm,
                    self.home_country(firm),
                    path[path.len() - 1],
                ))
            }
        };
        let b = &self.content.balance.customs;
        let seed = self.state.settings.seed;
        let known = rights.is_some_and(|r| r.known_shipper);
        // any tier gives the same steps and minutes; the fee needs the real one
        let any = self.content.parcel_tiers.keys().next();
        let steps = tier.or(any).map_or(Vec::new(), |t| {
            customs::plan(b, seed, &path, post, t, known)
        });
        let customs_minutes: i64 = steps.iter().map(|s| i64::from(s.minutes)).sum();
        Ok(json!({
            "found": true,
            "length_m": route.length_m,
            "minutes": route.minutes,
            "transfers": route.transfers,
            "legs": legs,
            "borders": borders,
            "customs_at": customs,
            "customs": {
                "post": post,
                "minutes": customs_minutes,
                "fee_cents": tier.map(|_| steps.iter().map(|s| s.fee_cents).sum::<i64>()),
                "delivery": rights.map(|r| r.delivery),
            },
            "minutes_with_customs": route.minutes + customs_minutes,
        }))
    }

    /// Harbours, stations, airports and border crossings of the planet.
    fn q_facilities(&self, args: &Value) -> Result<Value, QueryError> {
        let kinds = ["port", "station", "airport", "crossing", "rail_crossing"];
        let kind = match args.get("kind") {
            None | Some(Value::Null) => None,
            Some(v) => Some(v.as_str().filter(|k| kinds.contains(k)).ok_or(
                QueryError::InvalidArgument {
                    name: "kind".into(),
                    message: kinds.join(", "),
                },
            )?),
        };
        let net = self.land.network();
        let map = self.planet_countries();
        let cities = self.town_cities();
        let list: Vec<Value> = net
            .facilities
            .iter()
            .filter(|f| kind.is_none_or(|k| k == f.kind.name()))
            .map(|f| {
                let mut v = self.net_node(usize::from(f.node), &map, &cities);
                v["node"] = v["id"].take();
                v["kind"] = json!(f.kind.name());
                if let Some(t) = f.town {
                    v["city"] = json!(cities[usize::from(t)]);
                }
                v["owner"] = json!("public");
                v
            })
            .collect();
        Ok(json!({"facilities": list}))
    }

    /// The planet on a grid coarse enough for a globe view.
    fn q_globe(&self, args: &Value) -> Result<Value, QueryError> {
        let n = match args.get("n") {
            None | Some(Value::Null) => 64,
            Some(_) => arg_u64(args, "n")?,
        };
        if !(8..=128).contains(&n) || n % 2 != 0 {
            return Err(QueryError::InvalidArgument {
                name: "n".into(),
                message: "even, 8 to 128 cells per face edge".into(),
            });
        }
        let n = n as usize;
        let layer = args.get("layer").and_then(Value::as_str).unwrap_or("biome");
        if !["biome", "country", "district"].contains(&layer) {
            return Err(QueryError::InvalidArgument {
                name: "layer".into(),
                message: "biome, country or district".into(),
            });
        }
        let map = self.planet_countries();
        let world = &self.land.world;
        let view = planet::Grid::new(n, world.grid.radius_m);
        let letter = planet::globe::biome_letter;
        let faces: Vec<Value> = (0..6)
            .map(|f| {
                let (mut rows, mut heights) = (Vec::new(), Vec::new());
                for j in 0..n {
                    let cells: Vec<usize> = (0..n)
                        .map(|i| world.grid.cell_of(view.dirs[f * n * n + j * n + i]) as usize)
                        .collect();
                    rows.push(
                        cells
                            .iter()
                            .map(|&c| match layer {
                                "country" => match world.country[c] {
                                    planet::generate::NO_COUNTRY => '.',
                                    pc => map[usize::from(pc)].map_or('x', |id| {
                                        char::from_digit(u32::from(id.0), 36).unwrap_or('x')
                                    }),
                                },
                                "district" => match world.district[c] {
                                    u8::MAX => '.',
                                    r => char::from_digit(u32::from(r) + 1, 36).unwrap_or('x'),
                                },
                                _ => letter(world.biome[c]),
                            })
                            .collect::<String>(),
                    );
                    heights.push(
                        cells
                            .iter()
                            .map(|&c| world.height_dm[c])
                            .collect::<Vec<_>>(),
                    );
                }
                json!({"rows": rows, "height_dm": heights})
            })
            .collect();
        let legend: std::collections::BTreeMap<String, &str> = [
            planet::Biome::Ocean,
            planet::Biome::Lake,
            planet::Biome::Ice,
            planet::Biome::Alpine,
            planet::Biome::Boreal,
            planet::Biome::Temperate,
            planet::Biome::Arid,
            planet::Biome::Tropical,
        ]
        .into_iter()
        .map(|b| (letter(b).to_string(), crate::land::biome_name(b)))
        .collect();
        let cities: Vec<Value> = self
            .state
            .cities
            .iter()
            .map(|c| {
                let town = &world.cities[usize::from(self.land.towns[c.id.index()])];
                let d = world.grid.dirs[town.cell as usize];
                let millionths = |v: i64| v * 1_000_000 / planet::UNIT;
                json!({
                    "city": c.id, "name": c.name, "country": c.country,
                    "capital": town.capital,
                    "port": self.state.ports.iter().any(|p| p.city == c.id),
                    "population": c.population,
                    "dir": [millionths(d[0]), millionths(d[1]), millionths(d[2])],
                })
            })
            .collect();
        Ok(json!({
            "n": n,
            "radius_m": world.grid.radius_m,
            "legend": legend,
            "faces": faces,
            "cities": cities,
            "countries": self.state.countries.iter().map(|c| json!({
                "country": c.id, "name": c.name, "biome": c.biome,
            })).collect::<Vec<_>>(),
        }))
    }

    /// Ground kinds as text rows, one letter per sample (`step` metres).
    fn q_terrain_patch(&self, args: &Value) -> Result<Value, QueryError> {
        let (face, x, y, w, h) = self.rect_args(args)?;
        let step = args
            .get("step")
            .and_then(Value::as_u64)
            .unwrap_or(10)
            .max(1) as i64;
        if (w / step) * (h / step) > 65_536 {
            return Err(QueryError::InvalidArgument {
                name: "step".into(),
                message: "at most 65536 samples per patch".into(),
            });
        }
        let terrain = self.terrain();
        let mut rows = Vec::new();
        let mut heights = Vec::new();
        let mut water = Vec::new();
        let mut yy = y;
        while yy < y + h {
            let mut row = String::new();
            let mut hrow = Vec::new();
            let mut wrow = Vec::new();
            let mut xx = x;
            while xx < x + w {
                let s = terrain.sample(face, xx, yy);
                row.push(s.ground.letter());
                hrow.push(s.height_dm);
                wrow.push(s.water_dm);
                xx += step;
            }
            rows.push(row);
            heights.push(hrow);
            water.push(wrow);
            yy += step;
        }
        Ok(json!({
            "step": step,
            "legend": content::Ground::ALL.iter()
                .map(|g| (g.letter().to_string(), g.as_str()))
                .collect::<std::collections::BTreeMap<_, _>>(),
            "rows": rows,
            "height_dm": heights,
            "water_dm": water,
            "sea_level_dm": crate::terrain::SEA_LEVEL_DM,
        }))
    }

    /// Scatter objects in a rectangle, without those standing on buildings.
    fn q_terrain_scatter(&self, args: &Value) -> Result<Value, QueryError> {
        let (face, x, y, w, h) = self.rect_args(args)?;
        let types: Vec<&content::Building> = self.content.buildings.values().collect();
        // Building plots touching the rectangle, as (x0, y0, x1, y1) in dm.
        let plots: Vec<(i64, i64, i64, i64)> = self
            .state
            .buildings
            .iter()
            .filter(|b| b.pos.face == face)
            .map(|b| {
                let (fw, fd) = types[b.type_index as usize].footprint_m;
                let (cx, cy) = (i64::from(b.pos.x_m) * 10, i64::from(b.pos.y_m) * 10);
                let (hw, hd) = (i64::from(fw) * 5 + 10, i64::from(fd) * 5 + 10);
                (cx - hw, cy - hd, cx + hw, cy + hd)
            })
            .filter(|p| {
                p.2 >= x * 10 && p.0 <= (x + w) * 10 && p.3 >= y * 10 && p.1 <= (y + h) * 10
            })
            .collect();
        let items: Vec<Value> = self
            .terrain()
            .scatter(face, x, y, x + w, y + h)
            .into_iter()
            .filter(|i| {
                !plots
                    .iter()
                    .any(|p| i.x_dm >= p.0 && i.x_dm <= p.2 && i.y_dm >= p.1 && i.y_dm <= p.3)
            })
            .map(
                |i| json!({"model": i.model, "x_dm": i.x_dm, "y_dm": i.y_dm, "rot_deg": i.rot_deg}),
            )
            .collect();
        Ok(json!({ "count": items.len(), "items": items }))
    }

    pub(crate) fn firm_arg(&self, args: &Value) -> Result<FirmId, QueryError> {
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

    pub(crate) fn existing_firm(&self, id: u64) -> Result<FirmId, QueryError> {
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
            "days_per_week": self.rules.clock.days_per_week,
            "speeds_ticks_per_second": self.content.balance.time.speeds_ticks_per_second,
            "sun_longitude_deg": self.local.sun_longitude_deg(self.state.tick),
            "sun_dir": self.local.sun_dir(self.state.tick),
            "seed": self.state.settings.seed,
            "content_checksum": format!("{:016x}", self.state.content_checksum),
            "cities": self.state.cities.len(),
            "citizens": self.state.citizens.len(),
            "firms": self.state.firms.len(),
        })
    }

    fn q_firm_finances(&self, firm: FirmId) -> Value {
        let f = &self.state.firms[firm.index()];
        json!({
            "firm": firm,
            "name": f.name,
            "home_city": f.home_city,
            "cash_cents": self.state.ledger.balance(&Account::Firm(firm)),
            "daily_costs_cents": self.daily_costs(firm),
        })
    }

    fn daily_costs(&self, firm: FirmId) -> i64 {
        self.state.firms[firm.index()]
            .vehicles
            .iter()
            .map(|v| {
                self.content.vehicles[&self.state.vehicles[v.index()].model]
                    .maintenance_cents_per_day
            })
            .sum()
    }

    /// Book values of a firm's vehicles: (vehicle, purchase price, book value).
    fn vehicle_values(&self, firm: FirmId) -> impl Iterator<Item = (&VehicleRecord, i64, i64)> {
        let today = self.rules.clock.day(self.state.tick);
        let economy = &self.content.balance.economy;
        self.state.firms[firm.index()]
            .vehicles
            .iter()
            .map(move |v| {
                let r = &self.state.vehicles[v.index()];
                let price = self.content.vehicles[&r.model].price_cents;
                let age = today.saturating_sub(self.rules.clock.day(r.purchased));
                (r, price, score::vehicle_value(economy, price, age))
            })
    }

    /// Company value = equity of the balance sheet: cash plus vehicles at book
    /// value minus debts (a negative cash balance until loans exist).
    pub fn company_value(&self, firm: FirmId) -> i64 {
        let cash = self.state.ledger.balance(&Account::Firm(firm)).0;
        cash + self.vehicle_values(firm).map(|(_, _, v)| v).sum::<i64>() + self.land_value(firm)
    }

    fn q_balance_sheet(&self, firm: FirmId) -> Value {
        let cash = self.state.ledger.balance(&Account::Firm(firm)).0;
        let vehicles: Vec<Value> = self
            .vehicle_values(firm)
            .map(|(r, price, value)| {
                json!({"vehicle": r.id, "model": r.model, "purchase_cents": price, "book_value_cents": value})
            })
            .collect();
        let vehicles_value: i64 = self.vehicle_values(firm).map(|(_, _, v)| v).sum();
        let land_value = self.land_value(firm);
        let assets = cash.max(0) + vehicles_value + land_value;
        let liabilities = (-cash).max(0);
        json!({
            "firm": firm,
            "name": self.state.firms[firm.index()].name,
            "day": self.rules.clock.day(self.state.tick),
            "cash_cents": cash,
            "vehicles": vehicles,
            "vehicles_value_cents": vehicles_value,
            "land_value_cents": land_value,
            "assets_cents": assets,
            "liabilities_cents": liabilities,
            "equity_cents": assets - liabilities,
            "daily_costs_cents": self.daily_costs(firm),
        })
    }

    /// Score of every firm, best first (ties: lower firm id first).
    pub fn ranking(&self) -> Vec<(FirmId, Score, WindowStats)> {
        let today = self.rules.clock.day(self.state.tick) as u32;
        let r = &self.content.balance.ranking;
        let mut all: Vec<_> = self
            .state
            .firms
            .iter()
            .map(|f| {
                let w = f.stats.window(today);
                let s = score::score(r, self.company_value(f.id), &w, f.stats.in_transit);
                (f.id, s, w)
            })
            .collect();
        all.sort_by(|a, b| b.1.total.cmp(&a.1.total).then(a.0.cmp(&b.0)));
        all
    }

    /// Top `top` places (default 3) plus the viewer's place. Other firms show
    /// only name and score; the parts are private like the finances.
    fn q_ranking(&self, viewer: Option<FirmId>, args: &Value) -> Result<Value, QueryError> {
        let top = match args.get("top") {
            None | Some(Value::Null) => 3,
            Some(_) => arg_u64(args, "top")? as usize,
        };
        let entry = |rank: usize, (firm, s, w): &(FirmId, Score, WindowStats)| {
            let f = &self.state.firms[firm.index()];
            let mut e = json!({"rank": rank, "firm": firm, "name": f.name, "score": s.total});
            if viewer.is_none_or(|v| v == *firm) {
                e["parts"] = json!({
                    "company_value_cents": self.company_value(*firm),
                    "value_points": s.value_points,
                    "delivered_points": s.delivered_points,
                    "in_transit_points": s.in_transit_points,
                    "delivered_window": w.delivered,
                    "delivered_total": f.stats.delivered_total,
                    "in_transit": f.stats.in_transit,
                    "in_transit_counted": s.counted_in_transit,
                    "pace_permille": s.pace_permille,
                    "avg_delivery_minutes": w.avg_minutes(),
                    "seconds_per_km": w.seconds_per_km(),
                });
            }
            e
        };
        let all = self.ranking();
        let own = viewer.and_then(|v| all.iter().position(|(f, _, _)| *f == v));
        let own_entry = own.map(|i| {
            let mut e = entry(i + 1, &all[i]);
            // Score of the place above: the HUD shows the way there.
            e["score_above"] = i
                .checked_sub(1)
                .map_or(Value::Null, |a| json!(all[a].1.total));
            e
        });
        Ok(json!({
            "day": self.rules.clock.day(self.state.tick),
            "window_days": self.content.balance.ranking.window_days,
            "firms": all.len(),
            "top": all.iter().take(top).enumerate().map(|(i, e)| entry(i + 1, e)).collect::<Vec<_>>(),
            "own": own_entry,
        }))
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

    /// Private cars of a city's citizens: parked at a building, or on the
    /// road with their owner (from, to, departure and arrival tick).
    fn q_city_cars(&self, id: u64) -> Result<Value, QueryError> {
        if id >= self.state.cities.len() as u64 {
            return Err(QueryError::NotFound { kind: "city", id });
        }
        let (cars, cit) = (&self.state.cars, &self.state.citizens);
        let list: Vec<Value> = (0..cars.len())
            .filter(|&car| u64::from(cit.city[cars.owner[car] as usize]) == id)
            .map(|car| {
                let owner = cars.owner[car] as usize;
                let class = ["poor", "middle", "wealthy"][cit.class[owner] as usize];
                if cars.parked_at[car] != crate::citizens::NO_BUILDING {
                    json!({
                        "car": car, "owner": owner, "class": class,
                        "parked_at": cars.parked_at[car],
                    })
                } else {
                    json!({
                        "car": car, "owner": owner, "class": class,
                        "driving": {
                            "from": cars.from[car],
                            "to": cit.location[owner],
                            "depart_tick": cars.depart_tick[car],
                            "arrival_tick": cit.next_tick[owner],
                        },
                    })
                }
            })
            .collect();
        Ok(json!({ "city": id, "cars": list }))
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
            "travel_mode": self.way_mode(id as u32),
            "car": c.car_of(id as u32),
            "next_event": {"tick": c.next_tick[i], "kind": next},
        }))
    }

    /// What the view shows of a selected citizen: name, home, work, class,
    /// what they do now. Parcels and loyalty are `null` until the game has
    /// shipments and brand loyalty (`missing` names them).
    fn q_citizen_profile(&self, id: u64) -> Result<Value, QueryError> {
        let c = &self.state.citizens;
        if id as usize >= c.len() {
            return Err(QueryError::NotFound { kind: "citizen", id });
        }
        let i = id as usize;
        let (given, family) = crate::citizens::name_of(self.state.settings.seed, self.worldgen(), id as u32);
        let place = |b: u32| self.building_place(b);
        let state = match CitizenState::from_u8(c.state[i]) {
            CitizenState::AtHome => "at_home",
            CitizenState::AtWork => "at_work",
            CitizenState::AtShop => "at_shop",
            CitizenState::Travelling => "travelling",
        };
        let class = ["poor", "middle", "wealthy"][c.class[i] as usize];
        let sex = if crate::citizens::is_female(id as u32) { "female" } else { "male" };
        Ok(json!({
            "citizen": id,
            "given_name": given,
            "family_name": family,
            "sex": sex,
            "class": class,
            "home": place(c.home[i]),
            "work": c.work_of(id as u32).map(place),
            "state": state,
            "purpose": purpose_from_u8(c.purpose[i]),
            "travel_mode": c.travel_mode(id as u32, &self.rules.modes),
            "car": c.car_of(id as u32),
            "parcels": Value::Null,
            "loyalty": Value::Null,
            "missing": ["parcels", "loyalty"],
        }))
    }

    /// A building as the panels show it: type, name key, kind, city and
    /// its address (street name, class, house number; null off a street).
    fn building_place(&self, b: u32) -> Value {
        let building = &self.state.buildings[b as usize];
        let ty = self.content.buildings.keys().nth(building.type_index as usize).expect("type index");
        let address = self.addresses[building.city.index()]
            .of_plot(building.plot)
            .map(|(street, number)| json!({"street": street.name, "class": street.class, "number": number}));
        json!({
            "building": b,
            "type": ty,
            "name_key": self.content.buildings[ty].name_key,
            "kind": building.kind,
            "city": building.city,
            "city_name": self.state.cities[building.city.index()].name,
            "address": address,
        })
    }

    /// A building with the citizens who live or work there, by name.
    fn q_building_profile(&self, id: u64) -> Result<Value, QueryError> {
        if id as usize >= self.state.buildings.len() {
            return Err(QueryError::NotFound { kind: "building", id });
        }
        let b = id as u32;
        let c = &self.state.citizens;
        let (seed, wg) = (self.state.settings.seed, self.worldgen());
        let person = |i: usize| {
            let (given, family) = crate::citizens::name_of(seed, wg, i as u32);
            let class = ["poor", "middle", "wealthy"][c.class[i] as usize];
            json!({"citizen": i, "given_name": given, "family_name": family, "class": class})
        };
        let residents: Vec<Value> = (0..c.len()).filter(|&i| c.home[i] == b).map(person).collect();
        let workers: Vec<Value> = (0..c.len()).filter(|&i| c.work[i] == b).map(person).collect();
        let building = &self.state.buildings[id as usize];
        let mut v = self.building_place(b);
        v["residents_max"] = json!(building.residents);
        v["jobs"] = json!(building.workers);
        v["residents"] = json!(residents);
        v["workers"] = json!(workers);
        Ok(v)
    }

    fn q_firm_licenses(&self, firm: FirmId) -> Value {
        let home = self.home_country(firm);
        let day = self.rules.clock.day(self.state.tick) as u32;
        let lic = &self.state.licensing;
        let countries: Vec<Value> = self
            .state
            .countries
            .iter()
            .map(|c| {
                if c.id == home {
                    return json!({"country": c.id, "status": "home"});
                }
                let open = lic.open.contains(&c.id);
                match lic.get(firm, c.id) {
                    Some(l) if l.active => json!({
                        "country": c.id, "status": "licensed",
                        "bought_day": l.bought_day, "next_fee_day": l.next_fee_day,
                        "missed_fees": l.missed_fees,
                        "warnings": l.warnings.iter().map(|(d, i)| json!({"day": d, "issue": i})).collect::<Vec<_>>(),
                        "revocations": l.revocations,
                    }),
                    Some(l) => json!({
                        "country": c.id,
                        "status": if !open { "closed" } else if l.locked_until_day > day { "locked" } else { "available" },
                        "revocations": l.revocations, "locked_until_day": l.locked_until_day,
                        "price_cents": crate::license::price_cents(&self.content.balance.licenses, l.revocations),
                    }),
                    None => json!({
                        "country": c.id,
                        "status": if open { "available" } else { "closed" },
                        "revocations": 0,
                        "price_cents": crate::license::price_cents(&self.content.balance.licenses, 0),
                    }),
                }
            })
            .collect();
        json!({"firm": firm, "day": day, "countries": countries})
    }

    fn q_firm_rights(&self, firm: FirmId) -> Value {
        let home = self.home_country(firm);
        let countries: Vec<Value> = self
            .state
            .countries
            .iter()
            .map(|c| {
                let r = customs::rights(&self.state.licensing, firm, home, c.id);
                json!({
                    "country": c.id, "standing": r.standing,
                    "transit": r.transit, "handling": r.handling,
                    "own_terminal": r.own_terminal, "known_shipper": r.known_shipper,
                    "delivery": r.delivery,
                })
            })
            .collect();
        json!({"firm": firm, "countries": countries})
    }

    fn q_customs_rates(&self) -> Value {
        let b = &self.content.balance.customs;
        let seed = self.state.settings.seed;
        let mut tiers: Vec<_> = self.content.parcel_tiers.values().collect();
        tiers.sort_by_key(|t| t.order);
        let countries: Vec<Value> = self
            .state
            .countries
            .iter()
            .map(|c| {
                json!({
                    "country": c.id,
                    "rate_permille": customs::rate_permille(b, seed, c.id),
                    "fees": tiers.iter().map(|t| json!({
                        "tier": t.id,
                        "fee_cents": customs::fee_cents(b, seed, c.id, &t.id),
                    })).collect::<Vec<_>>(),
                })
            })
            .collect();
        json!({
            "posts": Mode::ALL.iter().map(|m| json!({
                "mode": m,
                "clearance_minutes": m.clearance_minutes(b),
                "public_per_hour": m.per_hour(b),
            })).collect::<Vec<_>>(),
            "transit_check_minutes": b.transit_check_minutes,
            "known_shipper_time_permille": b.trusted_time_permille,
            "inspect_permille": b.inspect_permille,
            "countries": countries,
        })
    }

    /// Customs steps of one shipment along a path of countries.
    fn q_customs_plan(&self, args: &Value) -> Result<Value, QueryError> {
        let invalid = |name: &str, message: &str| QueryError::InvalidArgument {
            name: name.into(),
            message: message.into(),
        };
        let path = args
            .get("path")
            .and_then(Value::as_array)
            .filter(|p| !p.is_empty())
            .ok_or_else(|| invalid("path", "expected a list of countries, origin first"))?
            .iter()
            .map(|v| match v.as_u64() {
                Some(id) if id < self.state.countries.len() as u64 => Ok(CountryId(id as u16)),
                Some(id) => Err(QueryError::NotFound {
                    kind: "country",
                    id,
                }),
                None => Err(invalid("path", "expected country ids")),
            })
            .collect::<Result<Vec<_>, _>>()?;
        let mode = args
            .get("mode")
            .and_then(Value::as_str)
            .and_then(Mode::parse)
            .ok_or_else(|| invalid("mode", "expected road, rail, sea or air"))?;
        let tier = args
            .get("tier")
            .and_then(Value::as_str)
            .and_then(|t| self.content.parcel_tiers.keys().find(|k| k.as_str() == t))
            .ok_or_else(|| invalid("tier", "expected a parcel tier"))?;
        let dest = path[path.len() - 1];
        let rights = match args.get("firm") {
            None | Some(Value::Null) => None,
            Some(_) => {
                let firm = self.firm_arg(args)?;
                Some(customs::rights(
                    &self.state.licensing,
                    firm,
                    self.home_country(firm),
                    dest,
                ))
            }
        };
        let b = &self.content.balance.customs;
        let known = rights.is_some_and(|r| r.known_shipper);
        let steps = customs::plan(b, self.state.settings.seed, &path, mode, tier, known);
        Ok(json!({
            "mode": mode,
            "tier": tier,
            "minutes": steps.iter().map(|s| u64::from(s.minutes)).sum::<u64>(),
            "fee_cents": steps.iter().map(|s| s.fee_cents).sum::<i64>(),
            "delivery": rights.map(|r| r.delivery),
            "steps": steps.iter().map(|s| json!({
                "country": s.country, "kind": s.kind,
                // a truck is checked at the road crossing, the others where they arrive
                "post": mode,
                "minutes": s.minutes, "fee_cents": s.fee_cents,
            })).collect::<Vec<_>>(),
        }))
    }

    fn q_money_supply(&self) -> Value {
        let mut firms = Cents::ZERO;
        let mut manufacturers = Cents::ZERO;
        let mut upkeep = Cents::ZERO;
        let mut mint = Cents::ZERO;
        let mut countries = Cents::ZERO;
        let mut landlords = Cents::ZERO;
        let mut businesses = Cents::ZERO;
        for (account, amount) in &self.state.ledger.balances {
            match account {
                Account::Firm(_) => firms += *amount,
                Account::Manufacturer(_) => manufacturers += *amount,
                Account::Upkeep => upkeep += *amount,
                Account::Mint => mint += *amount,
                Account::Country(_) => countries += *amount,
                Account::Landlord(_) => landlords += *amount,
                Account::Business(_) => businesses += *amount,
                Account::Citizen(_) => {}
            }
        }
        let citizens: i64 = self.state.citizens.wealth_cents.iter().sum();
        json!({
            "created_cents": -mint.0,
            "firms_cents": firms,
            "manufacturers_cents": manufacturers,
            "upkeep_cents": upkeep,
            "countries_cents": countries,
            "landlords_cents": landlords,
            "businesses_cents": businesses,
            "citizens_cents": citizens,
            "balance_cents": firms.0 + manufacturers.0 + upkeep.0 + countries.0 + landlords.0
                + businesses.0 + citizens + mint.0,
        })
    }
}
