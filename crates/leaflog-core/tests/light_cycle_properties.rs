//! Property tests for `light_cycle`: clock times, the daily
//! lights-on intervals and wire-form validation.

mod common;

use common::config;
use leaflog_core::Phase;
use leaflog_core::grows::PhotoperiodType;
use leaflog_core::light_cycle::{
    ClockTime, LightCycle, LightCycleError, LightCycleInput, MAX_HOURS_ON, PhaseHours,
    PhaseHoursInput, day_light_intervals,
};
use proptest::prelude::*;

const DAY: i64 = 24 * 3_600;

/// Either photoperiod type.
fn any_photoperiod() -> impl Strategy<Value = PhotoperiodType> {
    prop_oneof![
        Just(PhotoperiodType::Photoperiod),
        Just(PhotoperiodType::Auto),
    ]
}

/// A lit phase with a hours-on override for exactly that phase.
fn lit_phase_with_hours() -> impl Strategy<Value = (Phase, u8)> {
    (0u8..4, 1u8..=MAX_HOURS_ON).prop_map(|(index, hours)| {
        let phase = match index {
            0 => Phase::Germination,
            1 => Phase::Seedling,
            2 => Phase::Vegetative,
            _ => Phase::Flower,
        };
        (phase, hours)
    })
}

/// The override set for one phase only.
fn override_for(phase: Phase, hours: u8) -> PhaseHours {
    match phase {
        Phase::Germination => PhaseHours {
            germination: Some(hours),
            ..PhaseHours::default()
        },
        Phase::Seedling => PhaseHours {
            seedling: Some(hours),
            ..PhaseHours::default()
        },
        Phase::Vegetative => PhaseHours {
            vegetative: Some(hours),
            ..PhaseHours::default()
        },
        Phase::Flower => PhaseHours {
            flower: Some(hours),
            ..PhaseHours::default()
        },
        Phase::Drying | Phase::Curing => PhaseHours::default(),
    }
}

/// The raw wire form with one phase's hours set.
fn input_for(phase: Phase, hours: i64) -> LightCycleInput {
    let hours_on = match phase {
        Phase::Germination => PhaseHoursInput {
            germination: Some(hours),
            ..PhaseHoursInput::default()
        },
        Phase::Seedling => PhaseHoursInput {
            seedling: Some(hours),
            ..PhaseHoursInput::default()
        },
        Phase::Vegetative => PhaseHoursInput {
            vegetative: Some(hours),
            ..PhaseHoursInput::default()
        },
        Phase::Flower => PhaseHoursInput {
            flower: Some(hours),
            ..PhaseHoursInput::default()
        },
        Phase::Drying | Phase::Curing => PhaseHoursInput::default(),
    };
    LightCycleInput {
        lights_on: None,
        hours_on,
    }
}

