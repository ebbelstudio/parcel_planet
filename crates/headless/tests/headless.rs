//! Drives the real pp-headless binary over stdin/stdout and the control port.

use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};

use control::Client;
use serde_json::{Value, json};

fn headless(dir: &Path, extra: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_pp-headless"));
    command
        .arg("--logs-dir")
        .arg(dir.join("logs"))
        .arg("--crashes-dir")
        .arg(dir.join("crashes"))
        .args(extra)
        .stderr(Stdio::null());
    command
}

#[test]
fn logs_errors_and_crash_report_over_stdio() {
    let dir = tempfile::tempdir().unwrap();
    let mut client = Client::spawn(headless(dir.path(), &["--dev"])).unwrap();

    let info = client.call("program.info", Value::Null).unwrap();
    assert_eq!(
        (info["program"].as_str(), info["dev"].as_bool()),
        (Some("pp-headless"), Some(true))
    );

    client
        .call("debug.log", json!({"level": "error", "message": "parcel without sender", "code": "E-RPC-0004", "system": "sim"}))
        .unwrap();
    client
        .call(
            "debug.log",
            json!({"level": "info", "message": "just info"}),
        )
        .unwrap();
    let errors = client.call("errors.list", Value::Null).unwrap();
    assert_eq!(errors["entries"].as_array().unwrap().len(), 1);
    assert_eq!(errors["entries"][0]["system"], "sim");
    let tail = client
        .call("log.tail", json!({"contains": "just info"}))
        .unwrap();
    assert_eq!(tail["matched"], 1);

    // Intentional crash: the program survives, answers with E-RPC-0005 and the report folder.
    let err = client
        .call("debug.crash", json!({"message": "test crash 42"}))
        .unwrap_err();
    let control::CallError::Rpc(err) = err else {
        panic!("{err}")
    };
    assert_eq!(err.error_code(), Some("E-RPC-0005"));
    let report_dir = err.data.as_ref().unwrap()["report"]
        .as_str()
        .unwrap()
        .to_owned();
    let (report, _) = telemetry::crash::read_report(Path::new(&report_dir)).unwrap();
    assert_eq!(report.message, "test crash 42");
    assert_eq!(report.program, "pp-headless");

    let info = client.call("program.info", Value::Null).unwrap();
    assert!(info["broken"].as_str().unwrap().contains("debug.crash"));
    let errors = client
        .call("errors.list", json!({"code": "E-CRASH"}))
        .unwrap();
    assert_eq!(errors["matched"], 1);

    let perf = client.call("perf.stats", Value::Null).unwrap();
    assert!(perf["memory_rss_bytes"].as_u64().unwrap() > 0);

    client.call("program.shutdown", Value::Null).unwrap();
    assert!(client.close().unwrap().unwrap().success());

    // Log file with the crash on disk.
    let log_file = std::fs::read_dir(dir.path().join("logs"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let text = std::fs::read_to_string(log_file).unwrap();
    assert!(text.contains("E-CRASH-0001") && text.contains("pp-headless stopped"));
}

#[test]
fn debug_methods_need_dev_mode() {
    let dir = tempfile::tempdir().unwrap();
    let mut client = Client::spawn(headless(dir.path(), &[])).unwrap();
    let err = client.call("debug.crash", Value::Null).unwrap_err();
    assert!(err.to_string().starts_with("E-HEADLESS-0001"), "{err}");
    // End of stdin ends the program.
    assert!(client.close().unwrap().unwrap().success());
}

#[test]
fn control_port_without_stdio() {
    let dir = tempfile::tempdir().unwrap();
    let mut child = headless(dir.path(), &["--control-port", "0", "--no-stdio"])
        .stdin(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stderr = BufReader::new(child.stderr.take().unwrap());
    let mut line = String::new();
    let addr = loop {
        line.clear();
        assert!(stderr.read_line(&mut line).unwrap() > 0, "no port line");
        if let Some(addr) = line.trim().strip_prefix("pp-headless control port ") {
            break addr.to_owned();
        }
    };
    let mut client = Client::connect(addr.as_str()).unwrap();
    let methods = client.call("rpc.methods", Value::Null).unwrap();
    assert!(
        methods
            .as_array()
            .unwrap()
            .iter()
            .any(|m| m["name"] == "events.poll")
    );
    client.call("program.shutdown", Value::Null).unwrap();
    assert!(child.wait().unwrap().success());
}
