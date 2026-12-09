//! Unit tests on the standard planet and on a small test sphere.

use super::*;

/// The standard planet of Parcel Planet (content/worldgen/default.ron).
pub(crate) fn standard() -> Params {
    Params {
        radius_m: 350_141,
        rows_per_quarter: 275_000,
        module_m: 2,
        tolerance_permille: 50,
        col_multiple: 384,
        meridians: 24,
        seam_rows: 16,
        ice_row: 231_344,
    }
}

/// A small sphere (25 km) so seams lie close together.
fn small() -> Params {
    Params {
        radius_m: 25_000,
        rows_per_quarter: 19_635,
        ice_row: 16_464,
        ..standard()
    }
}

#[test]
fn standard_bands_match_the_plan() {
    let g = PlanetGrid::new(standard());
    let b = g.north_bands();
    let cols: Vec<u32> = b.iter().filter(|b| !b.ice).map(|b| b.cols).collect();
    assert_eq!(
        cols,
        [
            1047552, 947712, 857472, 775680, 701952, 635136, 574848, 519936, 470400, 425856,
            385152, 348672, 315648, 285696
        ]
    );
    let seams: Vec<i32> = b[1..].iter().map(|b| b.start_row).collect();
    assert_eq!(
        seams,
        [
            77040, 107136, 129008, 146480, 160960, 173344, 184048, 193472, 201744, 209056, 215632,
            221440, 226656, 231344
        ]
    );
    assert!(b.last().unwrap().ice);
    assert_eq!(g.band_ids().count(), 29);
}

#[test]
fn bands_mirror_and_rows_find_their_band() {
    let g = PlanetGrid::new(small());
    for id in g.band_ids() {
        let (lo, hi) = g.band_rows(id);
        assert!(lo < hi);
        assert_eq!(g.band_of_row(lo), id);
        assert_eq!(g.band_of_row(hi - 1), id);
        assert_eq!(g.band(id), g.band(BandId(-id.0)));
    }
    assert_eq!(g.band_of_row(-1), BandId(0));
    assert_eq!(g.seams().len(), 2 * (g.north_bands().len() - 1));
    let s = g.seams()[3];
    assert_eq!(g.seam_between(s - 1, s), Some(s));
    assert_eq!(g.seam_between(s, s + 5), None);
    assert_eq!(
        g.rows_to_seams(s),
        (0, g.band_rows(g.band_of_row(s)).1 - 1 - s)
    );
}

#[test]
fn locate_inverts_point_everywhere() {
    for params in [standard(), small()] {
        let g = PlanetGrid::new(params);
        let q = params.rows_per_quarter as i32 * 20;
        for (i, y_dm) in [-q, -q + 7, -123_457, -1, 0, 1, 5, 77_777, q - 3]
            .into_iter()
            .enumerate()
        {
            let span = g.span_dm(g.row_of(GridPos { x_dm: 0, y_dm }));
            for x_dm in [
                0,
                1,
                span / 4,
                span / 2 + 3,
                span - 1,
                (i as i32 * 7919) % span,
            ] {
                let p = GridPos { x_dm, y_dm };
                let back = g.locate_mm(g.point_mm(p, 0));
                let near =
                    |a: i32, b: i32, m: i32| (a - b).rem_euclid(m).min((b - a).rem_euclid(m)) <= 1;
                assert!(near(back.y_dm, y_dm, i32::MAX), "{p:?} → {back:?}");
                // Longitude is lost at the poles.
                if y_dm.abs() < q - 10 {
                    assert!(near(back.x_dm, x_dm, span), "{p:?} → {back:?}");
                }
                // Height does not move the position.
                let up = g.locate_mm(g.point_mm(p, 2_500_000));
                assert!(near(up.y_dm, back.y_dm, i32::MAX));
            }
        }
    }
}

#[test]
fn points_lie_on_the_sphere_and_rows_are_one_module_high() {
    let g = PlanetGrid::new(standard());
    let r = 350_141_000_i128;
    for y_dm in [0, 1_000_000, -3_000_000, 4_620_000] {
        let a = g
            .point_mm(GridPos { x_dm: 12_345, y_dm }, 0)
            .map(i128::from);
        let len = isqrt(a.iter().map(|v| v * v).sum());
        assert!((len - r).abs() <= 2, "{len}");
        // One row north is 2 m away (the chord of 2 m of arc).
        let b = g
            .point_mm(
                GridPos {
                    x_dm: g.transfer_x(
                        12_345,
                        g.row_of(GridPos { x_dm: 0, y_dm }),
                        g.row_of(GridPos {
                            x_dm: 0,
                            y_dm: y_dm + 20,
                        }),
                    ),
                    y_dm: y_dm + 20,
                },
                0,
            )
            .map(i128::from);
        let d = isqrt((0..3).map(|i| (a[i] - b[i]) * (a[i] - b[i])).sum());
        assert!((d - 2000).abs() <= 2, "{d}");
    }
    let x = g.point_mm(GridPos { x_dm: 0, y_dm: 0 }, 0);
    assert_eq!(x, [350_141_000, 0, 0]);
    let span = g.span_dm(0);
    let e = g.point_mm(
        GridPos {
            x_dm: span / 4,
            y_dm: 0,
        },
        0,
    );
    assert_eq!(e, [0, 350_141_000, 0]);
}

