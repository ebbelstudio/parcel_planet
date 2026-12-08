//! Building grid (docs/konzepte/bauraster.md): plot, house and street-space
//! measures in the world generation data are whole grid modules.

use content::ContentSet;

/// Measures that are still off the module, with the thread that owns them.
/// This list only gets shorter: a fixed measure must leave it, and no new
/// measure may join it.
const KNOWN_OFF: &[&str] = &[
    // Stadtmuster: lane road space becomes 10 m (Keith 08.12.2026).
    "streets.width_m.lane",
    // Stadtgenerierung: plot depths in the core move to 14 or 16 and 26 or 28 m.
    "streets.centre.plots.depth_min_m",
    "streets.centre.plots.depth_max_m",
];

#[test]
fn world_measures_are_whole_modules() {
    let loaded = ContentSet::load_repo_default().expect("content loads");
    let mut new_off = Vec::new();
    let mut fixed = Vec::new();
    for w in loaded.content.worldgen.values() {
        let module = w.build_grid.module_m;
        let off: Vec<String> = w
            .grid_measures()
            .into_iter()
            .filter(|(_, v)| v % module != 0)
            .map(|(path, v)| {
                if !KNOWN_OFF.contains(&path.as_str()) {
                    new_off.push(format!("{}: {path} = {v} m, module {module} m", w.id));
                }
                path
            })
            .collect();
        for known in KNOWN_OFF {
            if !off.iter().any(|p| p == known) {
                fixed.push(format!("{}: {known}", w.id));
            }
        }
    }
    assert!(
        new_off.is_empty(),
        "not a whole number of grid modules (docs/konzepte/bauraster.md): {new_off:?}"
    );
    assert!(
        fixed.is_empty(),
        "now on the grid, remove from KNOWN_OFF: {fixed:?}"
    );
}
