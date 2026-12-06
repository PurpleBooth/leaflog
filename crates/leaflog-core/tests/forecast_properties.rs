//! Property tests for `forecast`: the phase windows stay ordered and
//! contiguous for any combination of pins, plans and overrides.

mod common;

use common::config;
use leaflog_core::Phase;
use leaflog_core::forecast::{
    Actuals, Day, ForecastInput, PhaseDefaults, PhaseWindow, forecast, phase_at,
};
use leaflog_core::grows::PhotoperiodType;
use proptest::prelude::*;

/// Either photoperiod type.
fn any_photoperiod() -> impl Strategy<Value = PhotoperiodType> {
    prop_oneof![
        Just(PhotoperiodType::Photoperiod),
        Just(PhotoperiodType::Auto),
    ]
}

/// A grow-day pin, or none.
fn any_pin() -> impl Strategy<Value = Option<Day>> {
    proptest::option::of(0_i64..=400)
}

/// Arbitrary logged actuals: every boundary optionally pinned.
fn any_actuals() -> impl Strategy<Value = Actuals> {
    (
        any_pin(),
        any_pin(),
        any_pin(),
        any::<bool>(),
        any_pin(),
        any_pin(),
        any_pin(),
        any_pin(),
        any_pin(),
    )
        .prop_map(
            |(
                flip_day,
                harvest_day,
                trichome_check_day,
                germinated,
                germination_start,
                seedling_start,
                vegetative_start,
                flower_start,
                curing_start,
            )| Actuals {
                flip_day,
                harvest_day,
                trichome_check_day,
                germinated,
                germination_start,
                seedling_start,
                vegetative_start,
                flower_start,
                curing_start,
            },
        )
}

/// Arbitrary forecast inputs: either photoperiod type, an optional
/// veg plan, optional autoflower totals, an optional flower-days
/// override, and arbitrary pins.
fn any_input() -> impl Strategy<Value = ForecastInput> {
    (
        any_photoperiod(),
        proptest::option::of(0_u8..=13),
        proptest::option::of((40_i64..=150, 0_i64..=90)),
        proptest::option::of((50_i64..=120, 0_i64..=60)),
        any_actuals(),
    )
        .prop_map(
            |(photoperiod, planned_veg_weeks, auto_span, flower_span, actuals)| ForecastInput {
                photoperiod,
                planned_veg_weeks,
                auto_total_days: auto_span.map(|(lo, extra)| (lo, lo + extra)),
                flower_days_override: flower_span.map(|(lo, extra)| (lo, lo + extra)),
                defaults: PhaseDefaults::default(),
                actuals,
            },
        )
}

/// The phase chain the windows must follow, in order.
const EXPECTED_PHASES: [Phase; 6] = [
    Phase::Germination,
    Phase::Seedling,
    Phase::Vegetative,
    Phase::Flower,
    Phase::Drying,
    Phase::Curing,
];

proptest! {
    #![proptest_config(config())]

    /// For any pins, plans and overrides the phase windows come out
    /// ordered, contiguous and within their own bounds.
    #[test]
    fn windows_stay_ordered_and_contiguous(input in any_input()) {
        let windows = forecast(&input);
        prop_assert!(windows.len() <= 6, "at most one window per phase");
        for (index, window) in windows.iter().enumerate() {
            prop_assert_eq!(window.phase, EXPECTED_PHASES[index], "window {:?} follows the chain", index);
            prop_assert!(window.earliest_start <= window.likely_start);
            prop_assert!(window.likely_start <= window.latest_start);
            prop_assert!(window.earliest_end <= window.likely_end);
            prop_assert!(window.likely_end <= window.latest_end);
            prop_assert!(window.likely_start <= window.likely_end, "window {index} never ends before it starts");
            if index > 0 {
                let previous = &windows[index - 1];
                prop_assert!(window.likely_start >= previous.likely_end, "window {index} starts after window {} ends", index - 1);
                prop_assert!(window.earliest_start >= previous.earliest_start, "earliest starts never go backwards");
            }
        }
        // The chain may stop at the open-ended vegetative window, but
        // it always has the first three phases.
        prop_assert!(windows.len() >= 3, "germination, seedling and veg always exist");
    }

    /// Every day inside a window's likely span reads as that
    /// window's phase (D189: the one Phase lookup). Windows clamped
    /// down to a point by forward compression own no days, so they
    /// are skipped.
    #[test]
    fn days_inside_a_window_read_as_its_phase(input in any_input(), offset in 0_i64..=400) {
        let windows: Vec<PhaseWindow> = forecast(&input);
        for window in &windows {
            let span = window.likely_end - window.likely_start;
            if span <= 0 {
                continue; // collapsed to a point: it owns no days
            }
            let day = window.likely_start + offset % span;
            prop_assert_eq!(phase_at(&windows, day), window.phase);
        }
    }
}
