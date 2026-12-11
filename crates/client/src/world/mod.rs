//! 3D world view: one city of a locally running game, drawn from the
//! simulation's queries and events.
//!
//! - Terrain from `terrain.patch`, ground textures blended by a shader, rivers
//!   as an animated water surface (`terrain`).
//! - Buildings from `city.buildings` with their model variant
//!   (`content/buildings`: variant = building id modulo number of models).
//! - Streets along the plot grid (`roads`), scatter objects from `terrain.scatter`.
//! - Travelling citizens from `citizen.departed` / `citizen.arrived` (`agents`).
//! - Oblique camera with pan, zoom, turn (`camera`), warm sun, cool sky light,
//!   soft shadows, ambient occlusion and distance fog (`world-style.ron`).
//!
//! The view never changes the game state: it advances time and reads.

pub mod agents;
pub mod anim;
pub mod blocks;
pub mod build_grid;
pub mod chain;
pub mod clouds;
pub mod globe_view;
pub mod planet_tiles;
pub mod daylight;
pub mod estate;
pub mod doors;
pub mod furniture;
pub mod camera;
pub mod code_models;
pub mod cover;
pub mod frame;
pub mod house_doors;
pub mod house_lod;
pub mod lots;
pub mod map_marks;
pub mod minimap;
pub mod models;
pub mod parked;
pub mod roads;
pub mod select;
pub mod sea;
pub mod plots;
pub mod poly;
pub mod streets;
pub mod style;
pub mod terrain;
pub mod signals;
pub mod sky;
pub mod trip;
pub mod walk;

use bevy::asset::embedded_asset;
use bevy::math::Affine2;
use bevy::pbr::{DistanceFog, FogFalloff, MaterialPlugin, ScreenSpaceAmbientOcclusion};
use bevy::platform::collections::{HashMap, HashSet};
use bevy::prelude::*;
use frame::WorldFrame;
use models::{ModelLibrary, WantsModel};
use protocol::{EventEnvelope, GameSettings, SetupId};
use roads::{RoadCells, StreetNet};
use serde_json::{Value, json};
use server::{Session, SessionConfig};
use std::path::PathBuf;
use std::sync::Arc;
use style::{Palette, WorldStyle};
use terrain::{HeightGrid, TerrainExtension, TerrainMaterial};

#[derive(Clone, Debug)]
pub struct WorldOptions {
    pub setup: String,
    pub seed: u64,
    /// City to show; default: the home city of the first firm.
    pub city: Option<u64>,
    /// Citizens instead of the setup's number.
    pub citizens: Option<u32>,
    /// Firms in the game: the player (firm 0) and competitors (ranking).
    pub firms: u32,
}

pub struct WorldPlugin {
    pub root: PathBuf,
    pub options: WorldOptions,
}

/// The running game and the view's clock.
#[derive(Resource)]
pub struct GameLink {
    pub session: Session,
    pub ticks_per_second: f32,
    /// Game seconds per tick (balance), for the time of day.
    pub seconds_per_tick: u32,
    /// Fraction of the next tick already passed, for smooth movement.
    pub fraction: f32,
    pub paused: bool,
    pub city: u64,
    /// The shown city's distance to world time (`city.list` utc_offset_minutes).
    pub utc_offset_minutes: i32,
}

impl GameLink {
    pub fn query(&self, name: &str, args: &Value) -> Result<Value, String> {
        self.session.query(name, args).map_err(|e| e.to_string())
    }

    /// Current time in ticks, with the fraction of the running tick.
    pub fn now(&self) -> f64 {
        self.session.tick().0 as f64 + f64::from(self.fraction)
    }

    /// Local hour of the shown city, with fractions.
    pub fn hour(&self) -> f32 {
        let seconds = self.now() * f64::from(self.seconds_per_tick) + f64::from(self.utc_offset_minutes) * 60.0;
        (seconds.rem_euclid(86_400.0) / 3600.0) as f32
    }
}

/// Events of the ticks run this frame.
#[derive(Resource, Default)]
pub struct SimEvents(pub Vec<EventEnvelope>);

/// What the view knows about the shown city.
#[derive(Resource)]
pub struct CityView {
    pub name: String,
    pub net: StreetNet,
    pub roads: RoadCells,
    /// Street meshes per terrain chunk, handed to the chunk when it is built.
    pub streets: HashMap<(usize, usize), streets::Parts>,
    /// Lamp heads that glow at night, and the points below them for the
    /// pools of light, per terrain chunk.
    pub lamp_glow: HashMap<(usize, usize), Mesh>,
    pub lamp_lights: HashMap<(usize, usize), Vec<Vec3>>,
    /// Street furniture: props for the scatter, advertising spaces.
    pub street_props: Vec<(String, Transform)>,
    pub adverts: Vec<(furniture::Item, Vec3)>,
    /// Lamps left out because they would stand on a carriageway (scene x, z).
    pub lamps_dropped: Vec<[f32; 2]>,
    /// Ends of blind streets (scene x, z).
    pub dead_ends: Vec<[f32; 2]>,
    /// Places where two streets run into each other away from a junction.
    pub street_overlaps: Vec<[f32; 2]>,
    /// Junctions with arms meeting at a sharp angle: x, z, degrees.
    pub sharp_junctions: Vec<[f32; 3]>,
    pub junction_stubs: Vec<[f32; 3]>,
    /// Traffic lights as drawn, until their lamps are lit (`signals`).
    pub signal_heads: Vec<streets::SignalHead>,
    /// Street bays of the game that no street paints (`parking_check`).
    pub unpainted_stands: usize,
    /// Self-check of the game's parking stands as drawn (`parking_check`).
    pub parking: Value,
    /// Houses built by the procedural building kit.
    pub code_houses: usize,
    /// Triangles of the halls and outbuildings, which are always drawn in full.
    pub code_house_triangles: usize,
    /// Code houses whose footprint from the game was not whole grid cells.
    pub code_houses_off_cells: usize,
    /// Sheds and rear houses at the back of the yards.
    pub outbuildings: usize,
    /// Shops, kiosks and workshops drawn in the ground floor of a house.
    pub ground_trades: usize,
    /// Halls built by the kit, and the car parks on their plots.
    pub halls: usize,
    /// What the trade and industrial estates put on their plots.
    pub estate: estate::Dressed,
    /// Where the halls stand (scene x, z), for the camera.
    pub hall_places: Vec<[f32; 2]>,
    pub forecourts: usize,
    /// Parking spaces of businesses: wanted by the game (`stalls`) and drawn.
    pub stalls: (usize, usize),
    /// Drives from the street to car parks behind halls.
    pub drives: usize,
    /// Self-check: objects that would have stood in a street's space
    /// (carriageway, parking, sidewalk), by source; trees, sheds and props
    /// are left out there, buildings only counted.
    pub in_street: std::collections::BTreeMap<&'static str, usize>,
    /// Where asphalt is drawn, to check the lanes of the game against it.
    pub asphalt: streets::Asphalt,
    /// Street props and advertising spaces placed along the streets.
    pub furniture_placed: (usize, usize),
    /// Plots with a drive and with a gateway (`city.plots` access).
    pub plot_access: (usize, usize),
    /// Firewalls built at open row ends.
    pub end_walls: usize,
    /// Ground cover meshes per terrain chunk, flowers until they are spawned.
    pub cover: HashMap<(usize, usize), Mesh>,
    /// Gardens and parks per terrain chunk.
    pub gardens: HashMap<(usize, usize), streets::Parts>,
    pub flowers: Vec<(Transform, Color)>,
    pub cover_pieces: usize,
    /// Sideways offset of walkers from the street centre line (on the
    /// sidewalk); vehicles take theirs from each street (`agents::drive_path`).
    pub walk_offset_m: f32,
    /// Height above the ground of figures on the sidewalk and on the
    /// carriageway (crossings).
    pub sidewalk_y_m: f32,
    pub carriageway_y_m: f32,
    /// Building id -> face position (metres).
    pub buildings: HashMap<u64, (i64, i64)>,
    /// Half the side of the square that holds all buildings, metres.
    pub extent_m: f32,
    pub chunk_queue: Vec<(usize, usize)>,
    pub chunks_built: usize,
    pub chunks_total: usize,
    /// The city's port, when it has one.
    pub harbour: Option<sea::Harbour>,
    /// The procgen kit (street, cover, sea and ship generators).
    pub kit: procgen::Kit,
    pub scatter_items: usize,
    pub setup_ms: f64,
}

/// Roughness of street and paving materials (the art style's value for
/// everything built by code).
const ROAD_ROUGHNESS: f32 = 0.85;

/// Shared materials of the terrain chunks.
#[derive(Resource)]
struct WorldMaterials {
    terrain: Handle<TerrainMaterial>,
    water: Handle<StandardMaterial>,
    road: Handle<StandardMaterial>,
    /// The road material with a pattern's tile, by pattern id.
    patterns: HashMap<u8, Handle<StandardMaterial>>,
    grid: Handle<build_grid::GridMaterial>,
}

impl WorldMaterials {
    /// The material of street and ground faces that carry `pattern` (0 = plain).
    fn surface(&self, pattern: u8) -> Handle<StandardMaterial> {
        self.patterns.get(&pattern).unwrap_or(&self.road).clone()
    }
}

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "terrain.wesl");
        embedded_asset!(app, "water.wesl");
        embedded_asset!(app, "build_grid.wesl");
        embedded_asset!(app, "water_prepass.wesl");
        sea::add_render_systems(app);
        let style = match WorldStyle::builtin() {
            Ok(s) => s,
            Err(err) => {
                error!(system = "client", code = "E-CLIENT-0013", error = %err, "world view disabled");
                return;
            }
        };
        let palette = Palette::load(&self.root).unwrap_or_else(|err| {
            error!(system = "client", code = "E-CLIENT-0013", error = %err, "palette missing");
            Palette::default()
        });
        app.add_plugins((
            MaterialPlugin::<TerrainMaterial>::default(),
            MaterialPlugin::<sea::WaterMaterial>::default(),
            MaterialPlugin::<build_grid::GridMaterial>::default(),
            anim::FigurePlugin { root: self.root.clone() },
            doors::DoorPlugin { root: self.root.clone() },
            lots::LotPlugin,
            select::SelectPlugin,
        ))
            .insert_resource(style)
            .insert_resource(palette)
            .init_resource::<daylight::Daylight>()
            .init_resource::<minimap::SunFromGame>()
            .insert_resource(ModelLibrary::new(&self.root))
            .insert_resource(WorldSetup {
                root: self.root.clone(),
                options: self.options.clone(),
            })
            .init_resource::<SimEvents>()
            .init_resource::<agents::Travellers>()
            .init_resource::<agents::Buses>()
            .init_resource::<build_grid::BuildMode>()
            .add_systems(Startup, (setup_world, crate::new_game::spawn_world_hud, minimap::spawn))
            .add_systems(
                Update,
                (
                    request_restart,
                    restart_world.run_if(resource_exists::<PendingRestart>),
                    minimap::rebuild.run_if(resource_added::<GameLink>),
                )
                    .chain(),
            )
            .add_systems(
                Update,
                ((minimap::input, minimap::commands, minimap::place_camera, minimap::labels).chain().before(camera::control), (minimap::follow_sun, minimap::sun).chain().after(daylight::update)),
            )
            .add_systems(
                Update,
                (
                    advance_sim,
                    agents::handle_events,
                    agents::sync_buses,
                    agents::move_travellers.before(anim::choose_lod),
                    agents::move_walkers.before(anim::choose_lod),
                    house_doors::open_house_doors,
                    house_lod::update,
                    signals::switch,
                    agents::drop_stale,
                )
                    .chain()
                    .run_if(resource_exists::<GameLink>),
            )
            .add_systems(
                Update,
                (
                    build_chunks.run_if(resource_exists::<CityView>),
                    flow_water.run_if(resource_exists::<WorldMaterials>),
                    camera::control.run_if(minimap::pointer_free).run_if(lots::camera_free),
                    (camera::keep_following.after(agents::move_travellers), camera::place, daylight::fit_shadows).chain(),
                    models::finish_loading,
                    models::spawn_waiting,
                    build_end_walls.after(models::spawn_waiting),
                    parked::follow.after(advance_sim).after(agents::handle_events),
                    daylight::update.after(advance_sim),
                    models::spawn_static.run_if(resource_exists::<models::StaticInstances>),
                    (sea::follow_weather, sea::animate, sea::follow_camera).chain().run_if(resource_exists::<sea::Sea>),
                    (build_grid::keys, build_grid::pointer, build_grid::update).chain().after(camera::place),
                    globe_view::follow_distance.after(camera::place).after(daylight::update),
                    sky::update.after(globe_view::follow_distance),
                    contact_shadows_by_distance,
                    (map_marks::build, map_marks::update).chain().after(camera::place).after(minimap::rebuild),
                    (clouds::keys, clouds::follow_weather, clouds::update).chain().after(camera::place).run_if(resource_exists::<clouds::Clouds>),
                    planet_tiles::update.after(camera::place),
                ),
            );
    }
}

