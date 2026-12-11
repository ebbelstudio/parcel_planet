//! Blueprints on the planet grid (`docs/konzepte/bauraster.md`, stage 7):
//! standard plots, a blueprint from a bought lot, and checks before pasting.

use blueprint::{Blueprint, Item};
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

/// A game where firm 0 owns 96 × 64 m of free land north of the small test
/// town (the same land as in tests/lots.rs).
fn game_with_lot() -> Game {
    let s = GameSettings::new(3, SetupId::new("small_test").unwrap());
    let mut g = Game::new(s, content()).expect("game starts").0;
    let p = g
        .query(
            "lot.preview",
            &json!({"firm": 0, "city": 0, "drags": [[0, 504, 96, 568]]}),
        )
        .unwrap();
    assert_eq!(p["ok"], true, "{p}");
    let env = CommandEnvelope {
        version: COMMAND_VERSION,
        tick: g.tick(),
        firm: FirmId(0),
        seq: 0,
        command: serde_json::from_value(p["command"].clone()).unwrap(),
    };
    assert!(matches!(g.apply(&env), CommandOutcome::Accepted { .. }));
    g
}

fn check(g: &Game, text: &str, x_m: i32, y_m: i32, rot: u8) -> Value {
    g.query(
        "blueprint.check",
        &json!({"city": 0, "firm": 0, "x_m": x_m, "y_m": y_m, "rot": rot, "blueprint": text}),
    )
    .unwrap()
}

#[test]
fn standard_plots_come_from_content() {
    let g = game_with_lot();
    let p = g.query("blueprint.parcels", &json!({})).unwrap();
    let hub = p["parcels"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == "hub_96x64")
        .expect("hub plot");
    assert_eq!(
        (hub["w_m"].as_i64(), hub["h_m"].as_i64()),
        (Some(96), Some(64))
    );
    // Its empty blueprint fits the bought lot exactly.
    let text = hub["blueprint"].as_str().unwrap();
    let c = check(&g, text, 0, 504, 0);
    assert_eq!(c["ok"], true, "{c}");
}

#[test]
fn a_lot_becomes_a_blueprint_that_fits_only_on_own_land() {
    let g = game_with_lot();
    let lots = g
        .query("blueprint.lots", &json!({"firm": 0, "name": "depot"}))
        .unwrap();
    assert_eq!(lots["lots"].as_array().unwrap().len(), 1);
    let lot = &lots["lots"][0];
    assert_eq!(
        (lot["x_m"].as_i64(), lot["y_m"].as_i64()),
        (Some(0), Some(504))
    );
    assert_eq!(lot["problems"], json!([]));
    let mut b = Blueprint::from_text(lot["blueprint"].as_str().unwrap(), 2).unwrap();
    assert_eq!(b.name, "depot");
    assert_eq!(b.areas[0].size, (48, 32));

    // A fuel pump on it, of its own size (4 × 8 m).
    b.items.push(Item {
        area: 0,
        kind: "fuel_pump".into(),
        at_m: (10, 10),
        size_m: (4, 8),
        rot: 0,
        mirror: false,
        path: Vec::new(),
        floor: 0,
        level: 0,
    });
    b.check = b.checksum();
    let text = b.to_text();
    let here = check(&g, &text, 0, 504, 0);
    assert_eq!(here["ok"], true, "{here}");
    assert_eq!(here["items"].as_array().unwrap().len(), 1);
    // Off by one cell to the east: one column of 32 cells lies off the lot.
    let east = check(&g, &text, 2, 504, 0);
    assert_eq!(east["ok"], false, "{east}");
    assert_eq!(east["cells_off_lot"], 32);
    assert_eq!(east["anchor"]["x_m"], 2);
    // Turned, 64 × 96 m no longer fit on 96 × 64 m.
    let turned = check(&g, &text, 0, 504, 1);
    assert!(turned["cells_off_lot"].as_u64().unwrap() > 0);
    // Without a firm only the grid and the parts count.
    let free = g
        .query(
            "blueprint.check",
            &json!({"city": 0, "x_m": 2, "y_m": 504, "blueprint": text}),
        )
        .unwrap();
    assert_eq!(free["ok"], true, "{free}");

    // Unknown parts and parts of the wrong size are named.
    b.items[0].size_m = (4, 6);
    b.items.push(Item {
        kind: "warp_drive".into(),
        at_m: (30, 10),
        ..b.items[0].clone()
    });
    b.check = b.checksum();
    let parts = check(&g, &b.to_text(), 0, 504, 0)["parts"].clone();
    assert_eq!(
        parts
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["problem"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["size", "unknown"]
    );

    // Tampered text is refused before anything else.
    let bad = text.replacen("fuel_pump", "fuel_pumq", 1);
    assert_eq!(check(&g, &bad, 0, 504, 0)["text"], "checksum");
    // Another firm does not see the lot's blueprint.
    assert!(
        g.query("blueprint.lots", &json!({"firm": 0, "viewer": 1}))
            .is_err()
    );
}
