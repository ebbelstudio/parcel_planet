//! Control port of `pp-client` (developer mode, localhost only): the same JSON-RPC interface
//! as `pp-headless`, plus the methods that need a window: `ui.tree`, `ui.click`, `ui.hover`,
//! `ui.type`, `ui.set_value`, `camera.set`, `screenshot`, `frames.wait`.
//!
//! Requests are handled once per frame on the main thread, with full access to the `World`.
//! UI inputs and screenshots take effect a few frames later; their answer is sent only then,
//! so that the next request already sees the result.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use bevy::window::PrimaryWindow;
use control::methods::{Empty, mount_telemetry};
use control::rpc::{Incoming, Response, parse_line};
use control::transport::Message;
use control::{Inbox, Request, Router, RpcError};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use telemetry::{CrashReporter, Telemetry};
use ui_kit::UiInput;
use ui_kit::widgets::UiInputMsg;
use ui_kit::widgets::tree::ui_tree;

/// Frames an input needs until its effect shows in the UI tree.
const INPUT_SETTLE_FRAMES: u32 = 3;
/// Frames before a screenshot by default, so that layout and fonts have settled.
const SCREENSHOT_SETTLE_FRAMES: u32 = 2;
/// A screenshot that has not arrived after this many frames is reported as failed.
const SCREENSHOT_TIMEOUT_FRAMES: u32 = 600;
/// Frames used for the frame time statistics in `perf.stats`.
const FRAME_WINDOW: usize = 600;
const MAX_WAIT_FRAMES: u32 = 10_000;

/// Methods answered only after some frames. They work only as single requests.
const DEFERRED: [&str; 6] = [
    "ui.click",
    "ui.hover",
    "ui.type",
    "ui.set_value",
    "frames.wait",
    "screenshot",
];
/// Camera presets of the spec. `city_overview`, `street`, `city_low` and `harbour` work in the
/// world view, `ui_gallery` in the gallery; the rest come with their views.
const CAMERA_PRESETS: [&str; 8] = [
    "globe",
    "city_overview",
    "street",
    "city_low",
    "harbour",
    "sorting_center",
    "vehicle_interior",
    "ui_gallery",
];

pub struct ControlPlugin {
    pub port: u16,
    pub telemetry: Telemetry,
    pub reporter: Arc<CrashReporter>,
}

impl Plugin for ControlPlugin {
    fn build(&self, app: &mut App) {
        let mut inbox = Inbox::new();
        match inbox.listen(self.port) {
            Ok(addr) => eprintln!("pp-client control port {addr}"),
            Err(err) => {
                error!(system = "rpc", code = "E-RPC-0007", port = self.port, error = %err, "control port failed");
                return;
            }
        }
        inbox.seal();
        let state = ControlState {
            inbox,
            router: router(&self.telemetry, Arc::clone(&self.reporter)),
            pending: Vec::new(),
        };
        app.insert_non_send(state)
            .insert_resource(FrameStats::default())
            .add_systems(Last, run_control);
    }
}

struct ControlState {
    inbox: Inbox,
    router: Router<World>,
    pending: Vec<Pending>,
}

struct Pending {
    message: Message,
    id: Option<Value>,
    frames_left: u32,
    job: Job,
}

enum Job {
    /// Answer with this result once the frames have passed.
    Reply(Value),
    /// Take the screenshot once the frames have passed, then wait for the file.
    Screenshot {
        path: PathBuf,
        done: Option<ScreenshotSlot>,
        waited: u32,
        /// World view: camera drawing into an image, spawned with the request so
        /// the image exists in the renderer once the frames have passed.
        photo: Option<(Entity, Handle<Image>)>,
        /// An image some camera already draws into (the minimap globe).
        image: Option<Handle<Image>>,
    },
}

type ScreenshotSlot = Arc<Mutex<Option<Result<u64, String>>>>;

/// Frame times for `perf.stats`.
#[derive(Resource, Default)]
struct FrameStats {
    frames: u64,
    recent_ms: std::collections::VecDeque<f32>,
}

