//! The planet around the city view: the whole globe at its real size lies
//! under the city, the city on its place (`grid_origin`), and the camera
//! zooms on from the street to the orbit without a cut. Far out it looks
//! straight down; it never rolls over a pole (pole lock: north is always
//! the planet's north, the focus stays within `max_lat_deg`).
//!
//! The city stays flat (its ground drops at most a few metres below a
//! sphere over 1.5 km); under it the planet is lowered and an edge runs
//! from the city ground down to it. The planet comes from `world.globe`
//! (cells of a cube sphere with biome and height), the place and the
//! directions from `world.locate`.
//!
//! Coordinates: the scene origin is the city origin (chart 0, 0), +Y its
//! up, -Z its north, +X its east. The planet's centre lies at (0, -R, 0).
//! A camera focus (scene x, z) away from the city is read as an azimuthal
//! equidistant map around the origin: the direction lies |focus| / R away
//! from up, towards the focus. Display only.

use super::frame::WorldFrame;
use super::minimap::Globe;
use super::style::{GlobeViewStyle, Palette, WorldStyle};
use super::terrain::HeightGrid;
use bevy::asset::RenderAssetUsages;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::math::{DMat3, DQuat, DVec2, DVec3};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use serde_json::{Value, json};

/// Cube faces of the planet grid in planet axes (z north): normal, u, v.
const FACES: [([f64; 3], [f64; 3], [f64; 3]); 6] = [
    ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
    ([-1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0]),
    ([0.0, 1.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
    ([0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
    ([0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]),
    ([0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]),
];

/// Planet direction of a point on a cube face, `a` and `b` from -1 to 1,
/// equi-angular like the planet grid.
fn face_dir(face: usize, a: f64, b: f64) -> DVec3 {
    let (n, u, v) = FACES[face];
    let (ta, tb) = ((a * std::f64::consts::FRAC_PI_4).tan(), (b * std::f64::consts::FRAC_PI_4).tan());
    (DVec3::from(n) + DVec3::from(u) * ta + DVec3::from(v) * tb).normalize()
}

/// Face, column and row of the cell of `n` × `n` per face holding `d`.
fn cell_of(d: DVec3, n: usize) -> (usize, usize, usize) {
    let face = (0..6).max_by(|&a, &b| DVec3::from(FACES[a].0).dot(d).total_cmp(&DVec3::from(FACES[b].0).dot(d))).unwrap_or(0);
    let (nn, u, v) = FACES[face];
    let dn = DVec3::from(nn).dot(d);
    let at = |w: [f64; 3]| {
        let a = (DVec3::from(w).dot(d) / dn).atan() / std::f64::consts::FRAC_PI_4;
        (((a + 1.0) / 2.0 * n as f64) as usize).min(n - 1)
    };
    (face, at(u), at(v))
}

/// The planet under the city: radius and the turn from planet axes to the
/// scene.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Planet {
    pub radius: f64,
    /// Planet axes to scene axes (rows: east, up, south at the origin).
    pub to_scene: DMat3,
    pub max_lat: f64,
}

impl Planet {
    /// From the planet directions of the city origin (`up`) and of a point
    /// north of it.
    pub fn new(radius: f64, up: DVec3, north_of: DVec3, max_lat_deg: f64) -> Option<Planet> {
        let up = up.try_normalize()?;
        let north = (north_of - up * north_of.dot(up)).try_normalize()?;
        let east = north.cross(up);
        Some(Planet { radius, to_scene: DMat3::from_cols(east, up, -north).transpose(), max_lat: max_lat_deg.to_radians() })
    }

    /// The planet's north axis in the scene.
    pub fn axis(&self) -> DVec3 {
        self.to_scene * DVec3::Z
    }

    pub fn centre(&self) -> DVec3 {
        DVec3::new(0.0, -self.radius, 0.0)
    }

    /// Scene point at height `h` (m above the sphere) over scene direction `n`.
    pub fn point(&self, n: DVec3, h: f64) -> DVec3 {
        self.centre() + n * (self.radius + h)
    }

    /// Scene direction (from the centre) of a camera focus.
    pub fn dir_of_focus(&self, f: Vec2) -> DVec3 {
        let d = DVec2::new(f64::from(f.x), f64::from(f.y));
        let l = d.length();
        if l < 1e-9 {
            return DVec3::Y;
        }
        let (h, a) = (d / l, l / self.radius);
        DVec3::new(h.x * a.sin(), a.cos(), h.y * a.sin())
    }

    pub fn focus_of_dir(&self, n: DVec3) -> Vec2 {
        let a = n.y.clamp(-1.0, 1.0).acos();
        let h = DVec2::new(n.x, n.z);
        let l = h.length();
        if l < 1e-12 {
            return Vec2::ZERO;
        }
        let v = h / l * a * self.radius;
        Vec2::new(v.x as f32, v.y as f32)
    }

    /// East, up and south at scene direction `n`; north is always the
    /// planet's (pole lock).
    pub fn frame_at(&self, n: DVec3) -> (DVec3, DVec3, DVec3) {
        let axis = self.axis();
        let north = (axis - n * axis.dot(n)).try_normalize().unwrap_or(DVec3::NEG_Z);
        (north.cross(n), n, -north)
    }

    pub fn latitude(&self, n: DVec3) -> f64 {
        n.dot(self.axis()).clamp(-1.0, 1.0).asin()
    }

    /// The focus moved `d` metres along the ground (x east, y south):
    /// east along its parallel (a turn about the planet's axis), south
    /// along its meridian. The latitude stays within the pole lock and the
    /// focus short of the far side of the planet.
    pub fn pan(&self, focus: Vec2, d: Vec2) -> Vec2 {
        if d == Vec2::ZERO {
            return focus;
        }
        let n = self.dir_of_focus(focus);
        let axis = self.axis();
        let lat = self.latitude(n);
        let lon = f64::from(d.x) / (self.radius * lat.cos().max(1e-3));
        let n = DQuat::from_axis_angle(axis, lon) * n;
        let (east, _, _) = self.frame_at(n);
        // south is a turn about east; held at the pole lock
        let to = (lat - f64::from(d.y) / self.radius).clamp(-self.max_lat, self.max_lat);
        let n = DQuat::from_axis_angle(east, lat - to) * n;
        if n.y < -0.995 {
            return focus;
        }
        self.focus_of_dir(n)
    }
}

/// How far (0 to 1) the camera has turned to looking straight down at
/// `distance`: smooth on a log scale between the two style distances.
pub fn top_down(style: &GlobeViewStyle, distance: f32) -> f32 {
    let (a, b) = (style.top_down_from_m.ln(), style.top_down_full_m.ln());
    let x = ((distance.max(1.0).ln() - a) / (b - a)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// The planet's cells with their heights (m) for lookups.
#[derive(Resource, Clone, Debug, Default)]
pub struct PlanetGround {
    pub n: usize,
    pub height_m: Vec<f32>,
}

impl PlanetGround {
    /// Height of the cell under planet direction `d`, 0 on the sea.
    pub fn height(&self, d: DVec3) -> f32 {
        if self.n == 0 {
            return 0.0;
        }
        let (f, i, j) = cell_of(d, self.n);
        self.height_m.get(f * self.n * self.n + j * self.n + i).copied().unwrap_or(0.0)
    }
}

/// Where the city ground lies in the scene, for the camera: its extent
/// (x0, z0, x1, z1) and heights.
#[derive(Resource, Clone, Copy, Debug)]
pub struct CityGround {
    pub rect: [f32; 4],
    /// Ground outside the city is faded in over this distance.
    pub fade_m: f32,
}

impl CityGround {
    /// Distance of scene point `p` (x, z) outside the rectangle, 0 inside.
    pub fn outside(&self, p: Vec2) -> f32 {
        let dx = (self.rect[0] - p.x).max(p.x - self.rect[2]).max(0.0);
        let dz = (self.rect[1] - p.y).max(p.y - self.rect[3]).max(0.0);
        dx.hypot(dz)
    }
}

/// The point the camera looks at and the camera's place: on the city
/// ground over it, on the planet away from the city, blended across the
/// edge.
pub fn camera_transform(
    planet: &Planet,
    ground: &PlanetGround,
    city: &CityGround,
    cam: &super::camera::CityCamera,
    city_height: f32,
    style: &GlobeViewStyle,
) -> Transform {
    let n = planet.dir_of_focus(cam.focus);
    let w = {
        let x = (city.outside(cam.focus) / city.fade_m).clamp(0.0, 1.0);
        f64::from(x * x * (3.0 - 2.0 * x))
    };
    let far_h = f64::from(ground.height(planet.to_scene.transpose() * n)) - f64::from(style.sink_m);
    let h = f64::from(city_height) * (1.0 - w) + far_h.max(0.0) * w;
    let flat = DVec3::new(f64::from(cam.focus.x), h, f64::from(cam.focus.y));
    let target = flat.lerp(planet.point(n, h), w);
    let pitch = cam.pitch_deg + (style.top_down_pitch_deg - cam.pitch_deg) * top_down(style, cam.distance_m);
    let (east, up, south) = planet.frame_at(n);
    let basis = DQuat::from_mat3(&DMat3::from_cols(east, up, south));
    let rot = basis * DQuat::from_euler(EulerRot::YXZ, f64::from(cam.yaw_deg).to_radians(), -f64::from(pitch).to_radians(), 0.0);
    let eye = target + rot * DVec3::new(0.0, 0.0, f64::from(cam.distance_m));
    Transform { translation: eye.as_vec3(), rotation: rot.as_quat(), scale: Vec3::ONE }
}

/// Builds the planet around the city: asks the game, spawns the globe
/// mesh and inserts `Planet`, `PlanetGround` and `CityGround`. Without the
/// answers the city stays as it was.
pub fn spawn(world: &mut World, frame: WorldFrame, grid: &HeightGrid, city: u64) -> Option<()> {
    let style = world.resource::<WorldStyle>().clone();
    let palette = world.resource::<Palette>().clone();
    let link = world.get_resource::<super::GameLink>()?;
    let dir = |y_dm: i64| -> Option<DVec3> {
        let v = link.query("world.locate", &json!({"city": city, "x_dm": 0, "y_dm": y_dm})).ok()?;
        let d = v["dir"].as_array()?;
        let k = |i: usize| d.get(i).and_then(Value::as_f64);
        Some(DVec3::new(k(0)?, k(1)?, k(2)?))
    };
    let (up, north) = (dir(0)?, dir(10_000)?);
    let info = link.query("grid.info", &json!({})).ok()?;
    let radius = info["radius_m"].as_f64().or_else(|| info["params"]["radius_m"].as_f64())?;
    let g = style.globe.clone();
    let answer = link.query("world.globe", &json!({"n": g.grid_n})).ok()?;
    let globe = Globe::from_query(&answer, &style.minimap)?;
    let top_m = answer["max_height_dm"].as_f64().unwrap_or(60_000.0) as f32 / 10.0;
    let planet = Planet::new(radius, up, north, f64::from(g.max_lat_deg))?;
    let ground = PlanetGround { n: globe.n, height_m: globe.cells.iter().map(|c| c.1 * top_m).collect() };
    // the city ground in the scene
    let (x1, y1) = (grid.x0 + grid.cells_x() as i64 * grid.step, grid.y0 + grid.cells_y() as i64 * grid.step);
    let (a, b) = (frame.to_scene(grid.x0 as f64, grid.y0 as f64, 0.0), frame.to_scene(x1 as f64, y1 as f64, 0.0));
    let rect = [a.x.min(b.x), a.z.min(b.z), a.x.max(b.x), a.z.max(b.z)];
    let city_ground = CityGround { rect, fade_m: 3000.0 };
    // the planet under the city drops below the lowest point of its edge
    let (nx, ny) = (grid.nx, grid.ny);
    let lowest = (0..nx)
        .flat_map(|i| [(i, 0), (i, ny - 1)])
        .chain((0..ny).flat_map(|j| [(0, j), (nx - 1, j)]))
        .map(|(i, j)| grid.h(i, j))
        .fold(f32::INFINITY, f32::min)
        .max(0.0);
    let up_planet = planet.to_scene.transpose() * DVec3::Y;
    info!(system = "client", edge_low_m = lowest, cell_m = ground.height(up_planet), top_m, n = globe.n, "planet around the city");
    let mesh = globe_mesh(&planet, &globe, &ground, &palette, &g, rect, lowest, city);
    let skirt = skirt_mesh(grid, frame, &palette, &g, lowest);
    let mesh = world.resource_mut::<Assets<Mesh>>().add(mesh);
    let skirt = world.resource_mut::<Assets<Mesh>>().add(skirt);
    let material = world.resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 1.0,
        reflectance: 0.1,
        ..default()
    });
    for m in [mesh, skirt] {
        world.spawn((PlanetPart, Mesh3d(m), MeshMaterial3d(material.clone()), Transform::IDENTITY, NotShadowCaster, NotShadowReceiver));
    }
    world.insert_resource(planet);
    world.insert_resource(ground);
    world.insert_resource(city_ground);
    Some(())
}

/// Every entity of the planet view (removed on restart).
#[derive(Component)]
pub struct PlanetPart;

/// The planet: one flat colour per cell, the real heights; under the city
/// ground the planet drops below the city's lowest point. Other cities
/// are flat discs. Positions in scene metres (computed in f64).
#[allow(clippy::too_many_arguments)]
fn globe_mesh(
    planet: &Planet,
    globe: &Globe,
    ground: &PlanetGround,
    palette: &Palette,
    style: &GlobeViewStyle,
    rect: [f32; 4],
    lowest: f32,
    current: u64,
) -> Mesh {
    let n = globe.n;
    let cell_m = planet.radius * std::f64::consts::FRAC_PI_2 / n as f64;
    // corners within this flat distance of the city ground lie under it
    let hole = f64::from(rect[0].abs().max(rect[2].abs()).hypot(rect[1].abs().max(rect[3].abs()))) + 1.5 * cell_m;
    let floor = f64::from(lowest - style.hole_margin_m);
    let sink = f64::from(style.sink_m);
    let height = |f: usize, j: usize, i: usize| f64::from(ground.height_m[f * n * n + j.min(n - 1) * n + i.min(n - 1)]);
    let corner = |f: usize, j: usize, i: usize| {
        let at = |k: usize| 2.0 * k as f64 / n as f64 - 1.0;
        // a corner takes the mean of the cells round it
        let h = (height(f, j.saturating_sub(1), i.saturating_sub(1))
            + height(f, j.saturating_sub(1), i)
            + height(f, j, i.saturating_sub(1))
            + height(f, j, i))
            / 4.0;
        let d = planet.to_scene * face_dir(f, at(i), at(j));
        let flat = planet.point(d, 0.0);
        let h = if d.y > 0.0 && flat.x.hypot(flat.z) < hole { h.min(floor) } else { h };
        (planet.point(d, h - sink), d)
    };
    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(6 * n * n * 4);
    let mut normals: Vec<[f32; 3]> = Vec::with_capacity(6 * n * n * 4);
    let mut colors: Vec<[f32; 4]> = Vec::with_capacity(6 * n * n * 4);
    let mut indices: Vec<u32> = Vec::with_capacity(6 * n * n * 6);
    let mut quad = |pts: [(DVec3, DVec3); 4], c: [f32; 4], positions: &mut Vec<[f32; 3]>, normals: &mut Vec<[f32; 3]>, colors: &mut Vec<[f32; 4]>| {
        let base = positions.len() as u32;
        // flat shading shows the relief: the normal of the quad, outwards
        let face = (pts[2].0 - pts[0].0).cross(pts[3].0 - pts[1].0);
        let face = if face.dot(pts[0].1) < 0.0 { -face } else { face };
        let normal = face.try_normalize().unwrap_or(pts[0].1).as_vec3().to_array();
        for (p, _) in pts {
            positions.push(p.as_vec3().to_array());
            normals.push(normal);
            colors.push(c);
        }
        let (pa, pb, pc) = (pts[0].0, pts[1].0, pts[2].0);
        if (pb - pa).cross(pc - pa).dot(pts[0].1) > 0.0 {
            indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
        } else {
            indices.extend([base, base + 2, base + 1, base, base + 3, base + 2]);
        }
    };
    for f in 0..6 {
        for j in 0..n {
            for i in 0..n {
                let c = palette.get(&globe.cells[f * n * n + j * n + i].0).to_linear().to_f32_array();
                quad([corner(f, j, i), corner(f, j, i + 1), corner(f, j + 1, i + 1), corner(f, j + 1, i)], c, &mut positions, &mut normals, &mut colors);
            }
        }
    }
    // the other cities as flat discs a little above their cell
    let c = palette.get(&style.city).to_linear().to_f32_array();
    let r = f64::from(style.city_radius_m);
    const STEPS: usize = 20;
    for city in globe.cities.iter().filter(|c| c.id != current) {
        // minimap scene axes back to planet axes
        let pd = DVec3::new(f64::from(city.dir.x), -f64::from(city.dir.z), f64::from(city.dir.y)).normalize_or_zero();
        let d = planet.to_scene * pd;
        let (east, up, south) = planet.frame_at(d);
        let centre = planet.point(d, f64::from(ground.height(pd)) - sink + 8.0);
        for k in 0..STEPS {
            let ang = |k: usize| std::f64::consts::TAU * k as f64 / STEPS as f64;
            let at = |a: f64| centre + (east * a.cos() + south * a.sin()) * r;
            quad([(centre, up), (at(ang(k)), up), (at(ang(k + 1)), up), (centre, up)], c, &mut positions, &mut normals, &mut colors);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(indices))
}

/// The edge round the city ground: from its border down below the
/// planet's surface under the city.
fn skirt_mesh(grid: &HeightGrid, frame: WorldFrame, palette: &Palette, style: &GlobeViewStyle, lowest: f32) -> Mesh {
    let bottom = lowest - style.hole_margin_m - style.sink_m - 10.0;
    let c = palette.get(&style.skirt).to_linear().to_f32_array();
    let (nx, ny) = (grid.nx, grid.ny);
    // border samples counter-clockwise in face coordinates
    let mut ring: Vec<(usize, usize)> = (0..nx).map(|i| (i, 0)).collect();
    ring.extend((1..ny).map(|j| (nx - 1, j)));
    ring.extend((0..nx - 1).rev().map(|i| (i, ny - 1)));
    ring.extend((1..ny - 1).rev().map(|j| (0, j)));
    ring.push((0, 0));
    let at = |(i, j): (usize, usize)| {
        let (x, y) = ((grid.x0 + i as i64 * grid.step) as f64, (grid.y0 + j as i64 * grid.step) as f64);
        (frame.to_scene(x, y, grid.h(i, j)), frame.to_scene(x, y, bottom))
    };
    let (mut positions, mut normals, mut colors, mut indices) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let middle = {
        let (a, b) = (at((0, 0)).0, at((nx - 1, ny - 1)).0);
        (a + b) / 2.0
    };
    for pair in ring.windows(2) {
        let ((t0, b0), (t1, b1)) = (at(pair[0]), at(pair[1]));
        let out = ((t0 + t1) / 2.0 - middle).with_y(0.0).normalize_or_zero();
        let base = positions.len() as u32;
        for p in [t0, t1, b1, b0] {
            positions.push(p.to_array());
            normals.push(out.to_array());
            colors.push(c);
        }
        // facing outwards
        if (t1 - t0).cross(b0 - t0).dot(out) > 0.0 {
            indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
        } else {
            indices.extend([base, base + 2, base + 1, base, base + 3, base + 2]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(indices))
}

/// Fog, far plane, background and the sea grid follow the camera
/// distance, so the planet shows from the orbit.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn follow_distance(
    style: Res<WorldStyle>,
    palette: Res<Palette>,
    clear: Res<ClearColor>,
    planet: Option<Res<Planet>>,
    city: Option<Res<CityGround>>,
    cams: Query<&super::camera::CityCamera>,
    mut lenses: Query<(&mut Camera, &mut Projection, &mut DistanceFog, Option<&mut bevy::post_process::dof::DepthOfField>)>,
    mut sea: Query<&mut Visibility, With<super::sea::SeaGrid>>,
) {
    let (Some(_), Some(city), Ok(cam)) = (planet, city, cams.single()) else {
        return;
    };
    let g = &style.globe;
    let d = cam.distance_m;
    let start = style.fog_start_m + d * g.fog_scale.0;
    let end = style.fog_end_m + d * g.fog_scale.1;
    let space = {
        let x = ((d - g.space_from_m) / (g.space_full_m - g.space_from_m)).clamp(0.0, 1.0);
        x * x * (3.0 - 2.0 * x)
    };
    let clear_to = if space > 0.0 {
        bevy::camera::ClearColorConfig::Custom(clear.0.mix(&palette.get(&g.space), space))
    } else {
        bevy::camera::ClearColorConfig::Default
    };
    for (mut camera, mut projection, mut fog, dof) in &mut lenses {
        let (near, far) = ((d * 0.0005).max(0.5), end * 1.5);
        if let Projection::Perspective(p) = projection.as_ref()
            && ((p.far - far).abs() > 1.0 || (p.near - near).abs() > 0.01)
            && let Projection::Perspective(p) = projection.as_mut()
        {
            p.far = far;
            p.near = near;
        }
        if let FogFalloff::Linear { start: s, end: e } = fog.falloff
            && ((s - start).abs() > 1.0 || (e - end).abs() > 1.0)
        {
            fog.falloff = FogFalloff::Linear { start, end };
        }
        if let Some(mut dof) = dof
            && (dof.max_depth - end).abs() > 1.0
        {
            dof.max_depth = end;
        }
        use bevy::camera::ClearColorConfig as C;
        let same = match (&camera.clear_color, &clear_to) {
            (C::Default, C::Default) => true,
            (C::Custom(a), C::Custom(b)) => a == b,
            _ => false,
        };
        if !same {
            camera.clear_color = clear_to;
        }
    }
    // the flat sea grid belongs to the city view as it was (up to the old
    // farthest distance); away from it the planet's sea shows
    let away = city.outside(cam.focus) > 0.0 || d > style.camera.max_distance_m;
    for mut v in &mut sea {
        let want = if away { Visibility::Hidden } else { Visibility::Inherited };
        if *v != want {
            *v = want;
        }
    }
}

/// State for the test interface (`view.stats` → `globe`).
pub fn state(world: &mut World) -> Value {
    let Some(planet) = world.get_resource::<Planet>().copied() else {
        return json!({"shown": false});
    };
    let mut cams = world.query::<&super::camera::CityCamera>();
    let Ok(cam) = cams.single(world) else {
        return json!({"shown": true});
    };
    let n = planet.dir_of_focus(cam.focus);
    let style = world.resource::<WorldStyle>().globe.clone();
    json!({
        "shown": true,
        "radius_m": planet.radius,
        "focus_lat_deg": planet.latitude(n).to_degrees(),
        "focus_from_city_m": f64::from(cam.focus.length()),
        "top_down": top_down(&style, cam.distance_m),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn planet() -> Planet {
        // a city at 30° north on the planet's x meridian
        let lat = 30f64.to_radians();
        let up = DVec3::new(lat.cos(), 0.0, lat.sin());
        let north = DVec3::new((lat + 0.001).cos(), 0.0, (lat + 0.001).sin());
        Planet::new(350_000.0, up, north, 85.0).unwrap()
    }

    #[test]
    fn the_city_sits_on_top_of_the_planet_north_up_the_screen() {
        let p = planet();
        // the city's direction is scene up, the planet's north lies towards -Z
        let lat = 30f64.to_radians();
        let up = p.to_scene * DVec3::new(lat.cos(), 0.0, lat.sin());
        assert!((up - DVec3::Y).length() < 1e-9);
        let axis = p.axis();
        assert!(axis.z < 0.0 && axis.x.abs() < 1e-9, "{axis}");
        assert!((p.latitude(DVec3::Y) - lat).abs() < 1e-9);
        // east of the city is +X: the planet's y axis (towards east at longitude 0)
        assert!(((p.to_scene * DVec3::Y) - DVec3::X).length() < 1e-9);
    }

    #[test]
    fn a_focus_maps_to_the_sphere_and_back() {
        let p = planet();
        for f in [Vec2::ZERO, Vec2::new(500.0, -300.0), Vec2::new(-40_000.0, 7_000.0), Vec2::new(300_000.0, 500_000.0)] {
            let n = p.dir_of_focus(f);
            assert!((n.length() - 1.0).abs() < 1e-9);
            let back = p.focus_of_dir(n);
            assert!(back.distance(f) < 0.05, "{f} -> {back}");
        }
        // near the city the map is flat: the surface point lies under the focus
        let q = p.point(p.dir_of_focus(Vec2::new(1000.0, 0.0)), 0.0);
        assert!((q.x - 1000.0).abs() < 0.01 && q.y < 0.0 && q.y > -2.0, "{q}");
    }

    #[test]
    fn panning_keeps_the_distance_and_stops_at_the_pole_lock() {
        let p = planet();
        // 10 km east, then 10 km back
        let there = p.pan(Vec2::ZERO, Vec2::new(10_000.0, 0.0));
        assert!((there.length() - 10_000.0).abs() < 1.0, "{there}");
        let back = p.pan(there, Vec2::new(-10_000.0, 0.0));
        assert!(back.length() < 2.0, "{back}");
        // north (−y) as far as the lock, never past it
        let mut f = Vec2::ZERO;
        for _ in 0..400 {
            f = p.pan(f, Vec2::new(0.0, -5_000.0));
        }
        let lat = p.latitude(p.dir_of_focus(f)).to_degrees();
        assert!(lat <= 85.0 + 1e-6 && lat > 84.0, "{lat}");
    }

    #[test]
    fn the_camera_turns_to_look_straight_down_on_the_way_out() {
        let style = WorldStyle::builtin().unwrap().globe;
        assert_eq!(top_down(&style, 400.0), 0.0);
        assert_eq!(top_down(&style, 1.0e6), 1.0);
        let mid = top_down(&style, 10_000.0);
        assert!(mid > 0.0 && mid < 1.0);
        // in the city the camera is the flat city camera
        let p = planet();
        let ground = PlanetGround::default();
        let city = CityGround { rect: [-1500.0, -1500.0, 1500.0, 1500.0], fade_m: 3000.0 };
        let cam = super::super::camera::CityCamera { focus: Vec2::new(100.0, 50.0), yaw_deg: 30.0, pitch_deg: 50.0, distance_m: 420.0 };
        let t = camera_transform(&p, &ground, &city, &cam, 12.0, &style);
        let flat = cam.transform(12.0);
        assert!(t.translation.distance(flat.translation) < 0.5, "{t:?} {flat:?}");
        // from the orbit it looks at the planet's centre
        let far = super::super::camera::CityCamera { distance_m: 2.0e6, ..cam };
        let t = camera_transform(&p, &ground, &city, &far, 12.0, &style);
        let to_centre = (p.centre().as_vec3() - t.translation).normalize();
        assert!(t.forward().dot(to_centre) > 0.999, "{t:?}");
    }

    #[test]
    fn cells_are_found_for_directions() {
        for f in 0..6 {
            for (i, j) in [(0, 0), (3, 5), (7, 7)] {
                let at = |k: usize| (2.0 * k as f64 + 1.0) / 8.0 - 1.0;
                assert_eq!(cell_of(face_dir(f, at(i), at(j)), 8), (f, i, j));
            }
        }
    }
}
