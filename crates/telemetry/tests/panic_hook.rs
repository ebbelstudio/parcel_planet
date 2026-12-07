//! The panic hook is process-wide, so it gets its own test binary.

use telemetry::crash::{self, CrashReporter, LOG_FILE};
use telemetry::{Config, CrashExtras, TailQuery, Telemetry};

#[test]
fn panic_writes_report_with_replay() {
    let dir = tempfile::tempdir().unwrap();
    let logs = dir.path().join("logs");
    let telemetry = Telemetry::new(Config {
        logs_dir: Some(logs.clone()),
        ..Config::memory("pp-test")
    });
    telemetry.install_global().unwrap();
    telemetry.set_tick(7);
    tracing::info!(system = "sim", "before crash");

    let reporter = CrashReporter::new(dir.path().join("crashes"), "0.1.0", telemetry.clone());
    reporter.set_provider(|| CrashExtras {
        seed: Some(9),
        replay: Some(serde_json::json!({"seed": 9})),
        ..Default::default()
    });
    reporter.install_panic_hook();

    let result = std::thread::Builder::new()
        .name("sim-worker".into())
        .spawn(|| panic!("intentional test crash"))
        .unwrap()
        .join();
    assert!(result.is_err());

    let folder = reporter.last_report().expect("report folder");
    let (report, replay) = crash::read_report(&folder).unwrap();
    assert_eq!(report.message, "intentional test crash");
    assert_eq!(report.thread.as_deref(), Some("sim-worker"));
    assert_eq!((report.tick, report.seed), (7, Some(9)));
    assert!(report.location.unwrap().contains("panic_hook.rs"));
    assert_eq!(replay.unwrap()["seed"], 9);
    let tail = std::fs::read_to_string(folder.join(LOG_FILE)).unwrap();
    assert!(tail.contains("before crash") && tail.contains("E-CRASH-0001"));
    assert_eq!(telemetry.errors(&TailQuery::default()).entries.len(), 1);

    // An expected panic is caught without a second report.
    let caught = crash::catch_expected(|| -> u8 { panic!("expected {}", 1) });
    assert_eq!(caught.unwrap_err(), "expected 1");
    assert_eq!(reporter.last_report().as_deref(), Some(folder.as_path()));
    assert_eq!(telemetry.errors(&TailQuery::default()).entries.len(), 1);
    // The crash entry is flushed to the log file right away.
    let file = std::fs::read_dir(&logs)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    assert!(
        std::fs::read_to_string(file)
            .unwrap()
            .contains("E-CRASH-0001")
    );
}
