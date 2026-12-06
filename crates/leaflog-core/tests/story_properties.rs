//! Property tests for the story page: the wire shape round-trips
//! through serde for any combination of day facts and averages.

mod common;

use common::config;
use leaflog_core::Phase;
use leaflog_core::story::{Period, StoryDay, StoryPage};
use proptest::prelude::*;

/// Any known phase.
fn any_phase() -> impl Strategy<Value = Phase> {
    prop_oneof![
        Just(Phase::Germination),
        Just(Phase::Seedling),
        Just(Phase::Vegetative),
        Just(Phase::Flower),
        Just(Phase::Drying),
        Just(Phase::Curing),
    ]
}

/// Hours figures at sensor precision (whole hundredths of an hour);
/// the wire prints shortest-form floats, so bit-exact round-trips
/// are only meaningful on a quantized grid. Rounding on the integer
/// grid and dividing back yields the nearest double to the decimal,
/// which prints and parses identically.
fn quantized(value: f64, digits: i32) -> f64 {
    let scale = 10_f64.powi(digits);
    (value * scale).round() / scale
}

/// Hours figures: none, a whole hour, or a fractional hour.
fn any_hours() -> impl Strategy<Value = Option<f64>> {
    proptest::option::of((0.0f64..24.0).prop_map(|hours| {
        if hours < 1.0 {
            quantized(hours / 4.0, 2)
        } else {
            quantized(hours, 2)
        }
    }))
}

/// An averaged period: temperatures around grow range.
fn any_period() -> impl Strategy<Value = Period> {
    (
        proptest::option::of(-5.0f64..40.0),
        proptest::option::of(5.0f64..100.0),
        proptest::option::of(0.2f64..2.5),
    )
        .prop_map(|(temperature, humidity, vpd)| Period {
            temperature: temperature.map(|t| quantized(t, 2)),
            humidity: humidity.map(|h| quantized(h, 2)),
            vpd: vpd.map(|vpd| quantized(vpd, 2)),
        })
}

/// A story day with empty entry and photo lists (the averages are
/// what carry information here).
fn any_day() -> impl Strategy<Value = StoryDay> {
    (
        1_u16..=200,
        any_phase(),
        any::<bool>(),
        any::<bool>(),
        any_hours(),
        any_hours(),
        any_hours(),
        any_hours(),
        any_period(),
        any_period(),
    )
        .prop_map(
            |(
                grow_day,
                phase,
                automatic,
                has_observations,
                light_hours,
                temperature_unavailable_hours,
                humidity_unavailable_hours,
                light_unavailable_hours,
                on,
                off,
            )| StoryDay {
                date: format!("2026-03-{grow_day:02}"),
                grow_day,
                phase,
                actions: Vec::new(),
                photos: Vec::new(),
                automatic,
                has_observations,
                light_hours,
                temperature_unavailable_hours,
                humidity_unavailable_hours,
                light_unavailable_hours,
                periods: [on, off],
            },
        )
}

proptest! {
    #![proptest_config(config())]

    /// A story page survives a serde round-trip byte-identically in
    /// structure: every field keeps its value.
    #[test]
    fn a_story_page_round_trips_through_json(
        days in proptest::collection::vec(any_day(), 0..=3),
        photo_dates in proptest::collection::vec("[0-9]{2}", 0..=3),
        before in proptest::option::of("[A-Za-z]{3}"),
    ) {
        let page = StoryPage {
            timezone: String::from("UTC"),
            days,
            before,
            photo_dates,
        };
        let wire = serde_json::to_string(&page).expect("a story page serializes");
        let back: StoryPage = serde_json::from_str(&wire).expect("the wire form parses");
        prop_assert_eq!(back, page);
    }
}
