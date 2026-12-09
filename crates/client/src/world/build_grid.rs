//! Build mode: the planet grid over the ground and a pointer that snaps to it
//! (docs/konzepte/bauraster.md, docs/konzepte/bauraster-umstellung.md).
//!
//! The grid comes from the game's `grid.info` (the `grid` crate, no `sim`).
//! A city's positions are offsets in grid decimetres from its origin
//! (`grid_origin` in `city.list`), so the city view stays flat with straight
//! lines: face metre `(x, y)` of the view is grid position
//! `offset(origin, 10·x, 10·y)`. Until the game names an origin the lines
//! run on whole multiples of the steps from face (0, 0), without seams and
//! meridians.
//!
//! The overlay is drawn by a shader from the world position relative to an
//! anchor near the camera (a 32-m point), so it stays exact far from the
//! scene origin; it rides on the terrain chunk meshes (same mesh, own
//! material, lifted a little).

use super::frame::WorldFrame;
use super::style::{Palette, WorldStyle};
use super::terrain::HeightGrid;
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use bevy::window::PrimaryWindow;
use grid::{GridPos, Params, PlanetGrid, Step};
use serde_json::{Value, json};

pub const GRID_SHADER: &str = "embedded://pp_client/world/build_grid.wesl";

/// Seams and meridians handed to the shader at most.
const MAX_LINES: usize = 4;
/// Decimetres per metre of the nominal cell.
const DM: f64 = 10.0;

/// The planet grid and where the shown city lies in it.
#[derive(Resource, Clone, Debug, Default)]
pub struct GridFrame {
    pub grid: Option<PlanetGrid>,
    /// Grid position of the city's local (0, 0); `None` until the game names it.
    pub origin: Option<GridPos>,
}

impl GridFrame {
    /// From the answers of `grid.info` and the city's entry in `city.list`.
    pub fn from_answers(info: &Value, city: &Value) -> Self {
        let grid = params(info).map(PlanetGrid::new);
        let o = &city["grid_origin"];
        let origin = match (o["x_dm"].as_i64(), o["y_dm"].as_i64()) {
            (Some(x), Some(y)) if grid.is_some() => Some(GridPos {
                x_dm: x as i32,
                y_dm: y as i32,
            }),
            _ => None,
        };
        Self { grid, origin }
    }

    fn placed(&self) -> Option<(&PlanetGrid, GridPos)> {
        Some((self.grid.as_ref()?, self.origin?))
    }

    /// Length of a step in metres.
    pub fn step_m(&self, step: Step) -> f64 {
        match &self.grid {
            Some(g) => f64::from(g.step_dm(step)) / DM,
            None => match step {
                Step::Fine => 1.0,
                Step::Cell => 2.0,
                Step::Block => 8.0,
                Step::Large => 32.0,
            },
        }
    }

    /// Grid position of a local point (face metres), once the origin is known.
    /// Same rule as the game's chart (`planet::chart::Chart::grid_pos`): east
    /// steps count in the origin's band and keep their longitude in another.
    pub fn grid_pos(&self, local: (f64, f64)) -> Option<GridPos> {
        let (g, o) = self.placed()?;
        let y_dm = o.y_dm + (local.1 * DM).round() as i32;
        let x_dm = o.x_dm + (local.0 * DM).round() as i32;
        let x_dm = g.transfer_x(x_dm, g.row_of(o), g.row_of(GridPos { x_dm: 0, y_dm }));
        Some(g.wrap(GridPos { x_dm, y_dm }))
    }

    /// The nearest point of a step to a local point: the game's `snap`
    /// (halves round east and north) once the origin is known, the same rule
    /// on face metres before.
    pub fn snap(&self, local: (f64, f64), step: Step) -> (f64, f64) {
        if let (Some((g, o)), Some(p)) = (self.placed(), self.grid_pos(local)) {
            let (dx, dy) = g.delta(o, g.snap(p, step));
            return (f64::from(dx) / DM, f64::from(dy) / DM);
        }
        let s = self.step_m(step);
        let round = |v: f64| ((v + s / 2.0) / s).floor() * s;
        (round(local.0), round(local.1))
    }