#[derive(Resource, Clone)]
struct WorldSetup {
    root: PathBuf,
    options: WorldOptions,
}

/// The setup the running world was built from, kept for a new game.
#[derive(Resource, Clone)]
struct StartedWith(WorldSetup);

/// What the view rebuilds next frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Restart {
    /// A new game with this seed (new-game dialog), at its home city.
    NewGame(u64),
    /// Another city of the running game (minimap): the game goes on.
    City(u64),
}

#[derive(Resource)]
pub struct PendingRestart(pub Restart);

fn request_restart(mut requests: MessageReader<crate::new_game::NewGameRequest>, mut commands: Commands) {
    if let Some(r) = requests.read().last() {
        commands.insert_resource(PendingRestart(Restart::NewGame(r.seed)));
    }
}

/// A running game handed from one world view to the next: the session, its
/// speed in ticks per second and game seconds per tick.
type Running = (Session, f32, u32);

/// Entities of the client that live across rebuilds of the world view
/// (the minimap camera).
#[derive(Component)]
pub struct KeepOnRestart;

/// Removes the world view (everything in the scene that is not UI, a window
/// or kept) and builds it again: from a new game, or for another city of
/// the running one.
fn restart_world(world: &mut World) {
    let Some(PendingRestart(restart)) = world.remove_resource::<PendingRestart>() else {
        return;
    };
    let Some(StartedWith(mut setup)) = world.remove_resource::<StartedWith>() else {
        return;
    };
    let old = world.remove_resource::<GameLink>();
    let running = match restart {
        Restart::NewGame(seed) => {
            setup.options.seed = seed;
            setup.options.city = None;
            info!(system = "client", seed, "new game: rebuilding the world view");
            None
        }
        Restart::City(city) => {
            setup.options.city = Some(city);
            info!(system = "client", city, "other city: rebuilding the world view");
            old.map(|l| (l.session, l.ticks_per_second, l.seconds_per_tick))
        }
    };
    let roots: Vec<Entity> = world
        .query_filtered::<Entity, (With<Transform>, Without<ChildOf>, Without<Node>, Without<Window>, Without<KeepOnRestart>)>()
        .iter(world)
        .collect();
    for e in roots {
        world.entity_mut(e).despawn();
    }
    world.remove_resource::<CityView>();
    world.remove_resource::<HeightGrid>();
    world.remove_resource::<WorldFrame>();
    world.remove_resource::<build_grid::GridFrame>();
    world.remove_resource::<globe_view::Planet>();
    world.remove_resource::<globe_view::PlanetGround>();
    world.remove_resource::<globe_view::CityGround>();
    world.remove_resource::<planet_tiles::PlanetTiles>();
    world.remove_resource::<planet_tiles::PlacementRes>();

    world.remove_resource::<sea::Sea>();
    world.remove_resource::<sea::WaveUpload>();
    world.remove_resource::<models::StaticInstances>();
    world.insert_resource(agents::Travellers::default());
    world.insert_resource(house_doors::HouseDoors::default());
    world.remove_resource::<house_lod::HouseLod>();
    world.insert_resource(SimEvents::default());
    world.insert_resource(setup);
    build_world(world, running);
}

fn setup_world(world: &mut World) {
    build_world(world, None);
}

fn build_world(world: &mut World, running: Option<Running>) {
    let started = std::time::Instant::now();
    let setup = world.remove_resource::<WorldSetup>().expect("inserted by plugin");
    world.insert_resource(StartedWith(setup.clone()));
    let style = world.resource::<WorldStyle>().clone();
    let palette = world.resource::<Palette>().clone();
    spawn_lights_and_camera(world, &style, &palette);
    match start_game(&setup, &style, running) {
        Ok((link, city, frame, grid)) => {
            let mut link = link;
            let mut view = city;
            view.scatter_items = populate(world, &mut link, &mut view, frame, &grid, setup.options.seed);
            view.setup_ms = started.elapsed().as_secs_f64() * 1000.0;
            info!(
                system = "client",
                city = %view.name,
                buildings = view.buildings.len(),
                scatter = view.scatter_items,
                chunks = view.chunks_total,
                setup_ms = view.setup_ms,
                "world view ready"
            );
            let area = grid_area(&grid, frame);
            let (kit, harbour, seed) = (view.kit.clone(), view.harbour, setup.options.seed);
            // seed badge: the seed the game reports
            let game_seed = link.query("world.summary", &json!({})).ok().and_then(|s| s["seed"].as_u64());
            if let Some(mut badge) = world.get_resource_mut::<crate::new_game::WorldSeed>() {
                badge.0 = game_seed.or(Some(seed));
            }
            let city_info = link
                .query("city.list", &json!({}))
                .ok()
                .and_then(|l| l["cities"].as_array()?.iter().find(|c| c["city"].as_u64() == Some(link.city)).cloned())
                .unwrap_or_default();
            let grid_info = link.query("grid.info", &json!({})).unwrap_or_default();
            world.insert_resource(build_grid::GridFrame::from_answers(&grid_info, &city_info));
            world.insert_resource(link);
            world.insert_resource(view);
            world.insert_resource(frame);
            let city_id = world.resource::<GameLink>().city;
            if globe_view::spawn(world, frame, &grid, city_id).is_none() {
                warn!(system = "client", "the planet around the city could not be built");
            }
            world.insert_resource(grid);
            clouds::spawn(world, &kit, seed);
            sea::spawn(world, kit, seed, harbour, area);
        }
        Err(err) => {
            error!(system = "client", code = "E-CLIENT-0013", error = %err, "world view could not start the game");
        }
    }
}

/// Scene x, z corners (min, max) of the loaded terrain.
fn grid_area(grid: &HeightGrid, frame: WorldFrame) -> (Vec2, Vec2) {
    let a = frame.to_scene(grid.x0 as f64, grid.y0 as f64, 0.0);
    let b = frame.to_scene(
        (grid.x0 + grid.cells_x() as i64 * grid.step) as f64,
        (grid.y0 + grid.cells_y() as i64 * grid.step) as f64,
        0.0,
    );
    (Vec2::new(a.x.min(b.x), a.z.min(b.z)), Vec2::new(a.x.max(b.x), a.z.max(b.z)))
}

/// Camera with the look of the world view: perspective, ambient occlusion,
/// edge smoothing and distance fog.
/// Contact shadows of the world cameras, as the style sets them.
fn contact_shadows(style: &WorldStyle) -> Option<bevy::pbr::ContactShadows> {
    style.contact_shadows.map(|(length, linear_steps, thickness)| bevy::pbr::ContactShadows { linear_steps, thickness, length })
}

/// Whether contact shadows are traced at a camera distance.
fn contact_shadows_at(style: &WorldStyle, distance_m: f32) -> bool {
    style.contact_shadows.is_some() && distance_m <= style.contact_shadows_until_m
}

/// Traces contact shadows only as far as they can be seen.
fn contact_shadows_by_distance(
    style: Res<WorldStyle>,
    cams: Query<&camera::CityCamera>,
    mut sun: Query<&mut DirectionalLight, With<daylight::Sun>>,
) {
    let Ok(cam) = cams.single() else { return };
    let on = contact_shadows_at(&style, cam.distance_m);
    for mut light in &mut sun {
        if light.contact_shadows_enabled != on {
            light.contact_shadows_enabled = on;
        }
    }
}

fn lens(
    style: &WorldStyle,
    palette: &Palette,
) -> (
    Camera3d,
    Projection,
    Msaa,
    ScreenSpaceAmbientOcclusion,
    bevy::anti_alias::smaa::Smaa,
    DistanceFog,
    bevy::core_pipeline::tonemapping::Tonemapping,
) {
    (
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection {
            fov: style.camera.fov_deg.to_radians(),
            near: 0.5,
            far: style.globe.sky.horizon_min_m * 1.5,
            ..default()
        }),
        Msaa::Off,
        ScreenSpaceAmbientOcclusion::default(),
        bevy::anti_alias::smaa::Smaa::default(),
        DistanceFog {
            color: palette.get(&style.fog_color),
            falloff: FogFalloff::Linear {
                start: style.globe.sky.horizon_min_m * style.globe.sky.horizon_fade_from,
                end: style.globe.sky.horizon_min_m,
            },
            ..default()
        },
        match style.tonemapping.as_str() {
            "none" => bevy::core_pipeline::tonemapping::Tonemapping::None,
            _ => bevy::core_pipeline::tonemapping::Tonemapping::TonyMcMapface,
        },
    )
}

/// A second camera at the place of the city camera that draws into an
/// image of the window's size, for screenshots. macOS stops drawing into a
/// window while the screen is locked or the window is hidden; an image
/// target is drawn regardless. The caller despawns the camera after use.
pub fn photo_camera(world: &mut World) -> Option<(Entity, Handle<Image>)> {
    use bevy::camera::RenderTarget;
    use bevy::render::render_resource::{TextureFormat, TextureUsages};
    use bevy::window::PrimaryWindow;
    let style = world.get_resource::<WorldStyle>()?.clone();
    let palette = world.get_resource::<Palette>()?.clone();
    let mut cams = world.query::<(Entity, &camera::CityCamera)>();
    let parent = cams.single(world).map(|(e, _)| e).ok()?;
    let mut windows = world.query_filtered::<&Window, With<PrimaryWindow>>();
    let size = windows.single(world).ok()?.physical_size();
    let mut image = Image::new_target_texture(
        size.x.max(1),
        size.y.max(1),
        TextureFormat::Rgba8UnormSrgb,
        None,
    );
    image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    let handle = world.resource_mut::<Assets<Image>>().add(image);
    let photo_lens = lens(&style, &palette);
    let photo = world
        .spawn((
            photo_lens,
            Camera {
                order: 1,
                ..default()
            },
            RenderTarget::from(handle.clone()),
            Transform::IDENTITY,
            ChildOf(parent),
        ))
        .id();
    if let Some(shadows) = contact_shadows(&style) {
        world.entity_mut(photo).insert(shadows);
    }
    Some((photo, handle))
}

