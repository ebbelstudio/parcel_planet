# Katalog: Kommandos, Events, Abfragen

Automatisch erzeugt aus `crates/protocol/src/catalog.rs`. Nicht von Hand bearbeiten,
sondern `UPDATE_CATALOG=1 cargo test -p protocol catalog` ausführen.

## Kommandos

Gesendet als `CommandEnvelope` mit `version`, `tick`, `firm`, `seq` und `command`.

### `vehicle.buy`

Buy a new vehicle from its manufacturer. Price comes from the content data.

```json
{
  "vehicle.buy": {
    "model": "postvan_a"
  }
}
```

### `price.set_tier`

Choose a fixed price tier for a parcel tier or an add-on service.

```json
{
  "price.set_tier": {
    "service": {
      "parcel": "xs"
    },
    "tier": "cheap"
  }
}
```

### `license.buy`

Buy the postal licence of a foreign country whose state post is gone. The price rises with every earlier revocation there.

```json
{
  "license.buy": {
    "country": 1
  }
}
```

### `lot.buy`

Buy land: joined rectangles in grid rows and columns of a city (metres east and north of its grid origin). The lot must not touch water, streets, town plots or other lots, must lie in one band of the planet grid (no seam, no ice) and in one country (abroad only with a licence there). lot.preview gives the rectangles, the price and the problems.

```json
{
  "lot.buy": {
    "city": 0,
    "rects": [
      {
        "x_m": 2400,
        "y_m": -800,
        "w_m": 96,
        "h_m": 64
      },
      {
        "x_m": 2496,
        "y_m": -800,
        "w_m": 48,
        "h_m": 32
      }
    ]
  }
}
```

## Ablehnungen

| Code | Text-Schlüssel |
| --- | --- |
| `command.unsupported_version` | `reject-command-unsupported-version` |
| `command.unknown_firm` | `reject-command-unknown-firm` |
| `vehicle.buy.unknown_model` | `reject-vehicle-buy-unknown-model` |
| `vehicle.buy.not_available` | `reject-vehicle-buy-not-available` |
| `vehicle.buy.insufficient_funds` | `reject-vehicle-buy-insufficient-funds` |
| `price.set_tier.unknown_service` | `reject-price-set-tier-unknown-service` |
| `price.set_tier.unknown_tier` | `reject-price-set-tier-unknown-tier` |
| `license.buy.unknown_country` | `reject-license-buy-unknown-country` |
| `license.buy.home_country` | `reject-license-buy-home-country` |
| `license.buy.market_closed` | `reject-license-buy-market-closed` |
| `license.buy.already_licensed` | `reject-license-buy-already-licensed` |
| `license.buy.locked` | `reject-license-buy-locked` |
| `license.buy.insufficient_funds` | `reject-license-buy-insufficient-funds` |
| `lot.buy.unknown_city` | `reject-lot-buy-unknown-city` |
| `lot.buy.bad_shape` | `reject-lot-buy-bad-shape` |
| `lot.buy.outside_map` | `reject-lot-buy-outside-map` |
| `lot.buy.seam` | `reject-lot-buy-seam` |
| `lot.buy.ice` | `reject-lot-buy-ice` |
| `lot.buy.water` | `reject-lot-buy-water` |
| `lot.buy.blocked` | `reject-lot-buy-blocked` |
| `lot.buy.no_country` | `reject-lot-buy-no-country` |
| `lot.buy.no_license` | `reject-lot-buy-no-license` |
| `lot.buy.insufficient_funds` | `reject-lot-buy-insufficient-funds` |

## Events

Ausgeliefert als `EventEnvelope` mit `id`, `tick`, `cause` und `event`.

### `game.started`

```json
{
  "game.started": {
    "seed": 1,
    "cities": 3,
    "citizens": 600,
    "firms": 1
  }
}
```

### `day.started`

```json
{
  "day.started": {
    "day": 1,
    "weekday": 1
  }
}
```

### `weather.changed`

```json
{
  "weather.changed": {
    "country": 0,
    "wind_bft": 4,
    "wind_dir_deg": 270,
    "precipitation": 1
  }
}
```

### `firm.founded`

```json
{
  "firm.founded": {
    "firm": 0,
    "home_city": 0,
    "name": "Torvalo"
  }
}
```

### `money.transferred`

