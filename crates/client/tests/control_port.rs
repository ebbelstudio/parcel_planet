//! Drives the real pp-client over its control port, like Claude does.

use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};

use control::client::{CallError, Client};
use serde_json::{Value, json};

fn panel_visible(client: &mut Client, id: &str) -> bool {
    let tree = client.call("ui.tree", json!({})).unwrap();
    assert_eq!(tree["issues"], json!([]), "UI issues: {}", tree["issues"]);
    tree["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["id"] == id)
        .unwrap_or_else(|| panic!("{id} missing in ui.tree"))["visible"]
        .as_bool()
        .unwrap()
}

fn game_code(err: CallError) -> String {
    match err {
        CallError::Rpc(err) => err.error_code().unwrap_or_default().to_owned(),
        CallError::Io(err) => panic!("connection failed: {err}"),
    }
}

#[test]
fn finance_panel_opens_by_click_over_the_control_port() {
    let dir = tempfile::tempdir().unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_pp-client"))
        .args(["--view", "gallery", "--hidden", "--control-port", "0", "--logs-dir"])
        .arg(dir.path().join("logs"))
        .arg("--crashes-dir")
        .arg(dir.path().join("crashes"))
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let stderr = BufReader::new(child.stderr.take().unwrap());
    let mut lines = stderr.lines();
    let addr = lines
        .by_ref()
        .map_while(Result::ok)
        .find_map(|l| l.strip_prefix("pp-client control port ").map(str::to_owned))
        .expect("pp-client did not open its control port");
    // Keep draining stderr so that the client never blocks on a full pipe.
    std::thread::spawn(move || lines.for_each(drop));

    let mut client = Client::connect(addr.trim()).unwrap();
    let panel = "gallery.panel.finance";

    client
        .call("ui.click", json!({"id": "gallery.panel.finance.close"}))
        .unwrap();
    assert!(!panel_visible(&mut client, panel));
    client
        .call("ui.click", json!({"id": "gallery.overlays.open_panel"}))
        .unwrap();
    assert!(panel_visible(&mut client, panel));

    let err = client
        .call("ui.click", json!({"id": "gallery.nothing.here"}))
        .unwrap_err();
    assert_eq!(game_code(err), "E-CLIENT-0001");
    // A hidden window is not drawn: the screenshot is refused instead of saved blank.
    let err = client
        .call("screenshot", json!({"path": dir.path().join("x.png")}))
        .unwrap_err();
    assert_eq!(game_code(err), "E-CLIENT-0006");

    let errors = client.call("errors.list", json!({})).unwrap();
    let codes: Vec<&Value> = errors["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| &e["code"])
        .collect();
    assert!(codes.is_empty(), "unexpected errors: {codes:?}");

    assert_eq!(
        client.call("program.shutdown", json!({})).unwrap(),
        json!(true)
    );
    assert!(child.wait().unwrap().success());
}
