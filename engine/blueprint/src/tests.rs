//! Blueprint format, turning and placing on a small test sphere.

use super::*;
use grid::Params;

fn small() -> PlanetGrid {
    PlanetGrid::new(Params {
        radius_m: 25_000,
        rows_per_quarter: 19_635,
        module_m: 2,
        tolerance_permille: 50,
        col_multiple: 384,
        meridians: 24,
        seam_rows: 16,
        ice_row: 16_464,
    })
}

/// A 64 × 32 m hall plot with a sorter, a scanner and a belt line.
fn hall() -> Blueprint {
    let mut b = Blueprint::parcel("Sortierhalle 64x32", 32, 16, 74_880);
    b.items = vec![
        Item {
            area: 0,
            kind: "chute_sorter".into(),
            at_m: (10, 4),
            size_m: (4, 16),
            rot: 0,
            mirror: false,
            path: vec![],
        },
        Item {
            area: 0,
            kind: "scanner_basic".into(),
            at_m: (2, 2),
            size_m: (2, 2),
            rot: 1,
            mirror: false,
            path: vec![],
        },
        Item {
            area: 0,
            kind: "belt_straight".into(),
            at_m: (4, 2),
            size_m: (1, 1),
            rot: 0,
            mirror: false,
            path: (2..8).map(|y| (5, y)).collect(),
        },
    ];
    b.check = b.checksum();
    b
}

#[test]
fn text_round_trips_and_detects_tampering() {
    let b = hall();
    assert!(b.problems(2).is_empty(), "{:?}", b.problems(2));
    let text = b.to_text();
    assert!(text.contains("Sortierhalle"));
    let back = Blueprint::from_text(&text, 2).expect("reads back");
    assert_eq!(back.items, b.items);
    assert_eq!(back.to_text(), text, "writing is stable");
    let tampered = text.replace("chute_sorter", "chute_sortex");
    assert!(matches!(
        Blueprint::from_text(&tampered, 2),
        Err(TextError::Checksum { .. })
    ));
    assert!(matches!(
        Blueprint::from_text("nonsense", 2),
        Err(TextError::Syntax(_))
    ));
}

#[test]
fn problems_are_found() {
    let mut b = hall();
    b.items.push(Item {
        area: 0,
        kind: "x".into(),
        at_m: (11, 5),
        size_m: (1, 1),
        rot: 0,
        mirror: false,
        path: vec![],
    });
    b.items.push(Item {
        area: 0,
        kind: "x".into(),
        at_m: (63, 0),
        size_m: (2, 1),
        rot: 0,
        mirror: false,
        path: vec![],
    });
    b.items.push(Item {
        area: 9,
        kind: "x".into(),
        at_m: (0, 0),
        size_m: (1, 1),
        rot: 5,
        mirror: false,
        path: vec![],
    });
    b.areas.push(Area {
        id: 1,
        parent: Some(7),
        band_cols: 74_880,
        at: (31, 0),
        size: (2, 2),
    });
    let p = b.problems(2);
    assert!(p.contains(&Problem::ItemsOverlap { a: 0, b: 3 }), "{p:?}");
    assert!(p.contains(&Problem::ItemOutside { item: 4 }));
    assert!(p.contains(&Problem::ItemArea { item: 5 }));
    assert!(p.contains(&Problem::AreaParent { area: 1 }));
    assert!(p.contains(&Problem::AreasOverlap { a: 0, b: 1 }));
}

#[test]
fn four_turns_and_two_mirrors_give_the_same_blueprint() {
    let b = hall();
    let t = b.turned(1, false, 2).unwrap();
    assert_eq!(t.areas[0].size, (16, 32));
    assert!(t.problems(2).is_empty(), "{:?}", t.problems(2));
    // The sorter (4 × 16 at 10, 4) lies across after a quarter turn.
    assert_eq!(
        t.items[0].rect(),
        RectM {
            x: 32 - 4 - 16,
            y: 10,
            w: 16,
            h: 4
        }
    );
    let mut r = b.clone();
    for _ in 0..4 {
        r = r.turned(1, false, 2).unwrap();
    }
    assert_eq!(r, b);
    let m = b.turned(0, true, 2).unwrap().turned(0, true, 2).unwrap();
    assert_eq!(m, b);
    let mt = b.turned(3, true, 2).unwrap();
    assert!(mt.problems(2).is_empty());
    assert_eq!(
        mt.items
            .iter()
            .map(|i| i.rect().w * i.rect().h)
            .sum::<i32>(),
        b.items.iter().map(|i| i.rect().w * i.rect().h).sum::<i32>()
    );
}

#[test]
fn placing_follows_cells_and_refuses_seams_and_ice() {
    let g = small();
    let b = hall();
    let at = GridPos {
        x_dm: 1234,
        y_dm: 2000,
    };
    let p = b.place(&g, at);
    assert!(p.ok(), "{:?}", p.problems);
    assert_eq!(p.anchor, g.snap(at, Step::Cell));
    assert_eq!(p.areas[0].w_dm, 640);
    assert_eq!(p.items[0].at, g.offset(p.anchor, 100, 40));
    // Over a seam.
    let seam = g.seams()[g.seams().len() / 2];
    let p = b.place(
        &g,
        GridPos {
            x_dm: 0,
            y_dm: seam * 20 - 100,
        },
    );
    assert!(matches!(p.problems[..], [PlaceProblem::Seam { area: 0, row }] if row == seam));
    // On the ice.
    let ice = g.params().ice_row as i32 * 20;
    assert!(matches!(
        b.place(&g, GridPos { x_dm: 0, y_dm: ice }).problems[..],
        [PlaceProblem::Ice { area: 0 }]
    ));
}

#[test]
fn blueprints_over_a_seam_paste_only_at_their_row() {
    let g = small();
    let seam = g.seams()[g.seams().len() / 2 + 1];
    let (south, north) = (g.cols_of_row(seam - 1), g.cols_of_row(seam));
    let mut b = Blueprint::parcel("two bands", 4, 4, south);
    b.areas.push(Area {
        id: 1,
        parent: Some(0),
        band_cols: north,
        at: (0, 4),
        size: (4, 4),
    });
    b.anchor_row = Some(seam - 4);
    let at = GridPos {
        x_dm: 4000,
        y_dm: (seam - 4) * 20,
    };
    assert!(b.place(&g, at).ok(), "{:?}", b.place(&g, at).problems);
    let moved = b.place(
        &g,
        GridPos {
            x_dm: 4000,
            y_dm: (seam - 6) * 20,
        },
    );
    assert!(moved.problems.contains(&PlaceProblem::Band { area: 0 }));
    assert!(
        b.turned(1, false, 2).is_none(),
        "turning would mix the bands"
    );
    assert!(b.turned(0, true, 2).is_some());
}
