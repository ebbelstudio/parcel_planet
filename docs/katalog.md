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

### `build.wall`

Draw a wall piece between two points of the 1 m grid on an own lot or site, at 0, 45 or 90 degrees. A closed run of walls is a room. Cost is booked on confirmation.

```json
{
  "build.wall": {
    "on": {
      "lot": 0
    },
    "floor": 0,
    "from": {
      "x_m": 0,
      "y_m": 0
    },
    "to": {
      "x_m": 24,
      "y_m": 0
    },
    "kind": "brick"
  }
}
```

### `build.remove_wall`

Remove a wall piece. Rooms it closed open up again.

```json
{
  "build.remove_wall": {
    "wall": 3
  }
}
```

### `build.room_kind`

Give a room its kind and style (hall, store, counter room, office, ...).

```json
{
  "build.room_kind": {
    "room": 1,
    "kind": "hall"
  }
}
```

### `build.opening`

Put an opening (door, window, roller door, dock gate, shop window) into a wall piece, at_m metres from its start.

```json
{
  "build.opening": {
    "wall": 3,
    "at_m": 4,
    "kind": "dock_gate"
  }
}
```

### `build.floor`

Add a floor on top of a site (up to four).

```json
{
  "build.floor": {
    "site": 1
  }
}
```

### `build.yard`

Lay out an outdoor area: yard, parking, drive, fence, barrier, gatehouse, container yard, rail siding.

```json
{
  "build.yard": {
    "on": {
      "site": 1
    },
    "rect": {
      "x_m": 0,
      "y_m": -20,
      "w_m": 30,
      "h_m": 20
    },
    "kind": "parking"
  }
}
```

### `build.floor_height`

Set the height of a floor in whole metres (3 to 12).

```json
{
  "build.floor_height": {
    "site": 1,
    "floor": 0,
    "height_m": 6
  }
}
```

### `site.auto_fit`

Fit out an acceptance point by itself: counters, shelves and waiting area for the space. Not for sites with sorting.

```json
{
  "site.auto_fit": {
    "site": 2,
    "room": null
  }
}
```

### `site.rent`

Rent a counter in a kiosk or shop (commission per shipment) or a whole empty shop (rent per day, ground floor only).

```json
{
  "site.rent": {
    "building": 42,
    "kind": "counter"
  }
}
```

### `site.close`

Close a site: end the rent or stop using an own building.

```json
{
  "site.close": {
    "site": 2
  }
}
```

### `route.set`

Override the stop list of a tour.

```json
{
  "route.set": {
    "tour": 0,
    "stops": [
      {
        "site": 2
      },
      {
        "building": 42
      }
    ]
  }
}
```

### `line.set`

Create a line (line: null) or change one: sites at both ends, mode of transport, departures with an own cut-off or the line's, vehicle and driver.

```json
{
  "line.set": {
    "line": null,
    "from": 1,
    "to": 4,
    "mode": "road",
    "departures": [
      {
        "minute": 1320,
        "weekdays": 127,
        "cutoff_minutes": null
      }
    ],
    "cutoff_minutes": 30,
    "vehicle": 8,
    "driver": 12
  }
}
```

### `sortplan.set`

Set the destination of chutes of a site's sorting plan.

```json
{
  "sortplan.set": {
    "site": 1,
    "chutes": [
      {
        "chute": 0,
        "target": {
          "district": 1
        }
      },
      {
        "chute": 1,
        "target": "rest"
      }
    ]
  }
}
```

### `slot.book`

Book places on a public ship, train or plane.

```json
{
  "slot.book": {
    "mode": "sea",
    "voyage": 7,
    "slots": 2
  }
}
```

### `contract.offer`

Offer one leg of the chain as a contract to other firms: leg, time window, unit, quantity, payment and the three penalties.

```json
{
  "contract.offer": {
    "leg": {
      "kind": "container_run",
      "from": 1,
      "to": 9
    },
    "window": {
      "first_day": 3,
      "last_day": 30,
      "start_minute": 360,
      "end_minute": 600,
      "latest_pickup_minute": 540
    },
    "unit": "roll_cage",
    "parcels": 400,
    "payment": 120000,
    "penalty_late": 10000,
    "penalty_lost": 2000,
    "penalty_damaged": 1000
  }
}
```

### `contract.accept`

Take an offered contract; the firm becomes the carrier of that leg.

```json
{
  "contract.accept": {
    "contract": 0
  }
}
```

### `handover.agree`

Agree a fixed rate per shipment this firm hands over to another firm, with penalties and notice days.

```json
{
  "handover.agree": {
    "partner": 1,
    "rate": 350,
    "penalty_lost": 2000,
    "penalty_late": 100,
    "notice_days": 7
  }
}
```

### `staff.hire`

Hire staff for a site; citizens of the town take the jobs and the shift plan places them.

```json
{
  "staff.hire": {
    "site": 1,
    "count": 3
  }
}
```

### `grid.place`

Place a part of the grid editor in a room or yard.

```json
{
  "grid.place": {
    "site": 1,
    "part": "conveyor",
    "at": {
      "x_m": 4,
      "y_m": 2,
      "floor": 0,
      "level": 0
    },
    "quarter_turns": 1
  }
}
```

### `grid.remove`

Remove a placed part.

```json
{
  "grid.remove": {
    "site": 1,
    "part": 5
  }
}
```

### `grid.rotate`

Turn a placed part by a quarter.

```json
{
  "grid.rotate": {
    "site": 1,
    "part": 5
  }
}
```

### `grid.move`

Move a placed part.

```json
{
  "grid.move": {
    "site": 1,
    "part": 5,
    "to": {
      "x_m": 6,
      "y_m": 2,
      "floor": 0,
      "level": 0
    }
  }
}
```

### `grid.draw_line`

Draw a line of parts (a belt) from one cell to another.

```json
{
  "grid.draw_line": {
    "site": 1,
    "part": "conveyor",
    "from": {
      "x_m": 0,
      "y_m": 0,
      "floor": 0,
      "level": 0
    },
    "to": {
      "x_m": 12,
      "y_m": 0,
      "floor": 0,
      "level": 0
    }
  }
}
```

### `grid.apply_blueprint`

Insert a shipped or saved template with hull and parts.

```json
{
  "grid.apply_blueprint": {
    "site": 1,
    "blueprint": "post_shop",
    "at": {
      "x_m": 0,
      "y_m": 0,
      "floor": 0,
      "level": 0
    },
    "quarter_turns": 0
  }
}
```

### `firm.set_brand`

Choose how the firm shows itself: colour only or colour and logo.

```json
{
  "firm.set_brand": {
    "style": "color_and_logo",
    "color_rgb": 12599328
  }
}
```

