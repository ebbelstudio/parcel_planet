//! The sea in the city view.
//!
//! - One sea surface at sea level (worldgen: `terrain.patch` `sea_level_dm`;
//!   land lies above it, the sea floor below): a grid around the camera,
//!   fine near the focus and coarser outwards. The waves come from
//!   `procgen::sea::Ocean` (Tessendorf FFT, two cascades), computed on the
//!   CPU every frame and handed to the shader as textures with mip levels
//!   (`water.wesl`): displacement moves the grid, slopes give the normals,
//!   the Jacobian white caps. The sea state follows the game's weather at
//!   the port (`weather.at`), asked again every few seconds; waves calm down
//!   in shallow water (depth map from the terrain).
//! - A quay at the port and ships at anchor in the roadstead (models from the
//!   asset pipeline, containers on deck from procgen). Each ship is a rigid
//!   body with buoyancy at twelve points on the same wave fields. The water
//!   stays below each hull (hull outline in the shader), so waves never cut
//!   through a ship.

use super::GameLink;
use super::frame::WorldFrame;
use super::models::WantsModel;
use super::style::{CargoStyle, WorldStyle};
use super::terrain::HeightGrid;
use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::extract_resource::{ExtractResource, ExtractResourcePlugin};
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_resource::{
    AsBindGroup, Extent3d, Origin3d, ShaderType, TexelCopyBufferLayout, TexelCopyTextureInfo,
    TextureAspect, TextureDimension, TextureFormat,
};
use bevy::render::renderer::RenderQueue;
use bevy::render::texture::GpuImage;
use bevy::render::{Render, RenderApp, RenderSystems};
use bevy::shader::ShaderRef;
use content::types::ContainerLoad;
use procgen::Kit;
use procgen::cargo::{ContainerSize, container};
use procgen::mesh::{Mesh as PgMesh, Place, V3};
use procgen::rng::Rng;
use procgen::sea::{Hull, Ocean, ShipBody, heading_from_course};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::Arc;

/// The city's port (`port.list`): last land point on the shore and the
/// compass direction towards the open sea.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Harbour {
    pub port: u64,
    /// Face metres.
    pub shore: (f64, f64),
    pub sea_dir_deg: f32,
}

impl Harbour {
    /// The port of `city` on `face`, if it has one.
    pub fn of_city(ports: &Value, city: u64, face: u8) -> Option<Self> {
        ports["ports"].as_array()?.iter().find_map(|p| {
            let pos = &p["pos"];
            (p["city"].as_u64() == Some(city) && pos["face"].as_u64() == Some(u64::from(face)))
                .then(|| Harbour {
                    port: p["id"].as_u64().unwrap_or(0),
                    shore: (
                        pos["x_m"].as_f64().unwrap_or(0.0),
                        pos["y_m"].as_f64().unwrap_or(0.0),
                    ),
                    sea_dir_deg: p["sea_dir_deg"].as_f64().unwrap_or(0.0) as f32,
                })
        })
    }

    /// Unit vector towards the sea in face coordinates (north is +y).
    pub fn seaward(&self) -> (f64, f64) {
        let a = f64::from(self.sea_dir_deg).to_radians();
        (a.sin(), a.cos())
    }

    /// Face point `out` metres seaward of the shore and `side` metres to the
    /// right (seen from land).
    pub fn offshore(&self, out: f64, side: f64) -> (f64, f64) {
        let (dx, dy) = self.seaward();
        (
            self.shore.0 + dx * out + dy * side,
            self.shore.1 + dy * out - dx * side,
        )
    }
}

/// Sea state of the view and its water material.
#[derive(Resource)]
pub struct Sea {
    kit: Kit,
    pub harbour: Option<Harbour>,
    /// The wave fields (`procgen::sea::Ocean`), updated every frame.
    pub ocean: Ocean,
    pub wind_from_deg: u16,
    /// Wind force set by the test interface (`world.sea`), instead of the weather.
    pub forced_bft: Option<u8>,
    material: Handle<WaterMaterial>,
    since_weather_s: f32,
    /// Whether the loaded area has sea at all; an inland city computes no waves.
    pub in_area: bool,
    /// Time the last wave update took, milliseconds; 0 while the sea is not shown.
    pub update_ms: f32,
    /// Darker deep water in a storm: share at Bft 12.
    storm_tint: f32,
    /// Hull outline: the bow narrows to this share of the beam.
    bow_tip: f32,
}

/// The sea grid; it moves with the camera focus in whole steps.
#[derive(Component)]
pub struct SeaGrid {
    snap_m: f32,
}