fn spawn_lights_and_camera(world: &mut World, style: &WorldStyle, palette: &Palette) {
    let sun = Quat::from_euler(
        EulerRot::YXZ,
        style.sun_azimuth_deg.to_radians(),
        -style.sun_elevation_deg.to_radians(),
        0.0,
    );
    world.spawn((
        daylight::Sun,
        DirectionalLight {
            color: palette.get(&style.sun_color),
            illuminance: style.sun_illuminance,
            shadow_maps_enabled: true,
            contact_shadows_enabled: style.contact_shadows.is_some(),
            ..default()
        },
        Transform::from_rotation(sun),
        // also the layer of the clouds' shadow twins
        bevy::camera::visibility::RenderLayers::from_layers(&[0, clouds::SHADOW_LAYER]),
        daylight::cascades(style, style.camera.start_distance_m),
    ));
    world.spawn((
        daylight::Fill,
        DirectionalLight {
            color: palette.get(&style.fill_color),
            illuminance: style.fill_illuminance,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_rotation(daylight::fill_rotation(style.sun_azimuth_deg, style.fill_rise_deg)),
    ));
    world.insert_resource(bevy::light::DirectionalLightShadowMap { size: style.shadow_map_px });
    world.insert_resource(GlobalAmbientLight {
        color: palette.get(&style.sky_color),
        brightness: style.ambient_brightness,
        affects_lightmapped_meshes: true,
    });
    world.insert_resource(ClearColor(palette.get(&style.clear_color)));
    let cam = camera::start(style);
    let transform = cam.transform(0.0, &style.camera);
    let view = world.spawn((lens(style, palette), transform, cam, orbitcam::OrbitGlide::default())).id();
    if let Some(shadows) = contact_shadows(style) {
        world.entity_mut(view).insert(shadows);
    }

    let assets = world.resource::<AssetServer>().clone();
    let root = world.resource::<StartedWith>().0.root.clone();
    let mut images = world.resource_mut::<Assets<Image>>();
    let mut tex = |g: &str| terrain::load_tiling(&assets, &mut images, &root, format!("terrain/{g}.png"));
    let [grass, soil, sand, rock, snow, water_tex] = ["grass", "soil", "sand", "rock", "snow", "water"].map(&mut tex);
    let terrain = TerrainMaterial {
        base: StandardMaterial {
            perceptual_roughness: 0.95,
            ..default()
        },
        extension: TerrainExtension {
            params: Vec4::new(style.terrain_tile_m, style.terrain_flat_m.0, style.terrain_flat_m.1, 0.0),
            far: ["g", "d", "s", "r", "n", "w"].map(|letter| {
                let colour = style.globe.grounds.get(letter).map_or(Color::WHITE, |name| palette.get(name));
                Vec4::from_array(colour.to_linear().to_f32_array())
            }),
            grass,
            soil,
            sand,
            rock,
            snow,
            water: water_tex.clone(),
        },
    };
    let terrain = world.resource_mut::<Assets<TerrainMaterial>>().add(terrain);
    let mut mats = world.resource_mut::<Assets<StandardMaterial>>();
    let water = mats.add(StandardMaterial {
        base_color: Color::WHITE.with_alpha(style.water_alpha),
        base_color_texture: Some(water_tex),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.25,
        reflectance: 0.4,
        uv_transform: Affine2::from_scale(Vec2::splat(1.0 / style.terrain_tile_m)),
        ..default()
    });
    // Street colours come from the mesh's vertex colours (procgen).
    let road = mats.add(StandardMaterial {
        perceptual_roughness: ROAD_ROUGHNESS,
        ..default()
    });
    let night = daylight::NightMaterials::new(&mut mats);
    world.insert_resource(night);
    let grid = build_grid::material(style, palette);
    let grid = world.resource_mut::<Assets<build_grid::GridMaterial>>().add(grid);
    world.insert_resource(build_grid::GridHandle(grid.clone()));
    world.insert_resource(WorldMaterials {
        terrain,
        water,
        road,
        patterns: HashMap::default(),
        grid,
    });
}

/// Creates the game, picks the city and loads its terrain.
/// A new game for the view: content, settings from the options, the clock
/// moved on to the view's start hour. Returns the session and its speed.
fn new_session(setup: &WorldSetup, style: &WorldStyle) -> Result<Running, String> {
    let loaded = content::ContentSet::load(&setup.root, &content::LoadOptions::default())
        .map_err(|errs| format!("content: {} errors, first: {:?}", errs.len(), errs.first()))?;
    let content = Arc::new(loaded.content);
    let o = &setup.options;
    let settings = GameSettings {
        seed: o.seed,
        setup: SetupId::new(o.setup.clone()).map_err(|e| format!("setup: {e:?}"))?,
        citizens: o.citizens,
        cities: None,
        firms: o.firms,
    };
    content
        .setups
        .get(&settings.setup)
        .and_then(|s| content.worldgen.get(&s.worldgen))
        .ok_or_else(|| format!("unknown setup {}", o.setup))?;
    let ticks_per_second = content
        .balance
        .time
        .speeds_ticks_per_second
        .first()
        .copied()
        .unwrap_or(12) as f32;
    let seconds_per_tick = content.balance.time.seconds_per_tick.max(1);
    let ticks_per_hour = 3600 / u64::from(seconds_per_tick);
    let (mut session, _) = Session::new(settings, content, SessionConfig::default())
        .map_err(|e| format!("session: {e}"))?;
    session.advance(style.start_hour * ticks_per_hour);
    // The view shows every trip of the shown city (spec: citizen events only for subscribers).
    session.game_options().watch_all_citizens(true);
    Ok((session, ticks_per_second, seconds_per_tick))
}

fn start_game(
    setup: &WorldSetup,
    style: &WorldStyle,
    running: Option<Running>,
) -> Result<(GameLink, CityView, WorldFrame, HeightGrid), String> {
    let o = &setup.options;
    let (session, ticks_per_second, seconds_per_tick) = match running {
        Some(r) => r,
        None => new_session(setup, style)?,
    };
    let q = |name: &str, args: &Value| session.query(name, args).map_err(|e| e.to_string());
    let city = match o.city {
        Some(c) => c,
        None => q("firm.finances", &json!({"firm": 0}))?["home_city"]
            .as_u64()
            .unwrap_or(0),
    };
    let cities = q("city.list", &json!({}))?;
    let info = cities["cities"]
        .as_array()
        .and_then(|l| l.iter().find(|c| c["city"].as_u64() == Some(city)))
        .ok_or_else(|| format!("no city {city}"))?
        .clone();
    let face = info["face"].as_u64().unwrap_or(0) as u8;
    let (cx, cy) = (
        info["x"].as_i64().unwrap_or(0),
        info["y"].as_i64().unwrap_or(0),
    );
    let frame = WorldFrame { face, cx, cy };

    let net = StreetNet::from_query(&q("city.streets", &json!({"city": city}))?);
    let list = q("city.buildings", &json!({"city": city}))?;
    let mut buildings = HashMap::default();
    let mut reach = net.reach(cx as f64, cy as f64).ceil() as i64;
    for b in list["buildings"].as_array().into_iter().flatten() {
        let (x, y) = (b["x"].as_i64().unwrap_or(0), b["y"].as_i64().unwrap_or(0));
        buildings.insert(b["building"].as_u64().unwrap_or(0), (x, y));
        reach = reach.max((x - cx).abs()).max((y - cy).abs());
    }

    // Terrain square around the city, whole chunks, at most view_max_m; grown
    // to take in the city's port and the roadstead off it.
    let harbour = q("port.list", &json!({}))
        .ok()
        .and_then(|ports| sea::Harbour::of_city(&ports, city, face));
    let half = (reach + style.view_margin_m).min(style.view_max_m / 2);
    let (mut x0, mut y0, mut x1, mut y1) = (cx - half, cy - half, cx + half, cy + half);
    if let Some(h) = harbour {
        let m = style.sea.harbour_margin_m as f64;
        let out = f64::from(style.sea.roadstead_m);
        for (px, py) in [h.shore, h.offshore(out, 0.0)] {
            x0 = x0.min((px - m) as i64);
            y0 = y0.min((py - m) as i64);
            x1 = x1.max((px + m) as i64);
            y1 = y1.max((py + m) as i64);
        }
    }
    // Coarser samples for a large area, at most twice the base step.
    let mut step = style.terrain_step_m;
    while step < 2 * style.terrain_step_m
        && ((x1 - x0) / step) as usize * ((y1 - y0) / step) as usize > style.sea.max_terrain_cells
    {
        step *= 2;
    }
    // Whole chunks, the city centre on a sample.
    let chunk_m = step * style.chunk_cells as i64;
    let snap_down = |v: i64, c: i64| c - ((c - v) + chunk_m - 1).div_euclid(chunk_m) * chunk_m;
    let (x0, y0) = (snap_down(x0, cx), snap_down(y0, cy));
    let chunks_x = ((x1 - x0) + chunk_m - 1) / chunk_m;
    let chunks_y = ((y1 - y0) + chunk_m - 1) / chunk_m;
    let (cells_x, cells_y) = (
        chunks_x as usize * style.chunk_cells,
        chunks_y as usize * style.chunk_cells,
    );
    let mut query = |name: &str, args: &Value| session.query(name, args).map_err(|e| e.to_string());
    let grid = HeightGrid::load(&mut query, face, x0, y0, cells_x, cells_y, step)?;
    let kit = procgen::Kit::load(&setup.root).map_err(|e| format!("procgen kit: {e}"))?;
    let class = streets::class_of(&style.road_class)
        .ok_or_else(|| format!("unknown road class {}", style.road_class))?;
    let (carriageway, sidewalk) = (class.carriageway(&kit), class.sidewalk(&kit));
    let roads = RoadCells::build(&grid, &net);

    // Chunks nearest to the city centre first (the queue pops from the end).
    let (nx, ny) = (cells_x / style.chunk_cells, cells_y / style.chunk_cells);
    let mut chunk_queue: Vec<(usize, usize)> =
        (0..ny).flat_map(|j| (0..nx).map(move |i| (i, j))).collect();
    let centre = (
        (cx - x0) as f32 / chunk_m as f32 - 0.5,
        (cy - y0) as f32 / chunk_m as f32 - 0.5,
    );
    chunk_queue.sort_by(|a, b| {
        let d = |c: &(usize, usize)| (c.0 as f32 - centre.0).hypot(c.1 as f32 - centre.1);
        d(b).total_cmp(&d(a))
    });
    let layout = streets::Layout {
        seed: o.seed,
        chunk_cells: style.chunk_cells,
        lift: style.road_lift_m,
        curb_radius: style.curb_radius_m,
        bend_radius: style.bend_radius_m,
        turning_extra: style.turning_extra_m,
    };
    // the game's bays in the parking strips, where the street paints its lines
    let street_bays: Vec<[f32; 2]> = parked::stands(&q("city.parking", &json!({"city": city})).unwrap_or_default())
        .iter()
        .filter(|s| s.kind == "street_bay")
        .map(|s| {
            let p = frame.to_scene(s.at.0, s.at.1, 0.0);
            [p.x, p.z]
        })
        .collect();
    let streets = streets::build(&kit, &layout, &net, &grid, &frame, &style.furniture, &street_bays);
    let cover_started = std::time::Instant::now();
    // no grass tufts or pebbles on paving: central courtyards, paved and
    // parking yards
    let mut paved = plots::Keepout::default();
    if let Ok(v) = query("city.blocks", &json!({"city": city})) {
        for b in blocks::Block::list(&v).iter().filter(|b| b.kind == blocks::Kind::Housing && b.central) {
            paved.add_polygon(&b.outline);
        }
    }
    if let Ok(v) = query("city.plots", &json!({"city": city})) {
        for p in plots::Plot::list(&v).iter().filter(|p| matches!(p.yard, plots::Yard::Paved | plots::Yard::Parking)) {
            paved.add_polygon(&p.outline);
        }
    }
    let cover = cover::build(
        &kit,
        o.seed,
        &grid,
        &frame,
        &roads,
        &paved,
        cover::Reach {
            radius: style.cover_radius_m,
            flower_radius: style.flower_radius_m,
            chunk_cells: style.chunk_cells,
        },
    );
    debug!(
        system = "client",
        pieces = cover.pieces,
        ms = cover_started.elapsed().as_secs_f64() * 1000.0,
        "ground cover built"
    );
    let view = CityView {
        name: info["name"].as_str().unwrap_or_default().to_owned(),
        net,
        roads,
        streets: streets.surface,
        lamp_glow: streets.glow,
        lamp_lights: streets.lights,
        furniture_placed: (streets.props.len(), streets.adverts.len()),
        plot_access: (0, 0),
        end_walls: 0,
        street_props: streets.props,
        adverts: streets.adverts,
        lamps_dropped: streets.lamps_dropped,
        dead_ends: streets.dead_ends,
        street_overlaps: streets.overlaps,
        sharp_junctions: streets.sharp,
        junction_stubs: streets.stubs,
        signal_heads: streets.signal_heads,
        unpainted_stands: streets.unpainted_stands,
        parking: Value::Null,
        code_houses: 0,
        code_house_triangles: 0,
        code_houses_off_cells: 0,
        outbuildings: 0,
        ground_trades: 0,
        halls: 0,
        estate: Default::default(),
        hall_places: Vec::new(),
        forecourts: 0,
        stalls: (0, 0),
        drives: 0,
        in_street: Default::default(),
        asphalt: streets.asphalt,
        cover: cover.chunks,
        gardens: HashMap::default(),
        flowers: cover.flowers,
        cover_pieces: cover.pieces,
        walk_offset_m: (carriageway + sidewalk) / 2.0,
        sidewalk_y_m: style.road_lift_m + kit.num("road.curb_height"),
        carriageway_y_m: style.road_lift_m + kit.num("road.surface_height"),
        buildings,
        extent_m: reach as f32,
        chunks_total: chunk_queue.len(),
        harbour,
        kit: kit.clone(),
        chunk_queue,
        chunks_built: 0,
        scatter_items: 0,
        setup_ms: 0.0,
    };
    let link = GameLink {
        session,
        ticks_per_second,
        seconds_per_tick,
        fraction: 0.0,
        paused: false,
        city,
        utc_offset_minutes: info["utc_offset_minutes"].as_i64().unwrap_or(0) as i32,
    };
    Ok((link, view, frame, grid))
}

/// The kit's wealth level (0 poor, 1 mid, 2 rich) of a building type.
fn wealth_level(w: Option<content::Wealth>) -> u8 {
    match w {
        Some(content::Wealth::Rich) => 2,
        Some(content::Wealth::Mid) => 1,
        _ => 0,
    }
}

/// Whether a building stands wall to wall with its neighbours: a row or
/// corner type, or a home of another form (blocks of flats) on a row plot.
fn joined(ty: &content::Building, attached: bool) -> bool {
    matches!(ty.form, content::BuildingForm::Row | content::BuildingForm::Corner) || (attached && ty.kind == content::BuildingKind::Home)
}

/// The lot on whole cells of the planet grid; notes its size from the game
/// in `off` when that had to change.
fn on_cells(lot: procgen::building::Lot, kit: &procgen::Kit, plot: &plots::Plot, off: &mut Vec<(f32, f32)>) -> procgen::building::Lot {
    // a plot turned to a diagonal street has its own sides at 45 degrees to
    // the grid: its house keeps the true length (a multiple of a cell's
    // diagonal), else the row would open gaps between neighbours
    if plot.front_deg.rem_euclid(90.0) > 0.5 {
        return lot;
    }
    let snapped = lot.on_grid(kit);
    if (snapped.w - lot.w).abs() > 0.01 || (snapped.d - lot.d).abs() > 0.01 {
        off.push((lot.w, lot.d));
    }
    snapped
}

/// The lot for the building kit of building `id` (type `ty`) on plot `p`.
/// The kit builds every house, shop and office on a plot in the colours of
/// the palette (Keith 10.12.2026: no bought building models in the city);
/// None only for a landmark, which keeps a model of its own, and for a
/// building without a house place.
fn code_lot(ty: &content::Building, p: &plots::Plot, id: u64, style: &style::CodeHouses) -> Option<procgen::building::Lot> {
    use procgen::building::{Lot, Use};
    let ((_, _), w, d) = p.house?;
    if ty.form == content::BuildingForm::Landmark {
        return None;
    }
    // a shop, kiosk or workshop on the ground floor of a house
    let trade = p.ground_building.is_some();
    let home = ty.kind == content::BuildingKind::Home;
    let wealth = wealth_level(ty.wealth);
    let corner = ty.form == content::BuildingForm::Corner;
    let usage = match ty.kind {
        content::BuildingKind::Home if trade => Use::HomeShop,
        content::BuildingKind::Home => Use::Home,
        content::BuildingKind::Shop | content::BuildingKind::PickupPoint => Use::Shop,
        // offices and authorities: floors above a ground floor open to the street
        content::BuildingKind::Workplace | content::BuildingKind::Authority => Use::HomeShop,
    };
    let mut lot = Lot::new(w, d, usage, wealth, id);
    if p.storeys > 0 {
        // the game's own storey count wins where it gives one
        lot = lot.storeys(p.storeys);
    } else if home && joined(ty, p.attached) {
        // storeys from the flats the house holds: living space per resident
        // over the footprint, so that a narrow plot gets a taller house
        let space = ty.residents as f32 * style.m2_per_resident[usize::from(wealth)];
        lot = lot.storeys((space / (w * d).max(1.0)).round().clamp(f32::from(style.storeys.0), f32::from(style.storeys.1)) as u8);
    }
    // the plot's left neighbour stands to the left seen from the street,
    // which is the kit's -X ("right" seen from the house)
    let (plot_left, plot_right) = (p.open_left || !p.attached, p.open_right || !p.attached);
    (lot.open_left, lot.open_right) = (plot_right, plot_left);
    // a side onto a street (`plots::open_beside_detached`) is dressed like
    // the front, and so is every open side of a corner house
    (lot.street_left, lot.street_right) = (plot_right && (corner || p.street_right), plot_left && (corner || p.street_left));
    lot.passage = p.access == plots::Access::Passage;
    Some(lot)
}

/// Buildings and scatter objects as model instances. Returns the number of
/// scatter objects.
/// Self-check of the drawn parking stands: how many of each kind, street
/// bays that no street paints, street bays off the asphalt, car park stands
/// of the game more than a metre from any place the yards draw (`yard`, scene
/// x, z), and pairs of drawn stands where two cars (length, width) would
/// overlap.
fn parking_check(stands: &[parked::GameStand], drawn: &HashMap<u64, Transform>, unpainted: usize, asphalt: &streets::Asphalt, yard: &[[f32; 2]], frame: WorldFrame, car: [f32; 2]) -> Value {
    let mut kinds: std::collections::BTreeMap<&str, usize> = Default::default();
    for s in stands {
        *kinds.entry(s.kind.as_str()).or_default() += 1;
    }
    let street: Vec<[f32; 2]> = stands.iter().filter(|s| s.kind == "street_bay").filter_map(|s| drawn.get(&s.id)).map(|t| [t.translation.x, t.translation.z]).collect();
    let lots: Vec<[f32; 2]> = stands.iter().filter(|s| s.kind == "lot").map(|s| {
        let p = frame.to_scene(s.at.0, s.at.1, 0.0);
        [p.x, p.z]
    }).collect();
    let off_yard: Vec<[f32; 2]> = lots.iter().filter(|p| yard.iter().all(|q| (q[0] - p[0]).hypot(q[1] - p[1]) > 1.0)).copied().collect();
    let all: Vec<([f32; 2], f32)> = drawn.values().map(|t| ([t.translation.x, t.translation.z], t.rotation.to_euler(EulerRot::YXZ).0)).collect();
    json!({
        "kinds": kinds,
        "drawn": drawn.len(),
        "street_bays_unpainted": unpainted,
        "lots_off_drawn_places": off_yard.len(),
        "lots_off_drawn_places_at": off_yard.iter().take(5).collect::<Vec<_>>(),
        "street_bays_off_asphalt": street.iter().filter(|p| asphalt.off(**p) > 0.05).count(),
        "overlapping": parked::crowded_pairs(&all, car[0], car[1]),
    })
}

fn populate(
    world: &mut World,
    link: &mut GameLink,
    view: &mut CityView,
    frame: WorldFrame,
    grid: &HeightGrid,
    seed: u64,
) -> usize {
    let content = link.session.game().content().clone();
    let list = link
        .query("city.buildings", &json!({"city": link.city}))
        .unwrap_or_default();
    let style = world.resource::<WorldStyle>().clone();
    let mut plot_list = plots::Plot::list(&link.query("city.plots", &json!({"city": link.city})).unwrap_or_default());
    // buildings that stand wall to wall: row and corner houses, flats in rows
    let attached: HashSet<u64> = plot_list.iter().filter(|p| p.attached).filter_map(|p| p.building).collect();
    let row_houses: HashSet<u64> = list["buildings"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|b| {
            let id = b["building"].as_u64()?;
            let ty = b["type"].as_str().and_then(|t| protocol::BuildingTypeId::new(t).ok()).and_then(|t| content.buildings.get(&t))?;
            joined(ty, attached.contains(&id)).then_some(id)
        })
        .collect();
    plots::open_beside_detached(&mut plot_list, |b| row_houses.contains(&b));
    view.plot_access = (
        plot_list.iter().filter(|p| p.access == plots::Access::Drive).count(),
        plot_list.iter().filter(|p| p.access == plots::Access::Passage).count(),
    );
    let by_building: HashMap<u64, &plots::Plot> =
        plot_list.iter().filter_map(|p| Some((p.building?, p))).collect();
    // shops, kiosks and workshops on the ground floor of a house: the house
    // draws them, they are no house of their own
    let ground_floor: HashSet<u64> = plot_list.iter().filter_map(|p| p.ground_building).collect();
    let kit = view.kit.clone();
    // trees, bushes and street pieces built by code, as models by id
    world.resource_scope(|world, mut library: Mut<models::ModelLibrary>| {
        let material = world.resource::<WorldMaterials>().road.clone();
        code_models::register(&mut library, &mut world.resource_mut::<Assets<Mesh>>(), &material, &kit, seed);
    });
    let palette_index = |id: &str| kit.palette.index(id).unwrap_or(0);
    let mut drape = plots::Drape::default();
    let mut keepout = plots::Keepout::default();
    // nothing of the plots, blocks or nature stands in a street's space
    let street = roads::StreetSpace::new(&view.net);
    let clear = f64::from(style.plots.street_clear_m);
    let mut in_street: std::collections::BTreeMap<&'static str, usize> = Default::default();
    let mut footprints: HashMap<u64, plots::Footprint> = HashMap::default();
    let mut spawned = 0usize;
    // houses of the building kit, merged per terrain chunk, and the gateway
    // each one builds for its yard lane (by plot)
    let mut code_houses: HashMap<(usize, usize), procgen::Mesh> = HashMap::default();
    let mut house_lod = house_lod::HouseLod::new(kit.clone(), seed);
    let mut gates: HashMap<u64, (f32, f32)> = HashMap::default();
    let mut hall_openings: HashMap<u64, estate::Openings> = HashMap::default();
    let mut code_count = 0usize;
    let mut shop_fronts: Vec<(String, (f64, f64), f32)> = Vec::new();
    let mut off_cells = Vec::new();
    let mut plot_wealth: HashMap<u64, u8> = HashMap::default();
    for b in list["buildings"].as_array().into_iter().flatten() {
        let id = b["building"].as_u64().unwrap_or(0);
        if ground_floor.contains(&id) {
            view.ground_trades += 1;
            continue;
        }
        let Some(ty) = b["type"]
            .as_str()
            .and_then(|t| protocol::BuildingTypeId::new(t).ok())
            .and_then(|t| content.buildings.get(&t))
        else {
            continue;
        };
        // halls are built by the kit on their plot (its yard draws the car park)
        if let (Some(trade), Some(p)) = (ty.hall, by_building.get(&id).copied())
            && let Some(((x, y), w, d)) = p.house
        {
            {
                use procgen::industry::{Hall, Trade};
                let trade = match trade {
                    content::HallTrade::Workshop => Trade::Workshop,
                    content::HallTrade::Warehouse => Trade::Warehouse,
                    content::HallTrade::Factory => Trade::Factory,
                    content::HallTrade::Market => Trade::Market,
                };
                // (docks only where a lorry can turn before them)
                let hall = Hall::new(w, d, trade, id).yard(p.hall_yard.unwrap_or(procgen::industry::Side::Back)).apron(estate::apron(p, trade));
                let h = grid.min_height(x, y, f64::from(w) / 2.0, f64::from(d) / 2.0);
                keepout.add_polygon(&p.outline);
                let (dx, dy) = p.front();
                let mesh = procgen::industry::hall(&kit, seed, &hall);
                // the yard dresses itself at the hall's docks and gates
                hall_openings.insert(p.id, estate::Openings::from_hall(&mesh, trade, p.local((x, y))));
                if let Some((i, j)) = grid.cell_of(x, y) {
                    let at = frame.to_scene(x, y, h);
                    view.hall_places.push([at.x, at.z]);
                    let yaw = WorldFrame::facing(dx, dy).to_euler(EulerRot::YXZ).0;
                    code_houses
                        .entry((i / style.chunk_cells, j / style.chunk_cells))
                        .or_default()
                        .extend_placed(&mesh, &procgen::mesh::Place::at([at.x, at.y, at.z]).yaw(yaw));
                }
                view.halls += 1;
                spawned += 1;
                continue;
            }
        }
        // only landmarks still stand as a model
        let model = ty.models.get(id as usize % ty.models.len().max(1)).cloned();
        let (fw, fd) = (ty.footprint_m.0 as f32, ty.footprint_m.1 as f32);
        let plot = by_building.get(&id).copied();
        if plot.and_then(|p| p.house).is_some_and(|((x, y), _, _)| street.contains(x, y, 0.0)) {
            *in_street.entry("buildings").or_default() += 1;
        }
        if let Some(p) = plot {
            plot_wealth.insert(p.id, wealth_level(ty.wealth));
        }
        // On its plot the house stands at the plot's house place, front to the street.
        let ((x, y), rotation, (sx, sz)) = match plot.and_then(|p| Some((p, p.house?))) {
            Some((p, (centre, w, d))) => {
                let (dx, dy) = p.front();
                let fit = |want: f32, have: f32| (want / have.max(0.1)).clamp(0.75, 1.3);
                // row and corner houses fill their plot's width exactly
                let row = matches!(ty.form, content::BuildingForm::Row | content::BuildingForm::Corner);
                let scale = if row { (fit(w, fw), fit(d, fd)) } else { (1.0, 1.0) };
                (centre, WorldFrame::facing(dx, dy), scale)
            }
            None => {
                let pos = (b["x"].as_f64().unwrap_or(0.0), b["y"].as_f64().unwrap_or(0.0));
                let (dx, dy) = [(0.0, -1.0), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0)][id as usize % 4];
                (pos, WorldFrame::facing(dx, dy), (1.0, 1.0))
            }
        };
        // every building on a plot but a landmark is built by the kit
        if let Some((p, lot)) = plot.and_then(|p| Some((p, code_lot(ty, p, id, &style.code_houses)?))) {
            let ((x, y), _, _) = p.house.expect("code_lot needs a house place");
            // whole cells of the planet grid; the game's footprints should
            // already be, `code_houses_off_cells` counts those that were not
            let lot = on_cells(lot, &kit, p, &mut off_cells);
            let (w, d) = (lot.w, lot.d);
            let shop = lot.usage != procgen::building::Use::Home;
            let design = procgen::building::Design::roll(&kit, seed, &lot);
            let h = grid.min_height(x, y, f64::from(w) / 2.0, f64::from(d) / 2.0);
            keepout.add((x, y), f64::from(w.hypot(d)) / 2.0 + 1.0);
            let (dx, dy) = p.front();
            let (fx, fy) = (f64::from(dx), f64::from(dy));
            let (hw, hd) = (f64::from(w) / 2.0, f64::from(d) / 2.0);
            let corner = |u: f64, v: f64| (x + fy * u + fx * v, y - fx * u + fy * v);
            if shop {
                // tables, a board and potted plants before a shop, on the sidewalk
                let yaw = WorldFrame::facing(dx, dy).to_euler(EulerRot::YXZ).0;
                for (model, u, out, turn) in furniture::shop_front(&style.furniture.shop_front, seed, id, w) {
                    shop_fronts.push((model, corner(f64::from(u), hd + f64::from(out)), yaw + turn));
                }
            }
            if p.attached {
                footprints.insert(p.id, plots::Footprint { corners: [corner(-hw, -hd), corner(hw, -hd), corner(hw, hd), corner(-hw, hd)], centre: (x, y), base: h, height: design.wall_height() });
            }
            if let Some(gate) = design.passage_opening() {
                gates.insert(p.id, gate);
            }
            if let Some((i, j)) = grid.cell_of(x, y) {
                let at = frame.to_scene(x, y, h);
                let yaw = WorldFrame::facing(dx, dy).to_euler(EulerRot::YXZ).0;
                // drawn by distance: simplified from afar, in full near the
                // camera, where the main door is a part of its own
                house_lod.add((i / style.chunk_cells, j / style.chunk_cells), house_lod::Placed { design, building: Some(id), at, yaw });
            }
            code_count += 1;
            spawned += 1;
            continue;
        }
        let Some(model) = model else { continue };
        let h = grid.min_height(x, y, f64::from(fw * sx) / 2.0, f64::from(fd * sz) / 2.0);
        keepout.add((x, y), f64::from((fw * sx).hypot(fd * sz)) / 2.0 + 1.0);
        if let Some(p) = plot.filter(|p| p.attached) {
            let (dx, dy) = p.front();
            let (fx, fy) = (f64::from(dx), f64::from(dy));
            let (hw, hd) = (f64::from(fw * sx) / 2.0, f64::from(fd * sz) / 2.0);
            let corner = |u: f64, v: f64| (x + fy * u + fx * v, y - fx * u + fy * v);
            let height = world.resource::<models::ModelLibrary>().size(&model).map_or(fd, |s| s[1]);
            footprints.insert(
                p.id,
                plots::Footprint {
                    corners: [corner(-hw, -hd), corner(hw, -hd), corner(hw, hd), corner(-hw, hd)],
                    centre: (x, y),
                    base: h,
                    height,
                },
            );
        }
        let house = world.spawn((
            Transform::from_translation(frame.to_scene(x, y, h))
                .with_rotation(rotation)
                .with_scale(Vec3::new(sx, 1.0, sz)),
            Visibility::default(),
            WantsModel { id: model.clone() },
            Name::new(format!("building {id}")),
        )).id();
        // Open row end without a corner house: a firewall closes it, built
        // once the model is loaded, as high as the model's own side
        if let Some(p) = plot.filter(|p| p.attached && ty.form == content::BuildingForm::Row) {
            let sides: Vec<f32> = [(p.open_left, -1.0), (p.open_right, 1.0)].into_iter().filter(|s| s.0).map(|s| s.1).collect();
            if !sides.is_empty() {
                let colors = &style.plots.end_wall_colors;
                let facade = palette_index(&colors[id as usize % colors.len().max(1)]);
                world.entity_mut(house).insert(EndWalls { sides, w: fw, d: fd, facade });
            }
        }
        spawned += 1;
    }
    // sheds and rear houses at the back of the yards, built by the kit
    for p in plot_list.iter() {
        let Some((rear, (x, y), w, d)) = p.outbuilding else {
            continue;
        };
        if street.contains(x, y, f64::from(w.hypot(d)) / 2.0) {
            *in_street.entry("outbuildings").or_default() += 1;
            continue;
        }
        let key = p.id ^ 0x0b0b;
        let mesh = if rear {
            let wealth = plot_wealth.get(&p.id).copied().unwrap_or(0);
            let lot = procgen::building::Lot::new(w, d, procgen::building::Use::Home, wealth, key).storeys(style.code_houses.storeys.0);
            let lot = on_cells(lot, &kit, p, &mut off_cells);
            procgen::building::house(&kit, seed, &lot)
        } else {
            procgen::building::shed(&kit, seed, w, d, key)
        };
        let h = grid.min_height(x, y, f64::from(w) / 2.0, f64::from(d) / 2.0);
        keepout.add((x, y), f64::from(w.hypot(d)) / 2.0 + 0.5);
        if let Some((i, j)) = grid.cell_of(x, y) {
            let at = frame.to_scene(x, y, h);
            let (dx, dy) = p.front();
            let yaw = WorldFrame::facing(dx, dy).to_euler(EulerRot::YXZ).0;
            code_houses.entry((i / style.chunk_cells, j / style.chunk_cells)).or_default().extend_placed(&mesh, &procgen::mesh::Place::at([at.x, at.y, at.z]).yaw(yaw));
        }
        view.outbuildings += 1;
    }
    view.code_houses = code_count;
    view.code_houses_off_cells = off_cells.len();
    if !off_cells.is_empty() {
        warn!(system = "client", count = off_cells.len(), sizes = ?&off_cells[..off_cells.len().min(8)], "code houses not on whole grid cells");
    }
    world.insert_resource(house_lod);
    house_lod::spawn_simple(world);
    if !code_houses.is_empty() {
        let material = world.resource::<WorldMaterials>().road.clone();
        for (chunk, mesh) in code_houses {
            view.code_house_triangles += mesh.triangle_count();
            let mesh = world.resource_mut::<Assets<Mesh>>().add(streets::to_bevy(&mesh, &kit));
            world.spawn((Mesh3d(mesh), MeshMaterial3d(material.clone()), Transform::IDENTITY, Name::new(format!("code houses {chunk:?}"))));
        }
    }
    // Yards and fences on the plots, walls in the wedges of curved rows.
    let gardens_started = std::time::Instant::now();
    // cars and garden props of the yards, for the scatter
    let mut yard_models: Vec<(String, (f64, f64), f32)> = Vec::new();
    let housed: Vec<&plots::Plot> = plot_list.iter().filter(|p| p.house.is_some()).collect();
    // where the cars of a house without a stand of the game park: on its plot
    let mut car_places = parked::Places::default();
    for p in housed.iter() {
        let mut parts = plots::yard_with(&kit, seed, p, &style.plots, gates.get(&p.id).copied());
        if let Some(open) = hall_openings.get(&p.id) {
            view.estate += estate::dress(&kit, seed, p, &style.plots, open, &mut parts);
        }
        view.forecourts += parts.car_parks;
        view.stalls.0 += usize::from(p.stalls);
        view.stalls.1 += parts.stalls;
        view.drives += parts.drives;
        drape.put(grid, &frame, style.chunk_cells, p.centre, &parts.mesh, p.yaw());
        if let Some(building) = p.building {
            let places = parts.cars.iter().map(|&(at, turn)| {
                let (x, y) = p.face(at);
                Transform::from_translation(frame.to_scene(x, y, grid.height_at(x, y))).with_rotation(Quat::from_rotation_y(p.yaw() + turn))
            });
            car_places.by_building.insert(building, places.collect());
        }
        for (i, at, turn) in parts.props {
            yard_models.push((style.plots.garden_props[i].clone(), p.face(at), p.yaw() + turn));
        }
        for (model, at, turn) in parts.models {
            yard_models.push((model, p.face(at), p.yaw() + turn));
        }
        for (at, i) in parts.trees {
            let model = &style.plots.park_trees[i % style.plots.park_trees.len().max(1)];
            yard_models.push((model.clone(), p.face(at), i as f32 * 1.3));
        }
        if !p.yard.green() {
            keepout.add_polygon(&p.outline);
        }
    }
    // land left over in a trade or industrial estate is a green strip
    let estate_blocks: HashSet<u64> = link.query("city.blocks", &json!({"city": link.city})).ok().and_then(|v| {
        Some(v["blocks"].as_array()?.iter().filter(|b| matches!(b["zone"].as_str(), Some("trade" | "industry"))).filter_map(|b| b["id"].as_u64()).collect())
    }).unwrap_or_default();
    for p in plot_list.iter().filter(|p| p.house.is_none() && p.block.is_some_and(|b| estate_blocks.contains(&b))) {
        let mut parts = plots::YardParts::default();
        if estate::green_strip(&kit, p, &mut parts) {
            view.estate.green += 1;
            drape.put(grid, &frame, style.chunk_cells, p.centre, &parts.mesh, p.yaw());
            for (at, i) in parts.trees {
                let model = &style.plots.park_trees[i % style.plots.park_trees.len().max(1)];
                yard_models.push((model.clone(), p.face(at), i as f32 * 1.3));
            }
        }
    }
    // the parking stands of the game: in the street's bays, car parks, garages
    let game_stands = parked::stands(&link.query("city.parking", &json!({"city": link.city})).unwrap_or_default());
    let road_lift = style.road_lift_m + kit.num("road.surface_height");
    let mut stand_at: HashMap<u64, Transform> = HashMap::new();
    // cars in the street's bays stand where the game says; on car parks
    // they keep the places the yards draw until those follow the game's stalls
    for s in game_stands.iter().filter(|s| parked::DRAWN_KINDS.contains(&s.kind.as_str())) {
        let at = frame.to_scene(s.at.0, s.at.1, grid.height_at(s.at.0, s.at.1) + road_lift);
        stand_at.insert(s.id, Transform::from_translation(at).with_rotation(Quat::from_rotation_y(parked::stand_yaw(s.heading_deg))));
    }
    let car_length = content.balance.traffic.car_length_dm as f32 / 10.0;
    let yard_places: Vec<[f32; 2]> = car_places.by_building.values().flatten().map(|t| [t.translation.x, t.translation.z]).collect();
    view.parking = parking_check(&game_stands, &stand_at, view.unpainted_stands, &view.asphalt, &yard_places, frame, [car_length, 2.0 * style.car_half_width_m]);
    world.insert_resource(parked::ParkedCars::new(car_places, stand_at));
    for (i, mesh) in plots::fences(&kit, seed, &housed, style.plots.hedge_percent) {
        drape.put(grid, &frame, style.chunk_cells, housed[i].centre, &mesh, housed[i].yaw());
    }
    let mut wedges = procgen::Mesh::new();
    let colors = &style.plots.end_wall_colors;
    for p in plot_list.iter().filter(|p| p.attached) {
        let (Some(a), Some(b)) = (footprints.get(&p.id), p.right.and_then(|r| footprints.get(&r))) else {
            continue;
        };
        let Some(gap) = plots::wedge(a, b, style.plots.wedge_max_m) else {
            continue;
        };
        let base = a.base.min(b.base);
        let height = a.height.min(b.height) * style.plots.end_wall_eave + a.base.max(b.base) - base;
        let o = frame.to_scene(gap[0].0, gap[0].1, 0.0);
        let pts: Vec<[f32; 2]> = gap
            .iter()
            .map(|&(x, y)| {
                let s = frame.to_scene(x, y, 0.0);
                [s.x - o.x, s.z - o.z]
            })
            .collect();
        let facade = palette_index(&colors[p.id as usize % colors.len().max(1)]);
        wedges.extend_placed(&procgen::town::gap_filler(&kit, &pts, height, facade), &procgen::mesh::Place::at([o.x, base, o.z]));
    }
    if !wedges.is_empty() {
        let mesh = world.resource_mut::<Assets<Mesh>>().add(streets::to_bevy(&wedges, &kit));
        let material = world.resource::<WorldMaterials>().road.clone();
        world.spawn((Mesh3d(mesh), MeshMaterial3d(material), Transform::IDENTITY, Name::new("row wedges")));
    }
    // Blocks without houses: market, parks, greens.
    let mut park_trees = Vec::new();
    let fountain = view.net.square.map(|(c, _)| c);
    let block_list = blocks::Block::list(&link.query("city.blocks", &json!({"city": link.city})).unwrap_or_default());
    // only plots with a house keep the meadow and its trees out: an empty
    // plot (reserve) is part of the block's green inside
    let lots: Vec<Vec<(f64, f64)>> = plot_list.iter().filter(|p| p.house.is_some()).map(|p| p.outline.clone()).collect();
    for (n, block) in block_list.iter().enumerate() {
        // the outline follows the street edges, also round a bend that
        // cuts a corner of the block
        let mut block = block.clone();
        let ring: Vec<[f32; 2]> = poly::densify_ring(&block.outline, BLOCK_EDGE_STEP_M)
            .into_iter()
            .map(|(x, y)| {
                let s = frame.to_scene(x, y, 0.0);
                [s.x, s.z]
            })
            .collect();
        let inside = poly::centroid(&ring);
        let margin = if block.kind == blocks::Kind::Market { style.plots.market_inset_m } else { style.plots.block_inset_m };
        let pushed: Vec<[f32; 2]> = ring.iter().map(|&p| view.asphalt.push_out(p, inside, margin)).collect();
        block.outline = poly::unfold_ring(&pushed, BLOCK_MIN_EDGE_M, BLOCK_MAX_TURN_DEG)
            .into_iter()
            .map(|[px, pz]| frame.to_face(Vec3::new(px, 0.0, pz)))
            .collect();
        let block = &block;
        let parts = blocks::build(&kit, seed, block, n as u64, &style.plots, fountain, &lots);
        // gardens sit a little above the ground, streets and their
        // sidewalks higher: a square paved over sidewalks is raised to the
        // streets' level, or the sidewalks show through it in streaks
        let raise = if block.kind == blocks::Kind::Market { style.road_lift_m - style.plots.garden_lift_m } else { 0.0 };
        if !parts.mesh.is_empty() {
            let mut mesh = procgen::Mesh::default();
            mesh.extend_placed(&parts.mesh, &procgen::mesh::Place::at([0.0, raise, 0.0]));
            drape.put(grid, &frame, style.chunk_cells, block.anchor(), &mesh, 0.0);
        }
        keepout.add_polygon(&parts.keepout);
        for (at, i) in parts.trees {
            let model = &style.plots.park_trees[i % style.plots.park_trees.len().max(1)];
            park_trees.push((model.clone(), at, i as f32 * 1.3));
        }
        let lift = if block.kind == blocks::Kind::Market { kit.num("road.curb_height") + style.road_lift_m } else { 0.0 };
        for (prop, (x, y), yaw) in parts.props {
            if street.contains(x, y, clear) {
                *in_street.entry("block_props").or_default() += 1;
                continue;
            }
            world.spawn((
                Transform::from_translation(frame.to_scene(x, y, grid.height_at(x, y) + lift)).with_rotation(Quat::from_rotation_y(yaw)),
                Visibility::default(),
                WantsModel { id: prop },
                Name::new(format!("block {n}")),
            ));
        }
    }
    view.gardens = drape.finish(&kit, grid, &frame, style.plots.garden_lift_m);
    debug!(
        system = "client",
        blocks = block_list.len(),
        ms = gardens_started.elapsed().as_secs_f64() * 1000.0,
        "yards, fences and blocks built"
    );
    debug!(buildings = spawned, "buildings placed");

    // Scatter objects of the whole area, in squares the query allows.
    let mut scatter = models::StaticInstances::default();
    for (model, at) in std::mem::take(&mut view.street_props) {
        scatter.by_model.entry(model).or_default().push(at);
    }
    // advertising columns and poster boards: one entity each, so that a
    // firm's poster can go up on it later
    let posters = kit.colors("street.posters").to_vec();
    let material = world.resource::<WorldMaterials>().road.clone();
    for (n, (item, at)) in std::mem::take(&mut view.adverts).into_iter().enumerate() {
        let poster = posters[(item.pick % posters.len().max(1) as u64) as usize];
        let board = item.piece == furniture::Piece::Billboard;
        let mesh = if board { procgen::town::billboard(&kit, poster) } else { procgen::town::ad_column(&kit, poster) };
        let mesh = world.resource_mut::<Assets<Mesh>>().add(streets::to_bevy(&mesh, &kit));
        world.spawn((
            Mesh3d(mesh),
            MeshMaterial3d(material.clone()),
            Transform::from_translation(at).with_rotation(Quat::from_rotation_y(item.yaw)),
            furniture::Advert { id: n as u32, board },
            Name::new(if board { "poster board" } else { "advertising column" }),
        ));
    }
    signals::spawn(world, link, std::mem::take(&mut view.signal_heads), frame, &style.signals, style.view_ranges.tag("street_furniture", viewrange::Step::Whole));
    let trees = park_trees.len();
    for (n, (model, (x, y), rot)) in park_trees.into_iter().chain(yard_models).enumerate() {
        if street.contains(x, y, clear) {
            *in_street.entry(if n < trees { "park_trees" } else { "yard_models" }).or_default() += 1;
            continue;
        }
        scatter.by_model.entry(model).or_default().push(
            Transform::from_translation(frame.to_scene(x, y, grid.height_at(x, y)))
                .with_rotation(Quat::from_rotation_y(rot)),
        );
    }
    // (these stand in the street's space on purpose: on the sidewalk)
    let walk_lift = kit.num("road.curb_height");
    for (model, (x, y), rot) in shop_fronts {
        scatter.by_model.entry(model).or_default().push(
            Transform::from_translation(frame.to_scene(x, y, grid.height_at(x, y) + walk_lift)).with_rotation(Quat::from_rotation_y(rot)),
        );
    }
    let flowers = std::mem::take(&mut view.flowers);
    scatter.tinted.insert(cover::flower_model().to_owned(), flowers);
    // Only within the scatter radius of the centre: nothing is shown further out.
    let reach = style.scatter_radius_m.ceil() as i64;
    let (ax0, ay0) = (grid.x0.max(frame.cx - reach), grid.y0.max(frame.cy - reach));
    let ax1 = (grid.x0 + grid.cells_x() as i64 * grid.step).min(frame.cx + reach);
    let ay1 = (grid.y0 + grid.cells_y() as i64 * grid.step).min(frame.cy + reach);
    let tile = 2000;
    let mut items = 0usize;
    let mut y0 = ay0;
    while y0 < ay1 {
        let mut x0 = ax0;
        while x0 < ax1 {
            let w = tile.min(ax1 - x0);
            let h = tile.min(ay1 - y0);
            let r = link.query(
                "terrain.scatter",
                &json!({"face": frame.face, "x": x0, "y": y0, "w": w, "h": h}),
            );
            match r {
                Ok(v) => {
                    for it in v["items"].as_array().into_iter().flatten() {
                        let x = it["x_dm"].as_f64().unwrap_or(0.0) / 10.0;
                        let y = it["y_dm"].as_f64().unwrap_or(0.0) / 10.0;
                        if view.roads.contains_point(grid, x, y) || grid.is_water(x, y) || keepout.contains(x, y) {
                            continue;
                        }
                        if street.contains(x, y, clear) {
                            *in_street.entry("scatter").or_default() += 1;
                            continue;
                        }
                        // nature of the old model set is drawn by its code-built stand-in
                        let model = style.swapped(it["model"].as_str().unwrap_or_default(), items as u64);
                        let model = model.as_str();
                        let r = ((x - frame.cx as f64).hypot(y - frame.cy as f64)) as f32;
                        let small = style.scatter_small.iter().any(|p| model.starts_with(p.as_str()));
                        if r > style.scatter_radius_m || (small && r > style.scatter_small_radius_m) {
                            continue;
                        }
                        let rot = (it["rot_deg"].as_f64().unwrap_or(0.0) as f32).to_radians();
                        scatter.by_model.entry(model.to_owned()).or_default().push(
                            Transform::from_translation(frame.to_scene(x, y, grid.height_at(x, y)))
                                .with_rotation(Quat::from_rotation_y(rot)),
                        );
                        items += 1;
                    }
                }
                Err(err) => warn!(system = "client", code = "E-CLIENT-0014", error = %err, "scatter query failed"),
            }
            x0 += tile;
        }
        y0 += tile;
    }
    world.insert_resource(scatter);
    if in_street.get("buildings").is_some_and(|&n| n > 0) {
        debug!(system = "client", in_street = ?in_street, "houses stand in a street's space");
    }
    view.in_street = in_street;
    world.insert_resource(house_boxes(&plot_list, frame, grid, &style.selection));
    items
}