### `site.set_paint`

Paint the colour band, the roof or the whole building in the firm colour.

```json
{
  "site.set_paint": {
    "site": 1,
    "scope": "roof"
  }
}
```

### `site.save_template`

Save a site with hull and parts as a template for other lots.

```json
{
  "site.save_template": {
    "site": 1,
    "name": "Filiale Nord"
  }
}
```

### `build.confirm`

Pay for the draft of the build session and build it.

```json
{
  "build.confirm": {
    "on": {
      "site": 1
    }
  }
}
```

### `build.cancel`

Throw the draft of the build session away.

```json
{
  "build.cancel": {
    "on": {
      "site": 1
    }
  }
}
```

### `site.set_hours`

Open a counter Monday to Saturday from 8:00 to 18:00.

```json
{
  "site.set_hours": {
    "site": 1,
    "hours": [
      {
        "start_minute": 480,
        "minutes": 600,
        "weekdays": 63
      }
    ]
  }
}
```

### `contract.withdraw`

Withdraw an own contract offer nobody has accepted yet.

```json
{
  "contract.withdraw": {
    "contract": 0
  }
}
```

### `handover.cancel`

Give notice on a standing agreement; it ends after its notice days.

```json
{
  "handover.cancel": {
    "agreement": 0
  }
}
```

### `handover.allow_postage`

Hand shipments for a city to the state post at postage when no other way exists.

```json
{
  "handover.allow_postage": {
    "city": 3,
    "enabled": true
  }
}
```

### `line.remove`

Remove a line; trips under way still arrive.

```json
{
  "line.remove": {
    "line": 0
  }
}
```

### `build.remove_opening`

Remove a door, gate or window from a wall.

```json
{
  "build.remove_opening": {
    "site": 1,
    "opening": 2
  }
}
```

### `build.remove_yard`

Remove a yard of a site.

```json
{
  "build.remove_yard": {
    "site": 1,
    "yard": 0
  }
}
```

### `build.remove_floor`

Remove the top floor of a site.

```json
{
  "build.remove_floor": {
    "site": 1
  }
}
```

### `template.delete`

Delete an own template.

```json
{
  "template.delete": {
    "template": 0
  }
}
```

### `template.apply`

Put an own template on a site or lot, turned and mirrored; it goes into the draft.

```json
{
  "template.apply": {
    "on": {
      "lot": 0
    },
    "template": 0,
    "at": {
      "x_m": 0,
      "y_m": 0,
      "floor": 0,
      "level": 0
    },
    "quarter_turns": 1,
    "mirror": false
  }
}
```

### `auction.bid`

Bid on a lot of the auction after a liquidation.