    /// Local y of the seams within `reach` metres of a local y, nearest first.
    pub fn seams_near(&self, y: f64, reach: f64) -> Vec<f64> {
        let Some((g, o)) = self.placed() else {
            return Vec::new();
        };
        let mut out: Vec<f64> = g
            .seams()
            .into_iter()
            .map(|row| f64::from(row * g.row_dm() - o.y_dm) / DM)
            .filter(|s| (s - y).abs() <= reach)
            .collect();
        out.sort_by(|a, b| (a - y).abs().total_cmp(&(b - y).abs()));
        out.truncate(MAX_LINES);
        out
    }

    /// Local x of the meridians within `reach` metres of a local x (in the
    /// city's band), nearest first.
    pub fn meridians_near(&self, x: f64, reach: f64) -> Vec<f64> {
        let Some((g, o)) = self.placed() else {
            return Vec::new();
        };
        let row = g.row_of(o);
        let span = g.span_dm(row);
        let mut out: Vec<f64> = (0..g.params().meridians)
            .map(|m| {
                let dx = (g.meridian_x(m, row) - o.x_dm).rem_euclid(span);
                let dx = if dx * 2 > span { dx - span } else { dx };
                f64::from(dx) / DM
            })
            .filter(|m| (m - x).abs() <= reach)
            .collect();
        out.sort_by(|a, b| (a - x).abs().total_cmp(&(b - x).abs()));
        out.truncate(MAX_LINES);
        out
    }

    /// What the game knows about a local point: grid position, cell, band,
    /// real cell width, seams, meridian, point in space.
    pub fn describe(&self, local: (f64, f64)) -> Value {
        let (Some((g, _)), Some(p)) = (self.placed(), self.grid_pos(local)) else {
            return Value::Null;
        };
        let row = g.row_of(p);
        let (south, north) = g.rows_to_seams(row);
        json!({
            "pos": {"x_dm": p.x_dm, "y_dm": p.y_dm},
            "row": row,
            "col": g.col_of(p),
            "band": g.band_of_row(row).0,
            "buildable": g.buildable_row(row),
            "factor_ppm": g.row_factor_ppm(row),
            "rows_to_seam": {"south": south, "north": north},
            "meridian": g.meridian_at(p),
            "time_zone": g.time_zone(p),
            "point_mm": g.point_mm(p, 0),
        })
    }
}

/// Grid numbers from `grid.info`; `None` when missing or not buildable.
fn params(info: &Value) -> Option<Params> {
    let n = |k: &str| info[k].as_u64().and_then(|v| u32::try_from(v).ok());
    let p = Params {
        radius_m: n("radius_m")?,
        rows_per_quarter: n("rows_per_quarter")?,
        module_m: n("module_m")?,
        tolerance_permille: n("tolerance_permille")?,
        col_multiple: n("col_multiple")?,
        meridians: n("meridians")?,
        seam_rows: n("seam_rows")?,
        ice_row: n("ice_row")?,
    };
    p.problems().is_empty().then_some(p)
}

/// Whether the build mode is on, its snapping step and the pointer.
#[derive(Resource, Clone, Debug)]
pub struct BuildMode {
    pub on: bool,
    pub step: Step,
    /// Ground point under the pointer, face metres.
    pub pointer: Option<(f64, f64)>,
    last_cursor: Option<Vec2>,
}

impl Default for BuildMode {
    fn default() -> Self {
        Self {
            on: false,
            step: Step::Cell,
            pointer: None,
            last_cursor: None,
        }
    }
}

/// Marks the overlay copies of the terrain chunks.
#[derive(Component)]
pub struct GridOverlay;

/// Marks the pointer mark.
#[derive(Component)]
pub struct GridPointer;

