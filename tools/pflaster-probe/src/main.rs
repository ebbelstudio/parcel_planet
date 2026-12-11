//! Cobblestone variants side by side in the game's renderer (Bevy), for the
//! report docs/berichte/strassenbild-plastizitaet.md. Five strips of road,
//! left to right: plain colour, pattern texture, texture + normal map,
//! texture + normal map + parallax, real geometry near with the texture
//! beyond 20 m. Writes screenshots from four camera distances, each twice
//! with half a pixel of camera shift (flicker measure), and exits.
//!
//! Environment: OUT (folder), LOOK (client | ref), TM (tony | none | agx),
//! MIPS (1 | 0), FLIP (1 flips the normal map's y), ANISO (1..16).

use bevy::asset::RenderAssetUsages;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::light::CascadeShadowConfigBuilder;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::pbr::ScreenSpaceAmbientOcclusion;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use bevy::window::WindowResolution;

/// Edge of one texture tile in metres and in texels.
const TILE: f32 = 2.56;
const PX: usize = 512;
const ROWS: usize = 11;
const ROW_H: f32 = TILE / ROWS as f32;
/// Half joint between rows and between the stones of a row (the reference
/// shows the joints along the rows dark and wide, the cross joints faint),
/// bevel width, corner radius, stone height (metres).
const JOINT_ROW: f32 = 0.012;
const JOINT_CROSS: f32 = 0.004;
const BEVEL: f32 = 0.024;
const CORNER: f32 = 0.03;
const DEPTH: f32 = 0.012;
/// Height range the depth map covers (metres).
const RANGE: f32 = 0.02;

const STRIP_W: f32 = 5.0;
const STRIP_L: f32 = 60.0;
const KERB_W: f32 = 0.4;
const GEOMETRY_L: f32 = 20.0;

/// Stone tones and joint, sRGB, measured on the reference picture.
const TONES: [[u8; 3]; 5] = [[0xC2, 0xB2, 0xB4], [0xCC, 0xBB, 0xBB], [0xBA, 0xAB, 0xAE], [0xC8, 0xB6, 0xB5], [0xBF, 0xAF, 0xB0]];
const JOINT_COLOUR: [u8; 3] = [0x4A, 0x44, 0x68];

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
}

#[derive(Clone, Copy)]
struct Stone {
    x0: f32,
    len: f32,
    tone: usize,
    shade: f32,
    tilt: (f32, f32),
}

/// Rows of stones of one tile: stones of varying length, each row starting
/// at its own offset, wrapping at the tile edge.
fn layout() -> Vec<Vec<Stone>> {
    let mut rng = Rng(0x5EED_C0BB_1E57_0001);
    (0..ROWS)
        .map(|_| {
            let mut lens = Vec::new();
            let mut sum = 0.0;
            while sum < TILE - 0.2 {
                let l = 0.30 + rng.next() * 0.10;
                lens.push(l);
                sum += l;
            }
            let k = TILE / sum;
            let mut x = rng.next() * 0.32;
            lens.iter()
                .map(|l| {
                    let s = Stone {
                        x0: x,
                        len: l * k,
                        tone: (rng.next() * TONES.len() as f32) as usize % TONES.len(),
                        shade: 0.97 + rng.next() * 0.06,
                        tilt: ((rng.next() - 0.5) * 0.05, (rng.next() - 0.5) * 0.05),
                    };
                    x += l * k;
                    s
                })
                .collect()
        })
        .collect()
}

/// Height (metres above the joint), stone and how far the point is onto the
/// stone's face (0 in the joint, 1 on the flat top) at tile position x, y.
fn sample(rows: &[Vec<Stone>], x: f32, y: f32) -> (f32, Stone, f32) {
    let y = y.rem_euclid(TILE);
    let row = ((y / ROW_H) as usize).min(ROWS - 1);
    let yy = y - row as f32 * ROW_H;
    for s in &rows[row] {
        let xx = (x - s.x0).rem_euclid(TILE);
        if xx < s.len {
            let (dx, dy) = (xx.min(s.len - xx) - JOINT_CROSS, yy.min(ROW_H - yy) - JOINT_ROW);
            let d = if dx < CORNER && dy < CORNER && dx > 0.0 && dy > 0.0 { CORNER - (CORNER - dx).hypot(CORNER - dy) } else { dx.min(dy) };
            let t = (d / BEVEL).clamp(0.0, 1.0);
            let face = t * (2.0 - t);
            let (cx, cy) = (xx - s.len / 2.0, yy - ROW_H / 2.0);
            let h = face * (DEPTH + s.tilt.0 * cx + s.tilt.1 * cy);
            return (h.max(0.0), *s, if d <= 0.0 { 0.0 } else { face.max(0.001) });
        }
    }
    (0.0, rows[row][0], 0.0)
}

