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

### `query.city.list`

All cities with population.

```json
{}
```

### `query.city.overview`

Population, jobs, buildings and trips of one city.

```json
{"city": 0}
```

### `query.citizen.get`

One citizen: home, workplace, class, wealth, location and next planned event.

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

