//! Rolling a house for a lot: the same description as the templates,
//! filled in from the seed in one of three manners modelled on them:
//! brick with arched windows and often a gable to the street (haus_02),
//! white Gründerzeit plaster with bay window, flower boxes and wall dormer
//! (haus_03), plain plaster with stacked iron balconies (haus_04).
//! Shares and sizes come from `house.` in `assets/pipeline/procgen.ron`.

use super::facade::{Facade, Paint};
use super::spec::*;
use super::{pick_other, weighted, Lot, Use};
use meshkit::kit::Kit;
use meshkit::rng::Rng;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Manner {
    Brick,
    Plaster,
    Plain,
}

fn wealth_key(w: u8) -> &'static str {
    ["poor", "mid", "rich"][usize::from(w.min(2))]
}

fn id(kit: &Kit, c: u8) -> String {
    kit.palette.id(c).to_string()
}

pub(super) fn roll(kit: &Kit, seed: u64, lot: &Lot) -> Spec {
    let mut rng = Rng::for_object(seed, "house", &[lot.key]);
    let wk = wealth_key(lot.wealth);
    let p = |name: &str| kit.num(&format!("house.p_{name}.{wk}"));
    let detached = lot.detached();
    let shop = lot.usage != Use::Home;

    let storeys = lot.storeys.unwrap_or_else(|| match lot.usage {
        Use::Shop => 1 + weighted(&mut rng, &[3.0, 2.0]) as u8,
        Use::HomeShop => 2 + weighted(&mut rng, &[1.5, 3.0, 2.5, 0.6]) as u8,
        Use::Home if detached => 1 + weighted(&mut rng, [&[2.0, 3.0, 0.4], &[1.0, 4.0, 1.0], &[0.3, 4.0, 2.0]][usize::from(lot.wealth.min(2))]) as u8,
        Use::Home => 2 + weighted(&mut rng, &[2.0, 4.0, 3.0, 0.6]) as u8,
    });
    let storeys = storeys.clamp(1, 6);
    let upper = storeys - 1;

    let manner = [Manner::Brick, Manner::Plaster, Manner::Plain][weighted(&mut rng, &[p("brick"), p("plaster"), p("plain")])];
    let wall = match manner {
        Manner::Brick => *rng.pick(kit.colors("house.brick")),
        Manner::Plaster => *rng.pick(kit.colors("house.plaster")),
        Manner::Plain => *rng.pick(kit.colors("house.plain")),
    };
    let trim = pick_other(&mut rng, kit.colors("house.trim"), &[wall]);
    let roof_c = if manner == Manner::Brick && rng.chance(0.5) { kit.color("house.slate") } else { pick_other(&mut rng, kit.colors("house.roof"), &[wall]) };
    let door_c = pick_other(&mut rng, kit.colors("house.door"), &[wall]);
    let accent = pick_other(&mut rng, kit.colors("house.accent"), &[wall]);
    let rail = *rng.pick(kit.colors("house.rail"));
    let party = if rng.chance(0.5) { wall } else { pick_other(&mut rng, kit.colors("house.party_wall"), &[]) };
    let ground = (manner == Manner::Plaster && rng.chance(0.6)).then(|| *rng.pick(kit.colors("house.ground")));
    let stone = match manner {
        Manner::Plain => kit.color("house.stone_grey"),
        _ => pick_other(&mut rng, kit.colors("house.stone"), &[wall]),
    };
    // window frames after the manner of the house, weighted by repetition
    let frame = *rng.pick(kit.colors(match manner {
        Manner::Brick => "house.frames_brick",
        Manner::Plaster => "house.frames_plaster",
        Manner::Plain => "house.frames_plain",
    }));
    let colors = Colors {
        wall: id(kit, wall),
        party_wall: Some(id(kit, party)),
        ground: ground.map(|g| id(kit, g)),
        trim: id(kit, trim),
        stone: Some(id(kit, stone)),
        surround: None,
        detail: None,
        roof: id(kit, roof_c),
        frame: id(kit, frame),
        bars: None,
        glass: id(kit, kit.color("house.glass")),
        shop_room: None,
        door: id(kit, door_c),
        door_frame: None,
        hood: None,
        accent: id(kit, accent),
        fascia: None,
        // mortar courses as geometry cost too many triangles on rolled houses
        courses: None,
        rail: id(kit, rail),
        flowers: Vec::new(),
    };

    let ground_h = if shop { kit.num("house.shop_h") } else { kit.num("house.ground_h") };
    let storey_h = kit.num("house.storey_h") * rng.range(0.95, 1.08);
    let (w, d) = (lot.w, lot.d);
    let hw = w / 2.0;
    let bay_w = rng.range(kit.num("house.bay_min"), kit.num("house.bay_max"));
    let bays = (((w - 0.8) / bay_w).floor() as usize).max(1);
    let margin = 0.4;
    let step = (w - 2.0 * margin) / bays as f32;
    let xs: Vec<f32> = (0..bays).map(|i| -hw + margin + (i as f32 + 0.5) * step).collect();
    let ww = kit.num("house.window_w").min(step - 0.55).max(0.6);
    let wh = kit.num("house.window_h").min(storey_h - 1.35);
    let sill = kit.num("house.sill_h");
    let (head, bars) = match manner {
        Manner::Brick => ([Head::Arch, Head::Hood, Head::Plain][weighted(&mut rng, &[3.0, 1.5, 1.0])], Bars::Cross),
        Manner::Plaster => ([Head::Hood, Head::Pediment, Head::Plain][weighted(&mut rng, &[3.0, f32::from(lot.wealth), 1.0])], Bars::Tee),
        Manner::Plain => (Head::Plain, if rng.chance(0.6) { Bars::Cross } else { Bars::Tee }),
    };
    let win = Window { w: ww, h: wh, sill, head, bars, frame: 0.09, ledge: true, surround: if manner == Manner::Brick { 0.0 } else { 0.12 } };
    let top_win = (head == Head::Pediment || manner == Manner::Plaster).then_some(Window { head: Head::Plain, ..win });
    let door_bay = match bays {
        1 => 0,
        _ if rng.chance(0.65) => (bays - 1) * rng.below(2),
        _ => rng.below(bays),
    };
    let passage_bay = (lot.passage && bays >= 2).then(|| if door_bay == 0 { bays - 1 } else { 0 });

    // the roof
    let narrow = w <= kit.num("house.gable_max_w") && storeys <= 4;
    let ridge = if lot.usage == Use::Shop && storeys == 1 && rng.chance(0.7) {
        Ridge::Flat
    } else if narrow && (detached || manner == Manner::Brick) && rng.chance(if manner == Manner::Brick { 0.6 } else { 0.4 }) {
        Ridge::Across
    } else {
        Ridge::Along
    };
    let (pitch, top) = match manner {
        Manner::Plain if ridge == Ridge::Along => (rng.range(0.4, 0.55), rng.range(0.8, 1.8)),
        _ => (rng.range(kit.num("house.pitch_min"), kit.num("house.pitch_max")), 0.0),
    };
    let stepped = ridge == Ridge::Across && manner == Manner::Brick && rng.chance(0.55);
    let mut roof = RoofSpec {
        ridge,
        pitch: if ridge == Ridge::Across { pitch.max(0.9) } else { pitch },
        top,
        overhang: if ridge == Ridge::Along { kit.num("house.roof_overhang") } else { 0.2 },
        gable: if stepped { Gable::Stepped { steps: 4 } } else { Gable::Plain },
        fire_walls: !detached && rng.chance(kit.num("house.p_fire_parapet")),
        tiles: roof_c != kit.color("house.slate"),
        dormers: Vec::new(),
        wall_dormers: Vec::new(),
        chimneys: Vec::new(),
    };
    let eaves = ground_h + f32::from(upper) * storey_h + 0.35;
    if ridge == Ridge::Along {
        let wall_dormer = manner == Manner::Plaster && bays >= 3 && rng.chance(p("wall_dormer"));
        if wall_dormer {
            let x = if bays % 2 == 1 { xs[bays / 2] } else { 0.0 };
            let span = if bays % 2 == 1 { step * 1.3 } else { step * 1.6 };
            roof.wall_dormers.push(WallDormer { x, w: span.min(4.0), h: (d / 2.0 * pitch * 0.85).clamp(2.2, 3.6), shape: WallDormerShape::Curved, window: Window { w: 0.8, h: 1.1, head: Head::Plain, bars: Bars::Cross, ..win } });
        }
        if rng.chance(p("dormer")) && d / 2.0 * pitch > 1.8 {
            let n = 1 + rng.below(bays.min(3));
            let start = (bays - n) / 2;
            let (dw, dh) = (kit.num("house.dormer_w").min(step - 0.5), kit.num("house.dormer_h"));
            for &x in &xs[start..start + n] {
                if roof.wall_dormers.iter().all(|wd| (wd.x - x).abs() > wd.w / 2.0 + dw / 2.0 + 0.3) {
                    roof.dormers.push(Dormer { x, w: dw, h: dh, rear: false });
                }
            }
            if rng.chance(0.5) {
                roof.dormers.push(Dormer { x: xs[rng.below(bays)], w: dw, h: dh, rear: true });
            }
        }
    }
    if ridge != Ridge::Flat {
        for i in 0..weighted(&mut rng, &[1.0, 3.0, 1.5]) {
            let sgn = if i == 0 { 1.0 } else { -1.0 };
            let along = ridge == Ridge::Along;
            let x = if along { sgn * (hw - rng.range(0.6, 1.2)).max(0.0) } else { sgn * rng.range(0.5, 1.0).min(hw * 0.5) };
            let z = if along { rng.range(0.4, 0.9) * if rng.chance(0.5) { 1.0 } else { -1.0 } } else { -d / 2.0 * rng.range(0.3, 0.8) };
            roof.chimneys.push([x, z]);
        }
    }
    let rise = if ridge == Ridge::Across { hw * roof.pitch } else { 0.0 };

    // the front
    let mut front = Face { axes: Axes::At(xs.clone()), window: Some(win), top: top_win, ..Face::default() };
    front.ground = if shop {
        let style = match manner {
            Manner::Brick => ShopStyle::Classic,
            Manner::Plaster => [ShopStyle::Piers, ShopStyle::Classic][weighted(&mut rng, &[2.0, 1.0])],
            Manner::Plain => ShopStyle::Modern,
        };
        let own = lot.usage == Use::HomeShop && bays >= 2;
        let dw = 1.4;
        let (from, to, house_door) = if !own {
            (-hw + 0.15, hw - 0.15, None)
        } else if door_bay == 0 {
            (-hw + dw + 0.3, hw - 0.15, Some(-hw + 0.15 + dw / 2.0))
        } else {
            (-hw + 0.15, hw - dw - 0.3, Some(hw - 0.15 - dw / 2.0))
        };
        let door = (from + to) / 2.0 + rng.range(-0.3, 0.3) * (to - from);
        Ground::Shop(Shop { style, from, to, door, house_door, surround: style != ShopStyle::Piers || rng.chance(0.5), goods: rng.chance(0.3), emblem: style == ShopStyle::Classic && rng.chance(0.4), transom: style != ShopStyle::Modern && rng.chance(0.6), piers: Vec::new(), cafe: false, goods_spacing: None, glazed: false })
    } else {
        Ground::Windows { door: Some(door_bay), window: None }
    };
    if let Some(pb) = passage_bay {
        front.features.push(Feature::Passage { x: xs[pb], w: (step * 0.9).min(3.2) });
    }
    if shop || rng.chance(p("courses")) {
        // strong courses like the reference street: one over the shop, a
        // finer one at every floor of plastered fronts
        front.features.push(Feature::Band { storey: 1, h: 0.34, depth: 0.22 });
        if manner == Manner::Plaster {
            for st in 2..storeys {
                front.features.push(Feature::Band { storey: st, h: 0.24, depth: 0.16 });
            }
        }
    }
    if ridge == Ridge::Along {
        front.features.push(Feature::Cornice { h: 0.6, depth: 0.45 });
    }
    if ridge == Ridge::Across && rise > 2.2 {
        front.gable = gable_windows(&win, hw, rise);
    }
    // bay window, balconies, flower boxes
    let mut taken: Vec<(u8, usize)> = Vec::new();
    if manner == Manner::Plaster && upper >= 2 && bays >= 3 && rng.chance(p("oriel")) {
        let (a, b) = if bays % 2 == 1 { (bays / 2, bays / 2) } else { (bays / 2 - 1, bays / 2) };
        let to = (upper - 1).clamp(1, 2);
        let top_balcony = to + 1 < storeys;
        front.features.push(Feature::Oriel { axes: (a, b), from: 1, to, depth: 0.7, balcony: top_balcony.then_some(Railing::Balusters), boxes: 0 });
        if top_balcony {
            front.windows.push(Override { storey: to + 1, axes: (a..=b).collect(), window: Some(balcony_door(&win, storey_h)) });
        }
        for st in 1..=to + 1 {
            taken.extend((a..=b).map(|x| (st, x)));
        }
    } else if upper >= 1 && rng.chance(p("balcony")) {
        let a = if bays % 2 == 1 { bays / 2 } else { rng.below(bays) };
        let b = if bays >= 4 && manner == Manner::Plain { (a + 1).min(bays - 1) } else { a };
        let column = rng.chance(0.5);
        let last = if column { upper } else { 1 };
        for st in 1..=last {
            let railing = if manner == Manner::Plaster && rng.chance(0.5) { Railing::Balusters } else { Railing::Iron };
            front.features.push(Feature::Balcony { axes: (a, b), storey: st, reach: kit.num("house.balcony_reach"), railing, posts: column && manner == Manner::Plain && st < last, slab: None });
            front.windows.push(Override { storey: st, axes: (a..=b).collect(), window: Some(balcony_door(&win, storey_h)) });
            taken.extend((a..=b).map(|x| (st, x)));
        }
    }
    if upper >= 1 && rng.chance(p("flower_boxes")) {
        // on the two lowest upper storeys at most, like the references
        for st in 1..storeys.min(3) {
            let axes: Vec<usize> = (0..bays).filter(|&a| !taken.contains(&(st, a))).collect();
            if !axes.is_empty() && rng.chance(0.75) {
                front.features.push(Feature::FlowerBoxes { storeys: vec![st], axes });
            }
        }
    }
    if let Some(Feature::Oriel { axes, to, .. }) = front.features.iter().find(|f| matches!(f, Feature::Oriel { .. })).cloned()
        && rng.chance(0.7) {
            front.features.push(Feature::FlowerBoxes { storeys: (1..=to).collect(), axes: (axes.0..=axes.1).collect() });
        }
    if shop && rng.chance(kit.num("house.p_awning"))
        && let Ground::Shop(sh) = &front.ground {
            front.features.push(Feature::Awning { from: sh.from + 0.3, to: sh.to - 0.3, reach: kit.num("house.awning_reach"), drop: kit.num("house.awning_drop") });
        }
    if shop && rng.chance(kit.num("house.p_sign")) {
        let x = if door_bay == 0 { hw - 0.25 } else { -hw + 0.25 };
        front.features.push(Feature::Sign { x, y: ground_h - 1.6, w: 0.6, h: 0.6, t: None, emblem: false });
    }
    if manner == Manner::Brick && upper >= 1 && bays >= 2 && rng.chance(p("lesenes")) {
        let mut ls: Vec<f32> = vec![-hw + 0.2];
        ls.extend(xs.windows(2).map(|p| (p[0] + p[1]) / 2.0));
        ls.push(hw - 0.2);
        front.features.push(Feature::Lesenes { xs: ls, from: 1, arches: head == Head::Arch });
        if let Some(wi) = front.window.as_mut() {
            wi.head = Head::Plain;
        }
    }
    if ridge != Ridge::Across && ridge != Ridge::Flat && w > 5.0 {
        let x = if door_bay == 0 { hw - 0.15 } else { -hw + 0.15 };
        front.features.push(Feature::Downpipe { x });
    }

    // the rear: plainer windows, a back door opposite the front door,
    // sometimes its own balconies
    let rear_xs: Vec<f32> = xs.iter().rev().map(|x| -x).collect();
    let rear_win = Window { head: Head::Plain, bars: if manner == Manner::Plaster { Bars::Tee } else { Bars::Cross }, ..win };
    let mut rear = Face { axes: Axes::At(rear_xs), window: Some(rear_win), ground: Ground::Windows { door: Some(bays - 1 - door_bay), window: None }, ..Face::default() };
    if let Some(pb) = passage_bay {
        rear.features.push(Feature::Passage { x: -xs[pb], w: (step * 0.9).min(3.2) });
    }
    if upper > 0 && rng.chance(kit.num("house.p_rear_balcony")) {
        let a = rng.below(bays);
        let last = if rng.chance(0.6) { upper } else { 1 };
        let railing = if rng.chance(0.3) { Railing::Solid } else { Railing::Iron };
        for st in 1..=last {
            rear.features.push(Feature::Balcony { axes: (a, a), storey: st, reach: kit.num("house.balcony_reach"), railing, posts: false, slab: None });
            rear.windows.push(Override { storey: st, axes: vec![a], window: Some(balcony_door(&rear_win, storey_h)) });
        }
    }
    if upper >= 1 && rng.chance(p("flower_boxes") * 0.5) {
        rear.features.push(Feature::FlowerBoxes { storeys: vec![1], axes: Vec::new() });
    }
    if shop || manner == Manner::Plain {
        rear.features.push(Feature::Band { storey: 1, h: 0.2, depth: 0.08 });
    }
    if ridge == Ridge::Along {
        rear.features.push(Feature::Cornice { h: 0.3, depth: 0.14 });
        if w > 5.0 {
            rear.features.push(Feature::Downpipe { x: -hw + 0.15 });
        }
    }
    if ridge == Ridge::Across && rise > 2.2 {
        rear.gable = gable_windows(&rear_win, hw, rise);
    }

    let _ = eaves;
    Spec {
        w,
        d,
        storeys,
        ground_h,
        storey_h,
        knee: 0.35,
        plinth: kit.num("house.plinth_h"),
        sides: Sides { open_left: lot.open_left, open_right: lot.open_right, street_left: lot.street_left, street_right: lot.street_right },
        colors,
        front,
        rear,
        roof,
    }
}