fn run_control(world: &mut World) {
    let frame_ms = world.resource::<Time>().delta_secs() * 1000.0;
    {
        let mut stats = world.resource_mut::<FrameStats>();
        stats.frames += 1;
        if stats.recent_ms.len() == FRAME_WINDOW {
            stats.recent_ms.pop_front();
        }
        stats.recent_ms.push_back(frame_ms);
    }
    let Some(mut state) = world.remove_non_send::<ControlState>() else {
        return;
    };
    advance_pending(world, &mut state.pending);
    while let Some(message) = state.inbox.try_next() {
        match parse_line(message.line.trim()) {
            Incoming::Single(Ok(request)) if DEFERRED.contains(&request.method.as_str()) => {
                start_deferred(world, &mut state.pending, message, request);
            }
            _ => {
                if let Some(answer) = state.router.handle_line(world, &message.line) {
                    message.reply(answer);
                }
            }
        }
    }
    world.insert_non_send(state);
}

fn answer(message: &Message, id: Option<Value>, result: Result<Value, RpcError>) {
    let Some(id) = id else { return };
    let response = match result {
        Ok(value) => Response::ok(id, value),
        Err(err) => Response::err(id, err),
    };
    if let Ok(line) = serde_json::to_string(&response) {
        message.reply(line);
    }
}

fn start_deferred(
    world: &mut World,
    pending: &mut Vec<Pending>,
    message: Message,
    request: Request,
) {
    let id = request.id.clone();
    match deferred_job(world, &request.method, request.params) {
        Ok((frames_left, job)) => pending.push(Pending {
            message,
            id,
            frames_left,
            job,
        }),
        Err(err) => answer(&message, id, Err(err)),
    }
}

/// Checks the request and starts its effect. Returns the frames to wait and what follows.
fn deferred_job(world: &mut World, method: &str, params: Value) -> Result<(u32, Job), RpcError> {
    let params = if params.is_null() { json!({}) } else { params };
    match method {
        "frames.wait" => {
            let p: WaitParams = typed(params)?;
            if p.frames > MAX_WAIT_FRAMES {
                return Err(RpcError::invalid_params(format!(
                    "at most {MAX_WAIT_FRAMES} frames"
                )));
            }
            Ok((p.frames, Job::Reply(json!({"frames": p.frames}))))
        }
        "screenshot" => {
            let p: ScreenshotParams = typed(params)?;
            if p.hide_ui {
                return Err(RpcError::invalid_params(
                    "hide_ui is not supported yet: there is no world view to show without UI",
                ));
            }
            if p.path.extension().and_then(|e| e.to_str()) != Some("png") {
                return Err(RpcError::invalid_params("path must end with .png"));
            }
            match p.target.as_deref() {
                None | Some("view") => {}
                Some("window") => {
                    if screen_locked() {
                        return Err(RpcError::game(
                            "E-CLIENT-0007",
                            "the screen is locked, the screenshot would be blank; unlock the Mac and try again",
                        ));
                    }
                    let frames = p.settle_frames.unwrap_or(SCREENSHOT_SETTLE_FRAMES);
                    return Ok((frames, Job::Screenshot { path: p.path, done: None, waited: 0, photo: None, image: None }));
                }
                Some("minimap") => {
                    let image = world
                        .get_resource::<crate::world::minimap::Minimap>()
                        .map(|m| m.image.clone())
                        .ok_or_else(|| RpcError::game("E-CLIENT-0003", "the minimap needs the world view"))?;
                    let frames = p.settle_frames.unwrap_or(SCREENSHOT_SETTLE_FRAMES);
                    return Ok((
                        frames,
                        Job::Screenshot {
                            path: p.path,
                            done: None,
                            waited: 0,
                            photo: None,
                            image: Some(image),
                        },
                    ));
                }
                Some(other) => {
                    return Err(RpcError::invalid_params(format!("unknown target {other}; known: view, window, minimap")));
                }
            }
            let photo = crate::world::photo_camera(world);
            // A hidden window is not presented (at least on macOS): the image would be blank.
            // The world view's photo camera does not need the window.
            let hidden = photo.is_none()
                && world
                .query_filtered::<&Window, With<PrimaryWindow>>()
                .iter(world)
                .next()
                .is_some_and(|w| !w.visible);
            if hidden {
                return Err(RpcError::game(
                    "E-CLIENT-0006",
                    "the window is hidden, the screenshot would be blank; start pp-client without --hidden",
                ));
            }
            if photo.is_none() && screen_locked() {
                return Err(RpcError::game(
                    "E-CLIENT-0007",
                    "the screen is locked, the screenshot would be blank; unlock the Mac and try again",
                ));
            }
            let frames = p.settle_frames.unwrap_or(SCREENSHOT_SETTLE_FRAMES);
            Ok((
                frames,
                Job::Screenshot {
                    path: p.path,
                    done: None,
                    waited: 0,
                    photo,
                    image: None,
                },
            ))
        }
        _ => {
            // ui.click -> {"action": "click", ...}
            let action = method.trim_start_matches("ui.");
            let mut object = match params {
                Value::Object(map) => map,
                _ => return Err(RpcError::invalid_params("params must be an object")),
            };
            object.insert("action".into(), Value::String(action.to_owned()));
            let input: UiInput = serde_json::from_value(Value::Object(object.clone()))
                .map_err(|err| RpcError::invalid_params(err.to_string()))?;
            let id = object
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            let tree = ui_tree(world);
            let node = tree
                .find(&id)
                .ok_or_else(|| RpcError::game("E-CLIENT-0001", format!("no UI element {id}")))?;
            if !node.visible || !node.enabled {
                return Err(RpcError::game(
                    "E-CLIENT-0002",
                    format!(
                        "{id} is not usable (visible: {}, enabled: {})",
                        node.visible, node.enabled
                    ),
                ));
            }
            world.write_message(UiInputMsg(input));
            Ok((
                INPUT_SETTLE_FRAMES,
                Job::Reply(json!({"id": id, "action": action})),
            ))
        }
    }
}

