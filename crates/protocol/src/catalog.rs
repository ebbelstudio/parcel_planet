//! Catalog of all commands, events and queries with example JSON.
//!
//! `docs/katalog.md` is generated from this module by the test
//! `catalog_file_is_current` (run with `UPDATE_CATALOG=1` to rewrite it).

use crate::chain::*;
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
    QueryInfo {
        name: "parcel.trace",
        description: "Shipment chain: every station of a shipment with tick, place, carrier and cause (ParcelTraceView). Public.",
        example_args: r#"{"parcel": 77}"#,
    },
    QueryInfo {
        name: "parcel.list",
        description: "Shipment chain: shipments filtered by place (at), state and service (ParcelListView); all filters optional. Public.",
        example_args: r#"{"at": {"store": 2}, "state": "accepted", "service": 0}"#,
    },
    QueryInfo {
        name: "citizen.parcels",
        description: "Shipment chain: shipments a citizen sent and receives (CitizenParcelsView). Public.",
        example_args: r#"{"citizen": 5}"#,
    },
    QueryInfo {
        name: "chain.stats",
        description: "Shipment chain: transit times, backlogs and losses per firm and country (ChainStatsView). Public.",
        example_args: r#"{}"#,
    },
    QueryInfo {
        name: "site.info",
        description: "Shipment chain: roles, store, posts, throughput and backlog of a site (SiteInfoView). Private to the firm.",
        example_args: r#"{"site": 1}"#,
    },
    QueryInfo {
        name: "site.sortplan",
        description: "Shipment chain: chutes of a site and their destinations (SortplanView). Private to the firm.",
        example_args: r#"{"site": 1}"#,
    },
    QueryInfo {
        name: "firm.network",
        description: "Shipment chain: sites, lines and timetables of a firm (FirmNetworkView). Private to the firm.",
        example_args: r#"{"firm": 0}"#,
    },
    QueryInfo {
        name: "route.table",
        description: "Shipment chain: routing table of a site, per destination postal code the next site and departure (RouteTableView). Private to the firm.",
        example_args: r#"{"site": 1}"#,
    },
    QueryInfo {
        name: "tour.info",
        description: "Shipment chain: stop list, vehicle, driver and progress of a tour (TourInfoView). Private to the firm.",
        example_args: r#"{"tour": 1}"#,
    },
    QueryInfo {
        name: "unit.info",
        description: "Shipment chain: kind, state, destination, place and content of a container (UnitInfoView). Private to the firm.",
        example_args: r#"{"unit": 31}"#,
    },
    QueryInfo {
        name: "voyage.list",
        description: "Shipment chain: trips of the public shipping line, railway and airline with free places (VoyageListView); mode optional. Public.",
        example_args: r#"{"mode": "sea"}"#,
    },
    QueryInfo {
        name: "contract.list",
        description: "Shipment chain: open and running contracts between firms (ContractListView); firm optional. Public.",
        example_args: r#"{"firm": 0}"#,
    },
    QueryInfo {
        name: "firm.agreements",
        description: "Shipment chain: standing agreements of a firm; rates and penalties only for its two firms (FirmAgreementsView). Public.",
        example_args: r#"{"firm": 0}"#,
    },
    QueryInfo {
        name: "site.check",
        description: "Shipment chain: findings of the building check of a site (SiteCheckView). Private to the firm.",
        example_args: r#"{"site": 1}"#,
    },
    QueryInfo {
        name: "build.preview",
        description: "Shipment chain: length, closed room area, cost and findings of a wall before build.wall (BuildPreviewView). Private to the firm.",
        example_args: r#"{"firm": 0, "on": {"lot": 0}, "floor": 0, "from": {"x_m": 0, "y_m": 0}, "to": {"x_m": 24, "y_m": 0}, "kind": "brick"}"#,
    },
    QueryInfo {
        name: "line.info",
        description: "Shipment chain: one line with its timetable and the trip under way (LineInfoView). Private to the firm.",
        example_args: r#"{"line": 0}"#,
    },
    QueryInfo {
        name: "citizen.contacts",
        description: "Shipment chain: the people a citizen writes to and sends gifts to (CitizenContactsView). Public.",
        example_args: r#"{"citizen": 9}"#,
    },
    QueryInfo {
        name: "contract.info",
        description: "Shipment chain: one contract with its fulfilled and broken days; amounts only for its two firms (ContractInfoView). Public.",
        example_args: r#"{"contract": 0}"#,
    },
    QueryInfo {
        name: "firm.trust",
        description: "Shipment chain: trust of a firm per country with its level and limit of open contracts (FirmTrustView). Public.",
        example_args: r#"{"firm": 0}"#,
    },
    QueryInfo {
        name: "build.plan",
        description: "Shipment chain: shell, draft and ids of walls, rooms, openings, yards and parts of a site or lot (BuildPlanView). Private to the firm.",
        example_args: r#"{"firm": 0, "on": {"lot": 0}}"#,
    },
    QueryInfo {
        name: "template.list",
        description: "Shipment chain: the saved templates of a firm (TemplateListView). Private to the firm.",
        example_args: r#"{"firm": 0}"#,
    },
    QueryInfo {
        name: "blueprint.site",
        description: "Shipment chain: a site written as a blueprint text (BlueprintSiteView). Private to the firm.",
        example_args: r#"{"firm": 0, "site": 1}"#,
    },
    QueryInfo {
        name: "auction.list",
        description: "Shipment chain: lots for sale after a liquidation (AuctionListView). Public.",
        example_args: r#"{}"#,
    },
    QueryInfo {
        name: "firm.profile",
        description: "Shipment chain: colour, brand, status and state post of a firm (FirmProfileView). Public.",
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
        // ----- shipment chain -----
        (
            Command::BuildWall {
                on: BuildOn::Lot(LotId(0)),
                floor: FloorNo(0),
                from: GridPoint { x_m: 0, y_m: 0 },
                to: GridPoint { x_m: 24, y_m: 0 },
                kind: WallKindId("brick".into()),
            },
            "Draw a wall piece between two points of the 1 m grid on an own lot or site, at 0, 45 or 90 degrees. A closed run of walls is a room. Cost is booked on confirmation.",
        ),
        (
            Command::BuildRemoveWall { wall: WallId(3) },
            "Remove a wall piece. Rooms it closed open up again.",
        ),
        (
            Command::BuildRoomKind {
                room: RoomId(1),
                kind: RoomKindId("hall".into()),
            },
            "Give a room its kind and style (hall, store, counter room, office, ...).",
        ),
        (
            Command::BuildOpening {
                wall: WallId(3),
                at_m: 4,
                kind: OpeningKindId("dock_gate".into()),
            },
            "Put an opening (door, window, roller door, dock gate, shop window) into a wall piece, at_m metres from its start.",
        ),
        (
            Command::BuildFloor { site: SiteId(1) },
            "Add a floor on top of a site (up to four).",
        ),
        (
            Command::BuildYard {
                on: BuildOn::Site(SiteId(1)),
                rect: LotRect {
                    x_m: 0,
                    y_m: -20,
                    w_m: 30,
                    h_m: 20,
                },
                kind: YardKindId("parking".into()),
            },
            "Lay out an outdoor area: yard, parking, drive, fence, barrier, gatehouse, container yard, rail siding.",
        ),
        (
            Command::BuildFloorHeight {
                site: SiteId(1),
                floor: FloorNo(0),
                height_m: 6,
            },
            "Set the height of a floor in whole metres (3 to 12).",
        ),
        (
            Command::SiteAutoFit {
                site: SiteId(2),
                room: None,
            },
            "Fit out an acceptance point by itself: counters, shelves and waiting area for the space. Not for sites with sorting.",
        ),
        (
            Command::SiteRent {
                building: BuildingId(42),
                kind: RentKind::Counter,
            },
            "Rent a counter in a kiosk or shop (commission per shipment) or a whole empty shop (rent per day, ground floor only).",
        ),
        (
            Command::SiteClose { site: SiteId(2) },
            "Close a site: end the rent or stop using an own building.",
        ),
        (
            Command::RouteSet {
                tour: TourId(0),
                stops: vec![
                    TourStop::Site(SiteId(2)),
                    TourStop::Building(BuildingId(42)),
                ],
            },
            "Override the stop list of a tour.",
        ),
        (
            Command::LineSet {
                line: None,
                from: SiteId(1),
                to: SiteId(4),
                mode: TransportMode::Road,
                departures: vec![Departure {
                    minute: 1320,
                    weekdays: 0b0111_1111,
                    cutoff_minutes: None,
                }],
                cutoff_minutes: 30,
                vehicle: Some(VehicleId(8)),
                driver: Some(CitizenId(12)),
            },
            "Create a line (line: null) or change one: sites at both ends, mode of transport, departures with an own cut-off or the line's, vehicle and driver.",
        ),
        (
            Command::SortplanSet {
                site: SiteId(1),
                chutes: vec![
                    ChuteAssignment {
                        chute: ChuteId(0),
                        target: ChuteTarget::District(1),
                    },
                    ChuteAssignment {
                        chute: ChuteId(1),
                        target: ChuteTarget::Rest,
                    },
                ],
            },
            "Set the destination of chutes of a site's sorting plan.",
        ),
        (
            Command::SlotBook {
                mode: TransportMode::Sea,
                voyage: VoyageId(7),
                slots: 2,
            },
            "Book places on a public ship, train or plane.",
        ),
        (
            Command::ContractOffer {
                leg: ContractLeg {
                    kind: LegKind::ContainerRun,
                    from: SiteId(1),
                    to: SiteId(9),
                },
                window: TimeWindow {
                    first_day: 3,
                    last_day: 30,
                    start_minute: 360,
                    end_minute: 600,
                    latest_pickup_minute: Some(540),
                },
                unit: ContractUnit::RollCage,
                parcels: 400,
                payment: Cents(120_000),
                penalty_late: Cents(10_000),
                penalty_lost: Cents(2_000),
                penalty_damaged: Cents(1_000),
            },
            "Offer one leg of the chain as a contract to other firms: leg, time window, unit, quantity, payment and the three penalties.",
        ),
        (
            Command::ContractAccept {
                contract: ContractId(0),
            },
            "Take an offered contract; the firm becomes the carrier of that leg.",
        ),
        (
            Command::HandoverAgree {
                partner: FirmId(1),
                rate: Cents(350),
                penalty_lost: Cents(2_000),
                penalty_late: Cents(100),
                notice_days: 7,
            },
            "Agree a fixed rate per shipment this firm hands over to another firm, with penalties and notice days.",
        ),
        (
            Command::StaffHire {
                site: SiteId(1),
                count: 3,
            },
            "Hire staff for a site; citizens of the town take the jobs and the shift plan places them.",
        ),
        (
            Command::GridPlace {
                site: SiteId(1),
                part: GridPartId("conveyor".into()),
                at: PartCell {
                    x_m: 4,
                    y_m: 2,
                    floor: FloorNo(0),
                    level: 0,
                },
                quarter_turns: 1,
            },
            "Place a part of the grid editor in a room or yard.",
        ),
        (
            Command::GridRemove {
                site: SiteId(1),
                part: PartNo(5),
            },
            "Remove a placed part.",
        ),
        (
            Command::GridRotate {
                site: SiteId(1),
                part: PartNo(5),
            },
            "Turn a placed part by a quarter.",
        ),
        (
            Command::GridMove {
                site: SiteId(1),
                part: PartNo(5),
                to: PartCell {
                    x_m: 6,
                    y_m: 2,
                    floor: FloorNo(0),
                    level: 0,
                },
            },
            "Move a placed part.",
        ),
        (
            Command::GridDrawLine {
                site: SiteId(1),
                part: GridPartId("conveyor".into()),
                from: PartCell {
                    x_m: 0,
                    y_m: 0,
                    floor: FloorNo(0),
                    level: 0,
                },
                to: PartCell {
                    x_m: 12,
                    y_m: 0,
                    floor: FloorNo(0),
                    level: 0,
                },
            },
            "Draw a line of parts (a belt) from one cell to another.",
        ),
        (
            Command::GridApplyBlueprint {
                site: SiteId(1),
                blueprint: BlueprintId("post_shop".into()),
                at: PartCell {
                    x_m: 0,
                    y_m: 0,
                    floor: FloorNo(0),
                    level: 0,
                },
                quarter_turns: 0,
            },
            "Insert a shipped or saved template with hull and parts.",
        ),
        (
            Command::FirmSetBrand {
                style: BrandStyle::ColorAndLogo,
                color_rgb: 0x00c0_4020,
            },
            "Choose how the firm shows itself: colour only or colour and logo.",
        ),
        (
            Command::SiteSetPaint {
                site: SiteId(1),
                scope: PaintScope::Roof,
            },
            "Paint the colour band, the roof or the whole building in the firm colour.",
        ),
        (
            Command::SiteSaveTemplate {
                site: SiteId(1),
                name: "Filiale Nord".into(),
            },
            "Save a site with hull and parts as a template for other lots.",
        ),
        (
            Command::BuildConfirm {
                on: BuildOn::Site(SiteId(1)),
            },
            "Pay for the draft of the build session and build it.",
        ),
        (
            Command::BuildCancel {
                on: BuildOn::Site(SiteId(1)),
            },
            "Throw the draft of the build session away.",
        ),
        (
            Command::SiteSetHours {
                site: SiteId(1),
                hours: vec![Shift {
                    start_minute: 480,
                    minutes: 600,
                    weekdays: 63,
                }],
            },
            "Open a counter Monday to Saturday from 8:00 to 18:00.",
        ),
        (
            Command::ContractWithdraw {
                contract: ContractId(0),
            },
            "Withdraw an own contract offer nobody has accepted yet.",
        ),
        (
            Command::HandoverCancel {
                agreement: AgreementId(0),
            },
            "Give notice on a standing agreement; it ends after its notice days.",
        ),
        (
            Command::HandoverAllowPostage {
                city: CityId(3),
                enabled: true,
            },
            "Hand shipments for a city to the state post at postage when no other way exists.",
        ),
        (
            Command::LineRemove { line: LineId(0) },
            "Remove a line; trips under way still arrive.",
        ),
        (
            Command::BuildRemoveOpening {
                site: SiteId(1),
                opening: OpeningId(2),
            },
            "Remove a door, gate or window from a wall.",
        ),
        (
            Command::BuildRemoveYard {
                site: SiteId(1),
                yard: YardId(0),
            },
            "Remove a yard of a site.",
        ),
        (
            Command::BuildRemoveFloor { site: SiteId(1) },
            "Remove the top floor of a site.",
        ),
        (
            Command::TemplateDelete {
                template: TemplateId(0),
            },
            "Delete an own template.",
        ),
        (
            Command::TemplateApply {
                on: BuildOn::Lot(LotId(0)),
                template: TemplateId(0),
                at: PartCell {
                    x_m: 0,
                    y_m: 0,
                    floor: FloorNo(0),
                    level: 0,
                },
                quarter_turns: 1,
                mirror: false,
            },
            "Put an own template on a site or lot, turned and mirrored; it goes into the draft.",
        ),
        (
            Command::AuctionBid {
                lot: AuctionLotId(0),
                amount: Cents(5_000_000),
            },
            "Bid on a lot of the auction after a liquidation.",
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
        // ----- shipment chain -----
        Event::ParcelCreated {
            parcel: ParcelId(77),
            at: Place::Citizen(CitizenId(5)),
            carrier: FirmId(0),
            tier: ParcelTierId("s".into()),
            add_ons: vec![AddOnId("fragile".into())],
            sender: party(PartyKind::Citizen(CitizenId(5)), 10),
            recipient: party(PartyKind::Citizen(CitizenId(9)), 61),
            cause: Occasion::Gift,
            label: Label::Handwritten,
            service: FirmId(0),
        },
        Event::ParcelAccepted {
            parcel: ParcelId(77),
            at: Place::Store(SiteId(2)),
            carrier: FirmId(0),
            site: SiteId(2),
        },
        Event::ParcelAcceptRejected {
            parcel: ParcelId(77),
            at: Place::Citizen(CitizenId(5)),
            carrier: FirmId(0),
            reason: AcceptRefusal::StoreFull,
            site: SiteId(2),
            service: FirmId(0),
        },
        Event::ParcelCollected {
            parcel: ParcelId(77),
            at: Place::Vehicle(VehicleId(3)),
            carrier: FirmId(0),
            tour: TourId(1),
        },
        Event::ParcelScanned {
            parcel: ParcelId(77),
            at: Place::Part {
                site: SiteId(1),
                part: PartNo(12),
                offset_dm: 35,
            },
            carrier: FirmId(0),
            read: false,
        },
        Event::ParcelMissorted {
            parcel: ParcelId(77),
            at: Place::Unit(UnitId(30)),
            carrier: FirmId(0),
            target: ChuteTarget::Site(SiteId(5)),
        },
        Event::ParcelSorted {
            parcel: ParcelId(77),
            at: Place::Unit(UnitId(31)),
            carrier: FirmId(0),
            target: ChuteTarget::Site(SiteId(4)),
        },
        Event::ParcelDelivered {
            parcel: ParcelId(77),
            at: Place::Citizen(CitizenId(9)),
            carrier: FirmId(0),
            kind: DeliveryKind::HandedOver,
        },
        Event::ParcelDropped {
            parcel: ParcelId(77),
            at: Place::Doorstep(BuildingId(61)),
            carrier: FirmId(0),
        },
        Event::ParcelStolen {
            parcel: ParcelId(77),
            at: Place::Thief,
            carrier: FirmId(0),
            thief: CitizenId(14),
            service: FirmId(0),
        },
        Event::ParcelDamaged {
            parcel: ParcelId(77),
            at: Place::Doorstep(BuildingId(61)),
            carrier: FirmId(0),
            condition: Condition::Damaged,
        },
        Event::ParcelReturned {
            parcel: ParcelId(77),
            at: Place::Store(SiteId(2)),
            carrier: FirmId(0),
        },
        Event::ParcelLost {
            parcel: ParcelId(77),
            at: Place::Vehicle(VehicleId(3)),
            carrier: FirmId(0),
        },
        Event::UnitClosed {
            unit: UnitId(31),
            site: SiteId(1),
            target: ChuteTarget::Site(SiteId(4)),
            parcels: 48,
        },
        Event::UnitLoaded {
            unit: UnitId(31),
            at: Dock::Site(SiteId(1)),
            into: Conveyance::Vehicle(VehicleId(8)),
        },
        Event::UnitUnloaded {
            unit: UnitId(31),
            at: Dock::Terminal {
                city: CityId(3),
                mode: TransportMode::Sea,
            },
            from: Conveyance::Vehicle(VehicleId(8)),
        },
        Event::TourStarted {
            tour: TourId(1),
            vehicle: VehicleId(3),
            driver: CitizenId(20),
        },
        Event::TourStopDone {
            tour: TourId(1),
            stop: 4,
            parcels: 3,
            outcome: StopOutcome::Served,
            counts: StopCounts {
                handed_over: 2,
                doorstep: 1,
                ..StopCounts::default()
            },
        },
        Event::TourEnded {
            tour: TourId(1),
            left_over: 0,
            reason: TourEndReason::Done,
            missed_stops: 0,
        },
        Event::LineDeparted {
            line: LineId(0),
            vehicle: VehicleId(8),
            driver: CitizenId(12),
            units: 6,
            late_ticks: 0,
            left_behind: vec![UnitId(40)],
        },
        Event::LineArrived {
            line: LineId(0),
            vehicle: VehicleId(8),
            site: SiteId(4),
            units: 6,
            late_ticks: 3,
        },
        Event::VoyageDeparted {
            voyage: VoyageId(7),
            mode: TransportMode::Sea,
            units: 12,
        },
        Event::VoyageArrived {
            voyage: VoyageId(7),
            mode: TransportMode::Sea,
            delay_ticks: 40,
        },
        Event::CustomsArrived {
            unit: UnitId(50),
            country: CountryId(1),
            parcels: 300,
        },
        Event::CustomsCleared {
            unit: UnitId(50),
            country: CountryId(1),
            fee: Cents(45_000),
            wait_ticks: 96,
        },
        Event::CustomsSeized {
            parcel: ParcelId(80),
            at: Place::Unit(UnitId(50)),
            carrier: FirmId(0),
            country: CountryId(1),
        },
        Event::HandoverDone {
            parcel: ParcelId(77),
            at: Place::Store(SiteId(12)),
            from: FirmId(0),
            to: FirmId(2),
        },
        Event::LoyaltyChanged {
            holder: LoyaltyHolder::Citizen(CitizenId(9)),
            firm: FirmId(0),
            change: -3,
            old: 10,
            new: 7,
            reason: LoyaltyReason::Late,
        },
        Event::BuildWallBuilt {
            site: SiteId(1),
            wall: WallId(3),
            floor: FloorNo(0),
            length_m: 24,
        },
        Event::BuildWallRemoved {
            site: SiteId(1),
            wall: WallId(3),
        },
        Event::BuildRoomChanged {
            site: SiteId(1),
            room: RoomId(1),
            kind: Some(RoomKindId("hall".into())),
            area_m2: 576,
        },
        Event::BuildOpeningBuilt {
            site: SiteId(1),
            wall: WallId(3),
            opening: OpeningId(0),
            kind: OpeningKindId("dock_gate".into()),
        },
        Event::BuildFloorAdded {
            site: SiteId(1),
            floor: FloorNo(1),
        },
        Event::BuildYardBuilt {
            site: SiteId(1),
            yard: YardId(0),
            kind: YardKindId("parking".into()),
        },
        Event::BuildFloorHeightChanged {
            site: SiteId(1),
            floor: FloorNo(0),
            height_m: 6,
        },
        Event::SiteFitted {
            site: SiteId(2),
            parts: 7,
        },
        Event::SiteRented {
            firm: FirmId(0),
            site: SiteId(2),
            building: BuildingId(42),
            kind: RentKind::Counter,
        },
        Event::SiteClosed {
            firm: FirmId(0),
            site: SiteId(2),
        },
        Event::RouteChanged {
            tour: TourId(0),
            stops: 2,
        },
        Event::LineChanged {
            line: LineId(0),
            from: SiteId(1),
            to: SiteId(4),
        },
        Event::SortplanChanged {
            site: SiteId(1),
            chutes: 2,
        },
        Event::SlotBooked {
            firm: FirmId(0),
            slot: SlotId(0),
            voyage: VoyageId(7),
            slots: 2,
        },
        Event::ContractOffered {
            contract: ContractId(0),
            client: FirmId(1),
        },
        Event::ContractAccepted {
            contract: ContractId(0),
            carrier: FirmId(0),
        },
        Event::HandoverAgreed {
            agreement: AgreementId(0),
            firm: FirmId(0),
            partner: FirmId(1),
            rate: Cents(350),
        },
        Event::StaffHired {
            site: SiteId(1),
            post: PostId(3),
            citizen: CitizenId(20),
        },
        Event::GridPartPlaced {
            site: SiteId(1),
            part: PartNo(5),
            kind: GridPartId("conveyor".into()),
        },
        Event::GridPartRemoved {
            site: SiteId(1),
            part: PartNo(5),
        },
        Event::GridPartRotated {
            site: SiteId(1),
            part: PartNo(5),
        },
        Event::GridPartMoved {
            site: SiteId(1),
            part: PartNo(5),
        },
        Event::GridLineDrawn {
            site: SiteId(1),
            parts: 12,
        },
        Event::GridBlueprintApplied {
            site: SiteId(1),
            blueprint: BlueprintId("post_shop".into()),
            parts: 9,
        },
        Event::FirmBrandChanged {
            firm: FirmId(0),
            style: BrandStyle::ColorAndLogo,
            color_rgb: 0x00c0_4020,
        },
        Event::SitePainted {
            site: SiteId(1),
            scope: PaintScope::Roof,
        },
        Event::SiteTemplateSaved {
            site: SiteId(1),
            template: TemplateId(0),
        },
        Event::BuildConfirmed {
            firm: FirmId(0),
            on: BuildOn::Site(SiteId(1)),
            cost: Cents(1_250_000),
        },
        Event::BuildCancelled {
            firm: FirmId(0),
            on: BuildOn::Site(SiteId(1)),
        },
        Event::SiteHoursSet {
            site: SiteId(1),
            hours: vec![Shift {
                start_minute: 480,
                minutes: 600,
                weekdays: 63,
            }],
        },
        Event::StaffReleased {
            site: SiteId(1),
            citizen: CitizenId(12),
        },
        Event::SiteClosing {
            site: SiteId(1),
            closes: Tick(864_000),
        },
        Event::SiteRolesChanged {
            site: SiteId(1),
            old: vec![SiteRole::Acceptance],
            new: vec![SiteRole::Acceptance, SiteRole::Sorting],
        },
        Event::CounterQueueLeft {
            site: SiteId(1),
            citizen: CitizenId(9),
        },
        Event::TourHeld {
            site: SiteId(1),
            district: 2,
            reason: TourHoldReason::NoDriver,
        },
        Event::ParcelReadyForPickup {
            parcel: ParcelId(77),
            at: Place::Store(SiteId(2)),
            carrier: FirmId(0),
            until: Tick(1_296_000),
        },
        Event::ParcelBackInStore {
            parcel: ParcelId(77),
            at: Place::Store(SiteId(1)),
            carrier: FirmId(0),
            reason: BackReason::ShiftEnd,
        },
        Event::UnitOpened {
            unit: UnitId(31),
            site: SiteId(1),
        },
        Event::LineCancelled {
            line: LineId(0),
            reason: LineCancelReason::NoDriver,
        },
        Event::LineReliefSent {
            line: LineId(0),
            vehicle: VehicleId(9),
            broken_vehicle: VehicleId(8),
        },
        Event::LineRemoved { line: LineId(0) },
        Event::UnitShortage {
            site: SiteId(1),
            kind: UnitKindId("roll_cage".into()),
            empty: 2,
        },
        Event::RouteUnreachable {
            site: SiteId(1),
            parcels: 14,
        },
        Event::TerminalCraneStopped {
            city: CityId(3),
            mode: TransportMode::Sea,
            wind_bft: 9,
        },
        Event::TerminalCraneResumed {
            city: CityId(3),
            mode: TransportMode::Sea,
            wind_bft: 7,
        },
        Event::UnitLeftBehind {
            unit: UnitId(40),
            voyage: VoyageId(7),
            reason: LeftBehindReason::Cutoff,
        },
        Event::ContractWithdrawn {
            contract: ContractId(0),
        },
        Event::ContractExpired {
            contract: ContractId(0),
        },
        Event::ContractFulfilled {
            contract: ContractId(0),
            day: 5,
        },
        Event::ContractBreached {
            contract: ContractId(0),
            day: 6,
            reason: BreachReason::Late,
        },
        Event::ContractCancelled {
            contract: ContractId(0),
            reason: ContractEndReason::TooManyBreaches,
        },
        Event::HandoverProposed {
            agreement: AgreementId(0),
            firm: FirmId(0),
            partner: FirmId(1),
        },
        Event::HandoverCancelled {
            agreement: AgreementId(0),
            ends_day: 40,
        },
        Event::HandoverEnded {
            agreement: AgreementId(0),
        },
        Event::HandoverRejected {
            parcel: ParcelId(77),
            from: FirmId(0),
            to: FirmId(1),
            at: Place::Store(SiteId(1)),
            reason: HandoverRefusal::StoreFull,
        },
        Event::HandoverPostageSet {
            firm: FirmId(0),
            city: CityId(3),
            enabled: true,
        },
        Event::TrustChanged {
            firm: FirmId(1),
            country: CountryId(0),
            change: 2,
            reason: TrustReason::Fulfilled,
        },
        Event::DebtOpened {
            debt: DebtId(0),
            debtor: Account::Firm(FirmId(1)),
            creditor: Account::Firm(FirmId(0)),
            amount: Cents(40_000),
            reason: MoneyReason::Penalty,
        },
        Event::DebtSettled {
            debt: DebtId(0),
            debtor: Account::Firm(FirmId(1)),
            creditor: Account::Firm(FirmId(0)),
            amount: Cents(40_000),
            reason: MoneyReason::Penalty,
        },
        Event::BuildOpeningRemoved {
            site: SiteId(1),
            opening: OpeningId(2),
        },
        Event::BuildYardRemoved {
            site: SiteId(1),
            yard: YardId(0),
        },
        Event::BuildFloorRemoved {
            site: SiteId(1),
            floor: FloorNo(1),
        },
        Event::TemplateDeleted {
            template: TemplateId(0),
        },
        Event::TemplateApplied {
            on: BuildOn::Lot(LotId(0)),
            template: TemplateId(0),
            parts: 24,
        },
        Event::StateAidGranted {
            country: CountryId(0),
            firm: FirmId(2),
            amount: Cents(50_000_000),
            cash_before: Cents(-1_200_000),
        },
        Event::FirmLiquidated {
            firm: FirmId(2),
            country: CountryId(0),
        },
        Event::MarketOpened {
            country: CountryId(0),
        },
        Event::AuctionOpened {
            lot: AuctionLotId(0),
            asset: AuctionAsset::Site(SiteId(5)),
            min_bid: Cents(2_000_000),
            closes: Tick(2_592_000),
        },
        Event::AuctionBidPlaced {
            lot: AuctionLotId(0),
            firm: FirmId(0),
            amount: Cents(2_500_000),
        },
        Event::AuctionSold {
            lot: AuctionLotId(0),
            buyer: FirmId(0),
            amount: Cents(2_500_000),
        },
        Event::AuctionUnsold {
            lot: AuctionLotId(1),
        },
        Event::StaffDismissed {
            citizen: CitizenId(12),
            firm: FirmId(2),
            reason: DismissReason::Liquidation,
        },
    ]
}

