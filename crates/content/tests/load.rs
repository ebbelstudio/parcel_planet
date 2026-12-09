//! Loading the real data and deliberately broken copies of it.

use content::{ContentSet, LoadOptions, Severity};
use std::path::{Path, PathBuf};

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// A private copy of content/, balance/ and locales/ to break on purpose.
fn scratch(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("pp-content-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let repo = content::repo_root();
    for dir in ["content", "balance", "locales"] {
        copy_dir(&repo.join(dir), &root.join(dir));
    }
    root
}

fn errors_for(root: &Path) -> Vec<content::ContentError> {
    match ContentSet::load(root, &LoadOptions::default()) {
        Ok(_) => Vec::new(),
        Err(e) => e,
    }
}

#[test]
fn repository_data_is_valid() {
    let loaded = ContentSet::load_repo_default().unwrap_or_else(|e| {
        panic!(
            "content errors:\n{}",
            e.iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n")
        )
    });
    let c = &loaded.content;
    // All values from the design document exist as data.
    assert_eq!(c.parcel_tiers.len(), 6, "letter + 5 parcel tiers");
    assert_eq!(c.add_ons.len(), 4);
    assert_eq!(c.goods.len(), 7);
    assert!(
        loaded
            .warnings
            .iter()
            .all(|w| w.severity == Severity::Warning)
    );
    assert_eq!(
        c.checksum(),
        ContentSet::load_repo_default().unwrap().content.checksum()
    );
}

#[test]
fn broken_reference_names_file_line_entry_field() {
    let root = scratch("ref");
    let path = root.join("content/vehicles/postvan.ron");
    let text = std::fs::read_to_string(&path)
        .unwrap()
        .replace("\"karlsen_motors\"", "\"nobody_motors\"");
    std::fs::write(&path, &text).unwrap();
    let errors = errors_for(&root);
    let e = errors
        .iter()
        .find(|e| e.field.as_deref() == Some("manufacturer"))
        .expect("manufacturer error");
    assert_eq!(e.file, PathBuf::from("content/vehicles/postvan.ron"));
    assert_eq!(e.entry.as_deref(), Some("postvan_a"));
    let line = text
        .lines()
        .position(|l| l.contains("nobody_motors"))
        .unwrap()
        + 1;
    assert_eq!(e.line, Some(line));
    assert!(e.message.contains("nobody_motors"));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn syntax_error_and_range_errors_are_reported() {
    let root = scratch("syntax");
    std::fs::write(
        root.join("content/manufacturers/broken.ron"),
        "[ Manufacturer(id: \"x\", name_key: ) ]",
    )
    .unwrap();
    let path = root.join("content/parcels/tiers/tiers.ron");
    let text = std::fs::read_to_string(&path)
        .unwrap()
        .replace("max_weight_g: 3000", "max_weight_g: 0")
        .replace(
            "size_mm: (w: 500, h: 250, d: 500)",
            "size_mm: (w: 500, h: 300, d: 500)",
        )
        .replace(
            "size_mm: (w: 250, h: 125, d: 0)",
            "size_mm: (w: 250, h: 125, d: 5)",
        );
    std::fs::write(&path, text).unwrap();
    let errors = errors_for(&root);
    assert!(
        errors
            .iter()
            .any(|e| e.file.ends_with("broken.ron") && e.line == Some(1)),
        "{errors:?}"
    );
    assert!(
        errors
            .iter()
            .any(|e| e.entry.as_deref() == Some("s") && e.field.as_deref() == Some("max_weight_g"))
    );
    // Wealth: a shop with a wealth level, a home without one; then worldgen
    // has no wealthy home left.
    let b = root.join("content/buildings/buildings.ron");
    let text = std::fs::read_to_string(&b)
        .unwrap()
        .replace(
            "footprint_m: (8, 8), models",
            "footprint_m: (8, 8), wealth: Some(Mid), models",
        )
        .replace("wealth: Some(Rich), ", "");
    std::fs::write(&b, text).unwrap();
    let errors = errors_for(&root);
    let wealth_err = |entry: &str, field: &str| {
        errors
            .iter()
            .any(|e| e.entry.as_deref() == Some(entry) && e.field.as_deref() == Some(field))
    };
    assert!(wealth_err("shop_corner", "wealth"), "{errors:?}");
    assert!(wealth_err("home_house_rich", "wealth"), "{errors:?}");
    assert!(wealth_err("default", "homes"), "{errors:?}");
    // Parcel sizes: a thick letter, an edge off the grid, a broken A-series step.
    let size_errors = |id: &str| {
        errors
            .iter()
            .filter(|e| e.entry.as_deref() == Some(id) && e.field.as_deref() == Some("size_mm"))
            .count()
    };
    assert_eq!(size_errors("letter"), 1, "{errors:?}");
    assert!(size_errors("l") >= 2, "{errors:?}"); // off grid and not 2 × m
    assert_eq!(size_errors("xl"), 1, "{errors:?}"); // not 2 × l
    assert_eq!(size_errors("m"), 0, "{errors:?}");
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn duplicate_ids_and_unknown_fields_fail() {
    let root = scratch("dup");
    std::fs::write(
        root.join("content/manufacturers/dup.ron"),
        "Manufacturer(id: \"karlsen_motors\", name_key: \"manufacturer-karlsen-motors-name\")",
    )
    .unwrap();
    let path = root.join("balance/time.ron");
    let text = std::fs::read_to_string(&path)
        .unwrap()
        .replace("days_per_week", "days_per_wek");
    std::fs::write(&path, text).unwrap();
    let errors = errors_for(&root);
    assert!(
        errors
            .iter()
            .any(|e| e.message.contains("duplicate manufacturer")),
        "{errors:?}"
    );
    assert!(
        errors.iter().any(|e| e.file.ends_with("time.ron")),
        "{errors:?}"
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn new_vehicle_type_needs_no_code() {
    let root = scratch("newveh");
    std::fs::write(
        root.join("content/vehicles/transporter.ron"),
        r#"Vehicle(
    id: "transporter_b",
    name_key: "vehicle-transporter-b-name",
    manufacturer: "karlsen_motors",
    model: "veh_transporter_b",
    class: Transporter,
    interior_grid: (w: 8, h: 4, levels: 1, cell_mm: 500),
    speed_kmh: 80,
    fuel: Electric(kwh_per_100km: 30, battery_kwh: 75),
    price_cents: 3_200_000,
    maintenance_cents_per_day: 3_000,
    service_interval_km: 20_000,
    service_cents: 50_000,
    available: (min_world_wealth: 0),
)"#,
    )
    .unwrap();
    let loaded = ContentSet::load(&root, &LoadOptions::default()).expect("valid");
    assert!(
        loaded
            .content
            .vehicles
            .keys()
            .any(|k| k.as_str() == "transporter_b")
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn ships_carry_exactly_their_deck_load() {
    let root = scratch("ships");
    let ship = |containers: &str| {
        format!(
            r#"Vehicle(
    id: "ship_test",
    name_key: "vehicle-ship-container-a-name",
    manufacturer: "karlsen_motors",
    model: "veh_ship_container_a",
    class: Ship,
    interior_grid: (w: 24, h: 60, levels: 1, cell_mm: 500),
    speed_kmh: 30,
    fuel: Diesel(l_per_100km: 1500, tank_l: 60_000),
    price_cents: 100,
    maintenance_cents_per_day: 0,
    service_interval_km: 20_000,
    service_cents: 100,
    available: (min_world_wealth: 0),
    {containers}
)"#
        )
    };
    let file = root.join("content/vehicles/ship_test.ron");
    std::fs::write(
        &file,
        ship("containers: Some((size: Ft20, bays: 2, rows: 4, tiers: 2)),"),
    )
    .unwrap();
    let loaded = ContentSet::load(&root, &LoadOptions::default()).expect("valid");
    let v = loaded
        .content
        .vehicles
        .values()
        .find(|v| v.id.as_str() == "ship_test")
        .unwrap();
    assert_eq!(v.containers.unwrap().capacity(), 16);
    std::fs::write(&file, ship("")).unwrap();
    assert!(
        ContentSet::load(&root, &LoadOptions::default()).is_err(),
        "a ship without a deck load"
    );
    std::fs::write(
        &file,
        ship("containers: Some((size: Ft20, bays: 0, rows: 4, tiers: 2)),"),
    )
    .unwrap();
    assert!(
        ContentSet::load(&root, &LoadOptions::default()).is_err(),
        "an empty deck"
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn strict_assets_turns_missing_models_into_errors() {
    let root = scratch("assets");
    let strict = LoadOptions {
        strict_assets: true,
    };
    let content = ContentSet::load(&root, &LoadOptions::default())
        .expect("valid")
        .content;
    let mut ids: Vec<String> = content.vehicles.values().map(|v| v.model.clone()).collect();
    for b in content.buildings.values() {
        ids.extend(b.models.iter().cloned());
    }
    ids.extend(content.resources.values().map(|r| r.model.clone()));
    for b in content.biomes.values() {
        ids.extend(
            b.scatter
                .iter()
                .flat_map(|(_, l)| l.iter().map(|s| s.model.clone())),
        );
    }
    ids.sort();
    ids.dedup();
    let textures = root.join("assets/terrain");
    std::fs::create_dir_all(&textures).unwrap();
    for g in content.grounds.values() {
        std::fs::write(textures.join(format!("{}.png", g.texture)), b"").unwrap();
    }
    // Every model present (some in several versions): strict load passes.
    for id in &ids {
        let dir = root.join(content::assets::model_dir(id));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(format!("{id}_v01.glb")), b"").unwrap();
        std::fs::write(dir.join(format!("{id}_v02.glb")), b"").unwrap();
    }
    assert!(ContentSet::load(&root, &strict).is_ok());

    // The plot must hold the measured model size from the pipeline's meta file.
    let kiosk = root.join(content::assets::model_dir("bld_kiosk_a"));
    let meta = |x: &str| format!("(id: \"bld_kiosk_a\", check: (ok: true, size_m: ({x}, 3.7, 4)))");
    std::fs::write(kiosk.join("bld_kiosk_a_v02.meta.ron"), meta("4")).unwrap();
    assert!(ContentSet::load(&root, &strict).is_ok());
    std::fs::write(kiosk.join("bld_kiosk_a_v02.meta.ron"), meta("4.5")).unwrap();
    let Err(errors) = ContentSet::load(&root, &strict) else {
        panic!("a model larger than its plot must fail");
    };
    assert!(
        errors
            .iter()
            .any(|e| e.entry.as_deref() == Some("shop_kiosk")
                && e.field.as_deref() == Some("footprint_m")),
        "{errors:?}"
    );
    std::fs::remove_file(kiosk.join("bld_kiosk_a_v02.meta.ron")).unwrap();

    // One building variant missing: error on the building's models field.
    let missing = "bld_market_c";
    for v in ["v01", "v02"] {
        std::fs::remove_file(
            root.join(content::assets::model_dir(missing))
                .join(format!("{missing}_{v}.glb")),
        )
        .unwrap();
    }
    let Err(errors) = ContentSet::load(&root, &strict) else {
        panic!("missing model must fail in strict mode");
    };
    assert!(
        errors
            .iter()
            .any(|e| e.entry.as_deref() == Some("shop_market")
                && e.field.as_deref() == Some("models")
                && e.message.contains(missing)),
        "{errors:?}"
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn grid_parts_need_consistent_roles_and_scanner_values() {
    let root = scratch("grid");
    let path = root.join("content/grid_parts/sort_centre.ron");
    let text = std::fs::read_to_string(&path)
        .unwrap()
        // A scanner that reads handwriting better than print.
        .replace(
            "fail_printed_permille: 30, fail_handwritten_permille: 250",
            "fail_printed_permille: 300, fail_handwritten_permille: 250",
        )
        // A manual check without staff, a chute sorter without chutes.
        .replace(
            "throughput_per_hour: 180, staff: 1",
            "throughput_per_hour: 180, staff: 0",
        )
        .replace("chutes: 16, ", "");
    std::fs::write(&path, text).unwrap();
    let errors = errors_for(&root);
    let err = |entry: &str, field: &str| {
        errors
            .iter()
            .any(|e| e.entry.as_deref() == Some(entry) && e.field.as_deref() == Some(field))
    };
    assert!(err("scanner_basic", "scanner"), "{errors:?}");
    assert!(err("manual_check", "staff"), "{errors:?}");
    assert!(err("chute_sorter", "chutes"), "{errors:?}");
    assert!(!err("scanner_tunnel", "scanner"), "{errors:?}");
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn fuel_and_service_values_must_be_consistent() {
    let root = scratch("fleet");
    let edit = |file: &str, from: &str, to: &str| {
        let path = root.join(file);
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains(from), "{file}: {from}");
        std::fs::write(&path, text.replace(from, to)).unwrap();
    };
    // A service bay without mechanics, a pump that counts parcels.
    edit(
        "content/grid_parts/fleet.ron",
        "vehicles_per_day: 3, staff: 2",
        "vehicles_per_day: 3, staff: 0",
    );
    edit(
        "content/grid_parts/fleet.ron",
        "vehicles_per_day: 60,",
        "throughput_per_hour: 60,",
    );
    // A van without a tank, an own bay slower than the public workshop,
    // an interval range that excludes the manufacturer's interval.
    edit("content/vehicles/postvan.ron", "tank_l: 60", "tank_l: 0");
    edit(
        "balance/fleet.ron",
        "own_service_minutes: 180",
        "own_service_minutes: 600",
    );
    edit(
        "balance/fleet.ron",
        "service_interval_min_permille: 500",
        "service_interval_min_permille: 1_200",
    );
    let errors = errors_for(&root);
    let err = |entry: &str, field: &str| {
        errors
            .iter()
            .any(|e| e.entry.as_deref() == Some(entry) && e.field.as_deref() == Some(field))
    };
    assert!(err("service_bay", "staff"), "{errors:?}");
    assert!(err("fuel_pump", "vehicles_per_day"), "{errors:?}");
    assert!(!err("charger_fast", "vehicles_per_day"), "{errors:?}");
    assert!(err("postvan_a", "fuel"), "{errors:?}");
    assert!(err("fleet", "own_service_minutes"), "{errors:?}");
    assert!(err("fleet", "service_interval_min_permille"), "{errors:?}");
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn customs_values_must_be_consistent() {
    let root = scratch("customs");
    let path = root.join("balance/customs.ron");
    let text = std::fs::read_to_string(&path).unwrap();
    let edits = [
        // A transit check as long as a clearance, a letter dearer than a
        // parcel, a tier without a fee, a rate range upside down.
        ("transit_check_minutes: 10", "transit_check_minutes: 60"),
        ("(\"letter\", 10)", "(\"letter\", 50)"),
        ("        (\"xl\", 200),\n", ""),
        (
            "country_rate_min_permille: 800",
            "country_rate_min_permille: 1_400",
        ),
    ];
    let mut broken = text.clone();
    for (from, to) in edits {
        assert!(broken.contains(from), "{from}");
        broken = broken.replace(from, to);
    }
    std::fs::write(&path, broken).unwrap();
    let errors = errors_for(&root);
    let err = |field: &str, part: &str| {
        errors.iter().any(|e| {
            e.entry.as_deref() == Some("customs")
                && e.field.as_deref() == Some(field)
                && e.message.contains(part)
        })
    };
    assert!(err("transit_check_minutes", "shorter"), "{errors:?}");
    assert!(err("fee_cents", "tier xs"), "{errors:?}");
    assert!(err("fee_cents", "tier xl needs"), "{errors:?}");
    assert!(err("country_rate_min_permille", ""), "{errors:?}");
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn planes_are_the_fastest_vehicles() {
    let root = scratch("planes");
    std::fs::write(
        root.join("content/vehicles/plane.ron"),
        r#"Vehicle(
    id: "plane_slow",
    name_key: "vehicle-postvan-a-name",
    manufacturer: "karlsen_motors",
    model: "veh_postvan_a",
    class: Plane,
    interior_grid: (w: 8, h: 4, levels: 1, cell_mm: 500),
    speed_kmh: 60,
    fuel: Diesel(l_per_100km: 300, tank_l: 20_000),
    price_cents: 30_000_000,
    maintenance_cents_per_day: 30_000,
    service_interval_km: 20_000,
    service_cents: 100_000,
    available: (min_world_wealth: 0),
)"#,
    )
    .unwrap();
    let errors = errors_for(&root);
    assert!(
        errors
            .iter()
            .any(|e| e.entry.as_deref() == Some("postvan_a")
                && e.field.as_deref() == Some("speed_kmh")),
        "{errors:?}"
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn build_grid_steps_must_nest() {
    let root = scratch("build_grid");
    let path = root.join("content/worldgen/default.ron");
    let text = std::fs::read_to_string(&path)
        .unwrap()
        .replace("module_m: 2,", "module_m: 3,");
    std::fs::write(&path, &text).unwrap();
    let errors = errors_for(&root);
    assert!(
        errors
            .iter()
            .any(|e| e.field.as_deref() == Some("build_grid")),
        "{errors:?}"
    );
}

/// Building zones: only trade and industry are named, and never for homes.
#[test]
fn a_zone_is_trade_or_industry_and_not_for_homes() {
    for (name, from, to) in [
        ("zone_kind", "zone: Some(trade)", "zone: Some(mixed)"),
        (
            "zone_home",
            "footprint_m: (12, 12), wealth: Some(Poor),",
            "footprint_m: (12, 12), wealth: Some(Poor), zone: Some(industry),",
        ),
    ] {
        let root = scratch(name);
        let path = root.join("content/buildings/buildings.ron");
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains(from), "{from}");
        std::fs::write(&path, text.replace(from, to)).unwrap();
        let errors = errors_for(&root);
        assert!(
            errors.iter().any(|e| e.field.as_deref() == Some("zone")),
            "{errors:?}"
        );
    }
}

/// A hall is built by code: it needs no model, but an estate to stand in.
#[test]
fn a_hall_needs_a_zone_and_only_a_hall_has_a_forecourt() {
    for (name, from, to, field) in [
        (
            "hall_zone",
            "zone: Some(trade), hall: Some(workshop)",
            "hall: Some(workshop)",
            "hall",
        ),
        (
            "hall_court",
            "ground: Some(kiosk)",
            "ground: Some(kiosk), forecourt_m: 5",
            "forecourt_m",
        ),
        (
            "hall_models",
            "models: [], storeys: (1, 1), zone: Some(trade), hall: Some(workshop)",
            "models: [], storeys: (1, 1)",
            "models",
        ),
    ] {
        let root = scratch(name);
        let path = root.join("content/buildings/buildings.ron");
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains(from), "{from}");
        std::fs::write(&path, text.replace(from, to)).unwrap();
        let errors = errors_for(&root);
        assert!(
            errors.iter().any(|e| e.field.as_deref() == Some(field)),
            "{field}: {errors:?}"
        );
    }
}

#[test]
fn land_balance_must_be_consistent() {
    let root = scratch("land");
    let path = root.join("balance/land.ron");
    let text = std::fs::read_to_string(&path).unwrap();
    let edits = [
        // A coarse raster that is no multiple of the fine one, a site twice,
        // a site wider than it is long.
        ("cell_m: 8,", "cell_m: 7,"),
        ("SiteRule(id: \"parcel_centre\"", "SiteRule(id: \"depot\""),
        ("min_length_m: 48, min_width_m: 32", "min_length_m: 32, min_width_m: 48"),
        ("tax_ppm_per_day: 55,", "tax_ppm_per_day: -1,"),
    ];
    let mut broken = text.clone();
    for (from, to) in edits {
        assert!(broken.contains(from), "{from}");
        broken = broken.replacen(from, to, 1);
    }
    std::fs::write(&path, broken).unwrap();
    let errors = errors_for(&root);
    let err = |field: &str, part: &str| {
        errors.iter().any(|e| {
            e.entry.as_deref() == Some("land")
                && e.field.as_deref() == Some(field)
                && e.message.contains(part)
        })
    };
    assert!(err("cell_m", "multiple"), "{errors:?}");
    assert!(err("sites", "twice"), "{errors:?}");
    assert!(err("sites", "min_width_m"), "{errors:?}");
    assert!(err("tax_ppm_per_day", "negative"), "{errors:?}");
    std::fs::remove_dir_all(root).unwrap();
}
