//! Shared helpers for the property-test crates.

use proptest::prelude::*;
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

/// Unix seconds of a sane charting range (2002..=2039 keeps every
/// wire form parseable and far from `Timestamp`'s bounds).
pub fn arb_epoch() -> impl Strategy<Value = i64> {
    1_000_000_000_i64..=2_200_000_000
}

/// An RFC 3339 UTC instant for a Unix-second epoch.
#[must_use]
pub fn rfc3339(epoch: i64) -> String {
    jiff::Timestamp::from_second(epoch)
        .expect("range keeps timestamps valid")
        .to_string()
}

/// An arbitrary RFC 3339 UTC instant string.
pub fn arb_instant() -> impl Strategy<Value = String> {
    arb_epoch().prop_map(rfc3339)
}