fn advance_pending(world: &mut World, pending: &mut Vec<Pending>) {
    let mut finished = Vec::new();
    for (index, item) in pending.iter_mut().enumerate() {
        if item.frames_left > 0 {
            item.frames_left -= 1;
            continue;
        }
        match &mut item.job {
            Job::Reply(value) => {
                answer(&item.message, item.id.take(), Ok(std::mem::take(value)));
                finished.push(index);
            }
            Job::Screenshot {
                path,
                done,
                waited,
                photo,
                image,
            } => match done {
                None => *done = Some(take_screenshot(world, path.clone(), photo.take(), image.take())),
                Some(slot) => {
                    *waited += 1;
                    let result = slot.lock().unwrap_or_else(|p| p.into_inner()).take();
                    let result = match result {
                        Some(Ok(bytes)) => Some(Ok(json!({"path": path, "bytes": bytes}))),
                        Some(Err(err)) => Some(Err(err)),
                        None if *waited > SCREENSHOT_TIMEOUT_FRAMES => {
                            Some(Err("no image from the renderer".to_owned()))
                        }
                        None => None,
                    };
                    if let Some(result) = result {
                        let result = result.map_err(|err| {
                            error!(system = "client", code = "E-CLIENT-0004", path = %path.display(), "screenshot failed: {err}");
                            RpcError::game("E-CLIENT-0004", err)
                        });
                        answer(&item.message, item.id.take(), result);
                        finished.push(index);
                    }
                }
            },
        }
    }
    for index in finished.into_iter().rev() {
        pending.swap_remove(index);
    }
}

/// Asks the renderer for an image of the window and writes it as PNG when it arrives.
/// The world view is photographed by a camera that draws into an image, so the
/// picture does not depend on the window being on screen (`world::photo_camera`).
fn take_screenshot(
    world: &mut World,
    path: PathBuf,
    photo: Option<(Entity, Handle<Image>)>,
    image: Option<Handle<Image>>,
) -> ScreenshotSlot {
    let slot: ScreenshotSlot = Arc::new(Mutex::new(None));
    let result_slot = Arc::clone(&slot);
    let (request, photo) = match (photo, image) {
        (Some((camera, image)), _) => (Screenshot::image(image), Some(camera)),
        (None, Some(image)) => (Screenshot::image(image), None),
        (None, None) => (Screenshot::primary_window(), None),
    };
    world
        .spawn(request)
        .observe(move |captured: On<ScreenshotCaptured>, mut commands: Commands| {
            let result = write_png(&captured.image, &path);
            *result_slot.lock().unwrap_or_else(|p| p.into_inner()) = Some(result);
            if let Some(camera) = photo {
                commands.entity(camera).despawn();
            }
        });
    slot
}

fn write_png(image: &Image, path: &std::path::Path) -> Result<u64, String> {
    let dynamic = image
        .clone()
        .try_into_dynamic()
        .map_err(|err| err.to_string())?;
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|err| format!("{}: {err}", dir.display()))?;
    }
    dynamic
        .to_rgba8()
        .save(path)
        .map_err(|err| format!("{}: {err}", path.display()))?;
    std::fs::metadata(path)
        .map(|m| m.len())
        .map_err(|err| err.to_string())
}