```json
{
  "auction.bid": {
    "lot": 0,
    "amount": 5000000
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
| `command.not_implemented` | `reject-command-not-implemented` |
| `command.unknown_site` | `reject-command-unknown-site` |
| `command.unknown_room` | `reject-command-unknown-room` |
| `command.unknown_wall` | `reject-command-unknown-wall` |
| `command.unknown_tour` | `reject-command-unknown-tour` |
| `command.unknown_line` | `reject-command-unknown-line` |
| `command.unknown_voyage` | `reject-command-unknown-voyage` |
| `command.unknown_contract` | `reject-command-unknown-contract` |
| `command.unknown_partner` | `reject-command-unknown-partner` |
| `command.unknown_part` | `reject-command-unknown-part` |
| `command.unknown_lot` | `reject-command-unknown-lot` |
| `command.not_owner` | `reject-command-not-owner` |
| `build.wall.bad_angle` | `reject-build-wall-bad-angle` |
| `build.wall.zero_length` | `reject-build-wall-zero-length` |
| `build.wall.not_own_ground` | `reject-build-wall-not-own-ground` |
| `build.wall.rented_hull` | `reject-build-wall-rented-hull` |
| `build.wall.unknown_kind` | `reject-build-wall-unknown-kind` |
| `build.wall.insufficient_funds` | `reject-build-wall-insufficient-funds` |
| `build.remove_wall.rented_hull` | `reject-build-remove-wall-rented-hull` |
| `build.room_kind.unknown_kind` | `reject-build-room-kind-unknown-kind` |
| `build.room_kind.insufficient_funds` | `reject-build-room-kind-insufficient-funds` |
| `build.opening.outside_wall` | `reject-build-opening-outside-wall` |
| `build.opening.unknown_kind` | `reject-build-opening-unknown-kind` |
| `build.opening.rented_hull` | `reject-build-opening-rented-hull` |
| `build.opening.insufficient_funds` | `reject-build-opening-insufficient-funds` |
| `build.floor.too_many_floors` | `reject-build-floor-too-many-floors` |
| `build.floor.rented_hull` | `reject-build-floor-rented-hull` |
| `build.floor.insufficient_funds` | `reject-build-floor-insufficient-funds` |
| `build.floor_height.out_of_range` | `reject-build-floor-height-out-of-range` |
| `build.yard.not_own_ground` | `reject-build-yard-not-own-ground` |
| `build.yard.unknown_kind` | `reject-build-yard-unknown-kind` |
| `build.yard.insufficient_funds` | `reject-build-yard-insufficient-funds` |
| `site.auto_fit.has_sorting` | `reject-site-auto-fit-has-sorting` |
| `site.rent.not_for_rent` | `reject-site-rent-not-for-rent` |
| `site.rent.insufficient_funds` | `reject-site-rent-insufficient-funds` |
| `line.set.same_site` | `reject-line-set-same-site` |
| `sortplan.set.unknown_chute` | `reject-sortplan-set-unknown-chute` |
| `slot.book.no_free_slot` | `reject-slot-book-no-free-slot` |
| `slot.book.insufficient_funds` | `reject-slot-book-insufficient-funds` |
| `contract.offer.bad_window` | `reject-contract-offer-bad-window` |
| `contract.accept.not_open` | `reject-contract-accept-not-open` |
| `handover.agree.self` | `reject-handover-agree-self` |
| `staff.hire.post_taken` | `reject-staff-hire-post-taken` |
| `staff.hire.insufficient_funds` | `reject-staff-hire-insufficient-funds` |
| `grid.place.unknown_part` | `reject-grid-place-unknown-part` |
| `grid.place.blocked` | `reject-grid-place-blocked` |
| `grid.place.wrong_room` | `reject-grid-place-wrong-room` |
| `grid.place.insufficient_funds` | `reject-grid-place-insufficient-funds` |
| `grid.apply_blueprint.unknown_blueprint` | `reject-grid-apply-blueprint-unknown-blueprint` |
| `build.confirm.no_draft` | `reject-build-confirm-no-draft` |
| `build.confirm.insufficient_funds` | `reject-build-confirm-insufficient-funds` |
| `site.set_hours.bad_hours` | `reject-site-set-hours-bad-hours` |
| `command.firm_liquidated` | `reject-command-firm-liquidated` |
| `command.unknown_agreement` | `reject-command-unknown-agreement` |
| `command.unknown_template` | `reject-command-unknown-template` |
| `command.unknown_opening` | `reject-command-unknown-opening` |
| `command.unknown_yard` | `reject-command-unknown-yard` |
| `command.unknown_auction_lot` | `reject-command-unknown-auction-lot` |
| `site.rent.taken` | `reject-site-rent-taken` |
| `site.rent.occupied` | `reject-site-rent-occupied` |
| `site.rent.unknown_building` | `reject-site-rent-unknown-building` |
| `site.rent.no_license` | `reject-site-rent-no-license` |
| `site.close.not_your_site` | `reject-site-close-not-your-site` |
| `staff.hire.no_applicant` | `reject-staff-hire-no-applicant` |
| `staff.hire.operator_post` | `reject-staff-hire-operator-post` |
| `staff.hire.not_your_site` | `reject-staff-hire-not-your-site` |
| `site.set_hours.operator_hours` | `reject-site-set-hours-operator-hours` |
| `site.set_hours.not_your_site` | `reject-site-set-hours-not-your-site` |
| `route.set.unknown_stop` | `reject-route-set-unknown-stop` |
| `route.set.duplicate_stop` | `reject-route-set-duplicate-stop` |
| `route.set.unreachable_stop` | `reject-route-set-unreachable-stop` |
| `route.set.stop_done` | `reject-route-set-stop-done` |
| `sortplan.set.unknown_target` | `reject-sortplan-set-unknown-target` |
| `sortplan.set.no_sorting_role` | `reject-sortplan-set-no-sorting-role` |
| `line.set.unknown_site` | `reject-line-set-unknown-site` |
| `line.set.not_own_site` | `reject-line-set-not-own-site` |
| `line.set.unknown_vehicle` | `reject-line-set-unknown-vehicle` |
| `line.set.vehicle_unsuited` | `reject-line-set-vehicle-unsuited` |
| `line.set.vehicle_busy` | `reject-line-set-vehicle-busy` |
| `line.set.no_road` | `reject-line-set-no-road` |
| `line.set.no_dock` | `reject-line-set-no-dock` |
| `line.set.timetable_overlap` | `reject-line-set-timetable-overlap` |
| `line.set.bad_time` | `reject-line-set-bad-time` |
| `line.set.no_departure` | `reject-line-set-no-departure` |
| `line.set.mode_unavailable` | `reject-line-set-mode-unavailable` |
| `line.set.shift_too_short` | `reject-line-set-shift-too-short` |
| `line.set.no_connection` | `reject-line-set-no-connection` |
| `slot.book.closed` | `reject-slot-book-closed` |
| `slot.book.invalid_count` | `reject-slot-book-invalid-count` |
| `slot.book.unit_not_allowed` | `reject-slot-book-unit-not-allowed` |
| `contract.offer.unknown_leg` | `reject-contract-offer-unknown-leg` |
| `contract.offer.invalid_amount` | `reject-contract-offer-invalid-amount` |
| `contract.offer.invalid_fee` | `reject-contract-offer-invalid-fee` |
| `contract.offer.invalid_penalty` | `reject-contract-offer-invalid-penalty` |
| `contract.offer.window_passed` | `reject-contract-offer-window-passed` |
| `contract.offer.cannot_pay` | `reject-contract-offer-cannot-pay` |
| `contract.accept.own_offer` | `reject-contract-accept-own-offer` |
| `contract.accept.already_taken` | `reject-contract-accept-already-taken` |
| `contract.accept.no_rights` | `reject-contract-accept-no-rights` |
| `contract.accept.limit_reached` | `reject-contract-accept-limit-reached` |
| `contract.accept.trust_too_low` | `reject-contract-accept-trust-too-low` |
| `contract.withdraw.already_accepted` | `reject-contract-withdraw-already-accepted` |
| `handover.agree.unknown_firm` | `reject-handover-agree-unknown-firm` |
| `handover.agree.invalid_rate` | `reject-handover-agree-invalid-rate` |
| `handover.agree.invalid_penalty` | `reject-handover-agree-invalid-penalty` |
| `handover.agree.already_active` | `reject-handover-agree-already-active` |
| `handover.cancel.unknown_agreement` | `reject-handover-cancel-unknown-agreement` |
| `build.wall.overlap` | `reject-build-wall-overlap` |
| `build.wall.unsupported` | `reject-build-wall-unsupported` |
| `build.remove_wall.room_in_use` | `reject-build-remove-wall-room-in-use` |
| `build.remove_wall.supports_floor_above` | `reject-build-remove-wall-supports-floor-above` |
| `build.floor.no_support` | `reject-build-floor-no-support` |
| `build.floor_height.rented_hull` | `reject-build-floor-height-rented-hull` |
| `build.floor_height.parts_too_high` | `reject-build-floor-height-parts-too-high` |
| `build.floor_height.insufficient_funds` | `reject-build-floor-height-insufficient-funds` |
| `build.opening.not_ground_floor` | `reject-build-opening-not-ground-floor` |
| `build.opening.on_diagonal` | `reject-build-opening-on-diagonal` |
| `build.opening.overlap` | `reject-build-opening-overlap` |
| `build.room_kind.rented_hull` | `reject-build-room-kind-rented-hull` |
| `build.yard.occupied` | `reject-build-yard-occupied` |
| `build.yard.rented_hull` | `reject-build-yard-rented-hull` |
| `build.cancel.no_draft` | `reject-build-cancel-no-draft` |
| `grid.place.outside` | `reject-grid-place-outside` |
| `grid.place.level` | `reject-grid-place-level` |
| `grid.apply_blueprint.checksum` | `reject-grid-apply-blueprint-checksum` |
| `grid.apply_blueprint.version` | `reject-grid-apply-blueprint-version` |
| `grid.apply_blueprint.unknown_kind` | `reject-grid-apply-blueprint-unknown-kind` |
| `grid.apply_blueprint.conflict` | `reject-grid-apply-blueprint-conflict` |
| `site.auto_fit.not_empty` | `reject-site-auto-fit-not-empty` |
| `site.auto_fit.too_small` | `reject-site-auto-fit-too-small` |
| `site.auto_fit.room_kind` | `reject-site-auto-fit-room-kind` |
| `site.auto_fit.no_door` | `reject-site-auto-fit-no-door` |
| `site.auto_fit.insufficient_funds` | `reject-site-auto-fit-insufficient-funds` |
| `site.save_template.empty` | `reject-site-save-template-empty` |
| `auction.bid.insufficient_funds` | `reject-auction-bid-insufficient-funds` |
| `auction.bid.below_minimum` | `reject-auction-bid-below-minimum` |
| `auction.bid.closed` | `reject-auction-bid-closed` |
| `auction.bid.unknown_lot` | `reject-auction-bid-unknown-lot` |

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

### `parcel.created`

```json
{
  "parcel.created": {
    "parcel": 77,
    "at": {
      "citizen": 5
    },
    "carrier": 0,
    "tier": "s",
    "add_ons": [
      "fragile"
    ],
    "sender": {
      "kind": {
        "citizen": 5
      },
      "address": 10,
      "post_code": {
        "country": 0,
        "district": 3,
        "quarter": 12
      }
    },
    "recipient": {
      "kind": {
        "citizen": 9
      },
      "address": 61,
      "post_code": {
        "country": 0,
        "district": 3,
        "quarter": 12
      }
    },
    "cause": "gift",
    "label": "handwritten",
    "service": 0
  }
}
```

### `parcel.accepted`

```json
{
  "parcel.accepted": {
    "parcel": 77,
    "at": {
      "store": 2
    },
    "carrier": 0,
    "site": 2
  }
}
```

### `parcel.accept.rejected`

```json
{
  "parcel.accept.rejected": {
    "parcel": 77,
    "at": {
      "citizen": 5
    },
    "carrier": 0,
    "reason": "store_full",
    "site": 2,
    "service": 0
  }
}
```

### `parcel.collected`

```json
{
  "parcel.collected": {
    "parcel": 77,
    "at": {
      "vehicle": 3
    },
    "carrier": 0,
    "tour": 1
  }
}
```

### `parcel.scanned`

```json
{
  "parcel.scanned": {
    "parcel": 77,
    "at": {
      "part": {
        "site": 1,
        "part": 12,
        "offset_dm": 35
      }
    },
    "carrier": 0,
    "read": false
  }
}
```

### `parcel.missorted`

```json
{
  "parcel.missorted": {
    "parcel": 77,
    "at": {
      "unit": 30
    },
    "carrier": 0,
    "target": {
      "site": 5
    }
  }
}
```

### `parcel.sorted`

```json
{
  "parcel.sorted": {
    "parcel": 77,
    "at": {
      "unit": 31
    },
    "carrier": 0,
    "target": {
      "site": 4
    }
  }
}
```

### `parcel.delivered`

```json
{
  "parcel.delivered": {
    "parcel": 77,
    "at": {
      "citizen": 9
    },
    "carrier": 0,
    "kind": "handed_over"
  }
}
```

### `parcel.dropped`

```json
{
  "parcel.dropped": {
    "parcel": 77,
    "at": {
      "doorstep": 61
    },
    "carrier": 0
  }
}
```

### `parcel.stolen`

```json
{
  "parcel.stolen": {
    "parcel": 77,
    "at": "thief",
    "carrier": 0,
    "thief": 14,
    "service": 0
  }
}
```

### `parcel.damaged`

```json
{
  "parcel.damaged": {
    "parcel": 77,
    "at": {
      "doorstep": 61
    },
    "carrier": 0,
    "condition": "damaged"
  }
}
```

### `parcel.returned`

```json
{
  "parcel.returned": {
    "parcel": 77,
    "at": {
      "store": 2
    },
    "carrier": 0
  }
}
```

### `parcel.lost`

```json
{
  "parcel.lost": {
    "parcel": 77,
    "at": {
      "vehicle": 3
    },
    "carrier": 0
  }
}
```

### `unit.closed`

```json
{
  "unit.closed": {
    "unit": 31,
    "site": 1,
    "target": {
      "site": 4
    },
    "parcels": 48
  }
}
```

### `unit.loaded`

```json
{
  "unit.loaded": {
    "unit": 31,
    "at": {
      "site": 1
    },
    "into": {
      "vehicle": 8
    }
  }
}
```

### `unit.unloaded`

```json
{
  "unit.unloaded": {
    "unit": 31,
    "at": {
      "terminal": {
        "city": 3,
        "mode": "sea"
      }
    },
    "from": {
      "vehicle": 8
    }
  }
}
```

### `tour.started`

```json
{
  "tour.started": {
    "tour": 1,
    "vehicle": 3,
    "driver": 20
  }
}
```

### `tour.stop_done`

```json
{
  "tour.stop_done": {
    "tour": 1,
    "stop": 4,
    "parcels": 3,
    "outcome": "served",
    "counts": {
      "handed_over": 2,
      "mailbox": 0,
      "doorstep": 1,
      "back_to_counter": 0,
      "returned_to_store": 0,
      "collected": 0,
      "left_behind": 0
    }
  }
}
```

### `tour.ended`

```json
{
  "tour.ended": {
    "tour": 1,
    "left_over": 0,
    "reason": "done",
    "missed_stops": 0
  }
}
```

### `line.departed`

```json
{
  "line.departed": {
    "line": 0,
    "vehicle": 8,
    "driver": 12,
    "units": 6,
    "late_ticks": 0,
    "left_behind": [
      40
    ]
  }
}
```

### `line.arrived`

```json
{
  "line.arrived": {
    "line": 0,
    "vehicle": 8,
    "site": 4,
    "units": 6,
    "late_ticks": 3
  }
}
```

### `voyage.departed`

```json
{
  "voyage.departed": {
    "voyage": 7,
    "mode": "sea",
    "units": 12
  }
}
```

### `voyage.arrived`

```json
{
  "voyage.arrived": {
    "voyage": 7,
    "mode": "sea",
    "delay_ticks": 40
  }
}
```

### `customs.arrived`

```json
{
  "customs.arrived": {
    "unit": 50,
    "country": 1,
    "parcels": 300
  }
}
```

### `customs.cleared`

```json
{
  "customs.cleared": {
    "unit": 50,
    "country": 1,
    "fee": 45000,
    "wait_ticks": 96
  }
}
```

### `customs.seized`

```json
{
  "customs.seized": {
    "parcel": 80,
    "at": {
      "unit": 50
    },
    "carrier": 0,
    "country": 1
  }
}
```

### `handover.done`

```json
{
  "handover.done": {
    "parcel": 77,
    "at": {
      "store": 12
    },
    "from": 0,
    "to": 2
  }
}
```

### `loyalty.changed`

```json
{
  "loyalty.changed": {
    "holder": {
      "citizen": 9
    },
    "firm": 0,
    "change": -3,
    "old": 10,
    "new": 7,
    "reason": "late"
  }
}
```

### `build.wall_built`

```json
{
  "build.wall_built": {
    "site": 1,
    "wall": 3,
    "floor": 0,
    "length_m": 24
  }
}
```

### `build.wall_removed`

```json
{
  "build.wall_removed": {
    "site": 1,
    "wall": 3
  }
}
```

### `build.room_changed`

```json
{
  "build.room_changed": {
    "site": 1,
    "room": 1,
    "kind": "hall",
    "area_m2": 576
  }
}
```

### `build.opening_built`

```json
{
  "build.opening_built": {
    "site": 1,
    "wall": 3,
    "opening": 0,
    "kind": "dock_gate"
  }
}
```

### `build.floor_added`

```json
{
  "build.floor_added": {
    "site": 1,
    "floor": 1
  }
}
```

### `build.yard_built`

```json
{
  "build.yard_built": {
    "site": 1,
    "yard": 0,
    "kind": "parking"
  }
}
```

### `build.floor_height_changed`

```json
{
  "build.floor_height_changed": {
    "site": 1,
    "floor": 0,
    "height_m": 6
  }
}
```

### `site.fitted`

```json
{
  "site.fitted": {
    "site": 2,
    "parts": 7
  }
}
```

### `site.rented`

```json
{
  "site.rented": {
    "firm": 0,
    "site": 2,
    "building": 42,
    "kind": "counter"
  }
}
```

### `site.closed`

```json
{
  "site.closed": {
    "firm": 0,
    "site": 2
  }
}
```

### `route.changed`

```json
{
  "route.changed": {
    "tour": 0,
    "stops": 2
  }
}
```

### `line.changed`

```json
{
  "line.changed": {
    "line": 0,
    "from": 1,
    "to": 4
  }
}
```

### `sortplan.changed`

```json
{
  "sortplan.changed": {
    "site": 1,
    "chutes": 2
  }
}
```

### `slot.booked`

```json
{
  "slot.booked": {
    "firm": 0,
    "slot": 0,
    "voyage": 7,
    "slots": 2
  }
}
```

### `contract.offered`

```json
{
  "contract.offered": {
    "contract": 0,
    "client": 1
  }
}
```

### `contract.accepted`

```json
{
  "contract.accepted": {
    "contract": 0,
    "carrier": 0
  }
}
```

### `handover.agreed`

```json
{
  "handover.agreed": {
    "agreement": 0,
    "firm": 0,
    "partner": 1,
    "rate": 350
  }
}
```

### `staff.hired`

```json
{
  "staff.hired": {
    "site": 1,
    "post": 3,
    "citizen": 20
  }
}
```

### `grid.part_placed`

```json
{
  "grid.part_placed": {
    "site": 1,
    "part": 5,
    "kind": "conveyor"
  }
}
```

### `grid.part_removed`

```json
{
  "grid.part_removed": {
    "site": 1,
    "part": 5
  }
}
```

### `grid.part_rotated`

```json
{
  "grid.part_rotated": {
    "site": 1,
    "part": 5
  }
}
```

### `grid.part_moved`

```json
{
  "grid.part_moved": {
    "site": 1,
    "part": 5
  }
}
```

### `grid.line_drawn`

```json
{
  "grid.line_drawn": {
    "site": 1,
    "parts": 12
  }
}
```

### `grid.blueprint_applied`

```json
{
  "grid.blueprint_applied": {
    "site": 1,
    "blueprint": "post_shop",
    "parts": 9
  }
}
```

### `firm.brand_changed`

```json
{
  "firm.brand_changed": {
    "firm": 0,
    "style": "color_and_logo",
    "color_rgb": 12599328
  }
}
```

### `site.painted`

```json
{
  "site.painted": {
    "site": 1,
    "scope": "roof"
  }
}
```

### `site.template_saved`

```json
{
  "site.template_saved": {
    "site": 1,
    "template": 0
  }
}
```

### `build.confirmed`

```json
{
  "build.confirmed": {
    "firm": 0,
    "on": {
      "site": 1
    },
    "cost": 1250000
  }
}
```

### `build.cancelled`

```json
{
  "build.cancelled": {
    "firm": 0,
    "on": {
      "site": 1
    }
  }
}
```

### `site.hours_set`

```json
{
  "site.hours_set": {
    "site": 1,
    "hours": [
      {
        "start_minute": 480,
        "minutes": 600,
        "weekdays": 63
      }
    ]
  }
}
```

### `staff.released`

```json
{
  "staff.released": {
    "site": 1,
    "citizen": 12
  }
}
```

### `site.closing`

```json
{
  "site.closing": {
    "site": 1,
    "closes": 864000
  }
}
```

### `site.roles_changed`

```json
{
  "site.roles_changed": {
    "site": 1,
    "old": [
      "acceptance"
    ],
    "new": [
      "acceptance",
      "sorting"
    ]
  }
}
```

### `counter.queue_left`

```json
{
  "counter.queue_left": {
    "site": 1,
    "citizen": 9
  }
}
```

### `tour.held`

```json
{
  "tour.held": {
    "site": 1,
    "district": 2,
    "reason": "no_driver"
  }
}
```

### `parcel.ready_for_pickup`

```json
{
  "parcel.ready_for_pickup": {
    "parcel": 77,
    "at": {
      "store": 2
    },
    "carrier": 0,
    "until": 1296000
  }
}
```

### `parcel.back_in_store`

```json
{
  "parcel.back_in_store": {
    "parcel": 77,
    "at": {
      "store": 1
    },
    "carrier": 0,
    "reason": "shift_end"
  }
}
```

### `unit.opened`

```json
{
  "unit.opened": {
    "unit": 31,
    "site": 1
  }
}
```

### `line.cancelled`

```json
{
  "line.cancelled": {
    "line": 0,
    "reason": "no_driver"
  }
}
```

### `line.relief_sent`

```json
{
  "line.relief_sent": {
    "line": 0,
    "vehicle": 9,
    "broken_vehicle": 8
  }
}
```

### `line.removed`

```json
{
  "line.removed": {
    "line": 0
  }
}
```

### `unit.shortage`

```json
{
  "unit.shortage": {
    "site": 1,
    "kind": "roll_cage",
    "empty": 2
  }
}
```

### `route.unreachable`

```json
{
  "route.unreachable": {
    "site": 1,
    "parcels": 14
  }
}
```

### `terminal.crane_stopped`

```json
{
  "terminal.crane_stopped": {
    "city": 3,
    "mode": "sea",
    "wind_bft": 9
  }
}
```

### `terminal.crane_resumed`

```json
{
  "terminal.crane_resumed": {
    "city": 3,
    "mode": "sea",
    "wind_bft": 7
  }
}
```

### `unit.left_behind`

```json
{
  "unit.left_behind": {
    "unit": 40,
    "voyage": 7,
    "reason": "cutoff"
  }
}
```

### `contract.withdrawn`

```json
{
  "contract.withdrawn": {
    "contract": 0
  }
}
```

### `contract.expired`

```json
{
  "contract.expired": {
    "contract": 0
  }
}
```

### `contract.fulfilled`

```json
{
  "contract.fulfilled": {
    "contract": 0,
    "day": 5
  }
}
```

### `contract.breached`

```json
{
  "contract.breached": {
    "contract": 0,
    "day": 6,
    "reason": "late"
  }
}
```

### `contract.cancelled`

```json
{
  "contract.cancelled": {
    "contract": 0,
    "reason": "too_many_breaches"
  }
}
```

### `handover.proposed`

```json
{
  "handover.proposed": {
    "agreement": 0,
    "firm": 0,
    "partner": 1
  }
}
```

### `handover.cancelled`

```json
{
  "handover.cancelled": {
    "agreement": 0,
    "ends_day": 40
  }
}
```

### `handover.ended`

```json
{
  "handover.ended": {
    "agreement": 0
  }
}
```

### `handover.rejected`

```json
{
  "handover.rejected": {
    "parcel": 77,
    "from": 0,
    "to": 1,
    "at": {
      "store": 1
    },
    "reason": "store_full"
  }
}
```

### `handover.postage_set`

```json
{
  "handover.postage_set": {
    "firm": 0,
    "city": 3,
    "enabled": true
  }
}
```

### `trust.changed`

```json
{
  "trust.changed": {
    "firm": 1,
    "country": 0,
    "change": 2,
    "reason": "fulfilled"
  }
}
```

### `debt.opened`

```json
{
  "debt.opened": {
    "debt": 0,
    "debtor": {
      "firm": 1
    },
    "creditor": {
      "firm": 0
    },
    "amount": 40000,
    "reason": "penalty"
  }
}
```

### `debt.settled`

```json
{
  "debt.settled": {
    "debt": 0,
    "debtor": {
      "firm": 1
    },
    "creditor": {
      "firm": 0
    },
    "amount": 40000,
    "reason": "penalty"
  }
}
```

### `build.opening_removed`

```json
{
  "build.opening_removed": {
    "site": 1,
    "opening": 2
  }
}
```

### `build.yard_removed`

```json
{
  "build.yard_removed": {
    "site": 1,
    "yard": 0
  }
}
```

### `build.floor_removed`

```json
{
  "build.floor_removed": {
    "site": 1,
    "floor": 1
  }
}
```

### `template.deleted`

```json
{
  "template.deleted": {
    "template": 0
  }
}
```

### `template.applied`

```json
{
  "template.applied": {
    "on": {
      "lot": 0
    },
    "template": 0,
    "parts": 24
  }
}
```

### `state_aid.granted`

```json
{
  "state_aid.granted": {
    "country": 0,
    "firm": 2,
    "amount": 50000000,
    "cash_before": -1200000
  }
}
```

### `firm.liquidated`

```json
{
  "firm.liquidated": {
    "firm": 2,
    "country": 0
  }
}
```

### `market.opened`

```json
{
  "market.opened": {
    "country": 0
  }
}
```

### `auction.opened`

```json
{
  "auction.opened": {
    "lot": 0,
    "asset": {
      "site": 5
    },
    "min_bid": 2000000,
    "closes": 2592000
  }
}
```

### `auction.bid_placed`

```json
{
  "auction.bid_placed": {
    "lot": 0,
    "firm": 0,
    "amount": 2500000
  }
}
```

### `auction.sold`

```json
{
  "auction.sold": {
    "lot": 0,
    "buyer": 0,
    "amount": 2500000
  }
}
```

### `auction.unsold`

```json
{
  "auction.unsold": {
    "lot": 1
  }
}
```

### `staff.dismissed`

```json
{
  "staff.dismissed": {
    "citizen": 12,
    "firm": 2,
    "reason": "liquidation"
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

### `query.parcel.trace`

Shipment chain: every station of a shipment with tick, place, carrier and cause (ParcelTraceView). Public.

```json
{"parcel": 77}
```

### `query.parcel.list`

Shipment chain: shipments filtered by place (at), state and service (ParcelListView); all filters optional. Public.

```json
{"at": {"store": 2}, "state": "accepted", "service": 0}
```

### `query.citizen.parcels`

Shipment chain: shipments a citizen sent and receives (CitizenParcelsView). Public.

```json
{"citizen": 5}
```

### `query.chain.stats`

Shipment chain: transit times, backlogs and losses per firm and country (ChainStatsView). Public.

```json
{}
```

### `query.site.info`

Shipment chain: roles, store, posts, throughput and backlog of a site (SiteInfoView). Private to the firm.

```json
{"site": 1}
```

### `query.site.sortplan`

Shipment chain: chutes of a site and their destinations (SortplanView). Private to the firm.

```json
{"site": 1}
```

### `query.firm.network`

Shipment chain: sites, lines and timetables of a firm (FirmNetworkView). Private to the firm.

```json
{"firm": 0}
```

### `query.route.table`

Shipment chain: routing table of a site, per destination postal code the next site and departure (RouteTableView). Private to the firm.

```json
{"site": 1}
```

### `query.tour.info`

Shipment chain: stop list, vehicle, driver and progress of a tour (TourInfoView). Private to the firm.

```json
{"tour": 1}
```

### `query.unit.info`

Shipment chain: kind, state, destination, place and content of a container (UnitInfoView). Private to the firm.

```json
{"unit": 31}
```

### `query.voyage.list`

Shipment chain: trips of the public shipping line, railway and airline with free places (VoyageListView); mode optional. Public.

```json
{"mode": "sea"}
```

### `query.contract.list`

Shipment chain: open and running contracts between firms (ContractListView); firm optional. Public.

```json
{"firm": 0}
```

### `query.firm.agreements`

Shipment chain: standing agreements of a firm; rates and penalties only for its two firms (FirmAgreementsView). Public.

```json
{"firm": 0}
```

### `query.site.check`

Shipment chain: findings of the building check of a site (SiteCheckView). Private to the firm.

```json
{"site": 1}
```

### `query.build.preview`

Shipment chain: length, closed room area, cost and findings of a wall before build.wall (BuildPreviewView). Private to the firm.

```json
{"firm": 0, "on": {"lot": 0}, "floor": 0, "from": {"x_m": 0, "y_m": 0}, "to": {"x_m": 24, "y_m": 0}, "kind": "brick"}
```

### `query.line.info`

Shipment chain: one line with its timetable and the trip under way (LineInfoView). Private to the firm.

```json
{"line": 0}
```

### `query.citizen.contacts`

Shipment chain: the people a citizen writes to and sends gifts to (CitizenContactsView). Public.

```json
{"citizen": 9}
```

### `query.contract.info`

Shipment chain: one contract with its fulfilled and broken days; amounts only for its two firms (ContractInfoView). Public.

```json
{"contract": 0}
```

### `query.firm.trust`

Shipment chain: trust of a firm per country with its level and limit of open contracts (FirmTrustView). Public.

```json
{"firm": 0}
```

### `query.build.plan`

Shipment chain: shell, draft and ids of walls, rooms, openings, yards and parts of a site or lot (BuildPlanView). Private to the firm.

```json
{"firm": 0, "on": {"lot": 0}}
```

### `query.template.list`

Shipment chain: the saved templates of a firm (TemplateListView). Private to the firm.

```json
{"firm": 0}
```

### `query.blueprint.site`

Shipment chain: a site written as a blueprint text (BlueprintSiteView). Private to the firm.

```json
{"firm": 0, "site": 1}
```

### `query.auction.list`

Shipment chain: lots for sale after a liquidation (AuctionListView). Public.

```json
{}
```

### `query.firm.profile`

Shipment chain: colour, brand, status and state post of a firm (FirmProfileView). Public.

```json
{"firm": 0}
```

## Sendungskette: Besitz der Namen

Jeder Name der Sendungskette gehört genau einer Spur und einer Datei unter `crates/sim/src/chain/` (`chain::OWNERS`). Ablehnungscodes gehören der Spur ihres Kommandos, `command.*` der Spur 0. Rümpfe lehnen mit `command.not_implemented` ab, Abfragen liefern `implemented: false`.

| Name | Art | Spur | Datei | Sichtbar |
| --- | --- | --- | --- | --- |
| `build.wall` | Kommando | K | `build.rs` |  |
| `build.remove_wall` | Kommando | K | `build.rs` |  |
| `build.room_kind` | Kommando | K | `build.rs` |  |
| `build.opening` | Kommando | K | `build.rs` |  |
| `build.floor` | Kommando | K | `build.rs` |  |
| `build.yard` | Kommando | K | `build.rs` |  |
| `build.floor_height` | Kommando | K | `build.rs` |  |
| `site.auto_fit` | Kommando | K | `build.rs` |  |
| `site.rent` | Kommando | B | `site.rs` |  |
| `site.close` | Kommando | B | `site.rs` |  |
| `route.set` | Kommando | C | `tour.rs` |  |
| `line.set` | Kommando | G | `line.rs` |  |
| `sortplan.set` | Kommando | E | `sorting.rs` |  |
| `slot.book` | Kommando | H | `voyage.rs` |  |
| `contract.offer` | Kommando | I | `contract.rs` |  |
| `contract.accept` | Kommando | I | `contract.rs` |  |
| `handover.agree` | Kommando | I | `handover.rs` |  |
| `staff.hire` | Kommando | B | `staff.rs` |  |
| `grid.place` | Kommando | K | `build.rs` |  |
| `grid.remove` | Kommando | K | `build.rs` |  |
| `grid.rotate` | Kommando | K | `build.rs` |  |
| `grid.move` | Kommando | K | `build.rs` |  |
| `grid.draw_line` | Kommando | K | `build.rs` |  |
| `grid.apply_blueprint` | Kommando | K | `build.rs` |  |
| `firm.set_brand` | Kommando | B | `site.rs` |  |
| `site.set_paint` | Kommando | K | `build.rs` |  |
| `site.save_template` | Kommando | K | `build.rs` |  |
| `build.confirm` | Kommando | K | `build.rs` |  |
| `build.cancel` | Kommando | K | `build.rs` |  |
| `site.set_hours` | Kommando | B | `site.rs` |  |
| `contract.withdraw` | Kommando | I | `contract.rs` |  |
| `handover.cancel` | Kommando | I | `handover.rs` |  |
| `handover.allow_postage` | Kommando | I | `handover.rs` |  |
| `line.remove` | Kommando | G | `line.rs` |  |
| `build.remove_opening` | Kommando | K | `build.rs` |  |
| `build.remove_yard` | Kommando | K | `build.rs` |  |
| `build.remove_floor` | Kommando | K | `build.rs` |  |
| `template.delete` | Kommando | K | `build.rs` |  |
| `template.apply` | Kommando | K | `build.rs` |  |
| `auction.bid` | Kommando | O | `state_post.rs` |  |
| `parcel.created` | Event | A | `parcel.rs` |  |
| `parcel.accepted` | Event | B | `counter.rs` |  |
| `parcel.accept.rejected` | Event | B | `counter.rs` |  |
| `parcel.collected` | Event | C | `tour.rs` |  |
| `parcel.scanned` | Event | E | `sorting.rs` |  |
| `parcel.missorted` | Event | E | `sorting.rs` |  |
| `parcel.sorted` | Event | E | `sorting.rs` |  |
| `parcel.delivered` | Event | C | `delivery.rs` |  |
| `parcel.dropped` | Event | C | `delivery.rs` |  |
| `parcel.stolen` | Event | C | `delivery.rs` |  |
| `parcel.damaged` | Event | C | `delivery.rs` |  |
| `parcel.returned` | Event | C | `delivery.rs` |  |
| `parcel.lost` | Event | A | `parcel.rs` |  |
| `unit.closed` | Event | E | `units.rs` |  |
| `unit.loaded` | Event | E | `units.rs` |  |
| `unit.unloaded` | Event | E | `units.rs` |  |
| `tour.started` | Event | C | `tour.rs` |  |
| `tour.stop_done` | Event | C | `tour.rs` |  |
| `tour.ended` | Event | C | `tour.rs` |  |
| `line.departed` | Event | G | `line.rs` |  |
| `line.arrived` | Event | G | `line.rs` |  |
| `voyage.departed` | Event | H | `voyage.rs` |  |
| `voyage.arrived` | Event | H | `voyage.rs` |  |
| `customs.arrived` | Event | H | `border.rs` |  |
| `customs.cleared` | Event | H | `border.rs` |  |
| `customs.seized` | Event | H | `border.rs` |  |
| `handover.done` | Event | I | `handover.rs` |  |
| `loyalty.changed` | Event | C | `delivery.rs` |  |
| `build.wall_built` | Event | K | `build.rs` |  |
| `build.wall_removed` | Event | K | `build.rs` |  |
| `build.room_changed` | Event | K | `build.rs` |  |
| `build.opening_built` | Event | K | `build.rs` |  |
| `build.floor_added` | Event | K | `build.rs` |  |
| `build.yard_built` | Event | K | `build.rs` |  |
| `build.floor_height_changed` | Event | K | `build.rs` |  |
| `site.fitted` | Event | K | `build.rs` |  |
| `site.rented` | Event | B | `site.rs` |  |
| `site.closed` | Event | B | `site.rs` |  |
| `route.changed` | Event | C | `tour.rs` |  |
| `line.changed` | Event | G | `line.rs` |  |
| `sortplan.changed` | Event | E | `sorting.rs` |  |
| `slot.booked` | Event | H | `voyage.rs` |  |
| `contract.offered` | Event | I | `contract.rs` |  |
| `contract.accepted` | Event | I | `contract.rs` |  |
| `handover.agreed` | Event | I | `handover.rs` |  |
| `staff.hired` | Event | B | `staff.rs` |  |
| `grid.part_placed` | Event | K | `build.rs` |  |
| `grid.part_removed` | Event | K | `build.rs` |  |
| `grid.part_rotated` | Event | K | `build.rs` |  |
| `grid.part_moved` | Event | K | `build.rs` |  |
| `grid.line_drawn` | Event | K | `build.rs` |  |
| `grid.blueprint_applied` | Event | K | `build.rs` |  |
| `firm.brand_changed` | Event | B | `site.rs` |  |
| `site.painted` | Event | K | `build.rs` |  |
| `site.template_saved` | Event | K | `build.rs` |  |
| `build.confirmed` | Event | K | `build.rs` |  |
| `build.cancelled` | Event | K | `build.rs` |  |
| `site.hours_set` | Event | B | `site.rs` |  |
| `staff.released` | Event | B | `staff.rs` |  |
| `site.closing` | Event | B | `site.rs` |  |
| `site.roles_changed` | Event | B | `site.rs` |  |
| `counter.queue_left` | Event | B | `counter.rs` |  |
| `tour.held` | Event | C | `tour.rs` |  |
| `parcel.ready_for_pickup` | Event | C | `delivery.rs` |  |
| `parcel.back_in_store` | Event | C | `tour.rs` |  |
| `unit.opened` | Event | E | `units.rs` |  |
| `line.cancelled` | Event | G | `line.rs` |  |
| `line.relief_sent` | Event | G | `line.rs` |  |
| `line.removed` | Event | G | `line.rs` |  |
| `unit.shortage` | Event | G | `line.rs` |  |
| `route.unreachable` | Event | G | `network.rs` |  |
| `terminal.crane_stopped` | Event | H | `terminal.rs` |  |
| `terminal.crane_resumed` | Event | H | `terminal.rs` |  |
| `unit.left_behind` | Event | H | `voyage.rs` |  |
| `contract.withdrawn` | Event | I | `contract.rs` |  |
| `contract.expired` | Event | I | `contract.rs` |  |
| `contract.fulfilled` | Event | I | `contract.rs` |  |
| `contract.breached` | Event | I | `contract.rs` |  |
| `contract.cancelled` | Event | I | `contract.rs` |  |
| `handover.proposed` | Event | I | `handover.rs` |  |
| `handover.cancelled` | Event | I | `handover.rs` |  |
| `handover.ended` | Event | I | `handover.rs` |  |
| `handover.rejected` | Event | I | `handover.rs` |  |
| `handover.postage_set` | Event | I | `handover.rs` |  |
| `trust.changed` | Event | I | `contract.rs` |  |
| `debt.opened` | Event | I | `contract.rs` |  |
| `debt.settled` | Event | I | `contract.rs` |  |
| `build.opening_removed` | Event | K | `build.rs` |  |
| `build.yard_removed` | Event | K | `build.rs` |  |
| `build.floor_removed` | Event | K | `build.rs` |  |
| `template.deleted` | Event | K | `build.rs` |  |
| `template.applied` | Event | K | `build.rs` |  |
| `state_aid.granted` | Event | O | `state_post.rs` |  |
| `firm.liquidated` | Event | O | `state_post.rs` |  |
| `market.opened` | Event | O | `state_post.rs` |  |
| `auction.opened` | Event | O | `state_post.rs` |  |
| `auction.bid_placed` | Event | O | `state_post.rs` |  |
| `auction.sold` | Event | O | `state_post.rs` |  |
| `auction.unsold` | Event | O | `state_post.rs` |  |
| `staff.dismissed` | Event | O | `state_post.rs` |  |
| `parcel.trace` | Abfrage | A | `parcel.rs` | öffentlich |
| `parcel.list` | Abfrage | A | `parcel.rs` | öffentlich |
| `citizen.parcels` | Abfrage | A | `parcel.rs` | öffentlich |
| `chain.stats` | Abfrage | A | `parcel.rs` | öffentlich |
| `site.info` | Abfrage | B | `site.rs` | eigene Firma |
| `site.sortplan` | Abfrage | E | `sorting.rs` | eigene Firma |
| `firm.network` | Abfrage | G | `network.rs` | eigene Firma |
| `route.table` | Abfrage | G | `network.rs` | eigene Firma |
| `tour.info` | Abfrage | C | `tour.rs` | eigene Firma |
| `unit.info` | Abfrage | E | `units.rs` | eigene Firma |
| `voyage.list` | Abfrage | H | `voyage.rs` | öffentlich |
| `contract.list` | Abfrage | I | `contract.rs` | öffentlich |
| `firm.agreements` | Abfrage | I | `handover.rs` | öffentlich |
| `site.check` | Abfrage | K | `build.rs` | eigene Firma |
| `build.preview` | Abfrage | K | `build.rs` | eigene Firma |
| `line.info` | Abfrage | G | `network.rs` | eigene Firma |
| `citizen.contacts` | Abfrage | A | `parcel.rs` | öffentlich |
| `contract.info` | Abfrage | I | `contract.rs` | öffentlich |
| `firm.trust` | Abfrage | I | `contract.rs` | öffentlich |
| `build.plan` | Abfrage | K | `build.rs` | eigene Firma |
| `template.list` | Abfrage | K | `build.rs` | eigene Firma |
| `blueprint.site` | Abfrage | K | `build.rs` | eigene Firma |
| `auction.list` | Abfrage | O | `state_post.rs` | öffentlich |
| `firm.profile` | Abfrage | O | `state_post.rs` | öffentlich |

### Offen: Handlungen ohne Namen

Der Thread der Spur 0 legt sie an, sobald die Spur sie braucht.

- Spur B: staff: dismiss, change shift
- Spur C: delivery districts by hand