/// `view.lod`: what the camera draws of each class of `view_ranges`.
pub fn view_lod(world: &mut World) -> Option<Value> {
    let ranges = world.get_resource::<WorldStyle>()?.view_ranges.clone();
    let cam = camera::state(world)?;
    let mut v = ranges.tally(world);
    v["distance_m"] = cam["distance_m"].clone();
    v["band"] = cam["band"].clone();
    Some(v)
}

/// Boxes of the houses on the plots for picking and outlining
/// (`select::Houses`): the house the game gives, else the whole plot (a
/// hall's yard is picked with it); storeys give the height.
fn house_boxes(plots: &[plots::Plot], frame: WorldFrame, grid: &HeightGrid, s: &style::SelectionStyle) -> select::Houses {
    select::Houses(
        plots
            .iter()
            .filter_map(|p| {
                let building = p.building?;
                let (centre, w, d) = p.house.unwrap_or((p.centre, p.width, p.depth));
                let height = if p.storeys == 0 { s.hall_m } else { f32::from(p.storeys) * s.storey_m + s.roof_m };
                Some(select::HouseBox {
                    building,
                    base: frame.to_scene(centre.0, centre.1, grid.height_at(centre.0, centre.1)),
                    half: Vec2::new(w * 0.5, d * 0.5),
                    yaw: p.yaw(),
                    height,
                })
            })
            .collect(),
    )
}

