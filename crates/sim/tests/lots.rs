//! Buying land with the lot tool (`docs/konzepte/grundstueckskauf.md`).

use content::ContentSet;
use protocol::*;
use serde_json::{Value, json};
use sim::Game;
use std::sync::{Arc, OnceLock};

fn content() -> Arc<ContentSet> {
    static CONTENT: OnceLock<Arc<ContentSet>> = OnceLock::new();
    CONTENT
        .get_or_init(|| {
            Arc::new(
                ContentSet::load_repo_default()
                    .expect("valid content")
                    .content,
            )
        })
        .clone()
}

fn new_game(seed: u64) -> Game {
    let s = GameSettings::new(seed, SetupId::new("small_test").unwrap());
    Game::new(s, content()).expect("game starts").0
}

/// Preview of drags in the first city: a drag from (x, y) to (x + w, y + h)
/// is a rectangle w wide (east) and h high (north).
fn north(g: &Game, drags: Value) -> Value {
    g.query(
        "lot.preview",
        &json!({"firm": 0, "city": 0, "drags": drags}),
    )
    .unwrap()
}

fn buy(g: &mut Game, seq: u64, preview: &Value) -> CommandOutcome {
    let command: Command = serde_json::from_value(preview["command"].clone()).unwrap();
    let env = CommandEnvelope {
        version: COMMAND_VERSION,
        tick: g.tick(),
        firm: FirmId(0),
        seq,
        command,
    };
    g.apply(&env)
}

fn reject_of(o: CommandOutcome) -> RejectCode {
    match o {
        CommandOutcome::Rejected { reject } => reject.code,
        CommandOutcome::Accepted { .. } => panic!("command was accepted"),
    }
}

fn kinds(p: &Value) -> Vec<String> {
    let mut k: Vec<String> = p["problems"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["kind"].as_str().unwrap().to_string())
        .collect();
    k.dedup();
    k
}

fn sheet(g: &Game) -> Value {
    g.query("firm.balance_sheet", &json!({"firm": 0})).unwrap()
}

/// Free dry land about 500 m north of the small test town.
const FREE: [i64; 4] = [0, 504, 96, 568];

#[test]
fn land_is_bought_once_and_keeps_its_value() {
    let mut g = new_game(3);
    let p = north(&g, json!([FREE]));
    assert_eq!(p["ok"], true, "{p}");
    assert_eq!(p["area_m2"], 96 * 64);
    assert_eq!(p["rects"][0]["w_m"], 96);
    assert_eq!(p["rects"][0]["h_m"], 64);
    let price = p["price_cents"].as_i64().unwrap();
    // Near the town the ground costs more than far out.
    let far = north(&g, json!([[0, 4000, 96, 4064]]));
    assert!(far["ok"] == true && far["price_cents"].as_i64().unwrap() < price);

    let before = sheet(&g);
    let country = p["country"].as_u64().unwrap() as u16;
    let events = match buy(&mut g, 0, &p) {
        CommandOutcome::Accepted { events } => events,
        CommandOutcome::Rejected { reject } => panic!("lot not bought: {reject:?}"),
    };
    assert!(events.iter().any(|e| e.event
        == Event::MoneyTransferred {
            from: Account::Firm(FirmId(0)),
            to: Account::Country(CountryId(country)),
            amount: Cents(price),
            reason: MoneyReason::LandPurchase,
        }));
    assert!(
        events
            .iter()
            .any(|e| matches!(e.event, Event::LotBought { area_m2: 6144, .. }))
    );
    let after = sheet(&g);
    assert_eq!(
        after["cash_cents"].as_i64().unwrap(),
        before["cash_cents"].as_i64().unwrap() - price
    );
    // Cash turned into land: the company is worth as much as before.
    assert_eq!(after["land_value_cents"], price);
    assert_eq!(after["equity_cents"], before["equity_cents"]);
    let lots = g.query("firm.lots", &json!({"firm": 0})).unwrap();
    assert_eq!(lots["lots"].as_array().unwrap().len(), 1);

    // The same land again, or a piece of it: taken.
    let again = north(&g, json!([[40, 520, 120, 600]]));
    assert_eq!(kinds(&again), ["lot"]);
    assert_eq!(reject_of(buy(&mut g, 1, &again)), RejectCode::LotBuyBlocked);
    assert_eq!(sheet(&g)["cash_cents"], after["cash_cents"]);
}