/// A ship at anchor: a rigid body (`procgen::sea::ShipBody`) resting at
/// `base`, moved by the waves.
#[derive(Component)]
pub struct Ship {
    pub body: ShipBody,
    base: Vec3,
    /// Bow direction: rotation about +Y (the model's bow is +Z).
    heading: f32,
    /// Bow narrows over this many metres (hull outline for the water).
    taper_m: f32,
    /// Water depth at the anchor point and the share of full wave height
    /// there (the shader calms waves in shallow water the same way).
    depth_m: f32,
    wave_scale: f32,
}

/// Wave textures handed to the GPU every frame: per cascade one image with
/// the displacement (x, height, z) and one with slope and Jacobian, both
/// with a full mip chain so the waves fade cleanly into the distance.
#[derive(Resource, Clone)]
pub struct WaveUpload {
    pub images: Vec<(AssetId<Image>, Arc<Vec<u8>>)>,
    pub size: u32,
    pub levels: u32,
    pub version: u64,
}

impl ExtractResource<RenderApp> for WaveUpload {
    type Source = WaveUpload;
    fn extract_resource(source: &Self::Source) -> Self {
        source.clone()
    }
}

/// Bytes per texel: four half floats.
const TEXEL_BYTES: usize = 8;

/// Mip levels of an n x n texture down to 1 x 1.
fn mip_levels(n: usize) -> u32 {
    n.trailing_zeros() + 1
}

/// An empty wave texture (all mips, zero) that samples with repeat and
/// trilinear filtering.
fn wave_image(n: usize) -> Image {
    let levels = mip_levels(n);
    let bytes: usize = (0..levels).map(|l| (n >> l).pow(2) * TEXEL_BYTES).sum();
    let mut image = Image::new_uninit(
        Extent3d {
            width: n as u32,
            height: n as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        TextureFormat::Rgba16Float,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_descriptor.mip_level_count = levels;
    image.data = Some(vec![0; bytes]);
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 8,
        ..default()
    });
    image
}

/// Packs a field of three values per texel (and `w` as the fourth) as half
/// floats with all mip levels (box filter), level 0 first.
fn pack_mips(field: &[V3], n: usize, w: f32, out: &mut Vec<u8>, scratch: &mut Vec<[f32; 4]>) {
    out.clear();
    scratch.clear();
    scratch.extend(field.iter().map(|v| [v[0], v[1], v[2], w]));
    let mut size = n;
    loop {
        for t in scratch.iter() {
            for c in t {
                out.extend_from_slice(&half::f16::from_f32(*c).to_bits().to_le_bytes());
            }
        }
        if size == 1 {
            break;
        }
        let half_size = size / 2;
        for z in 0..half_size {
            for x in 0..half_size {
                let at = |dx: usize, dz: usize| scratch[(2 * z + dz) * size + 2 * x + dx];
                let (a, b, c, d) = (at(0, 0), at(1, 0), at(0, 1), at(1, 1));
                scratch[z * half_size + x] =
                    std::array::from_fn(|i| (a[i] + b[i] + c[i] + d[i]) * 0.25);
            }
        }
        scratch.truncate(half_size * half_size);
        size = half_size;
    }
}

/// Render world: writes the new wave fields into the existing textures
/// (every mip level), so the material keeps its bind group.
fn upload_waves(
    upload: Option<Res<WaveUpload>>,
    images: Res<RenderAssets<GpuImage>>,
    queue: Res<RenderQueue>,
    mut done: Local<u64>,
) {
    let Some(upload) = upload else {
        return;
    };
    if upload.version == *done {
        return;
    }
    for (id, data) in &upload.images {
        // a sea built a moment ago (new game) has no waves yet
        if data.is_empty() {
            return;
        }
        let Some(gpu) = images.get(*id) else {
            return;
        };
        if gpu.texture_descriptor.mip_level_count != upload.levels {
            return;
        }
        let mut offset = 0usize;
        for level in 0..upload.levels {
            let side = (upload.size >> level).max(1);
            let bytes = (side * side) as usize * TEXEL_BYTES;
            queue.write_texture(
                TexelCopyTextureInfo {
                    texture: &gpu.texture,
                    mip_level: level,
                    origin: Origin3d::ZERO,
                    aspect: TextureAspect::All,
                },
                &data[offset..offset + bytes],
                TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(side * TEXEL_BYTES as u32),
                    rows_per_image: Some(side),
                },
                Extent3d {
                    width: side,
                    height: side,
                    depth_or_array_layers: 1,
                },
            );
            offset += bytes;
        }
    }
    *done = upload.version;
}

/// Registers the wave upload in the render world (none in headless tests).
pub fn add_render_systems(app: &mut App) {
    app.add_plugins(ExtractResourcePlugin::<WaveUpload>::default());
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render.add_systems(Render, upload_waves.in_set(RenderSystems::PrepareResources));
    }
}