```json
{
  "money.transferred": {
    "from": {
      "firm": 0
    },
    "to": {
      "manufacturer": "karlsen_motors"
    },
    "amount": 1800000,
    "reason": "vehicle_purchase"
  }
}
```

### `vehicle.purchased`

```json
{
  "vehicle.purchased": {
    "firm": 0,
    "vehicle": 0,
    "model": "postvan_a",
    "price": 1800000
  }
}
```

### `price.tier_changed`

```json
{
  "price.tier_changed": {
    "firm": 0,
    "service": {
      "add_on": "express"
    },
    "tier": "expensive"
  }
}
```

### `license.bought`

```json
{
  "license.bought": {
    "firm": 0,
    "country": 1,
    "price": 2500000
  }
}
```

### `lot.bought`

```json
{
  "lot.bought": {
    "firm": 0,
    "lot": 0,
    "city": 0,
    "country": 0,
    "area_m2": 7680,
    "price": 1536000
  }
}
```

### `license.warned`

```json
{
  "license.warned": {
    "firm": 0,
    "country": 1,
    "issue": "unpaid_fee",
    "warnings": 1
  }
}
```

### `license.revoked`

```json
{
  "license.revoked": {
    "firm": 0,
    "country": 1,
    "issue": "unpaid_fee",
    "locked_until_day": 42
  }
}
```

### `citizen.departed`

```json
{
  "citizen.departed": {
    "citizen": 5,
    "from": 10,
    "to": 42,
    "purpose": "work",
    "mode": "walk",
    "arrival": 800
  }
}
```

### `citizen.arrived`

```json
{
  "citizen.arrived": {
    "citizen": 5,
    "at": 42,
    "purpose": "work"
  }
}
```

## Abfragen

Aufruf über die Testschnittstelle als `query.<name>`; optional `viewer` (Firma).

### `query.world.summary`

Tick, game time, number of cities, citizens and firms.

```json
{}
```

### `query.firm.finances`

Cash and running costs of a firm.

```json
{"firm": 0}
```

### `query.firm.vehicles`

Vehicles owned by a firm.

```json
{"firm": 0}
```

### `query.firm.prices`

Chosen price tier per service of a firm.

```json
{"firm": 0}
```

### `query.firm.balance_sheet`

Balance sheet of a firm: cash, vehicles at book value, assets, debts, equity (= company value) and running costs. Private to the firm.

```json
{"firm": 0}
```

### `query.firm.ranking`

Firm ranking by score (company value, deliveries of the last days, shipments in transit, pace by distance): the best `top` places (default 3) and the viewer's own place. Score parts only for the viewer.

```json
{"viewer": 0, "top": 3}
```

### `query.firm.licenses`

Postal licences of a firm per country: home or bought, fee due day, unpaid fees, warnings, revocations and lockout.

```json
{"firm": 0}
```

### `query.firm.rights`

What a firm may do per country: standing (home, licensed, revoked, foreign), passing through, handling, own terminals, known shipper at customs, and delivery (own, handover to the state post, no_route). Private to the firm.

```json
{"firm": 0}
```

### `query.customs.rates`

Customs values: clearance time and public throughput per kind of post (road crossing, station, harbour, airport), transit check, and per country its rate and the fee per parcel tier.

```json
{}
```

### `query.customs.plan`

Customs steps of one shipment along a path of countries (origin first, destination last) by road, rail, sea or air: transit checks and the one clearance with minutes and fee. With a firm: its shorter time as a known shipper and how the shipment is delivered at the destination.

```json
{"path": [0, 1], "mode": "road", "tier": "m", "firm": 0}
```

### `query.city.list`

All cities with country, population and position: face is the chart of the city (its own index), x and y metres east and north of its anchor. grid_origin is the city's origin on the building grid (grid decimetres, on a 32-m line): local points of the city count from there.

```json
{}
```

### `query.country.list`

Countries with biome, resources, favoured industry and cities.

```json
{}
```

### `query.world.globe`

The planet for a globe view: n cells per cube face edge (8 to 128, default 64), radius, per face text rows with one letter per biome (legend; with layer="country" the country number, with layer="district" the digit of the postal district, a dot outside the countries) and heights in dm, in the order of the planet grid (face, row, column); cities with their direction from the planet centre in millionths; countries with their lead biome.

```json
{"n": 32}
```

### `query.grid.info`

