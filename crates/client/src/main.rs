//! Bevy client. Rendering, camera, UI, audio. Sends commands only.
//!
//! Dev options (until the control port of the test interface is mounted):
//! `--lang de|en|qps`, `--scale 1.25`, `--input <json>` (a `UiInput`, may
//! repeat), `--ui-tree <file>`, `--screenshot <file>`, `--exit`.

mod args;
mod gallery;
mod intents;
mod script;

use bevy::prelude::*;
use bevy::window::WindowResolution;
use std::path::PathBuf;
use ui_kit::tokens::ColorToken;
use ui_kit::widgets::{UiKitPlugin, UiSettings, theme::color};

fn main() -> AppExit {
    let args = match args::Args::parse(std::env::args().skip(1)) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e}");
            return AppExit::error();
        }
    };
    let root = project_root();
    let tokens = ui_kit::Tokens::builtin();
    let clear = color(tokens.color(ColorToken::SurfaceBase));

    App::new()
        .add_plugins(
            DefaultPlugins
                .set(AssetPlugin {
                    file_path: root.join("assets").display().to_string(),
                    ..default()
                })
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        // Window title is the product name, not a translatable text.
                        title: env!("CARGO_PKG_NAME").to_string(),
                        resolution: WindowResolution::new(args.width, args.height),
                        visible: !args.hidden,
                        ..default()
                    }),
                    ..default()
                }),
        )
        .insert_resource(ClearColor(clear))
        .add_plugins(UiKitPlugin {
            locales_dir: root.join("locales"),
            assets_dir: root.join("assets"),
            tokens: Some(tokens),
            settings: UiSettings {
                language: args.language.clone(),
                scale: args.scale,
                dev_mode: true,
            },
        })
        .add_plugins((
            intents::IntentsPlugin,
            gallery::GalleryPlugin,
            script::ScriptPlugin::new(&args),
        ))
        .add_systems(Startup, |mut commands: Commands| {
            commands.spawn(Camera2d);
        })
        .run()
}

/// The repository root: `PP_ROOT`, else the workspace this binary was built in.
fn project_root() -> PathBuf {
    std::env::var_os("PP_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."))
}