fn typed<P: serde::de::DeserializeOwned>(params: Value) -> Result<P, RpcError> {
    serde_json::from_value(params).map_err(|err| RpcError::invalid_params(err.to_string()))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WaitParams {
    frames: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ScreenshotParams {
    path: PathBuf,
    #[serde(default)]
    settle_frames: Option<u32>,
    #[serde(default)]
    hide_ui: bool,
    /// `view` (default: the world view, or the window), `window` (the
    /// window with the UI, needs an unlocked screen) or `minimap` (the globe
    /// image of the minimap, without the panel around it).
    #[serde(default)]
    target: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DaylightParams {
    hour: Option<f32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MinimapRotateParams {
    #[serde(default)]
    yaw_deg: Option<f32>,
    #[serde(default)]
    pitch_deg: Option<f32>,
    #[serde(default)]
    distance: Option<f32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MinimapClickParams {
    u: f32,
    v: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LotDragParams {
    drags: Vec<[i64; 4]>,
    #[serde(default)]
    fine: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CameraParams {
    preset: String,
    focus_x: Option<f32>,
    focus_z: Option<f32>,
    yaw_deg: Option<f32>,
    pitch_deg: Option<f32>,
    distance_m: Option<f32>,
    lat_deg: Option<f32>,
    lon_deg: Option<f32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CameraInputParams {
    #[serde(default)]
    pan: [f32; 2],
    #[serde(default)]
    fast: bool,
    #[serde(default)]
    turn: f32,
    #[serde(default)]
    tilt: f32,
    #[serde(default)]
    wheel_lines: f32,
    pointer: Option<[f32; 2]>,
    #[serde(default)]
    seconds: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BuildModeParams {
    #[serde(default)]
    on: Option<bool>,
    #[serde(default)]
    step: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BuildPointerParams {
    x: f32,
    z: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PauseParams {
    paused: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ChainFixtureParams {
    path: Option<PathBuf>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SelectParams {
    /// A shipment of the chain view (`world.chain`).
    parcel: Option<u64>,
    citizen: Option<u64>,
    car: Option<u64>,
    building: Option<u64>,
    follow: Option<bool>,
}

#[derive(Deserialize)]
struct FollowParams {
    /// walk, bus or car
    mode: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CloudParams {
    #[serde(default)]
    on: Option<bool>,
    /// Share of the clouds that fly, 0 to 1; null follows the weather.
    #[serde(default, deserialize_with = "some_or_null")]
    cover: Option<Option<f32>>,
}

/// Tells a field that is null (`Some(None)`) from one that is missing (`None`).
fn some_or_null<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Option<f32>>, D::Error> {
    Option::<f32>::deserialize(d).map(Some)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SeaParams {
    /// Wind force 0 to 12; null follows the game's weather again.
    beaufort: Option<u8>,
    /// Compass direction the wind comes from.
    #[serde(default)]
    from_deg: Option<u16>,
}

#[derive(Serialize)]
struct ClientPerf {
    uptime_ms: u64,
    frames: u64,
    frame_ms_last: f32,
    frame_ms_mean: f32,
    frame_ms_max: f32,
    fps_mean: f32,
    memory_rss_bytes: Option<u64>,
    log: telemetry::StoreStats,
}

fn router(telemetry: &Telemetry, reporter: Arc<CrashReporter>) -> Router<World> {
    let mut router: Router<World> = Router::new();
    mount_telemetry(&mut router, telemetry);
    router.on_panic(move |_, err| match reporter.last_report() {
        Some(dir) => err.with("report", dir.display().to_string()),
        None => err,
    });
    for method in DEFERRED {
        router.raw(method, deferred_summary(method), |_: &mut World, _| {
            Err(RpcError::game(
                "E-CLIENT-0005",
                "send this method as a single request, not in a batch",
            ))
        });
    }
    let started = Instant::now();
    let t = telemetry.clone();
    router
        .typed(
            "ui.tree",
            "The whole UI: ids, components, texts, visibility, values, positions, issues.",
            |world: &mut World, _: Empty| {
                let tree = ui_tree(world);
                let issues = tree.issues();
                let mut value = serde_json::to_value(&tree)
                    .map_err(|err| RpcError::internal(err.to_string()))?;
                value["issues"] = serde_json::to_value(issues).unwrap_or_default();
                Ok(value)
            },
        )
        .typed(
            "camera.set",
            "Move the camera to a named preset, optionally changed: {preset, focus_x?, focus_z?, yaw_deg?, pitch_deg?, distance_m?}.",
            |world: &mut World, p: CameraParams| {
                if !CAMERA_PRESETS.contains(&p.preset.as_str()) {
                    return Err(RpcError::invalid_params(format!(
                        "unknown preset {}; known: {}",
                        p.preset,
                        CAMERA_PRESETS.join(", ")
                    )));
                }
                if p.preset == "ui_gallery" {
                    return Ok(json!({"preset": p.preset}));
                }
                crate::world::camera::set_preset(world, &p.preset, crate::world::camera::Adjust {
                    focus_x: p.focus_x,
                    focus_z: p.focus_z,
                    yaw_deg: p.yaw_deg,
                    pitch_deg: p.pitch_deg,
                    distance_m: p.distance_m,
                    lat_deg: p.lat_deg,
                    lon_deg: p.lon_deg,
                })
                    .map(|cam| json!({"preset": p.preset, "camera": cam}))
                    .ok_or_else(|| {
                        RpcError::game(
                            "E-CLIENT-0003",
                            format!("camera preset {} needs a view that is not open", p.preset),
                        )
                    })
            },
        )
        .typed(
            "camera.state",
            "Where the camera is: focus (scene x, z and, on the planet, lat_deg and lon_deg), yaw, pitch as stored and as seen (view_pitch_deg), distance, zoom band (street, city, region, continent, orbit), whether it still glides.",
            |world: &mut World, _: Empty| {
                crate::world::camera::state(world).ok_or_else(|| RpcError::game("E-CLIENT-0003", "camera.state needs the world view"))
            },
        )
        .typed(
            "camera.input",
            "Drive the camera as with keys, wheel and pointer: {pan: [x right, y down], fast, turn, tilt, wheel_lines, pointer: [x, y] from -1 to 1, seconds}; keys are held for seconds, the wheel turns once, then the camera glides to rest. Answers camera.state.",
            |world: &mut World, p: CameraInputParams| {
                crate::world::camera::drive(world, crate::world::camera::Drive {
                    pan: Vec2::from(p.pan),
                    fast: p.fast,
                    turn: p.turn,
                    tilt: p.tilt,
                    wheel_lines: p.wheel_lines,
                    pointer: p.pointer.map(Vec2::from),
                    seconds: p.seconds,
                })
                .ok_or_else(|| RpcError::game("E-CLIENT-0003", "camera.input needs the world view"))
            },
        )
        .typed(
            "view.lod",
            "How far each class of object is drawn: per class of view_ranges its distances (steps_m), the tagged meshes and how many of them the camera draws right now, in all, per detail step and as whole objects without a stand-in; with the camera's distance_m and zoom band.",
            |world: &mut World, _: Empty| {
                crate::world::view_lod(world).ok_or_else(|| RpcError::game("E-CLIENT-0003", "view.lod needs the world view"))
            },
        )
        .typed(
            "world.stats",
            "World view: city, buildings, scatter objects, terrain chunks, models, travellers, game time; ready once everything is drawn.",
            |world: &mut World, _: Empty| Ok(crate::world::stats(world)),
        )
        .typed(
            "lot.drag",
            "Lot tool as if dragged with the mouse: opens the tool and the buy panel, drags [[x0, y0, x1, y1], ...] in metres east and north of the shown city's grid origin (the first is the main rectangle), fine snapping; rectangles follow grid rows and columns. Answers the lot.preview of the simulation; buy with ui.click on hud.lot.panel.buy.",
            |world: &mut World, p: LotDragParams| {
                let link = world
                    .get_resource::<crate::world::GameLink>()
                    .ok_or_else(|| RpcError::game("E-CLIENT-0003", "lot.drag needs the world view"))?;
                let mut tool = crate::world::lots::LotTool::with_drags(p.drags, p.fine);
                let preview = crate::world::lots::preview(link, &tool)
                    .map_err(RpcError::invalid_params)?;
                tool.preview = Some(preview.clone());
                world.insert_resource(tool);
                Ok(preview)
            },
        )
        .typed(
            "build.mode",
            "Build mode: the planet grid over the ground (lines 2, 8, 32 m, seams, meridians) and the snapping pointer: {on?, step? (fine, cell, block, large)}. Answers the state as in world.stats.build.",
            |world: &mut World, p: BuildModeParams| {
                crate::world::build_grid::set_mode(world, p.on, p.step.as_deref())
                    .map_err(|e| RpcError::game("E-CLIENT-0003", e))
            },
        )
        .typed(
            "build.pointer",
            "Put the build pointer on the ground at scene {x, z} (as the mouse would): answers where it snaps to, in local metres, scene and grid (cell, band, seams, meridian, point in space).",
            |world: &mut World, p: BuildPointerParams| {
                crate::world::build_grid::set_pointer(world, p.x, p.z)
                    .map_err(|e| RpcError::game("E-CLIENT-0003", e))
            },
        )
        .typed(
            "world.pause",
            "Stop or resume the game clock of the world view: {paused}.",
            |world: &mut World, p: PauseParams| Ok(crate::world::set_paused(world, p.paused)),
        )
        .typed(
            "world.sea",
            "Set the view's sea state (wind force 0 to 12, direction it comes from); beaufort null follows the game's weather again. The game's weather is not changed: {beaufort, from_deg?}.",
            |world: &mut World, p: SeaParams| {
                crate::world::sea::force(world, p.beaufort, p.from_deg).ok_or_else(|| {
                    RpcError::game("E-CLIENT-0003", "world.sea needs the world view")
                })
            },
        )
        .typed(
            "world.clouds",
            "The cloud layer of the view: {on?} switches it as key C does, {cover} sets the share of clouds that fly from 0 to 1 (null follows the game's weather again). Answers on, cover, forced, flying, drawn (clouds the camera draws), shadow_casters and the wind.",
            |world: &mut World, p: CloudParams| {
                crate::world::clouds::set(world, p.on, p.cover).ok_or_else(|| RpcError::game("E-CLIENT-0003", "world.clouds needs the world view"))
            },
        )
        .typed(
            "world.daylight",
            "Hold the view at an hour of the day (0 to 24, sun, sky and lamps follow) or let it follow the game clock again with hour null: {hour}. Answers hour, night (0 day to 1 night) and whether it is held.",
            |world: &mut World, p: DaylightParams| {
                crate::world::daylight::set_hour(world, p.hour)
                    .ok_or_else(|| RpcError::game("E-CLIENT-0003", "world.daylight needs the world view"))
            },
        )
        .typed(
            "world.follow",
            "Point the city camera at the nearest traveller of a mode (walk, bus, car) and keep it there: {mode}.",
            |world: &mut World, p: FollowParams| {
                crate::world::camera::follow(world, &p.mode).ok_or_else(|| {
                    RpcError::game(
                        "E-CLIENT-0003",
                        format!("no world view or no traveller by {} on the way", p.mode),
                    )
                })
            },
        )
        .typed(
            "world.select",
            "Select a shipment, a citizen or a building as if clicked in the world: {parcel?} marks a shipment of world.chain with a ring, {follow?} keeps the camera on it at the distance of its kind of place (world.chain.selection); {citizen?} or {car?} (its owner, the car marked), {follow?} keeps the camera on them; or {building?}: the house is outlined and the building panel lists who lives or works there. Without any it clears the selection. Answers the selection and citizen.profile or building.profile; world.stats.selection says whether a marker or outline is drawn and the camera is on it.",
            |world: &mut World, p: SelectParams| {
                if let Some(parcel) = p.parcel {
                    return crate::world::chain::follow::select(world, parcel, p.follow).map_err(|e| RpcError::game("E-CLIENT-0003", e));
                }
                crate::world::chain::follow::clear(world);
                crate::world::select::select(world, p.citizen, p.car, p.building, p.follow)
                    .map_err(|e| RpcError::game("E-CLIENT-0003", e))
            },
        )
        .typed(
            "world.chain",
            "Shipment chain view: its source (game or fixture), and per shipment where it is drawn: in_hand (figure, clip), on_threshold (building), undrawn (reason); each with tier, state, place (at), scene position, distance to the camera and whether it is drawn this frame.",
            |world: &mut World, _: Empty| {
                crate::world::chain::report(world).ok_or_else(|| RpcError::game("E-CLIENT-0003", "world.chain needs the world view"))
            },
        )
        .typed(
            "chain.fixture",
            "Shipment chain view: draw the chain from a fixture with the answers of the chain queries instead of the game: {path} (relative to the repository, e.g. crates/client/tests/fixtures/chain/t1_street.json); {path: null} goes back to the game.",
            |world: &mut World, p: ChainFixtureParams| {
                crate::world::chain::set_fixture(world, p.path).map_err(|e| RpcError::game("E-CLIENT-0020", e))
            },
        )
        .typed(
            "minimap.state",
            "Minimap: camera place, whether folded, the shown city, where the globe comes from, and every city with its place in the globe image (u, v from -0.5 to 0.5, v down) and whether it faces the camera.",
            |world: &mut World, _: Empty| {
                crate::world::minimap::state(world)
                    .ok_or_else(|| RpcError::game("E-CLIENT-0003", "the minimap needs the world view"))
            },
        )
        .typed(
            "minimap.rotate",
            "Turn the minimap globe: camera {yaw_deg?, pitch_deg?, distance?} around the planet (distance in globe radii). Answers the new state.",
            |world: &mut World, p: MinimapRotateParams| {
                crate::world::minimap::rotate(world, p.yaw_deg, p.pitch_deg, p.distance)
                    .ok_or_else(|| RpcError::game("E-CLIENT-0003", "the minimap needs the world view"))
            },
        )
        .typed(
            "minimap.click",
            "Click the minimap globe at {u, v} (image place as in minimap.state): near a city it opens that city in the view (the game goes on), elsewhere it turns the globe there.",
            |world: &mut World, p: MinimapClickParams| {
                crate::world::minimap::click(world, Vec2::new(p.u, p.v))
                    .ok_or_else(|| RpcError::game("E-CLIENT-0003", "the minimap needs the world view"))
            },
        )
        .typed(
            "program.info",
            "Program name, version, platform.",
            |_: &mut World, _: Empty| {
                Ok(json!({
                    "program": "pp-client",
                    "version": env!("CARGO_PKG_VERSION"),
                    "os": std::env::consts::OS,
                    "arch": std::env::consts::ARCH,
                }))
            },
        )
        .typed(
            "program.shutdown",
            "Close the client after answering.",
            |world: &mut World, _: Empty| {
                world.write_message(AppExit::Success);
                Ok(true)
            },
        )
        .typed(
            "perf.stats",
            "Frame times over the last 600 frames, memory and log counters.",
            move |world: &mut World, _: Empty| {
                let stats = world.resource::<FrameStats>();
                let n = stats.recent_ms.len().max(1) as f32;
                let mean = stats.recent_ms.iter().sum::<f32>() / n;
                Ok(ClientPerf {
                    uptime_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
                    frames: stats.frames,
                    frame_ms_last: stats.recent_ms.back().copied().unwrap_or_default(),
                    frame_ms_mean: mean,
                    frame_ms_max: stats.recent_ms.iter().copied().fold(0.0, f32::max),
                    fps_mean: if mean > 0.0 { 1000.0 / mean } else { 0.0 },
                    memory_rss_bytes: memory_stats::memory_stats().map(|m| m.physical_mem as u64),
                    log: t.store().stats(),
                })
            },
        );
    router
}

fn deferred_summary(method: &str) -> &'static str {
    match method {
        "ui.click" => "Click a control by UiId: {id}. Answers once the click has taken effect.",
        "ui.hover" => "Hover a control by UiId: {id}.",
        "ui.type" => "Type text into a field: {id, text}.",
        "ui.set_value" => "Set a slider, number or toggle: {id, value}.",
        "frames.wait" => "Answer after the given number of frames: {frames}.",
        _ => "Save a PNG of the window: {path, settle_frames?}. Answers once the file is written.",
    }
}

/// Whether the macOS login session has its screen locked. Frames still run then, but the
/// window server hands back a blank image. Read from `ioreg` because the workspace forbids
/// the unsafe calls into CoreGraphics; about 20 ms, only paid per screenshot.
#[cfg(target_os = "macos")]
pub(crate) fn screen_locked() -> bool {
    std::process::Command::new("ioreg")
        .args(["-n", "Root", "-d1"])
        .output()
        .is_ok_and(|out| {
            String::from_utf8_lossy(&out.stdout).contains("\"CGSSessionScreenIsLocked\"=Yes")
        })
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn screen_locked() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn world_camera_presets_are_spec_presets() {
        for name in crate::world::camera::PRESETS {
            assert!(CAMERA_PRESETS.contains(&name), "{name}");
        }
    }
}
