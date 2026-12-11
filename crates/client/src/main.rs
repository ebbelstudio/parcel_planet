//! Bevy client. Rendering, camera, UI, audio. Sends commands only.
//!
//! Dev options: `--lang de|en|qps`, `--scale 1.25`, `--input <json>` (a `UiInput`, may
//! repeat), `--ui-tree <file>`, `--screenshot <file>`, `--exit`, `--hidden`,
//! `--control-port <port>` (JSON-RPC test interface on 127.0.0.1, see `control.rs`),
//! `--logs-dir`, `--crashes-dir`, `--view world|gallery` (default world: 3D city of a
//! local game, see `world/`), `--setup <id>`, `--seed <n>`, `--city <id>`,
//! `--firms <n>` (player is firm 0, the others compete; default 4).

mod args;
mod control;
mod figures;
mod gallery;
mod hud;
mod intents;
mod new_game;
mod script;
mod tokens;
mod world;

use bevy::log::{BoxedLayer, LogPlugin};
use bevy::prelude::*;
use bevy::window::WindowResolution;
use std::sync::OnceLock;
use telemetry::{Config, CrashReporter, Level, Telemetry};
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
    // macOS draws no window while the screen is locked, the PNG would be black.
    if args.screenshot.is_some() && control::screen_locked() {
        eprintln!(
            "E-CLIENT-0007: --screenshot needs an unlocked screen, unlock the Mac and try again"
        );
        return AppExit::error();
    }
    if let Err(err) = telemetry::Catalog::add_codes(protocol::ERROR_CODES) {
        eprintln!("telemetry: {err}");
    }
    let telemetry = Telemetry::new(Config {
        logs_dir: Some(args.logs_dir.clone()),
        min_level: Level::Info,
        ..Config::new("pp-client")
    });
    let _ = TELEMETRY.set(telemetry.clone());
    let reporter = CrashReporter::new(
        args.crashes_dir.clone(),
        env!("CARGO_PKG_VERSION"),
        telemetry.clone(),
    );
    reporter.install_panic_hook();
    let root = content::repo_root();
    procgen::kit::set_default_root(&root);
    let tokens = tokens::builtin();
    let clear = color(tokens.color(ColorToken::SurfaceBase));

    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(LogPlugin {
                custom_layer: telemetry_layer,
                ..default()
            })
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
        tokens,
        settings: UiSettings {
            language: args.language.clone(),
            scale: args.scale,
            dev_mode: true,
        },
    })
    .add_plugins((
        intents::IntentsPlugin,
        new_game::NewGamePlugin,
        script::ScriptPlugin::new(&args),
    ));
    match args.view {
        args::View::Gallery => {
            app.add_plugins(gallery::GalleryPlugin)
                .add_systems(Startup, |mut commands: Commands| {
                    commands.spawn(Camera2d);
                });
        }
        args::View::Figures => {
            app.add_plugins(figures::FigureGalleryPlugin { root: root.clone(), crowd: args.crowd });
        }
        args::View::World => {
            app.add_plugins(hud::HudPlugin);
            app.add_plugins(world::WorldPlugin {
                root: root.clone(),
                options: world::WorldOptions {
                    setup: args.setup.clone(),
                    seed: args.seed,
                    city: args.city,
                    citizens: args.citizens,
                    firms: args.firms,
                },
            });
            app.add_plugins(world::chain::ChainPlugin { root: root.clone(), fixture: args.chain_fixture.clone() });
        }
    }
    if let Some(port) = args.control_port {
        app.add_plugins(control::ControlPlugin {
            port,
            telemetry: telemetry.clone(),
            reporter,
        });
    }
    let exit = app.run();
    telemetry.flush();
    exit
}

/// The telemetry of this process, for the log layer that Bevy's `LogPlugin` installs.
static TELEMETRY: OnceLock<Telemetry> = OnceLock::new();

/// Sends every log line also to `logs/pp-client-<date>.jsonl` and the in-memory log
/// (`log.tail`, `errors.list`).
fn telemetry_layer(_: &mut App) -> Option<BoxedLayer> {
    TELEMETRY.get().map(|t| Box::new(t.layer()) as BoxedLayer)
}
