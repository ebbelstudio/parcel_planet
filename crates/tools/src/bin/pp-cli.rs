//! pp-cli: calls the control interface and prints the answer as JSON.
//!
//! Without `--port` it starts its own pp-headless for the duration of the call (or script).
//!
//! ```text
//! pp-cli call log.tail min_level=error limit=20
//! pp-cli query firm.finances --firm 1          # calls query.firm.finances
//! pp-cli --port 7878 call ui.click id=finance_menu
//! pp-cli script session.txt                    # one call per line, one session
//! pp-cli explain E-SIM-0012                    # offline, from the error catalog
//! ```

use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Command, ExitCode, Stdio};

use clap::{Parser, Subcommand};
use control::{CallError, Client};
use serde_json::Value;
use tools::cli::{parse_params, parse_script_line};

#[derive(Parser)]
#[command(
    name = "pp-cli",
    version,
    about = "Call the Parcel Planet control interface"
)]
struct Args {
    /// Connect to a running program on 127.0.0.1:<PORT> instead of starting pp-headless.
    #[arg(long, global = true)]
    port: Option<u16>,
    /// pp-headless to start (default: next to pp-cli, then PATH).
    #[arg(long, global = true)]
    headless: Option<PathBuf>,
    /// Start pp-headless in developer mode.
    #[arg(long, global = true)]
    dev: bool,
    /// One line of JSON instead of pretty output.
    #[arg(long, global = true)]
    compact: bool,
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Call any method: `call <method> [key=value | --key value]...`.
    Call {
        method: String,
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// Call `query.<name>`: `query firm.finances --firm 1`.
    Query {
        name: String,
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// Run calls from a file (or `-` for stdin) in one session, one per line.
    Script { file: PathBuf },
    /// List the methods of the program.
    Methods,
    /// Explain an error code from the built-in catalog (all codes without argument).
    Explain { code: Option<String> },
}

fn main() -> ExitCode {
    let args = Args::parse();
    if let Err(err) = telemetry::Catalog::add_codes(protocol::ERROR_CODES) {
        eprintln!("telemetry: {err}");
    }
    match run(&args) {
        Ok(code) => code,
        Err(message) => {
            eprintln!("pp-cli: {message}");
            ExitCode::from(2)
        }
    }
}

fn run(args: &Args) -> Result<ExitCode, String> {
    let calls: Vec<(String, Value)> = match &args.command {
        Cmd::Explain { code } => return explain(code.as_deref(), args.compact),
        Cmd::Call { method, args: rest } => vec![(method.clone(), parse_params(rest)?)],
        Cmd::Query { name, args: rest } => vec![(format!("query.{name}"), parse_params(rest)?)],
        Cmd::Methods => vec![("rpc.methods".to_owned(), Value::Null)],
        Cmd::Script { file } => read_script(file)?,
    };
    let mut client = connect(args)?;
    let mut failed = false;
    for (method, params) in calls {
        match client.call(&method, params) {
            Ok(result) => print(&result, args.compact),
            Err(CallError::Rpc(err)) => {
                failed = true;
                eprintln!("{method}: {err}");
                print(
                    &serde_json::to_value(&err).unwrap_or_default(),
                    args.compact,
                );
            }
            Err(CallError::Io(err)) => return Err(format!("{method}: {err}")),
        }
    }
    Ok(if failed {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    })
}

fn connect(args: &Args) -> Result<Client, String> {
    if let Some(port) = args.port {
        return Client::connect(("127.0.0.1", port)).map_err(|err| format!("port {port}: {err}"));
    }
    let program = args.headless.clone().unwrap_or_else(default_headless);
    let mut command = Command::new(&program);
    command.stderr(Stdio::inherit());
    if args.dev {
        command.arg("--dev");
    }
    Client::spawn(command).map_err(|err| format!("{}: {err}", program.display()))
}

/// pp-headless next to this executable (same cargo target folder), else from PATH.
fn default_headless() -> PathBuf {
    let name = format!("pp-headless{}", std::env::consts::EXE_SUFFIX);
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join(&name)))
        .filter(|path| path.exists())
        .unwrap_or_else(|| PathBuf::from(name))
}

fn read_script(file: &PathBuf) -> Result<Vec<(String, Value)>, String> {
    let reader: Box<dyn BufRead> = if file.as_os_str() == "-" {
        Box::new(BufReader::new(std::io::stdin()))
    } else {
        let opened =
            std::fs::File::open(file).map_err(|err| format!("{}: {err}", file.display()))?;
        Box::new(BufReader::new(opened))
    };
    let mut calls = Vec::new();
    for (number, line) in reader.lines().enumerate() {
        let line = line.map_err(|err| err.to_string())?;
        if let Some(call) =
            parse_script_line(&line).map_err(|err| format!("line {}: {err}", number + 1))?
        {
            calls.push(call);
        }
    }
    Ok(calls)
}

fn explain(code: Option<&str>, compact: bool) -> Result<ExitCode, String> {
    let catalog = telemetry::Catalog::builtin();
    let entries: Vec<_> = match code {
        Some(code) => vec![
            catalog
                .get(code)
                .ok_or_else(|| format!("{code} is not in the catalog"))?
                .clone(),
        ],
        None => catalog.entries().to_vec(),
    };
    print(
        &serde_json::to_value(entries).map_err(|err| err.to_string())?,
        compact,
    );
    Ok(ExitCode::SUCCESS)
}

fn print(value: &Value, compact: bool) {
    let text = if compact {
        serde_json::to_string(value)
    } else {
        serde_json::to_string_pretty(value)
    };
    println!("{}", text.unwrap_or_default());
}
