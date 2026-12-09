//! Catalog of all commands, events and queries with example JSON.
//!
//! `docs/katalog.md` is generated from this module by the test
//! `catalog_file_is_current` (run with `UPDATE_CATALOG=1` to rewrite it).

use crate::command::{Command, LotRect, ServiceRef};
use crate::event::{Account, CitizenActivity, Event, LicenseIssue, MoneyReason, TravelMode};
use crate::ids::*;
use crate::reject::RejectCode;
use crate::units::{Cents, Tick};

/// A query known to the simulation.
pub struct QueryInfo {
    /// Name without the `query.` prefix used by the test interface.
    pub name: &'static str,
    pub description: &'static str,
    pub example_args: &'static str,
}

/// All queries. Every query takes an optional `viewer` firm: with a viewer the
/// result only contains what that firm may see; without one (tests, replays,
/// tools) everything is visible.
pub const QUERIES: &[QueryInfo] = &[
    QueryInfo {
        name: "world.summary",
        description: "Tick, game time, number of cities, citizens and firms.",
        example_args: r#"{}"#,
    },
    QueryInfo {
        name: "firm.finances",
        description: "Cash and running costs of a firm.",
        example_args: r#"{"firm": 0}"#,
    },
    QueryInfo {
        name: "firm.vehicles",
        description: "Vehicles owned by a firm.",
        example_args: r#"{"firm": 0}"#,
    },
    QueryInfo {
        name: "firm.prices",
        description: "Chosen price tier per service of a firm.",
        example_args: r#"{"firm": 0}"#,
    },
    QueryInfo {
        name: "firm.balance_sheet",
        description: "Balance sheet of a firm: cash, vehicles at book value, assets, debts, equity (= company value) and running costs. Private to the firm.",
        example_args: r#"{"firm": 0}"#,
    },
    QueryInfo {
        name: "firm.ranking",
        description: "Firm ranking by score (company value, deliveries of the last days, shipments in transit, pace by distance): the best `top` places (default 3) and the viewer's own place. Score parts only for the viewer.",
        example_args: r#"{"viewer": 0, "top": 3}"#,
    },
    QueryInfo {
        name: "firm.licenses",
        description: "Postal licences of a firm per country: home or bought, fee due day, unpaid fees, warnings, revocations and lockout.",
        example_args: r#"{"firm": 0}"#,
    },
    QueryInfo {
        name: "firm.rights",
        description: "What a firm may do per country: standing (home, licensed, revoked, foreign), passing through, handling, own terminals, known shipper at customs, and delivery (own, handover to the state post, no_route). Private to the firm.",
        example_args: r#"{"firm": 0}"#,
    },
    QueryInfo {
        name: "customs.rates",
        description: "Customs values: clearance time and public throughput per kind of post (road crossing, station, harbour, airport), transit check, and per country its rate and the fee per parcel tier.",
        example_args: r#"{}"#,
    },
    QueryInfo {
        name: "customs.plan",
        description: "Customs steps of one shipment along a path of countries (origin first, destination last) by road, rail, sea or air: transit checks and the one clearance with minutes and fee. With a firm: its shorter time as a known shipper and how the shipment is delivered at the destination.",
        example_args: r#"{"path": [0, 1], "mode": "road", "tier": "m", "firm": 0}"#,
    },
    QueryInfo {
        name: "city.list",
        description: "All cities with country, population and position: face is the chart of the city (its own index), x and y metres east and north of its anchor. grid_origin is the city's origin on the building grid (grid decimetres, on a 32-m line): local points of the city count from there.",
        example_args: r#"{}"#,
    },
    QueryInfo {
        name: "country.list",
        description: "Countries with biome, resources, favoured industry and cities.",
        example_args: r#"{}"#,
    },
    QueryInfo {
        name: "world.globe",
        description: "The planet for a globe view: n cells per cube face edge (8 to 128, default 64), radius, per face text rows with one letter per biome (legend; with layer=\"country\" the country number, with layer=\"district\" the digit of the postal district, a dot outside the countries) and heights in dm, in the order of the planet grid (face, row, column); cities with their direction from the planet centre in millionths; countries with their lead biome.",
        example_args: r#"{"n": 32}"#,
    },
    QueryInfo {
        name: "grid.info",
        description: "The global building grid of the planet (docs/konzepte/bauraster.md): radius, rows per quarter meridian, module, tolerance, column multiple, meridians, seam rows, first ice row, snapping steps in grid decimetres, seam rows south to north and every band (0 at the equator, positive north) with its rows, latitudes in millionths of a degree, columns, cell width at its first and last row per million of the module and whether it is ice.",
        example_args: r#"{}"#,
    },
    QueryInfo {
        name: "grid.cell",
        description: "One position on the building grid, given as x_dm/y_dm (grid decimetres), row/col, lat_udeg/lon_udeg or point_mm (a point in space, millimetres from the planet centre): position, row, column, band, its columns, whether it can be built on, cell width per million of the module, real cell size in mm, rows to the seam south and north, latitude and longitude in millionths of a degree, time zone, the meridian it lies on, the point on the sphere in mm and the position snapped to the fine, cell, block and large steps; with w_dm and h_dm also whether that rectangle can be built on (rect: null, \"size\", \"ice\", \"off_planet\" or the seam row).",
        example_args: r#"{"lat_udeg": 48000000, "lon_udeg": 11000000, "w_dm": 640, "h_dm": 320}"#,
    },
    QueryInfo {
        name: "blueprint.parcels",
        description: "Standard plots for blueprints: id, text key, size in cells and metres, and an empty blueprint of each (one area, no parts) to start from.",
        example_args: r#"{}"#,
    },
    QueryInfo {
        name: "blueprint.lots",
        description: "Blueprints of a firm's bought lots (lot: only that one) as text: per lot one area per rectangle, anchored at the south-west corner (x_m, y_m from the city's grid origin), and problems; a lot over a seam keeps its anchor row and pastes only there. name sets the blueprints' name. Only the owner sees them.",
        example_args: r#"{"firm": 0, "name": "my depot"}"#,
    },
    QueryInfo {
        name: "blueprint.check",
        description: "Checks a blueprint (text) at x_m/y_m in a city, turned by rot quarter turns counter-clockwise and mirrored east-west with mirror: text (ok, syntax, checksum, invalid with problems), turn (multi_band: a blueprint over a seam cannot turn), anchor snapped to the cell, grid problems per area (seam with row, ice, off_planet, size, band), parts that are unknown or of the wrong size, with firm the cells that lie off that firm's lots in the city, and the placed areas and parts as grid rectangles. ok=true means it can be pasted there.",
        example_args: r#"{"city": 0, "x_m": 64, "y_m": 32, "rot": 1, "blueprint": "..."}"#,
    },
    QueryInfo {
        name: "world.countries",
        description: "Countries for maps: name, three-letter code, colour index (0 to colours-1, dealt from the seed), lead biome, capital city, neighbours with a land border, number of land masses, area, population and cities with the digit of their postal district.",
        example_args: r#"{}"#,
    },
    QueryInfo {
        name: "world.borders",
        description: "Border lines of the countries on the globe: per line the country, the other side (country, \"wilderness\" or with coast=true \"sea\"; null for a country without a city in this game), whether it is closed, its length and sections by kind (river, ridge, open, coast, wilderness) with points as directions from the planet centre in millionths. level 0 keeps every point, each further level (up to 4) every second of the one before; country limits the lines to one country.",
        example_args: r#"{"level": 2, "coast": false}"#,
    },
    QueryInfo {
        name: "world.network",
        description: "The public long-distance network of the planet: nodes (town, junction, crossing, airport; with city, country, at a crossing the other country and whether it is a checkpoint at the edge of the wilderness, and direction from the planet centre in millionths) and edges (mode road, rail, sea or air; road class expressway or highway; length, travel minutes, the countries along the way, whether a border is crossed, points along the way, none for air routes on the great circle), and the promises of the network with whether each holds. mode and country limit the edges, points=false leaves the lines out.",
        example_args: r#"{"mode": "rail", "points": false}"#,
    },
    QueryInfo {
        name: "world.route",
        description: "Fastest route between two cities over the public network. Without mode any means of transport; road: roads only; rail, sea or air: that mode carries the shipment and roads feed it. Gives found, length, travel minutes without handling and customs, changes of mode, the legs, every change of country with the node where it is checked, and customs_at: the node where customs are due (the crossing on the road, else the station, harbour or airport of arrival in the country of destination; null within a country). customs gives the expected time at the border without a queue (transit checks and the one clearance) and the kind of post; with tier also the fee, with firm its shorter time as a known shipper and how the shipment is delivered (own, handover, no_route). minutes_with_customs adds that time to the travel time.",
        example_args: r#"{"from": 0, "to": 1, "mode": "road"}"#,
    },
    QueryInfo {
        name: "world.facilities",
        description: "Harbours, stations, airports, road crossings and rail crossings of the planet with node, city, country (other: the second country of a crossing), direction and owner. kind limits the list.",
        example_args: r#"{"kind": "airport"}"#,
    },
    QueryInfo {
        name: "world.charts",
        description: "Where every city lies on the building grid of the globe: origin (grid decimetres, on a 32-m line), band, row and col of the origin, rows_to_seam south and north, row_factor_ppm (width of a grid decimetre east in this row), lat_udeg, lon_udeg, time_zone, point_mm (the origin in space, millimetres from the planet centre; +z is north, +x the zero meridian), half_m (the ground of the city reaches this far east and north) and the footprint of the town: radius of the built streets and of the planned ones around the origin, and the convex outline of the built streets as local points (dm from the origin) and as grid positions. A local point (x, y) lies on the grid at origin + (x, y) inside the band of the origin. blend_m is the band around a city's ground over which it runs out into the ground of the globe.",
        example_args: r#"{}"#,
    },
    QueryInfo {
        name: "world.locate",
        description: "A point on the globe, both ways: with city, x_dm and y_dm a local point of that city (grid decimetres from its origin), with point_mm any point in space (millimetres from the planet centre; only its direction counts). Gives the grid position, the direction in millionths, the point at sea level (point_mm) and on the ground (surface_mm), height, water level, ground kind, biome and country there, and chart: the city whose ground reaches the point with the local point (x_dm, y_dm), whether it lies inside that ground, and the share of the city's ground in thousandths (below 1000 in the band around it); null away from all cities.",
        example_args: r#"{"city": 0, "x_dm": 1200, "y_dm": -400}"#,
    },
    QueryInfo {
        name: "world.tile",
        description: "Ground of the planet on one terrain tile: level cuts a cube face into 2^level by 2^level tiles (0 to 14), x and y pick the tile along the two face axes, n is the number of steps per tile edge (2 to 64, a power of two, default 32). Gives (n+1) rows of (n+1) corner values along the first axis: height_dm, water_dm (water surface, null on dry ground), ground (one letter per kind as in terrain.patch) and biome (letters of world.globe), and the cities whose ground or its band the tile touches. A corner lies at the direction normal + u·tan(a·π/4) + v·tan(b·π/4), with a and b running over span.u and span.v in equal steps, divided by span.of; dirs=true adds these directions in millionths. Corners shared with neighbouring tiles, with other levels and across cube edges carry the same values. On a city's ground the values are those of terrain.sample.",
        example_args: r#"{"face": 0, "level": 3, "x": 2, "y": 5, "n": 16}"#,
    },
    QueryInfo {
        name: "terrain.sample",
        description: "Height (dm), ground kind and biome at a point (face is the chart of a city, x and y in metres east and north of its anchor), the water level over river beds, lake floors and the sea floor (water_dm, else null), whether it is sea or lake and how far from their shore (inland_m, negative on the water, capped at about 500).",
        example_args: r#"{"face": 0, "x": 120, "y": -40}"#,
    },
    QueryInfo {
        name: "terrain.patch",
        description: "Ground kinds as text rows (one letter per sample) and heights for a rectangle; sea level is sea_level_dm, land lies above it, the sea floor below. water_dm gives the water surface per sample (null on dry ground): rivers and lakes have their own level.",
        example_args: r#"{"face": 0, "x": -200, "y": -200, "w": 400, "h": 400, "step": 20}"#,
    },
    QueryInfo {
        name: "terrain.scatter",
        description: "Scatter objects (model, position in dm, rotation) in a rectangle, without those on building plots.",
        example_args: r#"{"face": 0, "x": -100, "y": -100, "w": 200, "h": 200}"#,
    },
    QueryInfo {
        name: "terrain.rivers",
        description: "River pieces as point lines (metres on the chart of their city) with width, optionally of one city. Beds and banks are part of the terrain.",
        example_args: r#"{"city": 0}"#,
    },
    QueryInfo {
        name: "city.streets",
        description: "Street network of a city: nodes (dm), segments with class (lane, street, main), usage (street, pedestrian, estate), bridge, growth stage and whether built; square, parks and road widths.",
        example_args: r#"{"city": 0}"#,
    },
    QueryInfo {
        name: "city.plots",
        description: "Plots of a city: outline as four corners along the street (dm; front start, front end, back end, back start), block, yard (garden, garage, parking, paved), access for cars to a garage or parking in the yard (none, drive beside the house, passage through the house), centre and size of the rectangle on the front, direction the front faces, front garden, house area and the house standing there, building, growth stage, parking spaces for staff and customers in the yard of a business (stalls).",
        example_args: r#"{"city": 0}"#,
    },
    QueryInfo {
        name: "city.blocks",
        description: "Blocks of a city, the areas enclosed by streets: kind (housing, market, park, green, square), whether central, area and outline (dm). A park carries `park`: its kind (meadow, playground, fountain) and its entrances (x_dm, y_dm on the edge of its land, side s/e/n/w, or sw/se/ne/nw at a cut corner).",
        example_args: r#"{"city": 0}"#,
    },
    QueryInfo {
        name: "port.list",
        description: "Sea ports: city, country, shore position, direction out to sea and distance from the city centre.",
        example_args: r#"{}"#,
    },
    QueryInfo {
        name: "weather.at",
        description: "Weather now at a point: wind force in Beaufort, direction the wind comes from in degrees, precipitation 0 to 3.",
        example_args: r#"{"face": 0, "x": 120, "y": -40}"#,
    },
    QueryInfo {
        name: "weather.storms",
        description: "Storm cells now active on the chart of a city (face): centre in metres, radius, heading and speed.",
        example_args: r#"{"face": 0}"#,
    },
    QueryInfo {
        name: "city.overview",
        description: "Population, jobs, buildings and trips of one city.",
        example_args: r#"{"city": 0}"#,
    },
    QueryInfo {
        name: "city.buildings",
        description: "Every building of one city: id, type, kind, position, residents and workers.",
        example_args: r#"{"city": 0}"#,
    },
    QueryInfo {
        name: "citizen.get",
        description: "One citizen: home, workplace, class, wealth, location, own car and next planned event.",
        example_args: r#"{"citizen": 0}"#,
    },
    QueryInfo {
        name: "citizen.profile",
        description: "What the view shows of a selected citizen: given and family name, sex, class, home and workplace (type, name key, city, address), what they do now, own car; parcels and loyalty stay null until shipments and brand loyalty exist (listed in missing).",
        example_args: r#"{"citizen": 0}"#,
    },
    QueryInfo {
        name: "building.profile",
        description: "What the view shows of a selected building: type, name key, city, address (street name, class, house number) and the citizens who live and work there by name.",
        example_args: r#"{"building": 0}"#,
    },
    QueryInfo {
        name: "city.cars",
        description: "Private cars of a city: owner, wealth class, and the building where each is parked or the trip it is on.",
        example_args: r#"{"city": 0}"#,
    },
    QueryInfo {
        name: "city.route",
        description: "Fastest road route by car between two buildings of one city: lanes, waypoints in dm on the right-hand lane, length and free-flow time.",
        example_args: r#"{"from": 0, "to": 1}"#,
    },
    QueryInfo {
        name: "car.trip",
        description: "Planned trip of a car on the road: drive out and in, and per cell or junction its waypoints, speed and the game milliseconds its front enters and leaves it.",
        example_args: r#"{"car": 0}"#,
    },
    QueryInfo {
        name: "city.traffic",
        description: "Every car on the roads of a city now: position in dm, heading, on a lane or in a junction.",
        example_args: r#"{"city": 0}"#,
    },
    QueryInfo {
        name: "bus.trip",
        description: "A bus's run along its line in the form of car.trip: all hops of all legs with waypoints and windows; between legs it stands at the stop.",
        example_args: r#"{"bus": 1073741824}"#,
    },
    QueryInfo {
        name: "city.buses",
        description: "Bus lines of a city with their stops (bus bays) and every bus now: line, position in dm, heading, and whether it stands at a stop or drives.",
        example_args: r#"{"city": 0}"#,
    },
    QueryInfo {
        name: "city.lanes",
        description: "Road net of a city: ways with their drawn centre line, right-hand lanes with cell boundaries, junctions and turning circles.",
        example_args: r#"{"city": 0}"#,
    },
    QueryInfo {
        name: "city.parking",
        description: "Parking stands of a city: bays in the parking strip, car parks, yards, garages and bus bays, with the centre of the car in dm, its heading, plot or way and the car standing there; counts per kind and cars without a stand.",
        example_args: r#"{"city": 0}"#,
    },
    QueryInfo {
        name: "city.sidewalks",
        description: "Walk net of a city: sidewalks, corners and crossings (zebra or unmarked, with or without lights) with waypoints in dm, and where each plot meets the sidewalk.",
        example_args: r#"{"city": 0}"#,
    },
    QueryInfo {
        name: "city.walkers",
        description: "Every citizen on the way on foot now: position in dm, heading, what they do (walk, wait, cross, board, ...) and whether they carry a bag.",
        example_args: r#"{"city": 0}"#,
    },
    QueryInfo {
        name: "junction.signals",
        description: "Traffic lights of a city: cycle, offset and green phases per arm and for pedestrians, stop lines, and the state now.",
        example_args: r#"{"city": 0}"#,
    },
    QueryInfo {
        name: "citizen.walk",
        description: "Planned way of a citizen: legs with start and end in game ms (out of the door, paths, sidewalk, wait, cross, board, drive, alight, in), with waypoints.",
        example_args: r#"{"citizen": 0}"#,
    },
    QueryInfo {
        name: "money.supply",
        description: "Money created so far and its distribution over account kinds.",
        example_args: r#"{}"#,
    },
    QueryInfo {
        name: "perf.counts",
        description: "Object counts and estimated simulation memory.",
        example_args: r#"{}"#,
    },
    QueryInfo {
        name: "lot.preview",
        description: "The lot tool: from drags on the building grid of a city (from and to in metres east and north of the city's grid origin, the first drag is the main rectangle) it gives the rectangles snapped to grid rows and columns (cell_m, fine=true snaps to fine_m; each side at least min_side_m), area, price (ground, levelling estimate), country, street distance, height difference, problems with points (shape, outside, seam, ice, water, street, plot, lot, country, licence) and suitability per facility kind with the reasons. ok=true means command (a lot.buy) can be sent as it is.",
        example_args: r#"{"firm": 0, "city": 0, "drags": [[2400, -800, 2496, -736], [2496, -800, 2544, -768]], "fine": false}"#,
    },
    QueryInfo {
        name: "firm.lots",
        description: "Lots a firm owns: city, country, frame, rectangles, area, price paid and the tick of the purchase.",
        example_args: r#"{"firm": 0}"#,
    },
];

