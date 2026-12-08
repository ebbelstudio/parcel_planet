//! The game's error catalog is valid on its own and together with the engine's codes.

#[test]
fn game_catalog_is_valid() {
    let game = telemetry::Catalog::parse(protocol::ERROR_CODES).expect("game catalog must parse");
    assert!(game.contains("E-SIM-0001"));
    let merged = telemetry::Catalog::merge(&[telemetry::ENGINE_CODES, protocol::ERROR_CODES])
        .expect("game codes must not repeat engine codes");
    assert!(merged.contains("E-CRASH-0001") && merged.contains("E-SIM-0001"));
}
