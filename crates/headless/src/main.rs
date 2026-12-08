//! pp-headless: the game without a window, for Claude, automated tests and the balancing AI.
//!
//! Speaks JSON-RPC 2.0 with one message per line on stdin/stdout and, with `--control-port`,
//! on a localhost TCP port. stdout carries nothing but JSON-RPC answers; logs go to
//! `logs/pp-headless-<date>.jsonl` and, from warnings up, to stderr.

use std::path::PathBuf;
use std::time::Duration;

use clap::Parser;
use control::Inbox;
use telemetry::{Config, CrashReporter, Level, Telemetry};

use headless::{Host, Options, default_content_root, router};

#[derive(Parser)]
#[command(name = "pp-headless", version, about)]
struct Args {
    /// Also listen on 127.0.0.1:<PORT> (0 picks a free port, reported on stderr).
    #[arg(long)]
    control_port: Option<u16>,
    /// Do not read stdin; serve only the control port.
    #[arg(long, requires = "control_port")]
    no_stdio: bool,
    /// Developer mode: debug.* methods and self-checks after every tick.
    #[arg(long)]
    dev: bool,
    #[arg(long, default_value = "logs")]
    logs_dir: PathBuf,
    #[arg(long, default_value = "crashes")]
    crashes_dir: PathBuf,
    /// Folder with content/ and balance/ (default: working folder if it has them, else the repository).
    #[arg(long)]
    content_root: Option<PathBuf>,
    /// Least severe level written to the log: trace, debug, info, warn, error.
    #[arg(long, default_value = "debug", value_parser = parse_level)]
    log_level: Level,
}

fn parse_level(text: &str) -> Result<Level, String> {
    serde_json::from_value(serde_json::Value::String(text.to_owned()))
        .map_err(|_| format!("unknown level {text}"))
}

fn main() {
    let args = Args::parse();
    if let Err(err) = telemetry::Catalog::add_codes(protocol::ERROR_CODES) {
        eprintln!("telemetry: {err}");
    }
    let telemetry = Telemetry::new(Config {
        logs_dir: Some(args.logs_dir),
        min_level: args.log_level,
        stderr_level: Some(Level::Warn),
        ..Config::new("pp-headless")
    });
    if let Err(err) = telemetry.install_global() {
        eprintln!("telemetry: {err}");
    }
    let reporter = CrashReporter::new(
        args.crashes_dir,
        env!("CARGO_PKG_VERSION"),
        telemetry.clone(),
    );
    reporter.install_panic_hook();

    let mut inbox = Inbox::new();
    if let Some(port) = args.control_port {
        match inbox.listen(port) {
            Ok(addr) => eprintln!("pp-headless control port {addr}"),
            Err(err) => {
                tracing::error!(system = "rpc", code = "E-RPC-0007", port, error = %err, "control port failed");
                std::process::exit(2);
            }
        }
    }
    if !args.no_stdio {
        inbox.attach_stdio();
    }
    inbox.seal();

    let options = Options {
        dev: args.dev,
        content_root: args.content_root.unwrap_or_else(default_content_root),
    };
    let mut host = Host::new(options, telemetry.clone(), reporter);
    let router = router(&telemetry);
    tracing::info!(
        system = "headless",
        version = env!("CARGO_PKG_VERSION"),
        dev = args.dev,
        "pp-headless started"
    );
    while !host.shutdown_requested() {
        match inbox.wait_one(&router, &mut host, Duration::from_millis(250)) {
            Ok(_) => {}
            // stdin closed and no port: nobody can talk to us any more.
            Err(_) => break,
        }
    }
    tracing::info!(system = "headless", "pp-headless stopped");
    telemetry.flush();
}