#[test]
fn joined_rectangles_make_one_lot_and_apart_they_do_not() {
    let g = new_game(3);
    // A second rectangle east of the first, sharing 32 m of its edge.
    let joined = north(&g, json!([FREE, [96, 504, 144, 536]]));
    assert_eq!(joined["ok"], true, "{joined}");
    assert_eq!(joined["area_m2"], 96 * 64 + 48 * 32);
    let apart = north(&g, json!([FREE, [120, 504, 168, 536]]));
    assert_eq!(kinds(&apart), ["shape"]);
    let corner = north(&g, json!([FREE, [96, 568, 144, 600]]));
    assert_eq!(kinds(&corner), ["shape"]);
}

#[test]
fn water_streets_and_town_plots_cannot_be_bought() {
    let mut g = new_game(3);
    // The sea south of the town.
    let wet = north(&g, json!([[0, -3000, 96, -2936]]));
    assert!(kinds(&wet).contains(&"water".to_string()), "{wet}");
    assert_eq!(reject_of(buy(&mut g, 0, &wet)), RejectCode::LotBuyWater);
    // The town centre.
    let town = north(&g, json!([[-48, -48, 48, 48]]));
    let k = kinds(&town);
    assert!(
        k.contains(&"street".to_string()) && k.contains(&"plot".to_string()),
        "{k:?}"
    );
    // Problems are marked on the lot itself, not where their cause lies.
    for p in town["problems"].as_array().unwrap() {
        let (x, y) = (p["x_dm"].as_i64().unwrap(), p["y_dm"].as_i64().unwrap());
        assert!(
            (-480..=480).contains(&x) && (-480..=480).contains(&y),
            "{p}"
        );
    }
    assert_eq!(reject_of(buy(&mut g, 1, &town)), RejectCode::LotBuyBlocked);
}

/// Lots lie in rows and columns of the building grid and never turn
/// (docs/konzepte/bauraster-umstellung.md).
#[test]
fn a_lot_follows_grid_rows_and_columns() {
    let mut g = new_game(3);
    let cell = content().balance.land.cell_m as i64;
    // Dragged from north-east to south-west, off the cell lines.
    let p = north(&g, json!([[93, 561, 3, 503]]));
    assert_eq!(p["ok"], true, "{p}");
    let r = &p["rects"][0];
    let (x, y) = (r["x_m"].as_i64().unwrap(), r["y_m"].as_i64().unwrap());
    let (w, h) = (r["w_m"].as_i64().unwrap(), r["h_m"].as_i64().unwrap());
    assert!([x, y, w, h].iter().all(|v| v % cell == 0), "{r}");
    assert!(x <= 3 && x + w >= 93 && y <= 503 && y + h >= 561, "{r}");
    // Corners run along the axes: no turned frame.
    let c: Vec<(i64, i64)> = r["corners_dm"]
        .as_array()
        .unwrap()
        .iter()
        .map(|q| (q[0].as_i64().unwrap(), q[1].as_i64().unwrap()))
        .collect();
    assert_eq!(
        c,
        [
            (x * 10, y * 10),
            ((x + w) * 10, y * 10),
            ((x + w) * 10, (y + h) * 10),
            (x * 10, (y + h) * 10)
        ]
    );
    // A rectangle off the raster is not bought.
    let mut command: Value = p["command"].clone();
    command["lot.buy"]["rects"][0]["x_m"] = json!(x + 1);
    let mut bad = p.clone();
    bad["command"] = command;
    assert_eq!(reject_of(buy(&mut g, 0, &bad)), RejectCode::LotBuyBadShape);
}

#[test]
fn land_costs_money_the_firm_must_have() {
    let mut g = new_game(3);
    // 352 × 352 m far out: 123,904 m² at 0.50 Coins is more than the 50,000
    // Coins of start capital.
    let big = north(&g, json!([[0, 4000, 352, 4352]]));
    assert_eq!(big["ok"], true, "{big}");
    assert!(big["price_cents"].as_i64().unwrap() > sheet(&g)["cash_cents"].as_i64().unwrap());
    assert_eq!(
        reject_of(buy(&mut g, 0, &big)),
        RejectCode::LotBuyInsufficientFunds
    );
    assert_eq!(
        g.query("firm.lots", &json!({"firm": 0})).unwrap()["lots"],
        json!([])
    );
}

