//! The planet around the city view: the whole globe at its real size lies
//! under the city, the city on its place (`grid_origin`), and the camera
//! zooms on from the street to the orbit without a cut. Far out it looks
//! straight down; it never rolls over a pole (pole lock: north is always
//! the planet's north, the focus stays within `max_lat_deg`).
//!
//! The city stays flat (its ground drops at most a few metres below a
//! sphere over 1.5 km); the planet's ground (`planet_tiles`, finer near
//! the camera) meets it on the city's flat map and curves away with the
//! sphere further out. Coarse heights for the camera come from
//! `world.globe`, the place and the directions from `world.locate`.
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
pub(super) fn face_dir(face: usize, a: f64, b: f64) -> DVec3 {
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
            // the origin, or the point opposite it (any heading leads there)
            return Vec2::new((a * self.radius) as f32, 0.0);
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
    /// along its meridian. The latitude stays within the pole lock; the
    /// focus goes all the way round the planet.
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
        self.focus_of_dir(n)
    }
}

/// Name of the zoom band of camera `distance` (street, city, region,
/// continent, orbit).
pub fn band(style: &GlobeViewStyle, distance: f32) -> &str {
    let last = style.bands.last().map_or("", |b| b.0.as_str());
    style.bands.iter().find(|b| b.1 > 0.0 && distance < b.1).map_or(last, |b| b.0.as_str())
}

impl Planet {
    /// Longitude of scene direction `n`, degrees east of the planet's
    /// zero meridian.
    pub fn longitude(&self, n: DVec3) -> f64 {
        let d = self.to_scene.transpose() * n;
        d.y.atan2(d.x)
    }

    /// Scene direction of a latitude and longitude (radians).
    pub fn dir_of(&self, lat: f64, lon: f64) -> DVec3 {
        self.to_scene * DVec3::new(lat.cos() * lon.cos(), lat.cos() * lon.sin(), lat.sin())
    }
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
    style: &WorldStyle,
) -> Transform {
    let n = planet.dir_of_focus(cam.focus);
    let w = {
        let x = (city.outside(cam.focus) / city.fade_m).clamp(0.0, 1.0);
        f64::from(x * x * (3.0 - 2.0 * x))
    };
    let far_h = f64::from(ground.height(planet.to_scene.transpose() * n)) - f64::from(style.globe.sink_m);
    let h = f64::from(city_height) * (1.0 - w) + far_h.max(0.0) * w;
    let flat = DVec3::new(f64::from(cam.focus.x), h, f64::from(cam.focus.y));
    let target = flat.lerp(planet.point(n, h), w);
    let pitch = cam.view_pitch(&style.camera);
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
    let place = super::planet_tiles::Placement {
        planet,
        city: city_ground,
        inset_m: g.city_inset_m,
        city_sink_m: g.city_sink_m,
        water_sink_m: g.sink_m,
    };
    super::planet_tiles::spawn_roots(world, &place)?;
    let up_planet = planet.to_scene.transpose() * DVec3::Y;
    info!(system = "client", cell_m = ground.height(up_planet), top_m, n = globe.n, "planet around the city");
    let discs = world.resource_mut::<Assets<Mesh>>().add(city_discs(&planet, &globe, &ground, &palette, &g, city));
    let material = world.resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 1.0,
        reflectance: 0.1,
        ..default()
    });
    world.spawn((PlanetPart, Mesh3d(discs), MeshMaterial3d(material), Transform::IDENTITY, NotShadowCaster, NotShadowReceiver));
    super::sky::spawn(world, &planet, &g.sky, &palette);
    world.insert_resource(planet);
    world.insert_resource(ground);
    world.insert_resource(city_ground);
    Some(())
}

/// Every entity of the planet view (removed on restart).
#[derive(Component)]
pub struct PlanetPart;