/// A glazed door down to the floor, for a balcony.
fn balcony_door(win: &Window, storey_h: f32) -> Window {
    Window { sill: 0.12, h: storey_h - 0.85, head: Head::Plain, ledge: false, ..*win }
}

/// Windows that fit under the slopes of a gable `rise` high on a wall `hw`
/// half wide: a row of three or one, and one near the top.
fn gable_windows(win: &Window, hw: f32, rise: f32) -> Vec<GableWindow> {
    let small = Window { w: win.w * 0.8, h: (win.h * 0.75).min(rise * 0.3), sill: 0.0, head: Head::Plain, ..*win };
    let fits = |x: f32, y: f32| x.abs() + small.w / 2.0 + 0.3 < hw * (1.0 - (y + small.h + 0.3) / rise);
    let y = 0.45;
    let mut out: Vec<GableWindow> = Vec::new();
    for x in [-hw * 0.45, 0.0, hw * 0.45] {
        if fits(x, y) {
            out.push(GableWindow { x, y, window: small });
        }
    }
    let y2 = y + small.h + 0.8;
    if fits(0.0, y2) {
        out.push(GableWindow { x: 0.0, y: y2, window: Window { w: small.w * 0.8, h: small.h * 0.85, ..small } });
    }
    out
}

/// The second front of a corner house on its open side: the front's
/// windows, bands and flower boxes in a rhythm along the depth.
pub(super) fn street_side(s: &Spec) -> Face {
    let n = (((s.d - 0.8) / 2.4).round() as usize).max(1);
    let keep = |f: &&Feature| matches!(f, Feature::Band { .. } | Feature::Cornice { .. } | Feature::FlowerBoxes { .. });
    let features = s.front.features.iter().filter(keep).map(|f| match f {
        Feature::FlowerBoxes { storeys, .. } => Feature::FlowerBoxes { storeys: storeys.clone(), axes: Vec::new() },
        other => other.clone(),
    });
    Face {
        axes: Axes::Even { n, margin: 0.4 },
        ground: Ground::Windows { door: None, window: s.front.window },
        window: s.front.window,
        top: s.front.top,
        windows: Vec::new(),
        gable: Vec::new(),
        features: features.collect(),
    }
}