The global building grid of the planet (docs/konzepte/bauraster.md): radius, rows per quarter meridian, module, tolerance, column multiple, meridians, seam rows, first ice row, snapping steps in grid decimetres, seam rows south to north and every band (0 at the equator, positive north) with its rows, latitudes in millionths of a degree, columns, cell width at its first and last row per million of the module and whether it is ice.

```json
{}
```

### `query.grid.cell`

One position on the building grid, given as x_dm/y_dm (grid decimetres), row/col, lat_udeg/lon_udeg or point_mm (a point in space, millimetres from the planet centre): position, row, column, band, its columns, whether it can be built on, cell width per million of the module, real cell size in mm, rows to the seam south and north, latitude and longitude in millionths of a degree, time zone, the meridian it lies on, the point on the sphere in mm and the position snapped to the fine, cell, block and large steps; with w_dm and h_dm also whether that rectangle can be built on (rect: null, "size", "ice", "off_planet" or the seam row).

```json
{"lat_udeg": 48000000, "lon_udeg": 11000000, "w_dm": 640, "h_dm": 320}
```

### `query.blueprint.parcels`

Standard plots for blueprints: id, text key, size in cells and metres, and an empty blueprint of each (one area, no parts) to start from.

```json
{}
```

### `query.blueprint.lots`

Blueprints of a firm's bought lots (lot: only that one) as text: per lot one area per rectangle, anchored at the south-west corner (x_m, y_m from the city's grid origin), and problems; a lot over a seam keeps its anchor row and pastes only there. name sets the blueprints' name. Only the owner sees them.

```json
{"firm": 0, "name": "my depot"}
```

### `query.blueprint.check`

Checks a blueprint (text) at x_m/y_m in a city, turned by rot quarter turns counter-clockwise and mirrored east-west with mirror: text (ok, syntax, checksum, invalid with problems), turn (multi_band: a blueprint over a seam cannot turn), anchor snapped to the cell, grid problems per area (seam with row, ice, off_planet, size, band), parts that are unknown or of the wrong size, with firm the cells that lie off that firm's lots in the city, and the placed areas and parts as grid rectangles. ok=true means it can be pasted there.

```json
{"city": 0, "x_m": 64, "y_m": 32, "rot": 1, "blueprint": "..."}
```

### `query.world.countries`

Countries for maps: name, three-letter code, colour index (0 to colours-1, dealt from the seed), lead biome, capital city, neighbours with a land border, number of land masses, area, population and cities with the digit of their postal district.

```json
{}
```

### `query.world.borders`

Border lines of the countries on the globe: per line the country, the other side (country, "wilderness" or with coast=true "sea"; null for a country without a city in this game), whether it is closed, its length and sections by kind (river, ridge, open, coast, wilderness) with points as directions from the planet centre in millionths. level 0 keeps every point, each further level (up to 4) every second of the one before; country limits the lines to one country.

```json
{"level": 2, "coast": false}
```

### `query.world.network`

The public long-distance network of the planet: nodes (town, junction, crossing, airport; with city, country, at a crossing the other country and whether it is a checkpoint at the edge of the wilderness, and direction from the planet centre in millionths) and edges (mode road, rail, sea or air; road class expressway or highway; length, travel minutes, the countries along the way, whether a border is crossed, points along the way, none for air routes on the great circle), and the promises of the network with whether each holds. mode and country limit the edges, points=false leaves the lines out.

```json
{"mode": "rail", "points": false}
```

### `query.world.route`

Fastest route between two cities over the public network. Without mode any means of transport; road: roads only; rail, sea or air: that mode carries the shipment and roads feed it. Gives found, length, travel minutes without handling and customs, changes of mode, the legs, every change of country with the node where it is checked, and customs_at: the node where customs are due (the crossing on the road, else the station, harbour or airport of arrival in the country of destination; null within a country). customs gives the expected time at the border without a queue (transit checks and the one clearance) and the kind of post; with tier also the fee, with firm its shorter time as a known shipper and how the shipment is delivered (own, handover, no_route). minutes_with_customs adds that time to the travel time.

```json
{"from": 0, "to": 1, "mode": "road"}
```

### `query.world.facilities`

Harbours, stations, airports, road crossings and rail crossings of the planet with node, city, country (other: the second country of a crossing), direction and owner. kind limits the list.

```json
{"kind": "airport"}
```

### `query.world.charts`

