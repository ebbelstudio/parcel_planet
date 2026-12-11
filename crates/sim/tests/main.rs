//! The integration tests of the simulation, one module per file, built as a
//! single test program (`autotests = false` in Cargo.toml). A new file in
//! tests/ needs its `mod` line here; the guard `sim_tests_are_all_in_main`
//! checks that none is missing. Run one file: `cargo test -p sim --test
//! sim_tests town::`.

mod blueprints;
mod chain_a;
mod chain_contract;
mod chain_g;
mod chain_h;
mod chain_manifest;
mod chain_worlds;
mod game;
mod lots;
mod parking;
mod pedestrians;
mod spur_b;
mod terrain;
mod town;
mod town_net;
mod traffic;