/// Runs the game at normal speed and collects the events of this frame.
fn advance_sim(time: Res<Time>, mut link: ResMut<GameLink>, mut events: ResMut<SimEvents>) {
    events.0.clear();
    if link.paused {
        return;
    }
    let total = link.fraction + time.delta_secs() * link.ticks_per_second;
    // Never more than two seconds of game at once (window dragged, debugger).
    let ticks = (total.floor() as u64).min(link.ticks_per_second as u64 * 2);
    link.fraction = total.fract();
    if ticks > 0 {
        let advance = link.session.advance(ticks);
        for v in &advance.violations {
            error!(system = "client", code = "E-CLIENT-0015", violation = ?v, "self-check failed while viewing");
        }
        events.0 = advance.events;
    }
}

/// Builds a few terrain chunks per frame, nearest to the centre first.
#[allow(clippy::too_many_arguments)]
fn build_chunks(
    mut commands: Commands,
    mut view: ResMut<CityView>,
    grid: Res<HeightGrid>,
    frame: Res<WorldFrame>,
    style: Res<WorldStyle>,
    mut materials: ResMut<WorldMaterials>,
    night: Res<daylight::NightMaterials>,
    build: Res<build_grid::BuildMode>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut standard: ResMut<Assets<StandardMaterial>>,
) {
    let n = style.chunk_cells;
    // the pattern materials need the kit, which arrives with the city
    if materials.patterns.is_empty() && !view.chunk_queue.is_empty() {
        materials.patterns = streets::pattern_materials(&view.kit, &mut images, &mut standard, ROAD_ROUGHNESS);
    }
    for _ in 0..style.chunks_per_frame {
        let Some((ci, cj)) = view.chunk_queue.pop() else {
            return;
        };
        let rect = (ci * n, cj * n, (ci + 1) * n, (cj + 1) * n);
        let ground = meshes.add(terrain::terrain_mesh(&grid, &frame, rect, -style.sea.deep_m));
        let mut chunk = commands.spawn((
            Mesh3d(ground.clone()),
            MeshMaterial3d(materials.terrain.clone()),
            Transform::IDENTITY,
            Name::new(format!("terrain {ci},{cj}")),
        ));
        chunk.with_child(build_grid::overlay_bundle(ground, materials.grid.clone(), &style, build.on));
        for (pattern, road) in view.streets.remove(&(ci, cj)).unwrap_or_default() {
            chunk.with_child((Mesh3d(meshes.add(road)), MeshMaterial3d(materials.surface(pattern))));
        }
        if let Some(glow) = view.lamp_glow.remove(&(ci, cj)) {
            chunk.with_child((Mesh3d(meshes.add(glow)), MeshMaterial3d(night.glow.clone())));
        }
        if let Some(points) = view.lamp_lights.remove(&(ci, cj)) {
            let pools = streets::light_pools(&points, style.daylight.pool_radius_m, |x, z| {
                let (fx, fy) = frame.to_face(Vec3::new(x, 0.0, z));
                grid.height_at(fx, fy)
            });
            chunk.with_child((
                Mesh3d(meshes.add(pools)),
                MeshMaterial3d(night.pool.clone()),
                bevy::light::NotShadowCaster,
                bevy::light::NotShadowReceiver,
            ));
        }
        for (pattern, garden) in view.gardens.remove(&(ci, cj)).unwrap_or_default() {
            chunk.with_child((Mesh3d(meshes.add(garden)), MeshMaterial3d(materials.surface(pattern))));
        }
        if let Some(cover) = view.cover.remove(&(ci, cj)) {
            chunk.with_child((
                Mesh3d(meshes.add(cover)),
                MeshMaterial3d(materials.road.clone()),
                bevy::light::NotShadowCaster,
            ));
        }
        if let Some(water) = terrain::water_mesh(&grid, &frame, style.water_fill_m, rect) {
            chunk.with_child((
                Mesh3d(meshes.add(water)),
                MeshMaterial3d(materials.water.clone()),
                bevy::light::NotShadowCaster,
            ));
        }
        view.chunks_built += 1;
    }
}