/// One example of every command.
pub fn command_examples() -> Vec<(Command, &'static str)> {
    vec![
        (
            Command::VehicleBuy {
                model: VehicleModelId("postvan_a".into()),
            },
            "Buy a new vehicle from its manufacturer. Price comes from the content data.",
        ),
        (
            Command::PriceSetTier {
                service: ServiceRef::Parcel(ParcelTierId("xs".into())),
                tier: PriceTierId("cheap".into()),
            },
            "Choose a fixed price tier for a parcel tier or an add-on service.",
        ),
        (
            Command::LicenseBuy {
                country: CountryId(1),
            },
            "Buy the postal licence of a foreign country whose state post is gone. The price rises with every earlier revocation there.",
        ),
        (
            Command::LotBuy {
                city: CityId(0),
                rects: vec![
                    LotRect {
                        x_m: 2400,
                        y_m: -800,
                        w_m: 96,
                        h_m: 64,
                    },
                    LotRect {
                        x_m: 2496,
                        y_m: -800,
                        w_m: 48,
                        h_m: 32,
                    },
                ],
            },
            "Buy land: joined rectangles in grid rows and columns of a city (metres east and north of its grid origin). The lot must not touch water, streets, town plots or other lots, must lie in one band of the planet grid (no seam, no ice) and in one country (abroad only with a licence there). lot.preview gives the rectangles, the price and the problems.",
        ),
    ]
}

