//! Scripted control from the command line: send `UiInput`s, write the UI
//! tree and a screenshot, then exit. The control port of the test interface
//! uses the same pieces: `UiInputMsg`, `ui_kit::widgets::tree::ui_tree` and
//! [`request_screenshot`].

use crate::args::Args;
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use ui_kit::UiInput;
use ui_kit::widgets::UiInputMsg;
use ui_kit::widgets::tree::ui_tree;

/// Frames to wait so that layout and fonts have settled.
const SETTLE_FRAMES: u32 = 10;

#[derive(Clone, Debug)]
enum Step {
    Input(UiInput),
    Tree(PathBuf),
    Screenshot(PathBuf),
    Exit,
}

#[derive(Resource)]
struct Script {
    steps: VecDeque<Step>,
    wait: u32,
    frames: u32,
    slowest_frame_ms: f32,
}

pub struct ScriptPlugin {
    steps: Vec<Step>,
}

impl ScriptPlugin {
    pub fn new(args: &Args) -> Self {
        let mut steps: Vec<Step> = args.inputs.iter().cloned().map(Step::Input).collect();
        steps.extend(args.ui_tree.clone().map(Step::Tree));
        steps.extend(args.screenshot.clone().map(Step::Screenshot));
        if args.exit {
            steps.push(Step::Exit);
        }
        Self { steps }
    }
}

impl Plugin for ScriptPlugin {
    fn build(&self, app: &mut App) {
        if self.steps.is_empty() {
            return;
        }
        app.insert_resource(Script {
            steps: self.steps.iter().cloned().collect(),
            wait: SETTLE_FRAMES,
            frames: 0,
            slowest_frame_ms: 0.0,
        })
        .add_systems(Last, run_script);
    }
}

/// Ask the renderer for a PNG of the window. It is written a few frames later.
// The observer outlives this call, so it needs an owned path.
#[allow(clippy::unnecessary_to_owned)]
pub fn request_screenshot(commands: &mut Commands, path: &Path) {
    commands
        .spawn(Screenshot::primary_window())
        .observe(save_to_disk(path.to_path_buf()));
}

fn run_script(world: &mut World) {
    let frame_ms = world.resource::<Time>().delta_secs() * 1000.0;
    // figure poses still baking would be missing from a screenshot
    let baking = world.get_resource::<crate::world::anim::PoseBank>().is_some_and(|b| b.pending());
    let mut script = world.resource_mut::<Script>();
    script.frames += 1;
    // The first frames include startup and shader compilation.
    if script.frames > SETTLE_FRAMES {
        script.slowest_frame_ms = script.slowest_frame_ms.max(frame_ms);
    }
    if script.wait > 0 {
        script.wait -= 1;
        return;
    }
    if baking {
        return;
    }
    let Some(step) = script.steps.pop_front() else {
        return;
    };
    script.wait = match step {
        Step::Input(_) => 3,
        Step::Screenshot(_) => SETTLE_FRAMES,
        _ => 1,
    };
    match step {
        Step::Input(input) => {
            world.write_message(UiInputMsg(input));
        }
        Step::Tree(path) => {
            let started = std::time::Instant::now();
            let tree = ui_tree(world);
            let build_us = started.elapsed().as_micros();
            let json = serde_json::to_string_pretty(&tree).unwrap_or_default();
            if let Err(e) = std::fs::write(&path, json) {
                error!(code = "E-UI-0040", path = %path.display(), error = %e, "cannot write ui tree");
            }
            let issues = tree.issues();
            info!(
                nodes = tree.nodes.len(),
                issues = issues.len(),
                coverage = tree.panel_coverage(),
                build_us,
                "ui tree written"
            );
        }
        Step::Screenshot(path) => {
            let mut commands = world.commands();
            request_screenshot(&mut commands, &path);
        }
        Step::Exit => {
            let elapsed = world.resource::<Time>().elapsed_secs();
            let script = world.resource::<Script>();
            info!(
                frames = script.frames,
                avg_frame_ms = elapsed * 1000.0 / script.frames.max(1) as f32,
                slowest_frame_ms = script.slowest_frame_ms,
                "script finished"
            );
            world.write_message(AppExit::Success);
        }
    }
}