Where every city lies on the building grid of the globe: origin (grid decimetres, on a 32-m line), band, row and col of the origin, rows_to_seam south and north, row_factor_ppm (width of a grid decimetre east in this row), lat_udeg, lon_udeg, time_zone, point_mm (the origin in space, millimetres from the planet centre; +z is north, +x the zero meridian), half_m (the ground of the city reaches this far east and north) and the footprint of the town: radius of the built streets and of the planned ones around the origin, and the convex outline of the built streets as local points (dm from the origin) and as grid positions. A local point (x, y) lies on the grid at origin + (x, y) inside the band of the origin. blend_m is the band around a city's ground over which it runs out into the ground of the globe.

```json
{}
```

### `query.world.locate`

A point on the globe, both ways: with city, x_dm and y_dm a local point of that city (grid decimetres from its origin), with point_mm any point in space (millimetres from the planet centre; only its direction counts). Gives the grid position, the direction in millionths, the point at sea level (point_mm) and on the ground (surface_mm), height, water level, ground kind, biome and country there, and chart: the city whose ground reaches the point with the local point (x_dm, y_dm), whether it lies inside that ground, and the share of the city's ground in thousandths (below 1000 in the band around it); null away from all cities.

```json
{"city": 0, "x_dm": 1200, "y_dm": -400}
```

### `query.world.tile`

Ground of the planet on one terrain tile: level cuts a cube face into 2^level by 2^level tiles (0 to 14), x and y pick the tile along the two face axes, n is the number of steps per tile edge (2 to 64, a power of two, default 32). Gives (n+1) rows of (n+1) corner values along the first axis: height_dm, water_dm (water surface, null on dry ground), ground (one letter per kind as in terrain.patch) and biome (letters of world.globe), and the cities whose ground or its band the tile touches. A corner lies at the direction normal + u·tan(a·π/4) + v·tan(b·π/4), with a and b running over span.u and span.v in equal steps, divided by span.of; dirs=true adds these directions in millionths. Corners shared with neighbouring tiles, with other levels and across cube edges carry the same values. On a city's ground the values are those of terrain.sample.

```json
{"face": 0, "level": 3, "x": 2, "y": 5, "n": 16}
```

### `query.terrain.sample`

Height (dm), ground kind and biome at a point (face is the chart of a city, x and y in metres east and north of its anchor), the water level over river beds, lake floors and the sea floor (water_dm, else null), whether it is sea or lake and how far from their shore (inland_m, negative on the water, capped at about 500).

```json
{"face": 0, "x": 120, "y": -40}
```

### `query.terrain.patch`

Ground kinds as text rows (one letter per sample) and heights for a rectangle; sea level is sea_level_dm, land lies above it, the sea floor below. water_dm gives the water surface per sample (null on dry ground): rivers and lakes have their own level.

```json
{"face": 0, "x": -200, "y": -200, "w": 400, "h": 400, "step": 20}
```

### `query.terrain.scatter`

Scatter objects (model, position in dm, rotation) in a rectangle, without those on building plots.

```json
{"face": 0, "x": -100, "y": -100, "w": 200, "h": 200}
```

### `query.terrain.rivers`

River pieces as point lines (metres on the chart of their city) with width, optionally of one city. Beds and banks are part of the terrain.

```json
{"city": 0}
```

### `query.city.streets`

Street network of a city: nodes (dm), segments with class (lane, street, main), usage (street, pedestrian, estate), bridge, growth stage and whether built; square, parks and road widths.

```json
{"city": 0}
```

### `query.city.plots`

Plots of a city: outline as four corners along the street (dm; front start, front end, back end, back start), block, yard (garden, garage, parking, paved), access for cars to a garage or parking in the yard (none, drive beside the house, passage through the house), centre and size of the rectangle on the front, direction the front faces, front garden, house area and the house standing there, building, growth stage, parking spaces for staff and customers in the yard of a business (stalls).

```json
{"city": 0}
```

### `query.city.blocks`

Blocks of a city, the areas enclosed by streets: kind (housing, market, park, green, square), whether central, area and outline (dm). A park carries `park`: its kind (meadow, playground, fountain) and its entrances (x_dm, y_dm on the edge of its land, side s/e/n/w, or sw/se/ne/nw at a cut corner).

```json
{"city": 0}
```

### `query.port.list`

Sea ports: city, country, shore position, direction out to sea and distance from the city centre.