fn party(kind: PartyKind, building: u32) -> Party {
    Party {
        kind,
        address: BuildingId(building),
        post_code: PostCode {
            country: CountryId(0),
            district: 3,
            quarter: 12,
        },
    }
}

/// Compile-time reminder: adding a command or event variant breaks these
/// matches until the examples above are extended.
#[allow(dead_code)]
fn exhaustive(c: &Command, e: &Event) {
    match c {
        Command::VehicleBuy { .. }
        | Command::PriceSetTier { .. }
        | Command::LicenseBuy { .. }
        | Command::LotBuy { .. }
        | Command::BuildWall { .. }
        | Command::BuildRemoveWall { .. }
        | Command::BuildRoomKind { .. }
        | Command::BuildOpening { .. }
        | Command::BuildFloor { .. }
        | Command::BuildYard { .. }
        | Command::BuildFloorHeight { .. }
        | Command::SiteAutoFit { .. }
        | Command::SiteRent { .. }
        | Command::SiteClose { .. }
        | Command::RouteSet { .. }
        | Command::LineSet { .. }
        | Command::SortplanSet { .. }
        | Command::SlotBook { .. }
        | Command::ContractOffer { .. }
        | Command::ContractAccept { .. }
        | Command::HandoverAgree { .. }
        | Command::StaffHire { .. }
        | Command::GridPlace { .. }
        | Command::GridRemove { .. }
        | Command::GridRotate { .. }
        | Command::GridMove { .. }
        | Command::GridDrawLine { .. }
        | Command::GridApplyBlueprint { .. }
        | Command::FirmSetBrand { .. }
        | Command::SiteSetPaint { .. }
        | Command::SiteSaveTemplate { .. }
        | Command::BuildConfirm { .. }
        | Command::BuildCancel { .. }
        | Command::SiteSetHours { .. }
        | Command::ContractWithdraw { .. }
        | Command::HandoverCancel { .. }
        | Command::HandoverAllowPostage { .. }
        | Command::LineRemove { .. }
        | Command::BuildRemoveOpening { .. }
        | Command::BuildRemoveYard { .. }
        | Command::BuildRemoveFloor { .. }
        | Command::TemplateDelete { .. }
        | Command::TemplateApply { .. }
        | Command::AuctionBid { .. } => {}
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
        | Event::CitizenArrived { .. }
        | Event::ParcelCreated { .. }
        | Event::ParcelAccepted { .. }
        | Event::ParcelAcceptRejected { .. }
        | Event::ParcelCollected { .. }
        | Event::ParcelScanned { .. }
        | Event::ParcelMissorted { .. }
        | Event::ParcelSorted { .. }
        | Event::ParcelDelivered { .. }
        | Event::ParcelDropped { .. }
        | Event::ParcelStolen { .. }
        | Event::ParcelDamaged { .. }
        | Event::ParcelReturned { .. }
        | Event::ParcelLost { .. }
        | Event::UnitClosed { .. }
        | Event::UnitLoaded { .. }
        | Event::UnitUnloaded { .. }
        | Event::TourStarted { .. }
        | Event::TourStopDone { .. }
        | Event::TourEnded { .. }
        | Event::LineDeparted { .. }
        | Event::LineArrived { .. }
        | Event::VoyageDeparted { .. }
        | Event::VoyageArrived { .. }
        | Event::CustomsArrived { .. }
        | Event::CustomsCleared { .. }
        | Event::CustomsSeized { .. }
        | Event::HandoverDone { .. }
        | Event::LoyaltyChanged { .. }
        | Event::BuildWallBuilt { .. }
        | Event::BuildWallRemoved { .. }
        | Event::BuildRoomChanged { .. }
        | Event::BuildOpeningBuilt { .. }
        | Event::BuildFloorAdded { .. }
        | Event::BuildYardBuilt { .. }
        | Event::BuildFloorHeightChanged { .. }
        | Event::SiteFitted { .. }
        | Event::SiteRented { .. }
        | Event::SiteClosed { .. }
        | Event::RouteChanged { .. }
        | Event::LineChanged { .. }
        | Event::SortplanChanged { .. }
        | Event::SlotBooked { .. }
        | Event::ContractOffered { .. }
        | Event::ContractAccepted { .. }
        | Event::HandoverAgreed { .. }
        | Event::StaffHired { .. }
        | Event::GridPartPlaced { .. }
        | Event::GridPartRemoved { .. }
        | Event::GridPartRotated { .. }
        | Event::GridPartMoved { .. }
        | Event::GridLineDrawn { .. }
        | Event::GridBlueprintApplied { .. }
        | Event::FirmBrandChanged { .. }
        | Event::SitePainted { .. }
        | Event::SiteTemplateSaved { .. }
        | Event::BuildConfirmed { .. }
        | Event::BuildCancelled { .. }
        | Event::SiteHoursSet { .. }
        | Event::StaffReleased { .. }
        | Event::SiteClosing { .. }
        | Event::SiteRolesChanged { .. }
        | Event::CounterQueueLeft { .. }
        | Event::TourHeld { .. }
        | Event::ParcelReadyForPickup { .. }
        | Event::ParcelBackInStore { .. }
        | Event::UnitOpened { .. }
        | Event::LineCancelled { .. }
        | Event::LineReliefSent { .. }
        | Event::LineRemoved { .. }
        | Event::UnitShortage { .. }
        | Event::RouteUnreachable { .. }
        | Event::TerminalCraneStopped { .. }
        | Event::TerminalCraneResumed { .. }
        | Event::UnitLeftBehind { .. }
        | Event::ContractWithdrawn { .. }
        | Event::ContractExpired { .. }
        | Event::ContractFulfilled { .. }
        | Event::ContractBreached { .. }
        | Event::ContractCancelled { .. }
        | Event::HandoverProposed { .. }
        | Event::HandoverCancelled { .. }
        | Event::HandoverEnded { .. }
        | Event::HandoverRejected { .. }
        | Event::HandoverPostageSet { .. }
        | Event::TrustChanged { .. }
        | Event::DebtOpened { .. }
        | Event::DebtSettled { .. }
        | Event::BuildOpeningRemoved { .. }
        | Event::BuildYardRemoved { .. }
        | Event::BuildFloorRemoved { .. }
        | Event::TemplateDeleted { .. }
        | Event::TemplateApplied { .. }
        | Event::StateAidGranted { .. }
        | Event::FirmLiquidated { .. }
        | Event::MarketOpened { .. }
        | Event::AuctionOpened { .. }
        | Event::AuctionBidPlaced { .. }
        | Event::AuctionSold { .. }
        | Event::AuctionUnsold { .. }
        | Event::StaffDismissed { .. } => {}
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
    out.push_str("## Sendungskette: Besitz der Namen\n\n");
    out.push_str("Jeder Name der Sendungskette gehört genau einer Spur und einer Datei unter `crates/sim/src/chain/` (`chain::OWNERS`). Ablehnungscodes gehören der Spur ihres Kommandos, `command.*` der Spur 0. Rümpfe lehnen mit `command.not_implemented` ab, Abfragen liefern `implemented: false`.\n\n");
    out.push_str("| Name | Art | Spur | Datei | Sichtbar |\n| --- | --- | --- | --- | --- |\n");
    for o in OWNERS {
        let kind = match o.kind {
            NameKind::Command => "Kommando",
            NameKind::Event => "Event",
            NameKind::Query => "Abfrage",
        };
        let vis = match (o.kind, o.public) {
            (NameKind::Query, true) => "öffentlich",
            (NameKind::Query, false) => "eigene Firma",
            _ => "",
        };
        out.push_str(&format!(
            "| `{}` | {} | {} | `{}` | {} |\n",
            o.name, kind, o.track, o.file, vis
        ));
    }
    out.push_str("\n### Offen: Handlungen ohne Namen\n\nDer Thread der Spur 0 legt sie an, sobald die Spur sie braucht.\n\n");
    for (what, track) in OPEN_NAMES {
        out.push_str(&format!("- Spur {track}: {what}\n"));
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

    const SPEC_COMMANDS: [&str; 18] = [
        "build.wall",
        "build.remove_wall",
        "build.room_kind",
        "build.opening",
        "build.floor",
        "build.yard",
        "build.floor_height",
        "site.auto_fit",
        "site.rent",
        "site.close",
        "route.set",
        "line.set",
        "sortplan.set",
        "slot.book",
        "contract.offer",
        "contract.accept",
        "handover.agree",
        "staff.hire",
    ];
    const GRID_COMMANDS: [&str; 6] = [
        "grid.place",
        "grid.remove",
        "grid.rotate",
        "grid.move",
        "grid.draw_line",
        "grid.apply_blueprint",
    ];
    const SPEC_EVENTS: [&str; 26] = [
        "parcel.created",
        "parcel.accepted",
        "parcel.accept.rejected",
        "parcel.collected",
        "parcel.scanned",
        "parcel.missorted",
        "parcel.sorted",
        "parcel.delivered",
        "parcel.dropped",
        "parcel.stolen",
        "parcel.damaged",
        "parcel.returned",
        "unit.closed",
        "unit.loaded",
        "unit.unloaded",
        "tour.started",
        "tour.stop_done",
        "tour.ended",
        "line.departed",
        "line.arrived",
        "voyage.departed",
        "voyage.arrived",
        "customs.cleared",
        "customs.seized",
        "handover.done",
        "loyalty.changed",
    ];
    const SPEC_QUERIES: [&str; 11] = [
        "parcel.trace",
        "parcel.list",
        "site.info",
        "site.sortplan",
        "firm.network",
        "route.table",
        "tour.info",
        "unit.info",
        "voyage.list",
        "citizen.parcels",
        "chain.stats",
    ];

    /// Sendungskette 0-17, 0-18, 0-23, 0-31: every name of the spec has a
    /// variant or query and a heading in the catalog.
    #[test]
    fn chain_names_of_the_spec_exist() {
        let cmds: BTreeSet<&str> = command_examples().iter().map(|(c, _)| c.name()).collect();
        let evs: BTreeSet<&str> = event_examples().iter().map(|e| e.name()).collect();
        let qs: BTreeSet<&str> = QUERIES.iter().map(|q| q.name).collect();
        let md = render_markdown();
        for n in SPEC_COMMANDS.iter().chain(&GRID_COMMANDS) {
            assert!(cmds.contains(n), "command {n} missing");
            assert!(md.contains(&format!("### `{n}`")), "{n} not in catalog");
        }
        for n in SPEC_EVENTS {
            assert!(evs.contains(n), "event {n} missing");
            assert!(md.contains(&format!("### `{n}`")), "{n} not in catalog");
        }
        for n in SPEC_QUERIES {
            assert!(qs.contains(n), "query {n} missing");
            assert!(
                md.contains(&format!("### `query.{n}`")),
                "{n} not in catalog"
            );
        }
    }

    /// 0-27: the owner table names exactly the chain commands, events and
    /// queries; every chain rejection code belongs to an owned command or
    /// to track 0.
    #[test]
    fn chain_names_have_one_owner() {
        let base_cmds = ["vehicle.buy", "price.set_tier", "license.buy", "lot.buy"];
        for (c, _) in command_examples() {
            let owned = owner(c.name()).is_some_and(|o| o.kind == NameKind::Command);
            assert_eq!(owned, !base_cmds.contains(&c.name()), "{}", c.name());
            assert_eq!(c.is_chain(), owned);
        }
        let n_base_events = 13;
        for (i, e) in event_examples().iter().enumerate() {
            let owned = owner(e.name()).is_some_and(|o| o.kind == NameKind::Event);
            assert_eq!(owned, i >= n_base_events, "{}", e.name());
        }
        for o in OWNERS {
            match o.kind {
                NameKind::Command => {
                    assert!(command_examples().iter().any(|(c, _)| c.name() == o.name))
                }
                NameKind::Event => assert!(event_examples().iter().any(|e| e.name() == o.name)),
                NameKind::Query => assert!(QUERIES.iter().any(|q| q.name == o.name), "{}", o.name),
            }
        }
        let first_chain = RejectCode::ALL
            .iter()
            .position(|c| *c == RejectCode::NotImplemented)
            .unwrap();
        for code in &RejectCode::ALL[first_chain..] {
            let c = code.code();
            let ok = c.starts_with("command.")
                || OWNERS
                    .iter()
                    .any(|o| o.kind == NameKind::Command && c.starts_with(&format!("{}.", o.name)));
            assert!(ok, "rejection {c} has no owner");
        }
    }

    /// 0-26: every chain command has an event in the past tense that the
    /// same track owns.
    #[test]
    fn every_chain_command_has_an_event() {
        let pairs = [
            ("build.wall", "build.wall_built"),
            ("build.remove_wall", "build.wall_removed"),
            ("build.room_kind", "build.room_changed"),
            ("build.opening", "build.opening_built"),
            ("build.floor", "build.floor_added"),
            ("build.yard", "build.yard_built"),
            ("build.floor_height", "build.floor_height_changed"),
            ("site.auto_fit", "site.fitted"),
            ("site.rent", "site.rented"),
            ("site.close", "site.closed"),
            ("build.confirm", "build.confirmed"),
            ("build.cancel", "build.cancelled"),
            ("site.set_hours", "site.hours_set"),
            ("route.set", "route.changed"),
            ("line.set", "line.changed"),
            ("sortplan.set", "sortplan.changed"),
            ("slot.book", "slot.booked"),
            ("contract.offer", "contract.offered"),
            ("contract.accept", "contract.accepted"),
            ("handover.agree", "handover.agreed"),
            ("staff.hire", "staff.hired"),
            ("grid.place", "grid.part_placed"),
            ("grid.remove", "grid.part_removed"),
            ("grid.rotate", "grid.part_rotated"),
            ("grid.move", "grid.part_moved"),
            ("grid.draw_line", "grid.line_drawn"),
            ("grid.apply_blueprint", "grid.blueprint_applied"),
            ("firm.set_brand", "firm.brand_changed"),
            ("site.set_paint", "site.painted"),
            ("site.save_template", "site.template_saved"),
            ("contract.withdraw", "contract.withdrawn"),
            ("handover.cancel", "handover.cancelled"),
            ("handover.allow_postage", "handover.postage_set"),
            ("line.remove", "line.removed"),
            ("build.remove_opening", "build.opening_removed"),
            ("build.remove_yard", "build.yard_removed"),
            ("build.remove_floor", "build.floor_removed"),
            ("template.delete", "template.deleted"),
            ("template.apply", "template.applied"),
            ("auction.bid", "auction.bid_placed"),
        ];
        let cmds = OWNERS
            .iter()
            .filter(|o| o.kind == NameKind::Command)
            .count();
        assert_eq!(pairs.len(), cmds);
        for (c, e) in pairs {
            let (oc, oe) = (owner(c).unwrap(), owner(e).unwrap());
            assert_eq!((oc.track, oc.file), (oe.track, oe.file), "{c} / {e}");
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
