//! J-84 to J-88: data of free building.

use content::{ContentSet, LoadOptions};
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

fn scratch(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("pp-building-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let repo = content::repo_root();
    for dir in ["content", "balance", "locales"] {
        copy_dir(&repo.join(dir), &root.join(dir));
    }
    root
}

fn content() -> ContentSet {
    ContentSet::load_repo_default().unwrap_or_else(|e| panic!("{e:?}")).content
}

#[test]
fn j84_nine_room_kinds() {
    let c = content();
    let ids: Vec<&str> = c.building.rooms.keys().map(String::as_str).collect();
    let mut want = vec![
        "hall", "storage", "counter_room", "office", "break_room", "workshop", "utility", "cold_room",
        "secure_room",
    ];
    want.sort();
    assert_eq!(ids, want);
    assert!(c.building.rooms.values().all(|r| r.cost_cents_per_m2 > 0 && !r.style.is_empty()));
}

#[test]
fn j85_wall_kinds_and_five_openings() {
    let c = content();
    let b = &c.building;
    assert!(!b.walls.is_empty());
    assert!(b.walls.values().all(|w| w.cost_cents_per_m2 > 0));
    let ids: Vec<&str> = b.openings.keys().map(String::as_str).collect();
    assert_eq!(ids, ["door", "loading_gate", "roller_door", "shop_window", "window"]);
    assert!(b.openings.values().all(|o| o.width_m >= 1 && o.cost_cents_per_m > 0));
    let o = |id: &str| &b.openings[id];
    assert!(o("door").walkable);
    for id in ["window", "shop_window"] {
        assert!(!o(id).walkable && !o(id).drivable);
    }
    assert!(o("roller_door").walkable && o("roller_door").drivable);
    assert!(o("loading_gate").needs_dock && o("loading_gate").dock_depth_m > 0);
}

#[test]
fn j86_limits_come_from_data() {
    let c = content();
    let mut kit = c.build_kit();
    let r = &kit.rules;
    assert_eq!(
        (r.max_floors, r.min_floor_height_m, r.max_floor_height_m, r.floor_height_step_m, r.default_floor_height_m, r.level_height_dm),
        (4, 3, 12, 1, 3, 25)
    );
    // Hall takes all sort centre parts by their role.
    let hall = kit.room("hall").unwrap();
    assert!(hall.allowed_parts.iter().any(|p| p == "belt_straight"));
    assert!(!kit.room("office").unwrap().allowed_parts.iter().any(|p| p == "belt_straight"));
    // Other limits, same code.
    kit.rules.max_floors = 2;
    kit.rules.max_floor_height_m = 6;
    let mut s = buildkit::Shell::new(&kit, vec![buildkit::Rect::new(0, 0, 10, 10)]);
    s.add_floor(&kit).unwrap();
    assert_eq!(s.add_floor(&kit), Err(buildkit::RejectCode::FloorLimit));
    assert_eq!(s.set_floor_height(&kit, 0, 70), Err(buildkit::RejectCode::FloorHeightOutOfRange));
}

#[test]
fn j87_broken_building_data_is_refused() {
    let root = scratch("broken");
    let rooms = root.join("content/rooms/rooms.ron");
    let text = std::fs::read_to_string(&rooms).unwrap();
    let text = text
        .replace("cost_cents_per_m2: 45_000)", "cost_cents_per_m2: 0, allowed_parts: [\"teleporter\"])")
        .replace("]\n", "    RoomKindDef(id: \"office\", name_key: \"build-room-office\", style: \"office\", cost_cents_per_m2: 1),\n]\n");
    std::fs::write(&rooms, text).unwrap();
    let walls = root.join("content/walls/walls.ron");
    let text = std::fs::read_to_string(&walls)
        .unwrap()
        .replace("id: \"window\", name_key: \"build-opening-window\", width_m: 2", "id: \"window\", name_key: \"build-opening-window\", width_m: 0")
        .replace("dock_depth_m: 20", "dock_depth_m: 0");
    std::fs::write(&walls, text).unwrap();
    let errors = match ContentSet::load(&root, &LoadOptions::default()) {
        Ok(_) => Vec::new(),
        Err(e) => e,
    };
    let err = |entry: &str, field: &str| {
        errors
            .iter()
            .any(|e| e.entry.as_deref() == Some(entry) && e.field.as_deref() == Some(field))
    };
    assert!(err("counter_room", "cost_cents_per_m2"), "{errors:?}");
    assert!(err("counter_room", "allowed_parts"), "{errors:?}");
    assert!(err("office", "id"), "{errors:?}");
    assert!(err("window", "width_m"), "{errors:?}");
    assert!(err("loading_gate", "dock_depth_m"), "{errors:?}");
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn j88_every_name_and_code_has_text_in_both_languages() {
    let c = content();
    let repo = content::repo_root();
    for lang in ["de", "en"] {
        let text = std::fs::read_to_string(repo.join(format!("locales/{lang}/chain_j.ftl"))).unwrap();
        let keys: std::collections::BTreeMap<&str, &str> = text
            .lines()
            .filter_map(|l| l.split_once(" = "))
            .collect();
        for k in c.building.text_keys() {
            assert!(keys.get(k.as_str()).is_some_and(|v| !v.trim().is_empty()), "{lang}: {k}");
        }
    }
}