```json
{}
```

### `query.weather.at`

Weather now at a point: wind force in Beaufort, direction the wind comes from in degrees, precipitation 0 to 3.

```json
{"face": 0, "x": 120, "y": -40}
```

### `query.weather.storms`

Storm cells now active on the chart of a city (face): centre in metres, radius, heading and speed.

```json
{"face": 0}
```

### `query.city.overview`

Population, jobs, buildings and trips of one city.

```json
{"city": 0}
```

### `query.city.buildings`

Every building of one city: id, type, kind, position, residents and workers.

```json
{"city": 0}
```

### `query.citizen.get`

One citizen: home, workplace, class, wealth, location, own car and next planned event.

```json
{"citizen": 0}
```

### `query.citizen.profile`

What the view shows of a selected citizen: given and family name, sex, class, home and workplace (type, name key, city, address), what they do now, own car; parcels and loyalty stay null until shipments and brand loyalty exist (listed in missing).

```json
{"citizen": 0}
```

### `query.building.profile`

What the view shows of a selected building: type, name key, city, address (street name, class, house number) and the citizens who live and work there by name.

```json
{"building": 0}
```

### `query.city.cars`

Private cars of a city: owner, wealth class, and the building where each is parked or the trip it is on.

```json
{"city": 0}
```

### `query.city.route`

Fastest road route by car between two buildings of one city: lanes, waypoints in dm on the right-hand lane, length and free-flow time.

```json
{"from": 0, "to": 1}
```

### `query.car.trip`

Planned trip of a car on the road: drive out and in, and per cell or junction its waypoints, speed and the game milliseconds its front enters and leaves it.

```json
{"car": 0}
```

### `query.city.traffic`

Every car on the roads of a city now: position in dm, heading, on a lane or in a junction.

```json
{"city": 0}
```

### `query.bus.trip`

A bus's run along its line in the form of car.trip: all hops of all legs with waypoints and windows; between legs it stands at the stop.

```json
{"bus": 1073741824}
```

### `query.city.buses`

Bus lines of a city with their stops (bus bays) and every bus now: line, position in dm, heading, and whether it stands at a stop or drives.

```json
{"city": 0}
```

### `query.city.lanes`

Road net of a city: ways with their drawn centre line, right-hand lanes with cell boundaries, junctions and turning circles.

```json
{"city": 0}
```

### `query.city.parking`

Parking stands of a city: bays in the parking strip, car parks, yards, garages and bus bays, with the centre of the car in dm, its heading, plot or way and the car standing there; counts per kind and cars without a stand.

```json
{"city": 0}
```

### `query.city.sidewalks`

Walk net of a city: sidewalks, corners and crossings (zebra or unmarked, with or without lights) with waypoints in dm, and where each plot meets the sidewalk.

```json
{"city": 0}
```

### `query.city.walkers`

Every citizen on the way on foot now: position in dm, heading, what they do (walk, wait, cross, board, ...) and whether they carry a bag.

```json
{"city": 0}
```

### `query.junction.signals`

Traffic lights of a city: cycle, offset and green phases per arm and for pedestrians, stop lines, and the state now.

```json
{"city": 0}
```

### `query.citizen.walk`

Planned way of a citizen: legs with start and end in game ms (out of the door, paths, sidewalk, wait, cross, board, drive, alight, in), with waypoints.

```json
{"citizen": 0}
```

### `query.money.supply`

Money created so far and its distribution over account kinds.

```json
{}
```

### `query.perf.counts`

Object counts and estimated simulation memory.

```json
{}
```

### `query.lot.preview`

The lot tool: from drags on the building grid of a city (from and to in metres east and north of the city's grid origin, the first drag is the main rectangle) it gives the rectangles snapped to grid rows and columns (cell_m, fine=true snaps to fine_m; each side at least min_side_m), area, price (ground, levelling estimate), country, street distance, height difference, problems with points (shape, outside, seam, ice, water, street, plot, lot, country, licence) and suitability per facility kind with the reasons. ok=true means command (a lot.buy) can be sent as it is.

```json
{"firm": 0, "city": 0, "drags": [[2400, -800, 2496, -736], [2496, -800, 2544, -768]], "fine": false}
```

### `query.firm.lots`

Lots a firm owns: city, country, frame, rectangles, area, price paid and the tick of the purchase.

```json
{"firm": 0}
```

