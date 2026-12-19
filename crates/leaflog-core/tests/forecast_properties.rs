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
        prop_assert!(windows.len() >= 3, "germination, seedling and veg always exist");
    }

    /// Every day inside a window's likely span reads as that window's phase
    /// (the one Phase lookup) — except human-gated windows without a pin:
    /// flowering, drying and curing never start by age, so their projected
    /// spans keep reading the preceding biological phase. Windows clamped
    /// down to a point by forward compression own no days, so they are
    /// skipped.
    #[test]
    fn days_inside_a_window_read_as_its_phase(input in any_input(), offset in 0_i64..=400) {
        let windows: Vec<PhaseWindow> = forecast(&input);
        for window in &windows {
            let span = window.likely_end - window.likely_start;
            if span <= 0 {
                continue;
            }
            let day = window.likely_start + offset % span;
            let reads_as_itself = window.starts_by_age();
            if reads_as_itself {
                prop_assert_eq!(phase_at(&windows, day), window.phase);
            } else {
                prop_assert_ne!(
                    phase_at(&windows, day),
                    window.phase,
                    "unpinned {:?} never reads by age",
                    window.phase
                );
            }
        }
    }
}

/// Early logged actuals: the flip lands inside the first week, the
/// harvest pin inside the vegetative stretch — reality contradicting
/// the predicted chain.
fn early_pins() -> impl Strategy<Value = Actuals> {
    (
        0_i64..=6,
        proptest::option::of(8_i64..=40),
        proptest::option::of(10_i64..=40),
    )
        .prop_map(|(flip, harvest, trichome)| Actuals {
            flip_day: Some(flip),
            harvest_day: harvest,
            trichome_check_day: trichome,
            ..Actuals::default()
        })
}

proptest! {
    #![proptest_config(config())]

    /// Even when logged reality lands inside the predicted chain, the
    /// windows stay ordered, contiguous and inside their own bands.
    #[test]
    fn early_actuals_still_produce_a_coherent_chain(
        photoperiod in any_photoperiod(),
        weeks in 1_u8..=13,
        actuals in early_pins(),
    ) {
        let input = ForecastInput {
            photoperiod,
            planned_veg_weeks: Some(weeks),
            auto_total_days: None,
            flower_days_override: None,
            defaults: PhaseDefaults::default(),
            actuals,
        };
        let windows = forecast(&input);
        prop_assert!(windows.len() >= 3);
        for (index, window) in windows.iter().enumerate() {
            prop_assert_eq!(window.phase, EXPECTED_PHASES[index]);
            prop_assert!(window.earliest_start <= window.likely_start);
            prop_assert!(window.likely_start <= window.latest_start);
            prop_assert!(window.earliest_end <= window.likely_end);
            prop_assert!(window.likely_end <= window.latest_end);
            prop_assert!(window.likely_start <= window.likely_end);
            if index > 0 {
                prop_assert!(window.likely_start >= windows[index - 1].likely_end);
                prop_assert!(window.earliest_start >= windows[index - 1].earliest_start);
            }
        }
    }
}

/// The photoperiod vegetative window spans exactly the planned
/// weeks, with a three-day late tail; without logged boundaries the
/// window is not marked actual.
#[test]
fn the_vegetative_window_spans_the_planned_weeks() {
    let input = ForecastInput {
        photoperiod: PhotoperiodType::Photoperiod,
        planned_veg_weeks: Some(4),
        auto_total_days: None,
        flower_days_override: None,
        defaults: PhaseDefaults::default(),
        actuals: Actuals::default(),
    };
    let windows = forecast(&input);
    let veg = windows
        .iter()
        .find(|window| window.phase == Phase::Vegetative)
        .expect("a planned photoperiod has a vegetative window");
    assert_eq!(veg.earliest_end, veg.likely_start + 28);
    assert_eq!(veg.likely_end, veg.likely_start + 28);
    assert_eq!(
        veg.latest_end,
        veg.likely_start + 31,
        "the late tail is three days"
    );
    assert!(!veg.actual_start);
}

/// A logged flip marks the vegetative window as actual even when no
/// other boundary is known.
#[test]
fn a_logged_flip_marks_vegetative_as_actual() {
    let input = ForecastInput {
        photoperiod: PhotoperiodType::Photoperiod,
        planned_veg_weeks: Some(1),
        auto_total_days: None,
        flower_days_override: None,
        defaults: PhaseDefaults::default(),
        actuals: Actuals {
            flip_day: Some(30),
            ..Actuals::default()
        },
    };
    let windows = forecast(&input);
    let veg = windows
        .iter()
        .find(|window| window.phase == Phase::Vegetative)
        .expect("a planned photoperiod has a vegetative window");
    assert!(
        veg.actual_start,
        "the flip pin is enough to mark the window actual"
    );
}

/// A pinned vegetative start marks the window actual all by itself:
/// no flip and no flower start are needed.
#[test]
fn a_pinned_vegetative_start_marks_vegetative_as_actual() {
    let input = ForecastInput {
        photoperiod: PhotoperiodType::Photoperiod,
        planned_veg_weeks: Some(1),
        auto_total_days: None,
        flower_days_override: None,
        defaults: PhaseDefaults::default(),
        actuals: Actuals {
            vegetative_start: Some(20),
            ..Actuals::default()
        },
    };
    let windows = forecast(&input);
    let veg = windows
        .iter()
        .find(|window| window.phase == Phase::Vegetative)
        .expect("a planned photoperiod has a vegetative window");
    assert!(
        veg.actual_start,
        "the vegetative pin alone marks the window actual"
    );
}

/// The autoflower cap and a logged trichome check settle the flower
/// end together: the cap wins when it is the later claim.
#[test]
fn autoflower_caps_and_trichome_checks_settle_the_flower_end() {
    let input = |trichome| ForecastInput {
        photoperiod: PhotoperiodType::Auto,
        planned_veg_weeks: None,
        auto_total_days: Some((75, 85)),
        flower_days_override: Some((60, 70)),
        defaults: PhaseDefaults::default(),
        actuals: Actuals {
            trichome_check_day: trichome,
            ..Actuals::default()
        },
    };
    let windows = forecast(&input(None));
    let flower = windows
        .iter()
        .find(|window| window.phase == Phase::Flower)
        .expect("a capped auto has a flower window");
    assert_eq!(
        flower.likely_end, 88,
        "auto cap 80 vs override floor 88: the later claim wins"
    );

    let checked = forecast(&input(Some(50)));
    let flower = checked
        .iter()
        .find(|window| window.phase == Phase::Flower)
        .expect("a capped auto has a flower window");
    assert_eq!(
        flower.likely_end, 88,
        "an early trichome check nudges but never shortens below the floor"
    );
}