/// Centre and clear width of the gateway through the front, if any.
pub(super) fn passage(s: &Spec) -> Option<(f32, f32)> {
    s.front.features.iter().find_map(|f| match f {
        Feature::Passage { x, w } => Some((*x, *w)),
        _ => None,
    })
}

/// Gateway through the ground floor: a dark opening with a flat arch and a
/// stone surround.
pub(super) fn passage_gate(f: &mut Facade, c: &Paint, x: f32, w: f32) {
    let hw = w / 2.0;
    let (x0, x1, h) = (x - hw, x + hw, 2.6);
    f.poly(&[[x0, 0.0], [x1, 0.0], [x1, h], [x1 - hw * 0.35, h + 0.4], [x0 + hw * 0.35, h + 0.4], [x0, h]], 0.02, c.dark);
    for (xa, xb) in [(x0 - 0.2, x0), (x1, x1 + 0.2)] {
        f.relief(xa, 0.0, xb, h, 0.1, c.stone);
    }
    f.relief(x0 + hw * 0.35 - 0.1, h + 0.4, x1 - hw * 0.35 + 0.1, h + 0.6, 0.1, c.stone);
    f.m.quad([x0 - 0.2, h, 0.1], [x0, h, 0.1], [x0 + hw * 0.35, h + 0.4, 0.1], [x0 + hw * 0.35 - 0.1, h + 0.6, 0.1], c.stone);
    f.m.quad([x1, h, 0.1], [x1 + 0.2, h, 0.1], [x1 - hw * 0.35 + 0.1, h + 0.6, 0.1], [x1 - hw * 0.35, h + 0.4, 0.1], c.stone);
    f.relief(x - 0.12, h + 0.36, x + 0.12, h + 0.7, 0.14, c.stone);
}
