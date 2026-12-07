//! Session tests: command order, replays, save games.

use content::ContentSet;
use protocol::*;
use server::{Session, SessionConfig, replay_run};
use std::sync::{Arc, OnceLock};

fn content() -> Arc<ContentSet> {
    static CONTENT: OnceLock<Arc<ContentSet>> = OnceLock::new();
    CONTENT
        .get_or_init(|| {
            Arc::new(
                ContentSet::load_repo_default()
                    .expect("valid content")
                    .content,
            )
        })
        .clone()
}

fn session(seed: u64, firms: u32) -> Session {
    let mut s = GameSettings::new(seed, SetupId::new("small_test").unwrap());
    s.firms = firms;
    Session::new(s, content(), SessionConfig::developer())
        .expect("starts")
        .0
}

fn buy() -> Command {
    Command::VehicleBuy {
        model: VehicleModelId::new("postvan_a").unwrap(),
    }
}

fn set_tier(tier: &str) -> Command {
    Command::PriceSetTier {
        service: ServiceRef::AddOn(AddOnId::new("express").unwrap()),
        tier: PriceTierId::new(tier).unwrap(),
    }
}

const DAY: u64 = 8640;

#[test]
fn commands_run_in_tick_firm_arrival_order() {
    let mut s = session(1, 3);
    let at = Tick(10);
    let seq_b = s.submit(FirmId(2), at, set_tier("cheap"));
    let seq_a = s.submit(FirmId(0), at, set_tier("cheap"));
    let seq_c = s.submit(FirmId(0), Tick(5), set_tier("expensive"));
    let adv = s.advance(20);
    let order: Vec<u64> = adv.outcomes.iter().map(|(seq, _)| *seq).collect();
    assert_eq!(order, vec![seq_c, seq_a, seq_b]);
    assert!(adv.outcomes.iter().all(|(_, o)| o.is_accepted()));
    assert!(adv.violations.is_empty());
}

#[test]
fn replay_reproduces_every_checkpoint() {
    let mut s = session(11, 2);
    assert!(s.send(FirmId(0), buy()).is_accepted());
    s.advance(DAY / 2);
    assert!(s.send(FirmId(1), set_tier("cheap")).is_accepted());
    assert!(!s.send(FirmId(9), buy()).is_accepted());
    s.advance(DAY);
    let replay = s.replay();
    assert!(replay.checkpoints.len() > 10);

    // Through JSON and binary, as stored in crash reports and save games.
    let json = serde_json::to_string(&replay).unwrap();
    let back: Replay = serde_json::from_str(&json).unwrap();
    assert_eq!(back, replay);
    assert_eq!(
        from_binary::<Replay>(&to_binary(&replay).unwrap()).unwrap(),
        replay
    );

    let report = replay_run(&back, content());
    assert!(report.ok, "{report:?}");
    assert_eq!(report.checkpoints_checked, replay.checkpoints.len());
    assert_eq!(report.ticks, s.tick().0);
}

#[test]
fn tampered_replay_is_detected() {
    let mut s = session(12, 1);
    s.advance(100);
    assert!(s.send(FirmId(0), buy()).is_accepted());
    s.advance(500);
    let mut replay = s.replay();
    replay.commands.clear();
    let report = replay_run(&replay, content());
    assert!(!report.ok);
    let d = report.first_divergence.expect("divergence found");
    assert!(d.tick.0 > 100 && d.tick.0 <= 600, "{d:?}");
}

#[test]
fn saved_session_continues_like_the_original() {
    let mut a = session(13, 1);
    assert!(a.send(FirmId(0), buy()).is_accepted());
    a.advance(DAY / 4);
    let bytes = a.save();
    let mut b = Session::load(&bytes, content(), SessionConfig::developer()).expect("loads");
    assert_eq!(a.checksum(), b.checksum());
    a.advance(DAY);
    b.advance(DAY);
    assert_eq!(a.checksum(), b.checksum());
    // The loaded session's replay still replays from game start.
    assert!(replay_run(&b.replay(), content()).ok);
}

#[test]
fn advance_until_stops_at_matching_event() {
    let mut s = session(14, 1);
    let adv = s.advance_until(3 * DAY, |e| matches!(e.event, Event::DayStarted { .. }));
    assert_eq!(adv.to, Tick(DAY));
    let perf = s.perf_stats();
    assert_eq!(perf.ticks_measured, 1000, "timing window");
    assert!(perf.citizens == 300);
}