/// The other cities seen from afar: flat discs a little above their cell.
fn city_discs(planet: &Planet, globe: &Globe, ground: &PlanetGround, palette: &Palette, style: &GlobeViewStyle, current: u64) -> Mesh {
    let c = palette.get(&style.city).to_linear().to_f32_array();
    let r = f64::from(style.city_radius_m);
    const STEPS: usize = 20;
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let mut colors: Vec<[f32; 4]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    for city in globe.cities.iter().filter(|c| c.id != current) {
        // minimap scene axes back to planet axes
        let pd = DVec3::new(f64::from(city.dir.x), -f64::from(city.dir.z), f64::from(city.dir.y)).normalize_or_zero();
        let d = planet.to_scene * pd;
        let (east, up, south) = planet.frame_at(d);
        let centre = planet.point(d, f64::from(ground.height(pd)) + 8.0);
        let base = positions.len() as u32;
        positions.push(centre.as_vec3().to_array());
        for k in 0..STEPS {
            let a = std::f64::consts::TAU * k as f64 / STEPS as f64;
            positions.push((centre + (east * a.cos() + south * a.sin()) * r).as_vec3().to_array());
        }
        for _ in 0..=STEPS {
            normals.push(up.as_vec3().to_array());
            colors.push(c);
        }
        for k in 0..STEPS as u32 {
            // counter-clockwise seen from above: east, then north
            indices.extend([base, base + 1 + (k + 1) % STEPS as u32, base + 1 + k]);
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
    mut lenses: Query<(&mut Camera, &mut Projection, &mut DistanceFog)>,
    mut sea: Query<&mut Visibility, With<super::sea::SeaGrid>>,
) {
    let (Some(city), Ok(cam)) = (city, cams.single()) else {
        return;
    };
    let g = &style.globe;
    let d = cam.distance_m;
    let Some(planet) = planet else { return };
    let pitch = f64::from(cam.view_pitch(&style.camera)).to_radians();
    let (start, end, _) = super::sky::horizon(planet.radius, f64::from(d), pitch, &g.sky);
    let space = super::sky::space_share(g, d);
    let clear_to = if space > 0.0 {
        bevy::camera::ClearColorConfig::Custom(clear.0.mix(&palette.get(&g.space), space))
    } else {
        bevy::camera::ClearColorConfig::Default
    };
    for (mut camera, mut projection, mut fog) in &mut lenses {
        let (near, far) = ((d * 0.0005).max(0.5), end + planet.radius as f32 * g.sky.beyond_horizon);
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
    let style = world.resource::<WorldStyle>();
    json!({
        "shown": true,
        "radius_m": planet.radius,
        "focus_lat_deg": planet.latitude(n).to_degrees(),
        "focus_lon_deg": planet.longitude(n).to_degrees(),
        "focus_from_city_m": f64::from(cam.focus.length()),
        "view_pitch_deg": cam.view_pitch(&style.camera),
        "band": band(&style.globe, cam.distance_m),
        "tiles": super::planet_tiles::state(world),
        "sky": super::sky::state(world),
        "marks": super::map_marks::state(world),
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
    fn panning_east_goes_once_round_the_planet_and_comes_back() {
        let p = planet();
        let lat = p.latitude(DVec3::Y);
        let round = std::f64::consts::TAU * p.radius * lat.cos();
        let (steps, mut f, mut east) = (360, Vec2::ZERO, 0.0f64);
        let mut farthest = 0.0f32;
        for _ in 0..steps {
            let before = p.longitude(p.dir_of_focus(f));
            f = p.pan(f, Vec2::new((round / f64::from(steps)) as f32, 0.0));
            let n = p.dir_of_focus(f);
            // every step moves east, the latitude stays
            east += (p.longitude(n) - before).rem_euclid(std::f64::consts::TAU);
            assert!((p.latitude(n) - lat).abs() < 1e-4, "{}", p.latitude(n));
            farthest = farthest.max(f.length());
        }
        assert!((east - std::f64::consts::TAU).abs() < 1e-3, "{east}");
        assert!(f.length() < 200.0, "{f}");
        assert!(f64::from(farthest) > p.radius * 2.0, "{farthest}");
        // straight over the point opposite the city: no stop there
        let eq = Planet::new(350_000.0, DVec3::X, DVec3::new(1.0, 0.0, 0.001), 85.0).unwrap();
        let half = (std::f64::consts::PI * eq.radius) as f32;
        let mut f = Vec2::ZERO;
        for _ in 0..200 {
            f = eq.pan(f, Vec2::new(half / 100.0, 0.0));
        }
        assert!(f.length() < 300.0, "{f}");
    }

    #[test]
    fn places_have_latitude_longitude_and_a_zoom_band() {
        let p = planet();
        for (lat, lon) in [(0.3f64, 1.0f64), (-1.2, -2.5), (0.0, 3.0)] {
            let n = p.dir_of(lat, lon);
            assert!((p.latitude(n) - lat).abs() < 1e-9 && (p.longitude(n) - lon).abs() < 1e-9);
        }
        let style = WorldStyle::builtin().unwrap().globe;
        let names: Vec<&str> = [15.0, 249.0, 250.0, 2_000.0, 30_000.0, 200_000.0, 1.0e6].iter().map(|d| band(&style, *d)).collect();
        assert_eq!(names, ["street", "street", "city", "city", "region", "continent", "orbit"]);
    }

    #[test]
    fn the_camera_turns_to_look_straight_down_on_the_way_out() {
        let style = WorldStyle::builtin().unwrap();
        // in the city the camera is the flat city camera
        let p = planet();
        let ground = PlanetGround::default();
        let city = CityGround { rect: [-1500.0, -1500.0, 1500.0, 1500.0], fade_m: 3000.0 };
        let cam = super::super::camera::CityCamera { focus: Vec2::new(100.0, 50.0), yaw_deg: 30.0, pitch_deg: 50.0, distance_m: 420.0 };
        let t = camera_transform(&p, &ground, &city, &cam, 12.0, &style);
        let flat = cam.transform(12.0, &style.camera);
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