/// Sea plane, wave patch, quay and ships. Called once the terrain is known.
pub fn spawn(world: &mut World, kit: Kit, seed: u64, harbour: Option<Harbour>, area: (Vec2, Vec2)) {
    let style = world.resource::<WorldStyle>().clone();
    let palette = world.resource::<super::style::Palette>().clone();
    let frame = *world.resource::<WorldFrame>();
    let s = &style.sea;

    let ocean = Ocean::new(&kit, seed, harbour.map_or(0, |h| h.port));
    let (depth_map, in_area) = {
        let grid = world.resource::<HeightGrid>();
        (depth_image(grid, s.depth_scale_m), harbour.is_some() || grid.has_sea())
    };
    let (n, levels) = (ocean.cascades[0].n, mip_levels(ocean.cascades[0].n));
    let wave_images: Vec<Handle<Image>> = {
        let mut images = world.resource_mut::<Assets<Image>>();
        (0..ocean.cascades.len() * 2)
            .map(|_| images.add(wave_image(n)))
            .collect()
    };
    let depth_map = world.resource_mut::<Assets<Image>>().add(depth_map);
    let (min, max) = area;
    let lin = |id: &str| -> Vec4 { palette.get(id).to_linear().to_vec4() };
    let lengths: Vec<f32> = ocean.cascades.iter().map(|c| c.length).collect();
    let growth = grid_growth(s.grid_steps, s.inner_step_m, s.reach_m);
    let ext = WaterExtension {
        params: WaterParams {
            misc: Vec4::new(0.0, 0.0, 0.0, s.swell_light),
            cascades: Vec4::new(
                1.0 / lengths[0],
                1.0 / lengths[1],
                lengths[0] / n as f32,
                lengths[1] / n as f32,
            ),
            grid: Vec4::new(
                s.inner_step_m,
                growth - 1.0,
                s.detail_scale,
                s.detail_strength,
            ),
            detail: Vec4::new(s.foam_grain, 0.0, 1.0, s.sky_reflection),
            area: Vec4::new(min.x, min.y, max.x - min.x, max.y - min.y),
            depth: Vec4::new(
                s.depth_scale_m,
                s.full_waves_depth_m,
                s.shore_foam_m,
                s.deep_color_depth_m,
            ),
            deep: lin(&s.deep_color),
            shallow: lin(&s.shallow_color),
            foam: lin(&s.foam_color),
            sky: lin(&style.sky_reflection_color)
                .truncate()
                .extend(s.sky_brightness),
            horizon: lin(&s.horizon_color),
            storm: lin(&s.storm_color),
            scatter: lin(&s.scatter_color).truncate().extend(s.scatter_strength),
            extra: Vec4::ZERO,
            hull_pos: [Vec4::ZERO; MAX_HULLS],
            hull_size: [Vec4::ZERO; MAX_HULLS],
        },
        depth_map,
        disp_0: wave_images[0].clone(),
        grad_0: wave_images[1].clone(),
        disp_1: wave_images[2].clone(),
        grad_1: wave_images[3].clone(),
    };
    let material = world
        .resource_mut::<Assets<WaterMaterial>>()
        .add(WaterMaterial {
            base: StandardMaterial {
                perceptual_roughness: 0.06,
                reflectance: 0.5,
                ..default()
            },
            extension: ext,
        });
    let grid_mesh =
        world
            .resource_mut::<Assets<Mesh>>()
            .add(sea_grid(s.grid_steps, s.inner_step_m, s.reach_m));
    world.spawn((
        Mesh3d(grid_mesh),
        MeshMaterial3d(material.clone()),
        Transform::IDENTITY,
        bevy::light::NotShadowCaster,
        bevy::camera::visibility::NoFrustumCulling,
        SeaGrid {
            snap_m: s.inner_step_m * 8.0,
        },
        Name::new("sea"),
    ));
    world.insert_resource(WaveUpload {
        images: wave_images
            .iter()
            .map(|h| (h.id(), Arc::new(Vec::new())))
            .collect(),
        size: n as u32,
        levels,
        version: 0,
    });
    let solid = world
        .resource_mut::<Assets<StandardMaterial>>()
        .add(StandardMaterial {
            perceptual_roughness: 0.8,
            ..default()
        });

    if let Some(h) = harbour {
        // Quay along the shore, water side towards the sea.
        let cells = (s.quay_m / kit.num("infra.cell")).round().max(1.0) as u32;
        let quay = procgen::infra::quay(&kit, seed, cells, h.port);
        let shore = frame.to_scene(h.shore.0, h.shore.1, 0.0);
        let (dx, dy) = h.seaward();
        // quay water face is +X: turn +X to the seaward direction
        let seaward_scene = Vec2::new(dx as f32, -(dy as f32));
        let yaw = f32::atan2(-seaward_scene.y, seaward_scene.x);
        let m = to_bevy(&quay, &kit);
        let handle = world.resource_mut::<Assets<Mesh>>().add(m);
        world.spawn((
            Mesh3d(handle),
            MeshMaterial3d(solid.clone()),
            Transform::from_translation(Vec3::new(shore.x, 0.0, shore.z))
                .with_rotation(Quat::from_rotation_y(yaw)),
            Name::new("quay"),
        ));

        let loads = deck_loads(world);
        for (i, spec) in s.ships.iter().enumerate() {
            let hull = Hull {
                length: spec.length_m,
                beam: spec.beam_m,
                draft: spec.draft_m,
            };
            let (x, y) = h.offshore(f64::from(spec.out_m), f64::from(spec.side_m));
            let p = frame.to_scene(x, y, 0.0);
            let depth_m = (-world.resource::<HeightGrid>().height_at(x, y)).max(0.0);
            let wave_scale = smoothstep(0.0, s.full_waves_depth_m, depth_m);
            // At anchor the bow points into the sea, turned a little per ship.
            let course = (h.sea_dir_deg + spec.turn_deg).rem_euclid(360.0);
            let heading = heading_from_course(course);
            // the model's keel is at y = 0: sink it to its draft
            let sunk = Transform::from_xyz(0.0, -spec.draft_m, 0.0);
            let model = world
                .spawn((
                    sunk,
                    Visibility::default(),
                    WantsModel {
                        id: spec.model.clone(),
                    },
                ))
                .id();
            let mut children = vec![model];
            if let (Some(cargo), Some(load)) = (&spec.cargo, loads.get(&spec.model)) {
                let mesh = cargo_mesh(&kit, seed, i as u64, cargo, load);
                let handle = world
                    .resource_mut::<Assets<Mesh>>()
                    .add(to_bevy(&mesh, &kit));
                children.push(
                    world
                        .spawn((Mesh3d(handle), MeshMaterial3d(solid.clone()), sunk))
                        .id(),
                );
            }
            world
                .spawn((
                    Transform::from_translation(p).with_rotation(Quat::from_rotation_y(heading)),
                    Visibility::default(),
                    Ship {
                        body: ShipBody::new(&kit, hull),
                        base: p,
                        heading,
                        taper_m: s.bow_taper * spec.length_m,
                        depth_m,
                        wave_scale,
                    },
                    Name::new(format!("ship {i} {}", spec.model)),
                ))
                .add_children(&children);
        }
    }

    world.insert_resource(Sea {
        storm_tint: s.storm_tint,
        bow_tip: s.bow_tip,
        kit,
        harbour,
        ocean,
        wind_from_deg: 0,
        forced_bft: None,
        material,
        since_weather_s: f32::INFINITY,
        in_area,
        update_ms: 0.0,
    });
}