/// One example of every event.
pub fn event_examples() -> Vec<Event> {
    vec![
        Event::GameStarted {
            seed: 1,
            cities: 3,
            citizens: 600,
            firms: 1,
        },
        Event::DayStarted { day: 1, weekday: 1 },
        Event::WeatherChanged {
            country: CountryId(0),
            wind_bft: 4,
            wind_dir_deg: 270,
            precipitation: 1,
        },
        Event::FirmFounded {
            firm: FirmId(0),
            home_city: CityId(0),
            name: "Torvalo".into(),
        },
        Event::MoneyTransferred {
            from: Account::Firm(FirmId(0)),
            to: Account::Manufacturer(ManufacturerId("karlsen_motors".into())),
            amount: Cents(1_800_000),
            reason: MoneyReason::VehiclePurchase,
        },
        Event::VehiclePurchased {
            firm: FirmId(0),
            vehicle: VehicleId(0),
            model: VehicleModelId("postvan_a".into()),
            price: Cents(1_800_000),
        },
        Event::PriceTierChanged {
            firm: FirmId(0),
            service: ServiceRef::AddOn(AddOnId("express".into())),
            tier: PriceTierId("expensive".into()),
        },
        Event::LicenseBought {
            firm: FirmId(0),
            country: CountryId(1),
            price: Cents(2_500_000),
        },
        Event::LotBought {
            firm: FirmId(0),
            lot: LotId(0),
            city: CityId(0),
            country: CountryId(0),
            area_m2: 7_680,
            price: Cents(1_536_000),
        },
        Event::LicenseWarned {
            firm: FirmId(0),
            country: CountryId(1),
            issue: LicenseIssue::UnpaidFee,
            warnings: 1,
        },
        Event::LicenseRevoked {
            firm: FirmId(0),
            country: CountryId(1),
            issue: LicenseIssue::UnpaidFee,
            locked_until_day: 42,
        },
        Event::CitizenDeparted {
            citizen: CitizenId(5),
            from: BuildingId(10),
            to: BuildingId(42),
            purpose: CitizenActivity::Work,
            mode: TravelMode::Walk,
            arrival: Tick(800),
        },
        Event::CitizenArrived {
            citizen: CitizenId(5),
            at: BuildingId(42),
            purpose: CitizenActivity::Work,
        },
    ]
}