fn srgb_to_linear(c: u8) -> f32 {
    let c = c as f32 / 255.0;
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

fn linear_to_srgb(c: f32) -> u8 {
    let c = if c <= 0.0031308 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
    (c.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

fn stone_colour(s: &Stone) -> [f32; 3] {
    let c = TONES[s.tone];
    [srgb_to_linear(c[0]) * s.shade, srgb_to_linear(c[1]) * s.shade, srgb_to_linear(c[2]) * s.shade]
}

fn joint_colour() -> [f32; 3] {
    [srgb_to_linear(JOINT_COLOUR[0]), srgb_to_linear(JOINT_COLOUR[1]), srgb_to_linear(JOINT_COLOUR[2])]
}

/// Colour (linear), normal and depth of every texel of the tile.
fn textures(rows: &[Vec<Stone>]) -> (Vec<[f32; 4]>, Vec<[f32; 4]>, Vec<[f32; 4]>) {
    let step = TILE / PX as f32;
    let joint = joint_colour();
    let (mut colour, mut normal, mut depth) = (Vec::new(), Vec::new(), Vec::new());
    for j in 0..PX {
        for i in 0..PX {
            let (x, y) = ((i as f32 + 0.5) * step, (j as f32 + 0.5) * step);
            let (h, s, face) = sample(rows, x, y);
            let c = stone_colour(&s);
            // joints in the joint colour, the bevel a little darker (baked cavity)
            let a = if face <= 0.0 { 0.0 } else { 0.72 + 0.28 * face };
            colour.push([joint[0] + (c[0] - joint[0]) * a, joint[1] + (c[1] - joint[1]) * a, joint[2] + (c[2] - joint[2]) * a, 1.0]);
            let e = step * 0.5;
            let dx = (sample(rows, x + e, y).0 - sample(rows, x - e, y).0) / (2.0 * e);
            let dy = (sample(rows, x, y + e).0 - sample(rows, x, y - e).0) / (2.0 * e);
            let n = Vec3::new(-dx, -dy, 1.0).normalize();
            normal.push([n.x * 0.5 + 0.5, n.y * 0.5 + 0.5, n.z * 0.5 + 0.5, 1.0]);
            let d = 1.0 - (h / RANGE).clamp(0.0, 1.0);
            depth.push([d, d, d, 1.0]);
        }
    }
    (colour, normal, depth)
}

/// Image with its mip chain (box filter); colour is stored as sRGB.
fn image(texels: &[[f32; 4]], srgb: bool, is_normal: bool, mips: bool, aniso: u16) -> Image {
    let mut data = Vec::new();
    let mut level: Vec<[f32; 4]> = texels.to_vec();
    let mut size = PX;
    let mut levels = 0;
    loop {
        for t in &level {
            if srgb {
                data.extend([linear_to_srgb(t[0]), linear_to_srgb(t[1]), linear_to_srgb(t[2]), 255]);
            } else {
                data.extend(t.map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8));
            }
        }
        levels += 1;
        if size == 1 || !mips {
            break;
        }
        let half = size / 2;
        let mut next = Vec::with_capacity(half * half);
        for j in 0..half {
            for i in 0..half {
                let mut sum = [0.0f32; 4];
                for (dj, di) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                    let t = level[(j * 2 + dj) * size + i * 2 + di];
                    for k in 0..4 {
                        sum[k] += t[k] / 4.0;
                    }
                }
                if is_normal {
                    let n = (Vec3::new(sum[0], sum[1], sum[2]) * 2.0 - 1.0).normalize() * 0.5 + 0.5;
                    sum = [n.x, n.y, n.z, 1.0];
                }
                next.push(sum);
            }
        }
        level = next;
        size = half;
    }
    let format = if srgb { TextureFormat::Rgba8UnormSrgb } else { TextureFormat::Rgba8Unorm };
    let mut img = Image::new_uninit(
        Extent3d { width: PX as u32, height: PX as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        format,
        RenderAssetUsages::RENDER_WORLD,
    );
    img.texture_descriptor.mip_level_count = levels;
    img.data = Some(data);
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: aniso,
        ..default()
    });
    img
}