/// Lets the river texture drift.
fn flow_water(
    time: Res<Time>,
    style: Res<WorldStyle>,
    materials: Res<WorldMaterials>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    if let Some(mut m) = mats.get_mut(&materials.water) {
        let t = time.elapsed_secs() * style.water_flow_m_per_s / style.terrain_tile_m;
        m.uv_transform = Affine2::from_scale_angle_translation(
            Vec2::splat(1.0 / style.terrain_tile_m),
            0.0,
            Vec2::new(t, t * 0.35),
        );
    }
}

/// State of the world view for the test interface (`world.stats`).
pub fn stats(world: &mut World) -> Value {
    let selection = select::stats(world);
    let globe = globe_view::state(world);
    let cloud_layer = clouds::state(world);
    let Some(view) = world.get_resource::<CityView>() else {
        return json!({"active": false});
    };
    let chunks_pending = view.chunk_queue.len();
    let view_json = json!({
        "city": view.name,
        "buildings": view.buildings.len(),
        "scatter_items": view.scatter_items,
        "street_props": view.furniture_placed.0,
        "advert_spaces": view.furniture_placed.1,
        "plots_with_drive": view.plot_access.0,
        "plots_with_gateway": view.plot_access.1,
        "end_walls": view.end_walls,
        "code_houses": view.code_houses,
        "hall_triangles": view.code_house_triangles,
        "house_detail": world.get_resource::<house_lod::HouseLod>().map(house_lod::HouseLod::stats),
        "code_houses_off_cells": view.code_houses_off_cells,
        "outbuildings": view.outbuildings,
        "ground_trades": view.ground_trades,
        "halls": view.halls,
        "estate": {
            "fences": view.estate.fences,
            "gates": view.estate.gates,
            "trucks": view.estate.trucks,
            "trailers": view.estate.trailers,
            "props": view.estate.props,
            "green": view.estate.green,
            "halls_at": view.hall_places,
        },
        "forecourts": view.forecourts,
        "stalls": {"wanted": view.stalls.0, "drawn": view.stalls.1, "drives": view.drives},
        "in_street": view.in_street,
        "lamps_dropped": view.lamps_dropped,
        "dead_ends": view.dead_ends,
        "street_overlaps": view.street_overlaps,
        "sharp_junctions": view.sharp_junctions,
        "junction_stubs": view.junction_stubs,
        "parking": view.parking,
        "build": build_grid::state(world),
        "selection": selection,
        "globe": globe,
        "signals": world.get_resource::<signals::SignalStats>().map(|s| json!({"drawn": s.drawn, "following": s.following, "junctions": s.junctions})),
        "cover_pieces": view.cover_pieces,
        "chunks_built": view.chunks_built,
        "chunks_total": view.chunks_total,
        "setup_ms": view.setup_ms,
        "extent_m": view.extent_m,
    });
    let lib = world.resource::<ModelLibrary>();
    let (models_ready, models_loading) = (lib.ready(), lib.loading());
    let waiting = world
        .query_filtered::<(), (With<WantsModel>, Without<models::ModelSpawned>)>()
        .iter(world)
        .count()
        + world
            .get_resource::<models::StaticInstances>()
            .map_or(0, models::StaticInstances::waiting);
    let modes = agents::count_by_mode(world.query::<&agents::Traveller>().iter(world));
    let figures = anim::stats(world);
    let house_doors = house_doors::stats(world);
    let lanes = lane_check(world);
    let tr = world.resource::<agents::Travellers>();
    let (seen, dropped, riders, adopted) = (tr.departures_seen, tr.dropped_over_limit, tr.bus_riders, tr.adopted_count);
    let link = world.resource::<GameLink>();
    let local_time = json!({"utc_offset_minutes": link.utc_offset_minutes, "hour": link.hour()});
    let parked_cars = world.get_resource::<parked::ParkedCars>().map(|p| json!({"parked": p.parked(), "on_stands": p.on_stands, "in_garages": p.in_garages, "without_place": p.unplaced}));
    let perf = link.session.perf_stats();
    let time = link.query("world.summary", &json!({})).unwrap_or_default();
    let entities = world.entities().count_spawned();
    let ships = sea::ship_stats(world);
    let adverts = {
        let mut q = world.query::<&furniture::Advert>();
        let all: Vec<_> = q.iter(world).map(|a| (a.id, a.board)).collect();
        json!({"columns": all.iter().filter(|a| !a.1).count(), "boards": all.iter().filter(|a| a.1).count(), "ids": all.len()})
    };
    let sea_json = world.get_resource::<sea::Sea>().map(|s| sea::stats(s, ships));
    let grid = world.resource::<HeightGrid>();
    let terrain = json!({"step_m": grid.step, "cells_x": grid.cells_x(), "cells_y": grid.cells_y()});
    json!({
        "active": true,
        "sea": sea_json,
        "clouds": cloud_layer,
        "terrain": terrain,
        "view": view_json,
        "models": {"ready": models_ready, "loading": models_loading, "instances_waiting": waiting},
        "travellers": {"walk": modes[0], "bus": modes[1], "car": modes[2], "departures_seen": seen, "dropped_over_limit": dropped, "bus_riders": riders, "adopted_at_start": adopted},
        "figures": figures,
        "house_doors": house_doors,
        "daylight": daylight::state(world),
        "adverts": adverts,
        "local_time": local_time,
        "cars": parked_cars,
        "lanes": lanes,
        "sim": {"tick": perf.tick, "mean_tick_ms": perf.mean_tick_ms, "max_tick_ms": perf.max_tick_ms, "day": time["day"], "hour": time["hour"], "minute": time["minute"]},
        "entities": entities,
        "ready": chunks_pending == 0 && models_loading == 0 && waiting == 0,
    })
}