/// Compile-time reminder: adding a command or event variant breaks these
/// matches until the examples above are extended.
#[allow(dead_code)]
fn exhaustive(c: &Command, e: &Event) {
    match c {
        Command::VehicleBuy { .. }
        | Command::PriceSetTier { .. }
        | Command::LicenseBuy { .. }
        | Command::LotBuy { .. } => {}
    }
    match e {
        Event::GameStarted { .. }
        | Event::DayStarted { .. }
        | Event::WeatherChanged { .. }
        | Event::FirmFounded { .. }
        | Event::MoneyTransferred { .. }
        | Event::VehiclePurchased { .. }
        | Event::PriceTierChanged { .. }
        | Event::LicenseBought { .. }
        | Event::LotBought { .. }
        | Event::LicenseWarned { .. }
        | Event::LicenseRevoked { .. }
        | Event::CitizenDeparted { .. }
        | Event::CitizenArrived { .. } => {}
    }
}

/// Render the catalog as Markdown.
pub fn render_markdown() -> String {
    let mut out = String::new();
    out.push_str("# Katalog: Kommandos, Events, Abfragen\n\n");
    out.push_str(
        "Automatisch erzeugt aus `crates/protocol/src/catalog.rs`. Nicht von Hand bearbeiten,\n",
    );
    out.push_str("sondern `UPDATE_CATALOG=1 cargo test -p protocol catalog` ausführen.\n\n");
    out.push_str("## Kommandos\n\n");
    out.push_str(
        "Gesendet als `CommandEnvelope` mit `version`, `tick`, `firm`, `seq` und `command`.\n\n",
    );
    for (cmd, desc) in command_examples() {
        out.push_str(&format!(
            "### `{}`\n\n{}\n\n```json\n{}\n```\n\n",
            cmd.name(),
            desc,
            json(&cmd)
        ));
    }
    out.push_str("## Ablehnungen\n\n| Code | Text-Schlüssel |\n| --- | --- |\n");
    for code in RejectCode::ALL {
        out.push_str(&format!(
            "| `{}` | `{}` |\n",
            code.code(),
            code.message_key()
        ));
    }
    out.push_str("\n## Events\n\n");
    out.push_str("Ausgeliefert als `EventEnvelope` mit `id`, `tick`, `cause` und `event`.\n\n");
    for ev in event_examples() {
        out.push_str(&format!(
            "### `{}`\n\n```json\n{}\n```\n\n",
            ev.name(),
            json(&ev)
        ));
    }
    out.push_str("## Abfragen\n\nAufruf über die Testschnittstelle als `query.<name>`; optional `viewer` (Firma).\n\n");
    for q in QUERIES {
        out.push_str(&format!(
            "### `query.{}`\n\n{}\n\n```json\n{}\n```\n\n",
            q.name, q.description, q.example_args
        ));
    }
    out
}