#[test]
fn the_dialog_says_what_a_lot_is_good_for() {
    let g = new_game(3);
    let small = north(&g, json!([FREE]));
    let fit = |p: &Value, site: &str| {
        p["sites"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["site"] == site)
            .unwrap()
            .clone()
    };
    // Far from any street: a depot fits by size but has no access.
    let depot = fit(&small, "depot")["missing"].clone();
    assert!(
        depot.as_array().unwrap().contains(&json!("road"))
            && !depot.as_array().unwrap().contains(&json!("size")),
        "{depot}"
    );
    assert!(
        fit(&small, "cargo_airport")["missing"]
            .as_array()
            .unwrap()
            .contains(&json!("size"))
    );
    assert!(
        fit(&small, "seaport")["missing"]
            .as_array()
            .unwrap()
            .contains(&json!("shore"))
    );
}

/// Land lies wholly in one country: never across a border or in the
/// wilderness, so nobody builds past the customs (Keith 08.12.2026).
#[test]
fn land_lies_wholly_in_one_country() {
    let mut g = new_game(3);
    let at = |city: u64, x: i64, y: i64| json!({"firm": 0, "city": city, "drags": [[x, y, x + 64, y + 64]]});
    // Places of the test planet (seed 3): wilderness alone, the edge of the
    // home country, and the edge of a foreign one.
    let wild = g.query("lot.preview", &at(0, 1500, -5000)).unwrap();
    assert_eq!(kinds(&wild), ["country"], "{wild}");
    assert_eq!(wild["country"], Value::Null);
    let edge = g.query("lot.preview", &at(0, -5500, -2500)).unwrap();
    assert_eq!(kinds(&edge), ["country"], "{edge}");
    assert_eq!(
        reject_of(buy(&mut g, 0, &edge)),
        RejectCode::LotBuyNoCountry
    );
    let border = g.query("lot.preview", &at(1, 1000, 6000)).unwrap();
    assert!(kinds(&border).contains(&"country".to_string()), "{border}");
    assert_eq!(
        reject_of(buy(&mut g, 1, &border)),
        RejectCode::LotBuyNoCountry
    );
    assert_eq!(
        g.query("firm.lots", &json!({"firm": 0})).unwrap()["lots"],
        json!([])
    );
}

/// Land tax (Keith 09.12.2026): every day a share of the price goes to the
/// country of the lot, and more for every square kilometre a firm owns, so
/// buying up the map does not pay.
#[test]
fn land_tax_goes_to_the_country_and_rises_with_hoarding() {
    let mut g = new_game(3);
    let p = north(&g, json!([FREE]));
    let price = p["price_cents"].as_i64().unwrap();
    let b = &content().balance.land;
    let tax = p["tax_cents_per_day"].as_i64().unwrap();
    assert!(tax > 0, "{p}");
    assert_eq!(
        tax,
        price * (b.tax_ppm_per_day + b.tax_extra_ppm_per_km2 * 6144 / 1_000_000) / 1_000_000
    );
    let country = CountryId(p["country"].as_u64().unwrap() as u16);
    assert!(matches!(
        buy(&mut g, 0, &p),
        CommandOutcome::Accepted { .. }
    ));

    // The same piece of land costs more tax a day when the firm owns more.
    let next = north(&g, json!([[0, 4000, 96, 4064]]));
    let alone = next["price_cents"].as_i64().unwrap()
        * (b.tax_ppm_per_day + b.tax_extra_ppm_per_km2 * 6144 / 1_000_000)
        / 1_000_000;
    assert!(
        next["tax_cents_per_day"].as_i64().unwrap() >= alone,
        "{next}"
    );

    // One day later the tax is paid to the treasury of the lot's country.
    let cash = sheet(&g)["cash_cents"].as_i64().unwrap();
    let per_day = g.clock().ticks_per_day;
    let mut taxed = Vec::new();
    for _ in 0..per_day {
        for e in g.step() {
            if let Event::MoneyTransferred {
                reason: MoneyReason::LandTax,
                to,
                amount,
                ..
            } = e.event
            {
                taxed.push((to, amount));
            }
        }
    }
    assert_eq!(taxed, [(Account::Country(country), Cents(tax))]);
    assert!(sheet(&g)["cash_cents"].as_i64().unwrap() <= cash - tax);
}
