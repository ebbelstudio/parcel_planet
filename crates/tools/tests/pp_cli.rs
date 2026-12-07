//! Runs the real pp-cli against the real pp-headless from the same target folder.

use std::path::PathBuf;
use std::process::{Command, Output};

fn pp_cli(args: &[&str]) -> Output {
    let cli = PathBuf::from(env!("CARGO_BIN_EXE_pp-cli"));
    let headless = cli.with_file_name(format!("pp-headless{}", std::env::consts::EXE_SUFFIX));
    assert!(
        headless.exists(),
        "build pp-headless first: cargo build -p headless ({})",
        headless.display()
    );
    let dir = tempfile::tempdir().unwrap();
    // pp-headless writes logs/ and crashes/ into its working folder.
    Command::new(cli)
        .args(args)
        .current_dir(dir.path())
        .output()
        .unwrap()
}

#[test]
fn call_script_and_explain() {
    let out = pp_cli(&["--compact", "call", "log.stats"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stats: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert!(stats["ring_capacity"].as_u64().unwrap() > 0);

    let out = pp_cli(&["call", "nope.nothing"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("E-RPC-0003"));

    let out = pp_cli(&["--compact", "explain", "E-RPC-0003"]);
    assert!(String::from_utf8_lossy(&out.stdout).contains("Unbekannte Methode"));

    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("session.txt");
    std::fs::write(&script, "# one session\ndebug.log level=error message=first code=E-RPC-0004\nerrors.list {\"limit\": 5}\n").unwrap();
    let out = pp_cli(&["--dev", "--compact", "script", script.to_str().unwrap()]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let lines: Vec<serde_json::Value> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(lines.len(), 2);
    assert_eq!(
        lines[1]["entries"][0]["message"], "first",
        "state is kept between script lines"
    );
}