/// Flat strip of road from z0 to z1 (z runs away from the camera as -z),
/// stone rows along the road: u along z, v across.
fn strip(x0: f32, z0: f32, z1: f32) -> Mesh {
    let x1 = x0 + STRIP_W;
    let p = [[x0, 0.0, -z0], [x1, 0.0, -z0], [x1, 0.0, -z1], [x0, 0.0, -z1]];
    let uv: Vec<[f32; 2]> = p.iter().map(|q| [-q[2] / TILE, (q[0] - x0) / TILE]).collect();
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, p.to_vec());
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; 4]);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    mesh.insert_indices(Indices::U32(vec![0, 1, 2, 0, 2, 3]));
    mesh.generate_tangents().expect("tangents");
    mesh
}

/// The same stones as real geometry: a bevelled block per stone with its
/// tone as vertex colour, over a plane in the joint colour.
fn stones(rows: &[Vec<Stone>], x0: f32, length: f32) -> (Mesh, usize) {
    let (mut pos, mut nor, mut col, mut idx) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut quad = |a: Vec3, b: Vec3, c: Vec3, d: Vec3, colour: [f32; 4]| {
        let n = (b - a).cross(c - a).normalize();
        let base = pos.len() as u32;
        for p in [a, b, c, d] {
            pos.push(p.to_array());
            nor.push(n.to_array());
            col.push(colour);
        }
        idx.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    };
    let j = joint_colour();
    let y0 = -DEPTH;
    quad(
        Vec3::new(x0, y0, 0.0),
        Vec3::new(x0 + STRIP_W, y0, 0.0),
        Vec3::new(x0 + STRIP_W, y0, -length),
        Vec3::new(x0, y0, -length),
        [j[0], j[1], j[2], 1.0],
    );
    let mut count = 0;
    for tz in 0..(length / TILE).ceil() as usize {
        for tx in 0..(STRIP_W / TILE).ceil() as usize {
            for (r, row) in rows.iter().enumerate() {
                for s in row {
                    // tile x (stone length) runs along the road, tile y across
                    let across = tx as f32 * TILE + r as f32 * ROW_H;
                    let along = tz as f32 * TILE + s.x0;
                    if across + ROW_H > STRIP_W + 1e-3 || along + s.len > length + 1e-3 {
                        continue;
                    }
                    count += 1;
                    let c = stone_colour(s);
                    let (lit, side) = ([c[0], c[1], c[2], 1.0], [c[0], c[1], c[2], 1.0]);
                    // corner at (along a, across v) with inset i and height h
                    let at = |a: f32, v: f32, h: f32| Vec3::new(x0 + across + v, y0 + h, -(along + a));
                    let top = |a: f32, v: f32| {
                        let h = DEPTH + s.tilt.0 * (a - s.len / 2.0) + s.tilt.1 * (v - ROW_H / 2.0);
                        at(a, v, h)
                    };
                    let (a0, v0) = (JOINT_CROSS, JOINT_ROW);
                    let (a1, v1) = (a0 + BEVEL, v0 + BEVEL);
                    let b = [at(a0, v0, 0.0), at(s.len - a0, v0, 0.0), at(s.len - a0, ROW_H - v0, 0.0), at(a0, ROW_H - v0, 0.0)];
                    let t = [top(a1, v1), top(s.len - a1, v1), top(s.len - a1, ROW_H - v1), top(a1, ROW_H - v1)];
                    quad(t[0], t[3], t[2], t[1], lit);
                    for k in 0..4 {
                        let n = (k + 1) % 4;
                        quad(b[k], t[k], t[n], b[n], side);
                    }
                }
            }
        }
    }
    let tris = idx.len() / 3;
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nor);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, col);
    mesh.insert_indices(Indices::U32(idx));
    info!("geometry strip: {count} stones, {tris} triangles on {} m2", STRIP_W * length);
    (mesh, tris)
}

fn env(name: &str, default: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| default.to_string())
}