/// Smooth step from 0 at `lo` to 1 at `hi`, as in the shader.
fn smoothstep(lo: f32, hi: f32, x: f32) -> f32 {
    let t = ((x - lo) / (hi - lo).max(1e-6)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The deck load of every ship model in the game's content (a ship carries
/// exactly the containers shown on its deck); empty without a game.
fn deck_loads(world: &World) -> HashMap<String, ContainerLoad> {
    let Some(link) = world.get_resource::<GameLink>() else {
        return HashMap::new();
    };
    link.session
        .game()
        .content()
        .vehicles
        .values()
        .filter_map(|v| Some((v.model.clone(), v.containers?)))
        .collect()
}

/// The containers on a ship's deck, one random paint each, in model
/// coordinates (bow +Z, keel at y = 0): `load` gives how many, `cargo`
/// where they stand.
fn cargo_mesh(kit: &Kit, seed: u64, key: u64, cargo: &CargoStyle, load: &ContainerLoad) -> PgMesh {
    let size = match load.size {
        content::types::ContainerSize::Ft20 => ContainerSize::Ft20,
        content::types::ContainerSize::Ft40 => ContainerSize::Ft40,
    };
    let (bays, rows, tiers) = (
        usize::from(load.bays),
        usize::from(load.rows),
        usize::from(load.tiers),
    );
    let [cw, ch, cl] = size.size(kit);
    let mut rng = Rng::for_object(seed, "ship.cargo", &[key]);
    let colours = kit.colors("container.paint");
    let mut m = PgMesh::new();
    let centre = |n: usize, i: usize, step: f32| (i as f32 - (n as f32 - 1.0) / 2.0) * step;
    for bay in 0..bays {
        let z = cargo.centre_z_m + centre(bays, bay, cl + cargo.gap_m);
        for row in 0..rows {
            let x = centre(rows, row, cw + cargo.gap_m);
            for tier in 0..tiers {
                let paint = *rng.pick(colours);
                let n = ((bay * rows + row) * tiers + tier) as u64;
                let b = container(kit, seed, size, Some(paint), key * 256 + n);
                m.extend_placed(&b, &Place::at([x, cargo.deck_y_m + tier as f32 * ch, z]));
            }
        }
    }
    m
}

fn to_bevy(mesh: &PgMesh, kit: &Kit) -> Mesh {
    super::streets::to_bevy(mesh, kit)
}

/// Asks the weather at the port every few seconds and changes the waves
/// when wind force or direction changed.
pub fn follow_weather(
    time: Res<Time>,
    style: Res<WorldStyle>,
    link: Option<Res<GameLink>>,
    frame: Res<WorldFrame>,
    mut sea: ResMut<Sea>,
) {
    sea.since_weather_s += time.delta_secs();
    if sea.since_weather_s < style.sea.weather_every_s {
        return;
    }
    sea.since_weather_s = 0.0;
    let Some(h) = sea.harbour else {
        return;
    };
    let (bft, from) = match sea.forced_bft {
        Some(b) => (b, sea.wind_from_deg),
        None => {
            let Some(link) = link else {
                return;
            };
            let (x, y) = h.offshore(f64::from(style.sea.roadstead_m) / 2.0, 0.0);
            let w = link.query(
                "weather.at",
                &json!({"face": frame.face, "x": x.round() as i64, "y": y.round() as i64}),
            );
            match w {
                Ok(w) => (
                    w["wind_bft"].as_u64().unwrap_or(0).min(12) as u8,
                    w["wind_dir_deg"].as_u64().unwrap_or(0) as u16,
                ),
                Err(err) => {
                    warn!(system = "client", code = "E-CLIENT-0016", error = %err, "weather query failed");
                    return;
                }
            }
        }
    };
    set_wind(&mut sea, bft, from, time.elapsed_secs());
}

fn set_wind(sea: &mut Sea, bft: u8, from_deg: u16, t: f32) {
    if sea.ocean.beaufort == bft && sea.wind_from_deg == from_deg {
        return;
    }
    sea.wind_from_deg = from_deg;
    sea.ocean.set_weather(bft, from_deg, t);
}

/// Computes the waves for this frame, hands them to the water shader and
/// moves the ships on the same water.
pub fn animate(
    time: Res<Time>,
    mut sea: ResMut<Sea>,
    mut upload: ResMut<WaveUpload>,
    mut materials: ResMut<Assets<WaterMaterial>>,
    mut ships: Query<(&mut Ship, &mut Transform)>,
    grids: Query<&Visibility, With<SeaGrid>>,
    mut scratch: Local<Vec<[f32; 4]>>,
) {
    // The wave fields cost milliseconds every frame: none are computed for a
    // city without sea or while the sea grid is hidden (camera far out or
    // away from the city), once the shader has its first textures.
    let shown = sea.in_area && grids.iter().any(|v| *v != Visibility::Hidden);
    if !shown && upload.version > 0 {
        sea.update_ms = 0.0;
        return;
    }
    let t = time.elapsed_secs();
    let dt = time.delta_secs().min(0.25);
    let started = std::time::Instant::now();
    let sea = &mut *sea;
    sea.ocean.update(t);
    let upload = &mut *upload;
    for (i, c) in sea.ocean.cascades.iter().enumerate() {
        for (j, field) in [&c.disp, &c.grad].into_iter().enumerate() {
            let slot = &mut upload.images[i * 2 + j].1;
            let buf = Arc::make_mut(slot);
            pack_mips(field, c.n, 0.0, buf, &mut scratch);
        }
    }
    upload.version += 1;
    let ocean = &sea.ocean;
    let (mut hull_pos, mut hull_size) = ([Vec4::ZERO; MAX_HULLS], [Vec4::ZERO; MAX_HULLS]);
    let mut hulls = 0;
    for (mut ship, mut transform) in &mut ships {
        let ship = &mut *ship;
        let pos = [ship.base.x, ship.base.z];
        ship.body
            .step(ocean, pos, ship.heading, ship.wave_scale, dt);
        let m = ship.body.motion;
        transform.translation = ship.base + Vec3::Y * m.heave;
        // pitch bow up about the ship's beam axis, roll starboard down about its length
        transform.rotation = Quat::from_rotation_y(ship.heading)
            * Quat::from_rotation_x(-m.pitch)
            * Quat::from_rotation_z(m.roll);
        if hulls < MAX_HULLS {
            let hull = ship.body.hull;
            let p = transform.translation;
            // lowest point of the keel when the ship leans
            let lean =
                m.roll.abs().sin() * hull.beam / 2.0 + m.pitch.abs().sin() * hull.length / 2.0;
            hull_pos[hulls] = Vec4::new(p.x, p.z, ship.heading.cos(), ship.heading.sin());
            hull_size[hulls] = Vec4::new(
                hull.beam / 2.0,
                hull.length / 2.0,
                p.y - hull.draft - lean,
                ship.taper_m,
            );
            hulls += 1;
        }
    }
    sea.update_ms = started.elapsed().as_secs_f32() * 1000.0;
    if let Some(mut mat) = materials.get_mut(&sea.material) {
        let p = &mut mat.extension.params;
        let bft = f32::from(ocean.beaufort);
        p.misc = Vec4::new(
            t,
            ocean.hs.max(0.05),
            sea.kit.num("sea.foam_jacobian"),
            p.misc.w,
        );
        let wind = Vec2::new(ocean.wind_dir.sin(), ocean.wind_dir.cos());
        p.detail = Vec4::new(p.detail.x, wind.x, wind.y, p.detail.w);
        // white caps from a fresh breeze on (Bft 4), full in a gale; storm grey
        p.extra = Vec4::new(
            ((bft - 3.0) / 5.0).clamp(0.0, 1.0),
            sea.storm_tint * (bft / 12.0).powi(2),
            sea.bow_tip,
            0.0,
        );
        p.hull_pos = hull_pos;
        p.hull_size = hull_size;
    }
}

/// Keeps the sea grid under the camera focus, moved in whole steps so the
/// fine middle does not swim.
pub fn follow_camera(
    cams: Query<&super::camera::CityCamera>,
    mut grids: Query<(&SeaGrid, &mut Transform)>,
) {
    let Ok(cam) = cams.single() else {
        return;
    };
    for (grid, mut transform) in &mut grids {
        let snapped = (cam.focus / grid.snap_m).round() * grid.snap_m;
        if transform.translation.xz() != snapped {
            transform.translation = Vec3::new(snapped.x, 0.0, snapped.y);
        }
    }
}

/// Test interface `world.sea {beaufort, from_deg?}`: sets the view's sea
/// state (the game's weather stays as it is); `{beaufort: null}` follows the
/// weather again. Returns the sea state.
pub fn force(world: &mut World, beaufort: Option<u8>, from_deg: Option<u16>) -> Option<Value> {
    let t = world.resource::<Time>().elapsed_secs();
    let ships = ship_stats(world);
    let mut sea = world.get_resource_mut::<Sea>()?;
    sea.forced_bft = beaufort.map(|b| b.min(12));
    if let Some(b) = sea.forced_bft {
        let from = from_deg.unwrap_or(sea.wind_from_deg) % 360;
        set_wind(&mut sea, b, from, t);
    } else {
        sea.since_weather_s = f32::INFINITY;
    }
    Some(stats(&sea, ships))
}

/// Where each ship lies: heave (m), pitch and roll (degrees).
pub fn ship_stats(world: &mut World) -> Vec<Value> {
    world
        .query::<(&Ship, &Name)>()
        .iter(world)
        .map(|(s, name)| {
            let m = s.body.motion;
            json!({
                "name": name.as_str(),
                "heave_m": m.heave,
                "pitch_deg": m.pitch.to_degrees(),
                "roll_deg": m.roll.to_degrees(),
                "depth_m": s.depth_m,
            })
        })
        .collect()
}

pub fn stats(sea: &Sea, ships: Vec<Value>) -> Value {
    json!({
        "port": sea.harbour.map(|h| h.port),
        "beaufort": sea.ocean.beaufort,
        "wind_from_deg": sea.wind_from_deg,
        "wave_height_m": sea.ocean.hs,
        "peak_period_s": sea.ocean.peak_period,
        "highest_crest_m": sea.ocean.top,
        "wave_update_ms": sea.update_ms,
        "forced": sea.forced_bft.is_some(),
        "ships": ships,
    })
}

/// Ships whose hull keeps the water out (`hull_mask` in the shader).
pub const MAX_HULLS: usize = 4;

#[derive(Clone, Copy, Debug, ShaderType)]
pub struct WaterParams {
    pub misc: Vec4,
    pub cascades: Vec4,
    pub grid: Vec4,
    pub detail: Vec4,
    pub area: Vec4,
    pub depth: Vec4,
    pub deep: Vec4,
    pub shallow: Vec4,
    pub foam: Vec4,
    pub sky: Vec4,
    pub horizon: Vec4,
    pub storm: Vec4,
    pub scatter: Vec4,
    pub extra: Vec4,
    pub hull_pos: [Vec4; MAX_HULLS],
    pub hull_size: [Vec4; MAX_HULLS],
}

/// Wave motion, depth colours, foam and sky reflection of the sea (`water.wesl`).
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct WaterExtension {
    #[uniform(100)]
    pub params: WaterParams,
    /// Water depth below sea level, red channel, `depth_scale_m` per unit.
    #[texture(101)]
    #[sampler(102)]
    pub depth_map: Handle<Image>,
    /// Wave fields of the two cascades (see `WaveUpload`).
    #[texture(103)]
    #[sampler(104)]
    pub disp_0: Handle<Image>,
    #[texture(105)]
    pub grad_0: Handle<Image>,
    #[texture(106)]
    pub disp_1: Handle<Image>,
    #[texture(107)]
    pub grad_1: Handle<Image>,
}

pub type WaterMaterial = ExtendedMaterial<StandardMaterial, WaterExtension>;

impl MaterialExtension for WaterExtension {
    fn vertex_shader() -> ShaderRef {
        "embedded://pp_client/world/water.wesl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "embedded://pp_client/world/water.wesl".into()
    }
    fn prepass_vertex_shader() -> ShaderRef {
        "embedded://pp_client/world/water_prepass.wesl".into()
    }
    fn enable_shadows() -> bool {
        false
    }
}

/// Grid centred on the origin, `steps` cells from the middle to each side:
/// `inner` metres wide in the middle, growing evenly so the last line lies
/// `reach` metres out.
pub fn sea_grid(steps: usize, inner: f32, reach: f32) -> Mesh {
    let lines = grid_lines(steps, inner, reach);
    let n = lines.len();
    let mut positions = Vec::with_capacity(n * n);
    for &z in &lines {
        for &x in &lines {
            positions.push([x, 0.0, z]);
        }
    }
    let mut indices = Vec::with_capacity((n - 1) * (n - 1) * 6);
    for j in 0..n - 1 {
        for i in 0..n - 1 {
            let a = (j * n + i) as u32;
            let (b, c, d) = (a + 1, a + n as u32, a + n as u32 + 1);
            // counter-clockwise seen from above (+Y)
            indices.extend([a, c, d, a, d, b]);
        }
    }
    // UVs only make the shader stage pass a free vec2 (the resting point)
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; n * n])
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0f32, 0.0]; n * n])
    .with_inserted_indices(Indices::U32(indices))
}

