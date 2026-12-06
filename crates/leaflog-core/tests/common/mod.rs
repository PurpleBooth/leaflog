//! Shared helpers for the property-test crates.

use proptest::test_runner::{Config, RngSeed};

/// The project's proptest configuration: deterministic seed, no
/// failure-persistence files, default case count.
#[must_use]
pub fn config() -> Config {
    Config {
        rng_seed: RngSeed::Fixed(0x1EAF_10C5),
        failure_persistence: None,
        ..Config::default()
    }
}