fn hex(c: u32) -> Color {
    Color::srgb_u8((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

#[derive(Resource)]
struct Shots {
    frame: u32,
    prefix: String,
}

#[derive(Component)]
struct Sun;

#[derive(Resource)]
struct Target(Handle<Image>);

/// Camera distances (m) of the three views.
const VIEWS: [f32; 4] = [16.0, 43.0, 130.0, 400.0];
const FOV_DEG: f32 = 35.0;
const HEIGHT_PX: f32 = 1000.0;

fn main() {
    let look = env("LOOK", "ref");
    let tm = env("TM", "tony");
    let mips = env("MIPS", "1");
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "pflaster-probe".into(),
                resolution: WindowResolution::new(1600, HEIGHT_PX as u32).with_scale_factor_override(1.0),
                ..default()
            }),
            ..default()
        }))
        .insert_resource(Shots { frame: 0, prefix: format!("{}/{look}-{tm}{}", env("OUT", "."), if mips == "1" { "" } else { "-nomips" }) })
        .add_systems(Startup, setup)
        .add_systems(Update, shoot)
        .run();
}

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>) {
    let look = env("LOOK", "ref");
    let mips = env("MIPS", "1") == "1";
    let aniso: u16 = env("ANISO", "16").parse().unwrap_or(16);
    let rows = layout();
    let (c, n, d) = textures(&rows);
    let colour = images.add(image(&c, true, false, mips, aniso));
    let normal = images.add(image(&n, false, true, mips, aniso));
    let depth = images.add(image(&d, false, false, mips, aniso));

    let mean = {
        let mut m = [0.0f32; 3];
        for t in &c {
            for k in 0..3 {
                m[k] += t[k] / c.len() as f32;
            }
        }
        Color::linear_rgb(m[0], m[1], m[2])
    };
    let rough = |m: StandardMaterial| StandardMaterial { perceptual_roughness: 0.95, reflectance: 0.2, ..m };
    let plain = materials.add(rough(StandardMaterial { base_color: mean, ..default() }));
    let textured = materials.add(rough(StandardMaterial { base_color_texture: Some(colour.clone()), ..default() }));
    let with_normal = materials.add(rough(StandardMaterial {
        base_color_texture: Some(colour.clone()),
        normal_map_texture: Some(normal.clone()),
        flip_normal_map_y: env("FLIP", "0") == "1",
        ..default()
    }));
    let with_parallax = materials.add(rough(StandardMaterial {
        base_color_texture: Some(colour.clone()),
        normal_map_texture: Some(normal.clone()),
        flip_normal_map_y: env("FLIP", "0") == "1",
        depth_map: Some(depth),
        parallax_depth_scale: RANGE / TILE,
        parallax_mapping_method: ParallaxMappingMethod::Relief { max_steps: 4 },
        max_parallax_layer_count: 16.0,
        ..default()
    }));
    let vertex = materials.add(rough(StandardMaterial::default()));

    let pitch = STRIP_W + KERB_W;
    for (i, mat) in [plain, textured, with_normal.clone(), with_parallax].into_iter().enumerate() {
        commands.spawn((Mesh3d(meshes.add(strip(i as f32 * pitch, 0.0, STRIP_L))), MeshMaterial3d(mat)));
    }
    let x4 = 4.0 * pitch;
    let (geometry, _) = stones(&rows, x4, GEOMETRY_L);
    commands.spawn((Mesh3d(meshes.add(geometry)), MeshMaterial3d(vertex)));
    commands.spawn((Mesh3d(meshes.add(strip(x4, GEOMETRY_L, STRIP_L))), MeshMaterial3d(with_normal)));

    // kerbs between the strips, bollards and a van-sized block on each strip
    let kerb = materials.add(rough(StandardMaterial { base_color: hex(0xD9CFC4), ..default() }));
    let dark = materials.add(rough(StandardMaterial { base_color: hex(0x4A4650), ..default() }));
    let van = materials.add(rough(StandardMaterial { base_color: hex(0xE8705A), ..default() }));
    let kerb_mesh = meshes.add(Cuboid::new(KERB_W, 0.3, STRIP_L));
    let bollard = meshes.add(Cylinder::new(0.07, 0.9));
    let block = meshes.add(Cuboid::new(1.9, 1.7, 4.4));
    for i in 0..=5 {
        let x = i as f32 * pitch - KERB_W / 2.0;
        commands.spawn((Mesh3d(kerb_mesh.clone()), MeshMaterial3d(kerb.clone()), Transform::from_xyz(x, 0.0, -STRIP_L / 2.0)));
    }
    for i in 0..5 {
        let x = i as f32 * pitch;
        for z in [3.0, 5.0] {
            commands.spawn((Mesh3d(bollard.clone()), MeshMaterial3d(dark.clone()), Transform::from_xyz(x + 0.6, 0.45, -z)));
        }
        commands.spawn((Mesh3d(block.clone()), MeshMaterial3d(van.clone()), Transform::from_xyz(x + 3.2, 0.85, -12.0)));
    }
    // ground around the strips
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(600.0, 600.0))),
        MeshMaterial3d(materials.add(rough(StandardMaterial { base_color: hex(0xE6D5CF), ..default() }))),
        Transform::from_xyz(0.0, -0.05, 0.0),
    ));

    // light: the client's values, or the reference picture's (warm sun,
    // violet sky light, lit surfaces below white before tone mapping)
    let (sun_colour, illuminance, elevation, sky, brightness) = match look.as_str() {
        "client" => (hex(0xF3E6CF), 12500.0, 48.0f32, hex(0xF3E6CF), 3000.0),
        _ => (hex(0xFFE8CC), 3800.0, 50.0f32, hex(0xB3B3FF), 470.0),
    };
    commands.insert_resource(GlobalAmbientLight { color: sky, brightness, ..default() });
    commands.insert_resource(ClearColor(hex(0x9FD3E6)));
    commands.spawn((
        DirectionalLight { color: sun_colour, illuminance, shadow_maps_enabled: true, ..default() },
        Transform::from_rotation(Quat::from_euler(EulerRot::YXZ, 115f32.to_radians(), -elevation.to_radians(), 0.0)),
        Sun,
    ));
    let tonemapping = match env("TM", "tony").as_str() {
        "none" => Tonemapping::None,
        "agx" => Tonemapping::AgX,
        "aces" => Tonemapping::AcesFitted,
        "reinhard" => Tonemapping::ReinhardLuminance,
        _ => Tonemapping::TonyMcMapface,
    };
    let mut target = Image::new_target_texture(1600, HEIGHT_PX as u32, TextureFormat::Rgba8UnormSrgb, None);
    target.texture_descriptor.usage |= bevy::render::render_resource::TextureUsages::COPY_SRC;
    let target = images.add(target);
    commands.spawn((
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection { fov: FOV_DEG.to_radians(), near: 0.5, far: 3000.0, ..default() }),
        Msaa::Off,
        ScreenSpaceAmbientOcclusion::default(),
        bevy::anti_alias::smaa::Smaa::default(),
        tonemapping,
        Transform::default(),
        bevy::camera::RenderTarget::from(target.clone()),
    ));
    commands.insert_resource(Target(target));
}