#[test]
fn cell_width_stays_within_tolerance_and_meridians_cross_seams() {
    let g = PlanetGrid::new(standard());
    for b in g.north_bands().iter().filter(|b| !b.ice) {
        for row in [b.start_row, b.end_row - 1] {
            let f = g.row_factor_ppm(row);
            // 5 % plus the rounding of the columns to 384 (under 0.06 %).
            assert!((949_400..=1_050_600).contains(&f), "row {row}: {f}");
        }
        assert_eq!(b.cols % 384, 0);
    }
    for row in [0, 77_039, 77_040, 200_000, -150_000] {
        for m in 0..24 {
            let x = g.meridian_x(m, row);
            assert_eq!(x % 320, 0, "meridians lie on 32-m lines");
            assert_eq!(
                g.meridian_at(GridPos {
                    x_dm: x,
                    y_dm: row * 20
                }),
                Some(m)
            );
            assert_eq!(
                g.time_zone(GridPos {
                    x_dm: x,
                    y_dm: row * 20
                }),
                m
            );
        }
    }
    // The same meridian on both sides of a seam is the same longitude.
    assert_eq!(
        g.lon_udeg(GridPos {
            x_dm: g.meridian_x(5, 77_039),
            y_dm: 77_039 * 20
        }),
        g.lon_udeg(GridPos {
            x_dm: g.meridian_x(5, 77_040),
            y_dm: 77_040 * 20
        })
    );
}

#[test]
fn snapping_and_crossing_seams() {
    let g = PlanetGrid::new(small());
    let p = GridPos {
        x_dm: 1234,
        y_dm: 5678,
    };
    assert_eq!(
        g.snap(p, Step::Fine),
        GridPos {
            x_dm: 1230,
            y_dm: 5680
        }
    );
    assert_eq!(
        g.snap(p, Step::Cell),
        GridPos {
            x_dm: 1240,
            y_dm: 5680
        }
    );
    assert_eq!(
        g.snap(p, Step::Block),
        GridPos {
            x_dm: 1200,
            y_dm: 5680
        }
    );
    assert_eq!(
        g.snap(p, Step::Large),
        GridPos {
            x_dm: 1280,
            y_dm: 5760
        }
    );
    let span = g.span_dm(0);
    assert_eq!(
        g.snap(
            GridPos {
                x_dm: span - 1,
                y_dm: 0
            },
            Step::Cell
        )
        .x_dm,
        0
    );
    // A line along a column moves by at most half a cell at a seam.
    let s = g.seams()[g.seams().len() / 2 + 2];
    for x in (0..g.span_dm(s - 1)).step_by(20 * 97) {
        let t = g.transfer_x(x, s - 1, s);
        let snapped = g
            .snap(
                GridPos {
                    x_dm: t,
                    y_dm: s * 20,
                },
                Step::Cell,
            )
            .x_dm;
        assert!((snapped - t).abs() <= 10);
    }
}

#[test]
fn rectangles_stay_in_one_band_and_off_the_ice() {
    let g = PlanetGrid::new(small());
    let s = g.seams()[g.seams().len() / 2];
    let r = |y_dm: i32, h_dm: i32| GridRect {
        at: GridPos { x_dm: 100, y_dm },
        w_dm: 200,
        h_dm,
    };
    assert_eq!(g.check_rect(r(s * 20 - 400, 400)), Ok(()));
    assert_eq!(
        g.check_rect(r(s * 20 - 400, 420)),
        Err(RectProblem::Seam(s))
    );
    assert_eq!(g.check_rect(r(0, 0)), Err(RectProblem::Size));
    let ice = g.params().ice_row as i32 * 20;
    assert_eq!(g.check_rect(r(ice, 20)), Err(RectProblem::Ice));
    assert_eq!(g.check_rect(r(ice - 20, 40)), Err(RectProblem::Ice));
    assert_eq!(g.check_rect(r(-ice - 20, 20)), Err(RectProblem::Ice));
}

