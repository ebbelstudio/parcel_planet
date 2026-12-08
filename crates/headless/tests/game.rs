//! Game methods of the real pp-headless: the acceptance flow of the test interface spec.

use std::path::Path;
use std::process::{Command, Stdio};

use control::{CallError, Client};
use serde_json::{Value, json};

fn spawn(dir: &Path, dev: bool) -> Client {
    let mut command = Command::new(env!("CARGO_BIN_EXE_pp-headless"));
    command
        .arg("--logs-dir")
        .arg(dir.join("logs"))
        .arg("--crashes-dir")
        .arg(dir.join("crashes"))
        .arg("--content-root")
        .arg(content::repo_root())
        .arg("--log-level")
        .arg("info")
        .current_dir(dir)
        .stderr(Stdio::null());
    if dev {
        command.arg("--dev");
    }
    Client::spawn(command).unwrap()
}

fn rpc_err(err: CallError) -> control::RpcError {
    match err {
        CallError::Rpc(err) => err,
        CallError::Io(err) => panic!("connection: {err}"),
    }
}

const BUY_VAN: &str = r#"{"firm": 0, "command": {"vehicle.buy": {"model": "postvan_a"}}}"#;

#[test]
fn play_a_day_without_help() {
    let dir = tempfile::tempdir().unwrap();
    let mut c = spawn(dir.path(), false);

    let err = rpc_err(c.call("query.world.summary", Value::Null).unwrap_err());
    assert_eq!(err.error_code(), Some("E-HEADLESS-0002"));

    // Without a seed the world is random, and the summary names the seed.
    let random = c.call("game.new", json!({})).unwrap();
    let seed = random["summary"]["seed"].as_u64().unwrap();
    assert!((1..=protocol::replay::MAX_RANDOM_SEED).contains(&seed));

    let started = c.call("game.new", json!({"seed": 7})).unwrap();
    assert_eq!(started["summary"]["citizens"], 300);
    assert_eq!(started["summary"]["seed"], 7);
    let sub = c
        .call(
            "events.subscribe",
            json!({"events": ["vehicle.*", "day.started"]}),
        )
        .unwrap();

    let cash = |c: &mut Client| {
        c.call("query.firm.finances", json!({"firm": 0})).unwrap()["cash_cents"]
            .as_i64()
            .unwrap()
    };
    let before = cash(&mut c);
    let outcome = c
        .call("cmd.send", serde_json::from_str(BUY_VAN).unwrap())
        .unwrap();
    assert!(outcome.get("accepted").is_some(), "{outcome}");

    // A rejection is a normal answer, not an error.
    let rejected = c
        .call(
            "cmd.send",
            json!({"firm": 0, "command": {"vehicle.buy": {"model": "no_such_van"}}}),
        )
        .unwrap();
    assert_eq!(
        rejected["rejected"]["reject"]["code"],
        "vehicle.buy.unknown_model"
    );

    let day = c.call("time.advance", json!({"days": 1})).unwrap();
    assert_eq!(day["ticks"], day["to"]);
    assert_eq!(day["event_counts"]["day.started"], 1);

    let vehicles = c.call("query.firm.vehicles", json!({"firm": 0})).unwrap();
    assert_eq!(vehicles["vehicles"].as_array().unwrap().len(), 1);
    let price = 1_800_000;
    let upkeep = 2_500;
    assert_eq!(
        before - cash(&mut c),
        price + upkeep,
        "only the van and one day of upkeep cost money"
    );

    let polled = c
        .call("events.poll", json!({"subscription": sub["subscription"]}))
        .unwrap();
    let names: Vec<&str> = polled["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["vehicle.purchased", "day.started"]);
    assert_eq!(polled["events"][0]["data"]["firm"], 0);

    let checked = c.call("invariants.check", Value::Null).unwrap();
    assert_eq!(checked["ok"], true);
    assert_eq!(
        c.call("errors.list", Value::Null).unwrap()["matched"],
        0,
        "logs without errors"
    );

    let err = rpc_err(c.call("query.nope", Value::Null).unwrap_err());
    assert_eq!(err.error_code(), Some("E-QUERY-0001"));
    let err = rpc_err(
        c.call("time.advance", json!({"days": 1, "ticks": 5}))
            .unwrap_err(),
    );
    assert_eq!(err.error_code(), Some("E-RPC-0004"));

    let perf = c.call("perf.stats", Value::Null).unwrap();
    assert_eq!(perf["game"]["tick"], day["to"]);
}

#[test]
fn advance_until_event_and_save_load_replay() {
    let dir = tempfile::tempdir().unwrap();
    let mut c = spawn(dir.path(), true);
    c.call("game.new", json!({"seed": 3})).unwrap();
    c.call("cmd.send", serde_json::from_str(BUY_VAN).unwrap())
        .unwrap();
    let until = c
        .call(
            "time.advance",
            json!({"until": "day.started", "max_ticks": 20000}),
        )
        .unwrap();
    assert_eq!(until["stopped_by"]["event"]["day.started"]["day"], 1);
    let stop_tick = until["to"].as_u64().unwrap();

    let saved = c
        .call("game.save", json!({"path": "saves/a.ppsave"}))
        .unwrap();
    assert_eq!(saved["tick"], stop_tick);
    c.call("time.advance", json!({"hours": 2})).unwrap();
    let replay = c
        .call("game.replay", json!({"path": "replay.json"}))
        .unwrap();
    assert_eq!(replay["commands"], 1);
    let summary_after = c.call("query.world.summary", Value::Null).unwrap();

    // The replay plays back with identical checksums.
    let run = c
        .call("replay.run", json!({"path": "replay.json"}))
        .unwrap();
    assert_eq!(run["replay"]["ok"], true, "{run}");
    assert!(run["replay"]["checkpoints_checked"].as_u64().unwrap() > 1);

    // Loading goes back to the saved tick; advancing again gives the same world.
    let loaded = c
        .call("game.load", json!({"path": "saves/a.ppsave"}))
        .unwrap();
    assert_eq!(loaded["tick"], stop_tick);
    c.call("time.advance", json!({"hours": 2})).unwrap();
    assert_eq!(
        c.call("query.world.summary", Value::Null).unwrap(),
        summary_after
    );
}

#[test]
fn intentional_crash_is_reproduced_from_its_report() {
    let dir = tempfile::tempdir().unwrap();
    let mut c = spawn(dir.path(), true);
    c.call("game.new", json!({"seed": 11})).unwrap();
    c.call("cmd.send", serde_json::from_str(BUY_VAN).unwrap())
        .unwrap();
    c.call("time.advance", json!({"hours": 3})).unwrap();

    let err = rpc_err(
        c.call(
            "debug.crash",
            json!({"message": "crash after a van and three hours"}),
        )
        .unwrap_err(),
    );
    assert_eq!(err.error_code(), Some("E-RPC-0005"));
    let folder = err.data.unwrap()["report"].as_str().unwrap().to_owned();

    // Game methods are refused until a new game is loaded.
    let refused = rpc_err(c.call("time.advance", json!({"ticks": 1})).unwrap_err());
    assert_eq!(refused.error_code(), Some("E-HEADLESS-0006"));

    let run = c.call("replay.run", json!({"path": folder})).unwrap();
    assert_eq!(run["replay"]["ok"], true, "{run}");
    assert_eq!(run["crash"]["reproduced"], true, "{run}");
    assert_eq!(run["crash"]["call"]["method"], "debug.crash");
    let (report, replay) = telemetry::crash::read_report(Path::new(&folder)).unwrap();
    assert_eq!(report.seed, Some(11));
    assert_eq!(replay.unwrap()["commands"].as_array().unwrap().len(), 1);
    assert_eq!(
        c.call("errors.list", json!({"code": "E-CRASH"})).unwrap()["matched"],
        1,
        "reproducing writes no second report"
    );

    c.call("game.new", json!({"seed": 1})).unwrap();
    c.call("time.advance", json!({"ticks": 1})).unwrap();
}

/// Every self-check code of `sim` is explained in the error catalog.
#[test]
fn sim_rule_codes_are_in_the_catalog() {
    let catalog = telemetry::Catalog::parse(protocol::ERROR_CODES).unwrap();
    for (code, rule) in sim::RULES {
        let entry = catalog
            .get(code)
            .unwrap_or_else(|| panic!("{code} ({rule}) missing in error-codes.ron"));
        assert!(
            entry.summary.contains(rule),
            "{code}: summary should name the rule {rule}"
        );
    }
}