proptest! {
    #![proptest_config(config())]

    /// Every wall-clock time round-trips through its `HH:MM` text,
    /// its minutes and its serde form.
    #[test]
    fn clock_time_round_trips(hour in 0u8..24, minute in 0u8..60) {
        let time = ClockTime { hour, minute };
        prop_assert_eq!(ClockTime::parse(&time.to_string()), Ok(time));
        prop_assert_eq!(time.minutes_since_midnight(), u32::from(hour) * 60 + u32::from(minute));
        let json = serde_json::to_string(&time).unwrap();
        prop_assert_eq!(serde_json::from_str::<ClockTime>(&json).ok(), Some(time));
    }

    /// A single-digit hour parses; hours past 23 and minutes past 59
    /// are rejected.
    #[test]
    fn clock_time_bounds(hour in 24u32..100, minute in 60u32..100, small in 0u8..10) {
        prop_assert_eq!(
            ClockTime::parse(&format!("{small}:05")),
            Ok(ClockTime { hour: small, minute: 5 })
        );
        for text in [format!("{hour:02}:00"), format!("07:{minute:02}")] {
            prop_assert!(matches!(
                ClockTime::parse(&text),
                Err(LightCycleError::BadLightsOn(_))
            ));
        }
    }

    /// The daily intervals cover the whole day, alternate off/on,
    /// never overlap or gap, and light exactly the phase's hours.
    #[test]
    fn day_intervals_cover_and_sum_the_lit_hours(
        hour in 0u8..24,
        minute in 0u8..60,
        (phase, hours) in lit_phase_with_hours(),
        photoperiod in any_photoperiod(),
        midnight in -4_000_000_000i64..4_000_000_000,
    ) {
        let cycle = LightCycle {
            lights_on: Some(ClockTime { hour, minute }),
            hours_on: override_for(phase, hours),
        };
        let intervals = day_light_intervals(&cycle, phase, photoperiod, midnight);
        prop_assert!(!intervals.is_empty(), "a lit phase has a schedule");
        prop_assert_eq!(intervals.first().map(|i| i.0), Some(midnight));
        prop_assert_eq!(intervals.last().map(|i| i.1), Some(midnight + DAY));
        let mut lit_seconds = 0_i64;
        for (index, (start, end, on)) in intervals.iter().copied().enumerate() {
            prop_assert!(start < end, "interval {index} is not empty");
            prop_assert!(start >= midnight && end <= midnight + DAY, "interval {index} stays in the day");
            if index > 0 {
                let (_, previous_end, previous_on) = intervals[index - 1];
                prop_assert_eq!(previous_end, start, "no gap before interval {:?}", index);
                prop_assert_ne!(on, previous_on, "off and on alternate");
            }
            if on {
                lit_seconds += end - start;
            }
        }
        prop_assert_eq!(lit_seconds, i64::from(hours) * 3_600);
        // The lights-on instant itself is lit.
        let on_offset = i64::from(hour) * 3_600 + i64::from(minute) * 60;
        let containing = intervals
            .iter()
            .find(|(start, end, _)| *start <= midnight + on_offset && midnight + on_offset < *end);
        prop_assert_eq!(containing.map(|interval| interval.2), Some(true));
    }

    /// Unlit phases (drying, curing) never schedule light.
    #[test]
    fn unlit_phases_have_no_intervals(
        hour in 0u8..24, minute in 0u8..60, photoperiod in any_photoperiod(),
    ) {
        let cycle = LightCycle {
            lights_on: Some(ClockTime { hour, minute }),
            hours_on: PhaseHours::default(),
        };
        prop_assert!(day_light_intervals(&cycle, Phase::Drying, photoperiod, 0).is_empty());
        prop_assert!(day_light_intervals(&cycle, Phase::Curing, photoperiod, 0).is_empty());
    }

    /// Valid wire forms validate into the stored form; hours outside
    /// 1..=24 are rejected with the offending phase and value.
    #[test]
    fn validate_round_trips_in_range_and_rejects_the_rest(
        hour in 0u8..24, minute in 0u8..60,
        (phase, hours) in lit_phase_with_hours(),
        out_of_range in 25_i64..1_000,
    ) {
        let lights_on = format!("{hour:02}:{minute:02}");
        let input = LightCycleInput {
            lights_on: Some(lights_on.clone()),
            hours_on: input_for(phase, i64::from(hours)).hours_on,
        };
        let valid = input.validate().expect("in-range hours validate");
        prop_assert_eq!(valid.lights_on, Some(ClockTime { hour, minute }));
        prop_assert_eq!(override_for(phase, hours), valid.hours_on);

        let rejected = input_for(phase, out_of_range).validate();
        prop_assert_eq!(
            rejected,
            Err(LightCycleError::HoursOnRange { phase, value: Some(out_of_range) })
        );
    }

    /// A stored Light Cycle survives a JSON round-trip untouched.
    #[test]
    fn light_cycle_survives_json(hour in 0u8..24, minute in 0u8..60, hours in 1u8..=MAX_HOURS_ON) {
        let cycle = LightCycle {
            lights_on: Some(ClockTime { hour, minute }),
            hours_on: override_for(Phase::Vegetative, hours),
        };
        let json = serde_json::to_string(&cycle).unwrap();
        prop_assert_eq!(serde_json::from_str::<LightCycle>(&json).ok(), Some(cycle));
    }
}

/// An on-time with minutes offsets the on block by 6:30, not 6:00 —
/// the minute part of the clock time carries into the schedule.
#[test]
fn an_on_time_with_minutes_offsets_by_the_minute_part() {
    let cycle = LightCycle {
        lights_on: Some(ClockTime {
            hour: 6,
            minute: 30,
        }),
        hours_on: PhaseHours {
            vegetative: Some(18),
            ..PhaseHours::default()
        },
    };
    let intervals = day_light_intervals(&cycle, Phase::Vegetative, PhotoperiodType::Photoperiod, 0);
    let first_on = 6 * 3_600 + 30 * 60;
    assert_eq!(
        intervals,
        vec![
            (0, 30 * 60, true),
            (30 * 60, first_on, false),
            (first_on, DAY, true)
        ],
        "the 18 h block starting 06:30 spills 00:00-00:30 from yesterday"
    );
}

/// An on block that starts at midnight and runs all day tiles the
/// day edge-to-edge without zero-length padding intervals.
#[test]
fn a_midnight_on_time_tiles_without_padding() {
    let cycle = LightCycle {
        lights_on: Some(ClockTime { hour: 0, minute: 0 }),
        hours_on: PhaseHours {
            vegetative: Some(12),
            ..PhaseHours::default()
        },
    };
    let intervals = day_light_intervals(&cycle, Phase::Vegetative, PhotoperiodType::Photoperiod, 0);
    assert_eq!(
        intervals,
        vec![(0, 12 * 3_600, true), (12 * 3_600, DAY, false)],
        "exactly two intervals: on then off, no zero-length ends"
    );
}