#[test]
fn lat_lon_round_trip() {
    let g = PlanetGrid::new(standard());
    let p = g.at_udeg(45_000_000, 10_000_000);
    assert_eq!(g.row_of(p), 137_500);
    // One decimetre is about 0.9 millionths of a degree of latitude, and
    // 23 of longitude in this band.
    assert!((g.lat_udeg(p) - 45_000_000).abs() <= 1);
    assert!((g.lon_udeg(p) - 10_000_000).abs() <= 24);
    assert!((359_999_000..360_000_000).contains(&g.lon_udeg(GridPos { x_dm: -10, y_dm: 0 })));
}

#[test]
fn bad_params_are_reported() {
    assert!(standard().problems().is_empty());
    assert!(small().problems().is_empty());
    assert!(
        !Params {
            radius_m: 350_000,
            ..standard()
        }
        .problems()
        .is_empty()
    );
    assert!(
        !Params {
            col_multiple: 100,
            ..standard()
        }
        .problems()
        .is_empty()
    );
    assert!(
        !Params {
            ice_row: 231_345,
            ..standard()
        }
        .problems()
        .is_empty()
    );
}

#[test]
fn offsets_wrap_round_the_planet() {
    let g = PlanetGrid::new(small());
    let span = g.span_dm(0);
    let a = GridPos {
        x_dm: span - 30,
        y_dm: 100,
    };
    let b = g.offset(a, 50, -40);
    assert_eq!(b, GridPos { x_dm: 20, y_dm: 60 });
    assert_eq!(g.delta(a, b), (50, -40));
    assert_eq!(g.delta(b, a), (-50, 40));
}

/// The binary search `locate_mm` used before CORDIC (09.12.2026): the fast
/// version must give exactly the same position, so planets stay the same.
fn locate_by_search(g: &PlanetGrid, v: [i64; 3]) -> GridPos {
    let [x, y, z] = v.map(i128::from);
    let h = isqrt(x * x + y * y);
    let q = g.params().rows_per_quarter as i32 * g.row_dm();
    if h == 0 && z == 0 {
        return GridPos::default();
    }
    let (mut lo, mut hi) = (-q, q - 1);
    while lo < hi {
        let mid = lo + (hi - lo + 1) / 2;
        let (s, c) = g.lat_sin_cos(mid);
        if z * c - h * s >= 0 {
            lo = mid
        } else {
            hi = mid - 1
        }
    }
    let y_dm = lo;
    let span = g.span_dm(y_dm.div_euclid(g.row_dm()));
    if x == 0 && y == 0 {
        return GridPos { x_dm: 0, y_dm };
    }
    let quad = match (x > 0, y > 0, x < 0, y < 0) {
        (true, _, _, false) => 0,
        (false, true, _, _) => 1,
        (_, false, true, _) => 2,
        _ => 3,
    };
    let (mut lo, mut hi) = (quad * span / 4, (quad + 1) * span / 4 - 1);
    while lo < hi {
        let mid = lo + (hi - lo + 1) / 2;
        let (s, c) = sin_cos_quarter(4 * i128::from(mid), i128::from(span));
        if y * c - x * s >= 0 {
            lo = mid
        } else {
            hi = mid - 1
        }
    }
    GridPos { x_dm: lo, y_dm }
}

#[test]
fn fast_locate_equals_the_binary_search() {
    for params in [standard(), small()] {
        let g = PlanetGrid::new(params);
        let mut seed = 0x9E37_79B9_7F4A_7C15_u64;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let r = i64::from(params.radius_m) * 1000;
        let mut points: Vec<[i64; 3]> = Vec::new();
        for _ in 0..800 {
            let v = [0, 1, 2].map(|_| (next() % (2 * r as u64 + 1)) as i64 - r);
            points.push(v);
            // Points made from grid positions lie on decimetre edges.
            let q = params.rows_per_quarter as i32 * 20;
            let y_dm = (next() % (2 * q as u64)) as i32 - q;
            let span = g.span_dm(y_dm.div_euclid(20));
            let p = GridPos {
                x_dm: (next() % span as u64) as i32,
                y_dm,
            };
            points.push(g.point_mm(p, 0));
            points.push(g.point_mm(p, (next() % 9_000_000) as i64));
        }
        points.extend([
            [0, 0, 5],
            [0, 0, -5],
            [5, 0, 0],
            [0, 5, 0],
            [-5, 0, 0],
            [0, -5, 0],
            [3, -3, 0],
            [-1, -1, 1],
        ]);
        for v in points {
            assert_eq!(g.locate_mm(v), locate_by_search(&g, v), "{v:?}");
        }
    }
}