/// Growth factor r of the cell widths: inner * (r^steps - 1) / (r - 1) = reach.
/// A cell at distance d from the middle is then about inner + (r - 1) d wide.
fn grid_growth(steps: usize, inner: f32, reach: f32) -> f32 {
    let steps = steps.max(1);
    let total = |r: f32| {
        if (r - 1.0).abs() < 1e-6 {
            inner * steps as f32
        } else {
            inner * (r.powi(steps as i32) - 1.0) / (r - 1.0)
        }
    };
    let (mut lo, mut hi) = (1.0f32, 2.0f32);
    for _ in 0..60 {
        let mid = (lo + hi) / 2.0;
        if total(mid) < reach {
            lo = mid
        } else {
            hi = mid
        }
    }
    (lo + hi) / 2.0
}

/// Line positions from -reach to +reach: cell widths grow by a constant
/// factor from `inner` in the middle.
fn grid_lines(steps: usize, inner: f32, reach: f32) -> Vec<f32> {
    let steps = steps.max(1);
    let r = grid_growth(steps, inner, reach);
    let mut half = vec![0.0f32];
    let mut w = inner;
    for _ in 0..steps {
        let next = half[half.len() - 1] + w;
        half.push(next);
        w *= r;
    }
    let mut lines: Vec<f32> = half.iter().rev().map(|v| -v).collect();
    lines.extend(half.iter().skip(1));
    lines
}