fn json<T: serde::Serialize>(v: &T) -> String {
    serde_json::to_string_pretty(v).expect("examples serialize")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    use std::path::PathBuf;

    #[test]
    fn names_are_unique_and_roundtrip() {
        let mut names = BTreeSet::new();
        for (cmd, _) in command_examples() {
            assert!(names.insert(cmd.name()), "duplicate command {}", cmd.name());
            let back: Command = serde_json::from_str(&json(&cmd)).unwrap();
            assert_eq!(back, cmd);
        }
        for ev in event_examples() {
            assert!(names.insert(ev.name()), "duplicate event {}", ev.name());
            let back: Event = serde_json::from_str(&json(&ev)).unwrap();
            assert_eq!(back, ev);
            let bin = crate::to_binary(&ev).unwrap();
            assert_eq!(crate::from_binary::<Event>(&bin).unwrap(), ev);
        }
        for q in QUERIES {
            assert!(names.insert(q.name), "duplicate query {}", q.name);
            serde_json::from_str::<serde_json::Value>(q.example_args).unwrap();
        }
    }

    #[test]
    fn catalog_file_is_current() {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/katalog.md");
        let fresh = render_markdown();
        if std::env::var_os("UPDATE_CATALOG").is_some() {
            std::fs::write(&path, &fresh).unwrap();
            return;
        }
        let stored = std::fs::read_to_string(&path).unwrap_or_default();
        assert!(
            stored == fresh,
            "docs/katalog.md is outdated: run `UPDATE_CATALOG=1 cargo test -p protocol catalog`"
        );
    }
}
