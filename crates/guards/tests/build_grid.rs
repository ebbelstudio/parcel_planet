//! Building grid (docs/konzepte/bauraster.md): the global grid of every
//! planet keeps its promises, and measures in the world generation data are
//! whole grid modules.

use content::ContentSet;
use grid::{GridPos, PlanetGrid};

/// Measures that are still off the module, with the thread that owns them.
/// This list only gets shorter: a fixed measure must leave it, and no new
/// measure may join it.
const KNOWN_OFF: &[&str] = &[];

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

/// Keith's decisions of 08.12.2026 for the standard planet: 2-m rows, 14
/// bands per hemisphere within ±5 %, columns divisible by 384, 24 meridians
/// on cell edges in every band, ice from 75.7°.
#[test]
fn planet_grid_keeps_its_promises() {
    let loaded = ContentSet::load_repo_default().expect("content loads");
    for (wg, w) in &loaded.content.worldgen {
        for (name, planet) in &w.planets {
            let g = PlanetGrid::new(planet.grid_params());
            let p = g.params();
            let at = format!("{wg:?}/{name}");
            assert_eq!(p.module_m, w.build_grid.module_m, "{at}: rows are one module high");
            for b in g.north_bands() {
                assert_eq!(b.cols % 384, 0, "{at}: columns divisible by 384");
                assert_eq!(b.start_row % 16, 0, "{at}: seams on 32-m lines");
                for m in 0..p.meridians {
                    let x = g.meridian_x(m, b.start_row);
                    assert_eq!(x % (g.row_dm() * 16), 0, "{at}: meridian {m} on a 32-m line");
                }
            }
            // A row is exactly one module from the next, everywhere.
            for row in [0, p.ice_row as i32 / 2, p.ice_row as i32 - 1] {
                let a = g.point_mm(GridPos { x_dm: 0, y_dm: row * g.row_dm() }, 0);
                let b = g.point_mm(GridPos { x_dm: 0, y_dm: (row + 1) * g.row_dm() }, 0);
                let d2: i128 = (0..3).map(|i| i128::from(a[i] - b[i]).pow(2)).sum();
                let d = (d2 as u128).isqrt() as i64;
                assert!((d - i64::from(p.module_m) * 1000).abs() <= 2, "{at}: row {row} is {d} mm");
            }
            if name == "standard" {
                let bands = g.north_bands().iter().filter(|b| !b.ice).count();
                assert_eq!(bands, 14, "{at}: 14 bands per hemisphere");
                assert_eq!(p.ice_row, 231_344, "{at}: ice from 75.7°");
                assert_eq!(g.north_bands()[bands].start_row, 231_344);
                for b in &g.north_bands()[..bands] {
                    for row in [b.start_row, b.end_row - 1] {
                        // ±5 % plus the rounding of the columns to 384 (below 0.06 %).
                        let f = g.row_factor_ppm(row);
                        assert!((949_400..=1_050_600).contains(&f), "{at}: row {row} {f}");
                    }
                }
            }
        }
    }
}