/// Uniforms of `build_grid.wesl`.
#[derive(Clone, Copy, Debug, Default, ShaderType)]
pub struct GridParams {
    /// Scene x, z of the anchor (a 32-m point near the camera); seams and meridians in use.
    pub anchor: Vec4,
    /// Cell, block and large step in metres.
    pub steps: Vec4,
    /// Scene z of seams, scene x of meridians, relative to the anchor.
    pub seams: Vec4,
    pub meridians: Vec4,
    pub cell: Vec4,
    pub block: Vec4,
    pub large: Vec4,
    pub seam: Vec4,
    pub meridian: Vec4,
    /// Line widths in pixels: cell, block, large, seam and meridian.
    pub width: Vec4,
    /// Spacing in pixels at which a set of lines is gone and full.
    pub fade: Vec4,
}

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct GridMaterial {
    #[uniform(0)]
    pub params: GridParams,
    pub depth_bias: f32,
}

impl Material for GridMaterial {
    fn fragment_shader() -> ShaderRef {
        GRID_SHADER.into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
    fn depth_bias(&self) -> f32 {
        self.depth_bias
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
}

/// The overlay material with the style's colours and widths.
pub fn material(style: &WorldStyle, palette: &Palette) -> GridMaterial {
    let b = &style.build_grid;
    let colour = |id: &str, a: f32| {
        let c = palette.get(id).to_linear();
        Vec4::new(c.red, c.green, c.blue, a)
    };
    GridMaterial {
        params: GridParams {
            steps: Vec4::new(2.0, 8.0, 32.0, 0.0),
            cell: colour(&b.cell, b.alpha.0),
            block: colour(&b.block, b.alpha.1),
            large: colour(&b.large, b.alpha.2),
            seam: colour(&b.seam, b.alpha.3),
            meridian: colour(&b.meridian, b.alpha.3),
            width: Vec4::new(b.width_px.0, b.width_px.1, b.width_px.2, b.width_px.3),
            fade: Vec4::new(b.fade_px.0, b.fade_px.1, 0.0, 0.0),
            ..default()
        },
        depth_bias: b.depth_bias,
    }
}

/// The overlay over one terrain chunk: same mesh, lifted, hidden unless the
/// build mode is on.
pub fn overlay_bundle(
    mesh: Handle<Mesh>,
    material: Handle<GridMaterial>,
    style: &WorldStyle,
    on: bool,
) -> impl Bundle {
    (
        Mesh3d(mesh),
        MeshMaterial3d(material),
        Transform::from_xyz(0.0, style.build_grid.lift_m, 0.0),
        if on { Visibility::Inherited } else { Visibility::Hidden },
        GridOverlay,
        bevy::light::NotShadowCaster,
        bevy::light::NotShadowReceiver,
    )
}

/// Key B switches the build mode, keys 1 to 4 choose the step.
pub fn keys(keys: Res<ButtonInput<KeyCode>>, mut mode: ResMut<BuildMode>) {
    if keys.just_pressed(KeyCode::KeyB) {
        mode.on = !mode.on;
    }
    if !mode.on {
        return;
    }
    for (key, step) in [
        (KeyCode::Digit1, Step::Fine),
        (KeyCode::Digit2, Step::Cell),
        (KeyCode::Digit3, Step::Block),
        (KeyCode::Digit4, Step::Large),
    ] {
        if keys.just_pressed(key) {
            mode.step = step;
        }
    }
}

/// Ground point (face metres) where a ray meets the terrain: the ray is cut
/// with the level of the last height a few times, enough for city slopes.
pub fn ground_hit(ray: Ray3d, grid: &HeightGrid, frame: WorldFrame) -> Option<(f64, f64)> {
    if ray.direction.y >= -1e-4 {
        return None;
    }
    let mut level = grid.height_at(frame.cx as f64, frame.cy as f64);
    let mut hit = None;
    for _ in 0..8 {
        let t = (level - ray.origin.y) / ray.direction.y;
        if t <= 0.0 {
            return None;
        }
        let p = ray.get_point(t);
        let face = frame.to_face(p);
        hit = Some(face);
        level = grid.height_at(face.0, face.1);
    }
    hit
}

/// Follows the mouse pointer while the build mode is on (when the pointer
/// moved; a point set over the control port stays until then).
pub fn pointer(
    mut mode: ResMut<BuildMode>,
    windows: Query<&Window, With<PrimaryWindow>>,
    cams: Query<(&Camera, &GlobalTransform), With<super::camera::CityCamera>>,
    grid: Option<Res<HeightGrid>>,
    frame: Option<Res<WorldFrame>>,
) {
    if !mode.on {
        return;
    }
    let (Some(grid), Some(frame)) = (grid, frame) else {
        return;
    };
    let Some(cursor) = windows.single().ok().and_then(Window::cursor_position) else {
        return;
    };
    if mode.last_cursor == Some(cursor) {
        return;
    }
    mode.last_cursor = Some(cursor);
    let Ok((cam, at)) = cams.single() else {
        return;
    };
    if let Ok(ray) = cam.viewport_to_world(at, cursor) {
        mode.pointer = ground_hit(ray, &grid, *frame);
    }
}

/// Shows or hides the overlay, moves its anchor to the camera, passes the
/// seams and meridians near it and places the pointer mark.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn update(
    mut commands: Commands,
    mode: Res<BuildMode>,
    gf: Option<Res<GridFrame>>,
    frame: Option<Res<WorldFrame>>,
    grid: Option<Res<HeightGrid>>,
    style: Res<WorldStyle>,
    palette: Res<Palette>,
    handle: Option<Res<GridHandle>>,
    mut materials: ResMut<Assets<GridMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut std_materials: ResMut<Assets<StandardMaterial>>,
    cams: Query<&super::camera::CityCamera>,
    mut overlays: Query<&mut Visibility, (With<GridOverlay>, Without<GridPointer>)>,
    mut marks: Query<(&mut Transform, &mut Visibility), (With<GridPointer>, Without<GridOverlay>)>,
) {
    let (Some(gf), Some(frame), Some(grid), Some(handle)) = (gf, frame, grid, handle) else {
        return;
    };
    if mode.is_changed() {
        let v = if mode.on { Visibility::Inherited } else { Visibility::Hidden };
        for mut vis in &mut overlays {
            *vis = v;
        }
    }
    if !mode.on {
        for (_, mut vis) in &mut marks {
            *vis = Visibility::Hidden;
        }
        return;
    }
    let Ok(cam) = cams.single() else {
        return;
    };
    let reach = style.build_grid.reach_m;
    let focus = frame.to_face(Vec3::new(cam.focus.x, 0.0, cam.focus.y));
    let anchor = gf.snap(focus, Step::Large);
    let anchor_scene = frame.to_scene(anchor.0, anchor.1, 0.0);
    if let Some(mut m) = materials.get_mut(&handle.0) {
        let p = &mut m.params;
        let seams = gf.seams_near(focus.1, reach);
        let meridians = gf.meridians_near(focus.0, reach);
        // scene z = -(local y - anchor y), scene x = local x - anchor x
        let pack = |v: &[f64], f: &dyn Fn(f64) -> f64| {
            let mut out = [1.0e9_f32; 4];
            for (o, x) in out.iter_mut().zip(v) {
                *o = f(*x) as f32;
            }
            Vec4::from_array(out)
        };
        p.anchor = Vec4::new(anchor_scene.x, anchor_scene.z, seams.len() as f32, meridians.len() as f32);
        p.seams = pack(&seams, &|y| -(y - anchor.1));
        p.meridians = pack(&meridians, &|x| x - anchor.0);
        let cell = gf.step_m(Step::Cell) as f32;
        p.steps = Vec4::new(cell, gf.step_m(Step::Block) as f32, gf.step_m(Step::Large) as f32, 0.0);
    }
    // the pointer mark on the snapped point
    let snapped = mode.pointer.map(|p| gf.snap(p, mode.step));
    if marks.is_empty() {
        let size = style.build_grid.pointer_m;
        let mesh = meshes.add(Plane3d::default().mesh().size(size, size));
        let mat = std_materials.add(StandardMaterial {
            base_color: palette.get(&style.build_grid.pointer),
            unlit: true,
            depth_bias: style.build_grid.depth_bias,
            ..default()
        });
        commands.spawn((
            Mesh3d(mesh),
            MeshMaterial3d(mat),
            Transform::IDENTITY,
            Visibility::Hidden,
            GridPointer,
            bevy::light::NotShadowCaster,
            Name::new("build pointer"),
        ));
        return;
    }
    for (mut t, mut vis) in &mut marks {
        match snapped {
            Some((x, y)) => {
                let h = grid.height_at(x, y) + style.build_grid.lift_m * 1.5;
                t.translation = frame.to_scene(x, y, h);
                *vis = Visibility::Inherited;
            }
            None => *vis = Visibility::Hidden,
        }
    }
}

/// The overlay material shared by all chunks.
#[derive(Resource, Clone)]
pub struct GridHandle(pub Handle<GridMaterial>);

fn round_m(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

/// State for `world.stats` and the `build.*` methods.
pub fn state(world: &World) -> Value {
    let Some(mode) = world.get_resource::<BuildMode>() else {
        return Value::Null;
    };
    let gf = world.get_resource::<GridFrame>().cloned().unwrap_or_default();
    let frame = world.get_resource::<WorldFrame>().copied();
    let overlays = world
        .iter_entities()
        .filter(|e| e.contains::<GridOverlay>())
        .count();
    let pointer = match (mode.pointer, frame) {
        (Some(p), Some(f)) => {
            let s = gf.snap(p, mode.step);
            let scene = f.to_scene(s.0, s.1, 0.0);
            json!({
                "local_m": [round_m(p.0), round_m(p.1)],
                "snapped_m": [round_m(s.0), round_m(s.1)],
                "snapped_scene": [round_m(f64::from(scene.x)), round_m(f64::from(scene.z))],
                "grid": gf.describe(p),
                "snapped_grid": gf.describe(s),
            })
        }
        _ => Value::Null,
    };
    json!({
        "on": mode.on,
        "step": mode.step.as_str(),
        "step_m": gf.step_m(mode.step),
        "grid_known": gf.grid.is_some(),
        "origin": gf.origin.map(|o| json!({"x_dm": o.x_dm, "y_dm": o.y_dm})),
        "overlays": overlays,
        "pointer": pointer,
    })
}

/// `build.mode`: switch the build mode and choose the step.
pub fn set_mode(world: &mut World, on: Option<bool>, step: Option<&str>) -> Result<Value, String> {
    let step = match step {
        Some(s) => Some(Step::parse(s).ok_or_else(|| format!("unknown step {s}; known: fine, cell, block, large"))?),
        None => None,
    };
    let mut mode = world
        .get_resource_mut::<BuildMode>()
        .ok_or("build.mode needs the world view")?;
    if let Some(on) = on {
        mode.on = on;
    }
    if let Some(step) = step {
        mode.step = step;
    }
    Ok(state(world))
}

/// `build.pointer`: put the pointer on the ground at scene (x, z) and say
/// where it snaps to.
pub fn set_pointer(world: &mut World, x: f32, z: f32) -> Result<Value, String> {
    let frame = *world
        .get_resource::<WorldFrame>()
        .ok_or("build.pointer needs the world view")?;
    let mut mode = world
        .get_resource_mut::<BuildMode>()
        .ok_or("build.pointer needs the world view")?;
    if !mode.on {
        return Err("switch the build mode on first (build.mode {on: true})".into());
    }
    mode.pointer = Some(frame.to_face(Vec3::new(x, 0.0, z)));
    Ok(state(world))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info() -> Value {
        // the real planet (content/worldgen/default.ron)
        json!({
            "radius_m": 350_141, "rows_per_quarter": 275_000, "module_m": 2,
            "tolerance_permille": 50, "col_multiple": 384, "meridians": 24,
            "seam_rows": 16, "ice_row": 231_344,
        })
    }

    fn placed(x_dm: i32, y_dm: i32) -> GridFrame {
        GridFrame::from_answers(&info(), &json!({"grid_origin": {"x_dm": x_dm, "y_dm": y_dm}}))
    }

    #[test]
    fn the_grid_comes_from_grid_info_and_the_origin_from_the_city() {
        let gf = placed(320, 1_540_800);
        assert_eq!(gf.grid.as_ref().unwrap().params().radius_m, 350_141);
        assert_eq!(gf.origin, Some(GridPos { x_dm: 320, y_dm: 1_540_800 }));
        assert_eq!(gf.step_m(Step::Cell), 2.0);
        assert_eq!(gf.step_m(Step::Large), 32.0);
        // no origin in city.list: grid known, city not placed
        let loose = GridFrame::from_answers(&info(), &json!({}));
        assert!(loose.grid.is_some() && loose.origin.is_none());
        // broken numbers: no grid at all
        let bad = GridFrame::from_answers(&json!({"radius_m": 1}), &json!({}));
        assert!(bad.grid.is_none());
    }

    #[test]
    fn the_pointer_snaps_like_the_game() {
        let gf = placed(320, 0);
        let g = gf.grid.clone().unwrap();
        for (local, step) in [
            ((3.3, -7.9), Step::Cell),
            ((10.6, 4.1), Step::Block),
            ((-17.0, 15.9), Step::Large),
            ((0.44, 0.51), Step::Fine),
        ] {
            let s = gf.snap(local, step);
            let p = gf.grid_pos(local).unwrap();
            let want = g.delta(gf.origin.unwrap(), g.snap(p, step));
            assert_eq!(((s.0 * DM).round() as i32, (s.1 * DM).round() as i32), want, "{local:?} {step:?}");
            // a snapped point lies on its step and within half a step
            let m = gf.step_m(step);
            assert!((s.0 / m).fract().abs() < 1e-9 && (s.1 / m).fract().abs() < 1e-9);
            assert!((s.0 - local.0).abs() <= m / 2.0 && (s.1 - local.1).abs() <= m / 2.0, "{local:?} {step:?} -> {s:?}");
        }
        // without an origin the same rule on face metres
        let loose = GridFrame::default();
        assert_eq!(loose.snap((3.0, -3.0), Step::Cell), (4.0, -2.0));
        assert_eq!(loose.snap((47.9, 16.1), Step::Large), (32.0, 32.0));
    }

    #[test]
    fn seams_and_meridians_near_a_city_are_found_where_the_grid_has_them() {
        let g = placed(0, 0).grid.unwrap();
        let seam = g.seams().into_iter().find(|&s| s > 0).unwrap();
        // a city 100 m south of the first northern seam, on a meridian's 32-m line
        let origin = GridPos { x_dm: g.meridian_x(3, seam - 50) + 640, y_dm: (seam - 50) * g.row_dm() };
        let gf = placed(origin.x_dm, origin.y_dm);
        let seams = gf.seams_near(0.0, 500.0);
        assert_eq!(seams, vec![100.0]);
        assert!(gf.seams_near(0.0, 50.0).is_empty());
        let meridians = gf.meridians_near(0.0, 500.0);
        assert_eq!(meridians, vec![-64.0]);
        let d = gf.describe((-64.0, 99.0));
        assert_eq!(d["meridian"], json!(3));
        assert_eq!(d["rows_to_seam"]["north"], json!(0));
        // without an origin neither is known
        assert!(GridFrame::default().seams_near(0.0, 1e9).is_empty());
        assert!(GridFrame::default().meridians_near(0.0, 1e9).is_empty());
        assert!(GridFrame::default().describe((0.0, 0.0)).is_null());
    }

    #[test]
    fn a_ray_meets_the_ground_where_it_crosses_the_height() {
        let grid = HeightGrid {
            x0: -100,
            y0: -100,
            step: 4,
            nx: 51,
            ny: 51,
            height_m: vec![5.0; 51 * 51],
            ground: vec![0; 51 * 51],
        };
        let frame = WorldFrame { face: 0, cx: 0, cy: 0 };
        let ray = Ray3d::new(Vec3::new(10.0, 25.0, -20.0), Dir3::new(Vec3::new(0.0, -1.0, 1.0)).unwrap());
        let (x, y) = ground_hit(ray, &grid, frame).unwrap();
        // 20 m down to the ground at 5 m, 20 m towards +z (south)
        assert!((x - 10.0).abs() < 1e-4 && (y - 0.0).abs() < 1e-4, "{x} {y}");
        let up = Ray3d::new(Vec3::Y, Dir3::Y);
        assert!(ground_hit(up, &grid, frame).is_none());
    }
}