/// Water depth below sea level per terrain sample as an image in scene
/// orientation (+x right, +z down the rows), 0 on land.
fn depth_image(grid: &HeightGrid, scale_m: f32) -> Image {
    let (nx, ny) = (grid.cells_x() + 1, grid.cells_y() + 1);
    let mut data = vec![0u8; nx * ny];
    for row in 0..ny {
        // scene +z is face -y: the first row is the northern edge
        let j = ny - 1 - row;
        for i in 0..nx {
            let depth = (-grid.h(i, j)).max(0.0);
            data[row * nx + i] = ((depth / scale_m).clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    }
    let mut image = Image::new(
        Extent3d {
            width: nx as u32,
            height: ny as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::R8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::linear();
    image
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn harbour_is_found_and_offshore_points_lie_seaward() {
        let ports = json!({"ports": [
            {"id": 3, "city": 1, "pos": {"face": 0, "x_m": 100, "y_m": 0}, "sea_dir_deg": 90.0, "coast_m": 10},
            {"id": 4, "city": 2, "pos": {"face": 0, "x_m": 0, "y_m": -50}, "sea_dir_deg": 180.0, "coast_m": 10},
        ]});
        assert_eq!(Harbour::of_city(&ports, 1, 1), None);
        let h = Harbour::of_city(&ports, 2, 0).unwrap();
        assert_eq!(h.port, 4);
        // sea to the south: out goes to -y, right (seen from land) is west
        let (x, y) = h.offshore(100.0, 10.0);
        assert!(
            (x + 10.0).abs() < 1e-6 && (y + 150.0).abs() < 1e-6,
            "{x} {y}"
        );
    }

    #[test]
    fn sea_grid_is_fine_in_the_middle_and_reaches_out() {
        let lines = grid_lines(100, 1.0, 6000.0);
        assert_eq!(lines.len(), 201);
        assert!((lines[100]).abs() < 1e-6);
        assert!((lines[101] - 1.0).abs() < 1e-4);
        assert!((lines[200] - 6000.0).abs() < 1.0, "{}", lines[200]);
        assert!((lines[0] + 6000.0).abs() < 1.0);
        assert!(lines.windows(2).all(|w| w[1] > w[0]));
    }

    #[test]
    fn ships_match_their_models_and_the_container_ship_carries_sixteen() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let kit = Kit::load(&root).unwrap();
        let style = WorldStyle::builtin().unwrap();
        let content = content::ContentSet::load(&root, &content::LoadOptions::default())
            .unwrap()
            .content;
        let load = |model: &str| {
            content
                .vehicles
                .values()
                .find(|v| v.model == model)
                .and_then(|v| v.containers)
        };
        assert_eq!(
            load("veh_ship_container_a").unwrap().capacity(),
            16,
            "Keith 07.12.2026: about 16 containers"
        );
        for spec in &style.sea.ships {
            // hull sizes from the model check: (width, height, length)
            let meta = std::fs::read_to_string(
                root.join(format!("assets/models/veh/{}_v01.meta.ron", spec.model)),
            )
            .unwrap();
            let size = &meta[meta.find("size_m: (").unwrap() + 9..];
            let size: Vec<f32> = size[..size.find(')').unwrap()]
                .split(',')
                .map(|v| v.trim().parse().unwrap())
                .collect();
            assert!(
                (size[0] - spec.beam_m).abs() < 0.2 && (size[2] - spec.length_m).abs() < 0.2,
                "{}",
                spec.model
            );
            assert_eq!(
                spec.cargo.is_some(),
                load(&spec.model).is_some(),
                "{}: deck place and load go together",
                spec.model
            );
            if let (Some(cargo), Some(load)) = (&spec.cargo, load(&spec.model)) {
                let mesh = cargo_mesh(&kit, 1, 0, cargo, &load);
                // a ship shows exactly the containers it carries
                let one = container(&kit, 1, ContainerSize::Ft20, None, 0)
                    .positions
                    .len();
                assert_eq!(
                    mesh.positions.len(),
                    one * load.capacity() as usize,
                    "{}",
                    spec.model
                );
                let b = mesh.bounds().unwrap();
                assert!(
                    b.min[0] > -spec.beam_m / 2.0 && b.max[0] < spec.beam_m / 2.0,
                    "{} cargo too wide",
                    spec.model
                );
                assert!(
                    b.min[2] > -spec.length_m / 2.0 && b.max[2] < spec.length_m / 2.0,
                    "{} cargo too long",
                    spec.model
                );
            }
        }
    }

    #[test]
    fn shared_wave_code_is_identical_in_both_shaders() {
        let block = |src: &str| {
            let a = src
                .find("// --- shared with water_prepass.wesl")
                .expect("start marker");
            let b = src.find("// --- end shared ---").expect("end marker");
            src[a..b].to_string()
        };
        assert_eq!(
            block(include_str!("water.wesl")),
            block(include_str!("water_prepass.wesl"))
        );
    }

    #[test]
    fn wave_textures_carry_every_mip_level() {
        let n = 8;
        let field: Vec<V3> = (0..n * n).map(|i| [i as f32, 1.0, -2.0]).collect();
        let (mut out, mut scratch) = (Vec::new(), Vec::new());
        pack_mips(&field, n, 0.5, &mut out, &mut scratch);
        assert_eq!(mip_levels(n), 4);
        assert_eq!(out.len(), (64 + 16 + 4 + 1) * TEXEL_BYTES);
        let texel = |i: usize, c: usize| {
            half::f16::from_bits(u16::from_le_bytes([
                out[i * 8 + c * 2],
                out[i * 8 + c * 2 + 1],
            ]))
            .to_f32()
        };
        assert_eq!((texel(0, 1), texel(0, 2), texel(0, 3)), (1.0, -2.0, 0.5));
        // the last level is the mean of all texels
        assert!((texel(84, 0) - 31.5).abs() < 0.1, "{}", texel(84, 0));
    }
}
