//! J-75: every code is listed, unique, snake_case and tested.

use buildkit::*;

const REJECTS: &[&str] = &[
    "wall_bad_angle", "wall_zero_length", "wall_off_grid", "wall_outside_site", "wall_duplicate",
    "wall_crossing_off_grid", "wall_unknown_kind", "wall_not_found", "wall_unsupported",
    "wall_supports_floor_above", "wall_through_opening", "floor_limit", "floor_height_out_of_range",
    "floor_height_off_step", "floor_not_found", "floor_not_empty", "floor_is_ground", "floor_not_top",
    "shell_too_tall", "shell_locked", "room_unknown_kind", "room_not_found", "opening_does_not_fit",
    "opening_overlap", "opening_across_node", "opening_unknown_kind", "opening_not_found",
    "opening_on_diagonal", "opening_above_ground", "data_version", "data_duplicate_id",
];

const PROBLEMS: &[&str] = &[
    "room_without_door", "room_without_kind", "room_too_small", "spot_unreachable",
    "spot_outside_site", "spot_on_wall", "gate_without_dock", "gate_without_access",
    "gate_not_outside", "part_in_unsuitable_room", "part_across_wall", "wall_open_end",
    "wall_outside_site",
];

fn camel(code: &str) -> String {
    code.split('_').map(|w| w[..1].to_uppercase() + &w[1..]).collect()
}

#[test]
fn j75_codes_are_complete_and_tested() {
    let rejects: Vec<&str> = RejectCode::ALL.iter().map(|c| c.as_str()).collect();
    let problems: Vec<&str> = ProblemCode::ALL.iter().map(|c| c.as_str()).collect();
    assert_eq!(rejects, REJECTS);
    assert_eq!(problems, PROBLEMS);
    let tests: String = [
        include_str!("walls.rs"),
        include_str!("rooms.rs"),
        include_str!("floors.rs"),
        include_str!("openings.rs"),
        include_str!("checks.rs"),
        include_str!("data.rs"),
        include_str!("duplicates.rs"),
    ]
    .concat();
    for (list, prefix) in [(REJECTS, "RejectCode::"), (PROBLEMS, "ProblemCode::")] {
        let mut seen = std::collections::BTreeSet::new();
        for c in list {
            assert!(seen.insert(c), "{c} twice");
            assert!(c.chars().all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_'));
            let name = format!("{prefix}{}", camel(c));
            assert!(tests.contains(&name), "{name} is not expected in any test");
        }
    }
    assert_eq!(RejectCode::WallBadAngle.text_key(), "build-reject-wall-bad-angle");
    assert_eq!(ProblemCode::GateWithoutDock.text_key(), "build-problem-gate-without-dock");
}