/// Longest side (m) of a block outline before it is fitted to the streets.
const BLOCK_EDGE_STEP_M: f64 = 2.0;
/// Shortest side (m) and sharpest turn (degrees) of a block outline fitted
/// to the streets; closer points and sharper turns are folds of the fit.
const BLOCK_MIN_EDGE_M: f32 = 0.5;
const BLOCK_MAX_TURN_DEG: f32 = 120.0;

/// Checks the planned drives of the cars on the streets (`car.trip`)
/// against the asphalt the view draws: every point of every lane and
/// junction piece, how many lie more than `LANE_TOLERANCE_M` off it, and
/// the worst one.
fn lane_check(world: &mut World) -> Value {
    const LANE_TOLERANCE_M: f32 = 0.3;
    let travellers: Vec<_> = world.query::<&agents::Traveller>().iter(world).filter_map(|t| t.trip.clone()).collect();
    let driven: Vec<(Vec<(f64, f64)>, bool)> = world
        .query::<&agents::Traveller>()
        .iter(world)
        .filter(|t| t.trip.is_none() && t.mode != protocol::TravelMode::Walk)
        .map(|t| (t.path.clone(), t.mode == protocol::TravelMode::Bus))
        .collect();
    let Some(view) = world.get_resource::<CityView>() else {
        return json!(null);
    };
    let frame = *world.resource::<WorldFrame>();
    let (mut trips, mut points, mut off) = (0usize, 0usize, 0usize);
    let mut worst: (f32, [f64; 2]) = (0.0, [0.0; 2]);
    for trip in &travellers {
        trips += 1;
        for piece in trip.pieces.iter().filter(|p| p.speed.is_some()) {
            for &(x, y) in &piece.points {
                let s = frame.to_scene(x, y, 0.0);
                let d = view.asphalt.off([s.x, s.z]);
                points += 1;
                if d > LANE_TOLERANCE_M {
                    off += 1;
                }
                if d > worst.0 {
                    worst = (d, [x, y]);
                }
            }
        }
    }
    // vehicles without a plan (buses): both sides of the vehicle on the asphalt
    let style = world.resource::<WorldStyle>();
    let (mut paths, mut sides, mut sides_off) = (0usize, 0usize, 0usize);
    let mut side_worst: (f32, [f64; 2]) = (0.0, [0.0; 2]);
    for (path, half) in &driven {
        let half = if *half { style.bus_half_width_m } else { style.car_half_width_m };
        paths += 1;
        for w in path.windows(2) {
            let (dx, dy) = (w[1].0 - w[0].0, w[1].1 - w[0].1);
            let l = dx.hypot(dy);
            if l < 1e-6 {
                continue;
            }
            let (rx, ry) = (dy / l * f64::from(half), -dx / l * f64::from(half));
            for (x, y) in [(w[0].0 + rx, w[0].1 + ry), (w[0].0 - rx, w[0].1 - ry)] {
                let s = frame.to_scene(x, y, 0.0);
                let d = view.asphalt.off([s.x, s.z]);
                sides += 1;
                if d > LANE_TOLERANCE_M {
                    sides_off += 1;
                }
                if d > side_worst.0 {
                    side_worst = (d, [f64::from(s.x), f64::from(s.z)]);
                }
            }
        }
    }
    json!({
        "trips": trips, "points": points, "off_asphalt": off, "worst_off_m": worst.0, "worst_at": worst.1,
        "paths": {"vehicles": paths, "sides": sides, "off_asphalt": sides_off, "worst_off_m": side_worst.0, "worst_at_scene": side_worst.1},
    })
}