/// Every 40 frames the next view: four distances, each also shifted by
/// half a pixel sideways.
fn shoot(
    mut commands: Commands,
    mut shots: ResMut<Shots>,
    mut camera: Single<&mut Transform, With<Camera3d>>,
    mut sun: Single<&mut bevy::light::CascadeShadowConfig, With<Sun>>,
    mut exit: MessageWriter<AppExit>,
    target: Res<Target>,
) {
    const HOLD: u32 = 40;
    const WARM_UP: u32 = 240;
    shots.frame += 1;
    if shots.frame <= WARM_UP {
        return;
    }
    let step = ((shots.frame - WARM_UP - 1) / HOLD) as usize;
    let phase = (shots.frame - WARM_UP - 1) % HOLD;
    if step >= VIEWS.len() * 2 {
        if phase == HOLD - 1 {
            exit.write(AppExit::Success);
        }
        return;
    }
    let distance = VIEWS[step / 2];
    if phase == 0 {
        let target = if distance < 30.0 { Vec3::new(17.5, 0.0, -5.5) } else { Vec3::new(13.5, 0.0, -9.0) };
        let (yaw, pitch) = (44f32.to_radians(), 32f32.to_radians());
        let back = Vec3::new(yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos());
        let mut t = Transform::from_translation(target + back * distance).looking_at(target, Vec3::Y);
        if step % 2 == 1 {
            let pixel = 2.0 * distance * (FOV_DEG.to_radians() / 2.0).tan() / HEIGHT_PX;
            let right = t.right();
            t.translation += right * (pixel * 0.5);
        }
        **camera = t;
        **sun = CascadeShadowConfigBuilder {
            maximum_distance: (distance * 4.0).max(120.0),
            first_cascade_far_bound: distance * 1.3,
            ..default()
        }
        .build();
    }
    if phase == HOLD - 10 {
        let path = format!("{}-v{}{}.png", shots.prefix, step / 2 + 1, if step % 2 == 0 { "a" } else { "b" });
        commands.spawn(Screenshot::image(target.0.clone())).observe(save_to_disk(path));
    }
}