/// Pause or resume the game clock of the view (client command `world.pause`).
pub fn set_paused(world: &mut World, paused: bool) -> Value {
    match world.get_resource_mut::<GameLink>() {
        Some(mut link) => {
            link.paused = paused;
            json!({"paused": paused})
        }
        None => json!({"active": false}),
    }
}

/// Firewalls still to build at the open ends of a row house.
#[derive(Component)]
pub struct EndWalls {
    /// +1 left, -1 right seen from the house.
    sides: Vec<f32>,
    w: f32,
    d: f32,
    facade: u8,
}

/// Builds the firewalls of row houses whose model has arrived, along the
/// model's own side outline.
fn build_end_walls(
    mut commands: Commands,
    houses: Query<(Entity, &WantsModel, &EndWalls), With<models::ModelSpawned>>,
    library: Res<models::ModelLibrary>,
    mut meshes: ResMut<Assets<Mesh>>,
    style: Res<WorldStyle>,
    view: Option<ResMut<CityView>>,
    materials: Option<Res<WorldMaterials>>,
) {
    let (Some(mut view), Some(materials)) = (view, materials) else {
        return;
    };
    for (entity, want, walls) in &houses {
        let Some(model) = library.get(&want.id) else {
            commands.entity(entity).remove::<EndWalls>();
            continue;
        };
        let mut points: Vec<[f32; 3]> = Vec::new();
        for part in &model.parts {
            let Some(positions) = meshes.get(&part.mesh).and_then(|m| m.attribute(Mesh::ATTRIBUTE_POSITION)).and_then(|a| a.as_float3()) else {
                continue;
            };
            points.extend(positions.iter().map(|q| part.transform.transform_point(Vec3::from(*q)).to_array()));
        }
        let s = &style.plots;
        let mut wall = procgen::Mesh::new();
        for &side in &walls.sides {
            if let Some(profile) = plots::side_profile(&points, walls.w, walls.d, side, s.end_wall_tolerance_m, s.end_wall_step_m) {
                wall.extend(&plots::end_wall(&view.kit, &plots::EndWall { w: walls.w, profile, side, thickness: s.end_wall_m, facade: walls.facade }));
            }
        }
        commands.entity(entity).remove::<EndWalls>();
        if wall.is_empty() {
            continue;
        }
        let mesh = meshes.add(streets::to_bevy(&wall, &view.kit));
        view.end_walls += 1;
        commands.entity(entity).with_child((Mesh3d(mesh), MeshMaterial3d(materials.road.clone())));
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    fn row_type() -> content::Building {
        ron::from_str(r#"Building(id: "home_row_mid_8", name_key: "x", kind: Home, residents: 5, jobs: 0, footprint_m: (8, 12), wealth: Some(Mid), models: ["m"], form: Row)"#).unwrap()
    }

    fn row_plot() -> plots::Plot {
        plots::Plot { attached: true, house: Some(((0.0, 0.0), 8.0, 12.0)), ..Default::default() }
    }

    #[test]
    fn contact_shadows_are_traced_only_near_the_ground() {
        let mut style = WorldStyle::builtin().unwrap();
        assert!(contact_shadows_at(&style, 40.0));
        assert!(!contact_shadows_at(&style, style.contact_shadows_until_m + 1.0));
        style.contact_shadows = None;
        assert!(!contact_shadows_at(&style, 40.0));
    }

    #[test]
    fn code_houses_stand_on_whole_grid_cells_and_odd_sizes_are_counted() {
        let kit = procgen::Kit::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap();
        let mut off = Vec::new();
        let lot = procgen::building::Lot::new(8.0, 12.0, procgen::building::Use::Home, 1, 7);
        let p = row_plot();
        assert_eq!(on_cells(lot, &kit, &p, &mut off), lot);
        assert!(off.is_empty());
        let odd = procgen::building::Lot::new(9.2, 11.1, procgen::building::Use::Home, 1, 7);
        // a plot turned to a diagonal keeps its house's true length
        let turned = plots::Plot { front_deg: 315.0, ..row_plot() };
        assert_eq!(on_cells(odd, &kit, &turned, &mut off), odd);
        assert!(off.is_empty());
        let odd = on_cells(odd, &kit, &p, &mut off);
        assert_eq!((odd.w, odd.d, off), (10.0, 12.0, vec![(9.2, 11.1)]));
    }

    #[test]
    fn a_code_house_opens_the_side_where_the_plot_has_no_neighbour() {
        let all = style::CodeHouses { m2_per_resident: [34.0, 50.0, 90.0], storeys: (2, 5) };
        // the plot's left neighbour (seen from the street) is the kit's -X side
        let mut p = row_plot();
        p.open_left = true;
        let lot = code_lot(&row_type(), &p, 7, &all).unwrap();
        assert!(lot.open_right && !lot.open_left);
        p.open_left = false;
        p.open_right = true;
        let lot = code_lot(&row_type(), &p, 7, &all).unwrap();
        assert!(lot.open_left && !lot.open_right);
        // storeys from residents over the footprint: 5 · 50 m² over 96 m²
        assert_eq!(lot.storeys, Some(3));
        assert!(!lot.street_left && !lot.street_right);
        p.street_right = true;
        let lot = code_lot(&row_type(), &p, 7, &all).unwrap();
        assert!(lot.street_left && !lot.street_right, "a side onto a street gets a second front");
        // every house is the kit's: inside a row, and standing free, where
        // the kit rolls the storeys of a detached house itself
        p.open_right = false;
        assert!(code_lot(&row_type(), &p, 7, &all).is_some());
        let flats: content::Building = ron::from_str(r#"Building(id: "home_apartment", name_key: "x", kind: Home, residents: 24, jobs: 0, footprint_m: (12, 12), wealth: Some(Poor), models: ["m"])"#).unwrap();
        p.attached = false;
        let free = code_lot(&flats, &p, 7, &all).expect("a free-standing home is the kit's too");
        assert!(free.storeys.is_none() && free.open_left && free.open_right);
        // a shop is a shop, an office has floors above an open ground floor
        let shop: content::Building = ron::from_str(r#"Building(id: "shop", name_key: "x", kind: Shop, residents: 0, jobs: 4, footprint_m: (8, 8), models: [])"#).unwrap();
        assert_eq!(code_lot(&shop, &p, 7, &all).unwrap().usage, procgen::building::Use::Shop);
        let office = content::Building { kind: content::BuildingKind::Workplace, ..shop.clone() };
        assert_eq!(code_lot(&office, &p, 7, &all).unwrap().usage, procgen::building::Use::HomeShop);
        // a landmark keeps its own model
        let hall = content::Building { form: content::BuildingForm::Landmark, ..shop };
        assert!(code_lot(&hall, &p, 7, &all).is_none());
        // a shop on the ground floor of a house: flats above a shop, with
        // the game's storeys
        p.attached = true;
        p.ground_building = Some(99);
        p.storeys = 4;
        let lot = code_lot(&flats, &p, 7, &all).unwrap();
        assert_eq!(lot.usage, procgen::building::Use::HomeShop);
        assert_eq!(lot.storeys, Some(4));
    }
}
