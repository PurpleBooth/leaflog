//! Property tests for `light_timeline`: the schedule and sensor
//! staircases tile their window edge-to-edge, resolve keeps the
//! schedule prefix and sensor suffix apart, and any positive reading
//! counts as lights-on.

mod common;

use common::config;
use leaflog_core::Phase;
use leaflog_core::forecast::{Actuals, PhaseDefaults, PhaseWindow};
use leaflog_core::grows::PhotoperiodType;
use leaflog_core::light_cycle::{ClockTime, LightCycle, PhaseHours};
use leaflog_core::light_timeline::{
    LightInterval, light_value_is_on, resolve_light_periods, schedule_light_on_at,
    schedule_light_periods, sensor_light_periods,
};
use proptest::prelude::*;

const DAY: i64 = 24 * 3_600;
const GROW_START: &str = "2026-03-01";

/// Unix seconds for an RFC 3339 stamp (the tests only feed valid ones).
fn epoch_of(stamp: &str) -> i64 {
    stamp
        .parse::<jiff::Timestamp>()
        .expect("tests feed valid stamps")
        .as_second()
}

/// A vegetative-only forecast: every day of the window reads as lit.
fn vegetative_windows() -> Vec<PhaseWindow> {
    vec![PhaseWindow {
        phase: Phase::Vegetative,
        earliest_start: 0,
        likely_start: 0,
        latest_start: 0,
        earliest_end: 300,
        likely_end: 300,
        latest_end: 300,
        actual_start: false,
    }]
}

/// A cycle with lights on at 06:00 UTC-sharp and `hours` on.
fn cycle_with(hours: u8) -> LightCycle {
    LightCycle {
        lights_on: Some(ClockTime { hour: 6, minute: 0 }),
        hours_on: PhaseHours {
            vegetative: Some(hours),
            ..PhaseHours::default()
        },
    }
}

/// RFC 3339 for a UTC offset from 2026-03-10T00:00:00Z.
fn at_offset(seconds: i64) -> String {
    let epoch = epoch_of("2026-03-10T00:00:00Z") + seconds;
    jiff::Timestamp::from_second(epoch)
        .expect("range keeps timestamps valid")
        .to_string()
}

proptest! {
    #![proptest_config(config())]

    /// However long the lights stay on, the schedule tiles the window
    /// edge-to-edge with alternating non-empty intervals, every
    /// on-block lasts exactly its hours in absolute time, and the
    /// point lookup agrees with the interval it lands in.
    #[test]
    fn the_schedule_tiles_and_the_point_lookup_agrees(
        hours in 1_u8..=23,
        from_hour in 0_i64..=12,
        span_days in 1_i64..=3,
    ) {
        let from = at_offset(from_hour * 3_600);
        let to = at_offset((from_hour + span_days * 24) * 3_600);
        let schedule = schedule_light_periods(
            &from,
            &to,
            "UTC",
            GROW_START,
            &vegetative_windows(),
            &cycle_with(hours),
            PhotoperiodType::Photoperiod,
        );
        prop_assert!(!schedule.is_empty(), "a lit phase yields a schedule");

        // Tiling: starts ascend, no empty intervals, edge to edge,
        // adjacent states alternate.
        prop_assert_eq!(epoch_of(&schedule[0].start), epoch_of(&from));
        prop_assert_eq!(epoch_of(&schedule[schedule.len() - 1].end), epoch_of(&to));
        for (index, interval) in schedule.iter().enumerate() {
            let (start, end) = (epoch_of(&interval.start), epoch_of(&interval.end));
            prop_assert!(start < end, "interval {index} is non-empty");
            if index > 0 {
                let previous = &schedule[index - 1];
                prop_assert_eq!(epoch_of(&previous.end), start, "intervals stay adjacent");
                prop_assert!(previous.on != interval.on, "states alternate");
            }
            // Every interior on-block lasts exactly its hours in
            // absolute time; edge blocks are clipped by the window.
            if interval.on && start > epoch_of(&from) && end < epoch_of(&to) {
                prop_assert_eq!(end - start, i64::from(hours) * 3_600);
            }
            // The point lookup agrees mid-interval and at the edge:
            // a lights-off instant already reads dark (end exclusive).
            let mid = jiff::Timestamp::from_second((start + end) / 2)
                .expect("midpoints are valid")
                .to_string();
            prop_assert_eq!(schedule_light_on_at(&mid, "UTC", GROW_START, &vegetative_windows(), &cycle_with(hours), PhotoperiodType::Photoperiod), Some(interval.on));
            if end < epoch_of(&to) {
                let edge = jiff::Timestamp::from_second(end).expect("edges are valid").to_string();
                let expected_on = schedule[index + 1].on;
                prop_assert_eq!(schedule_light_on_at(&edge, "UTC", GROW_START, &vegetative_windows(), &cycle_with(hours), PhotoperiodType::Photoperiod), Some(expected_on));
            }
        }
    }

    /// The sensor staircase covers exactly [first reading, to]: each
    /// reading holds until the next, the last until the window end,
    /// states alternate, and out-of-window or non-finite readings
    /// vanish.
    #[test]
    fn the_sensor_staircase_holds_until_the_next_reading(
        first_offset in 0_i64..=3_600,
        second_offset in 3_601_i64..=2 * DAY,
        first_on in any::<bool>(),
        second_on in any::<bool>(),
    ) {
        let from = at_offset(0);
        let to = at_offset(2 * DAY);
        let staircase = vec![
            (epoch_of(&from) + first_offset, if first_on { 42.0 } else { -1.0 }),
            (epoch_of(&from) + second_offset, if second_on { 0.5 } else { 0.0 }),
        ];
        let periods = sensor_light_periods(&from, &to, &staircase);
        prop_assert_eq!(epoch_of(&periods[0].start), epoch_of(&from) + first_offset);
        prop_assert_eq!(epoch_of(&periods[periods.len() - 1].end), epoch_of(&to));
        if first_on == second_on {
            prop_assert_eq!(periods.len(), 1, "equal states merge into one hold");
            prop_assert_eq!(periods[0].on, first_on);
        } else {
            prop_assert_eq!(periods.len(), 2);
            prop_assert_eq!(epoch_of(&periods[0].end), epoch_of(&from) + second_offset);
            prop_assert_eq!(periods[0].on, first_on);
            prop_assert_eq!(periods[1].on, second_on);
            prop_assert!(periods[0].on != periods[1].on);
        }
    }

    /// Resolve keeps the schedule's pre-sensor prefix and the sensor
    /// tail: nothing from the schedule survives past the first
    /// reading, and an empty sensor defers to the schedule.
    #[test]
    fn resolve_keeps_the_prefix_and_the_sensor_tail(
        schedule_end in 3_600_i64..=DAY,
        sensor_offset in 3_600_i64..=2 * DAY,
        sensor_on in any::<bool>(),
    ) {
        let from = at_offset(0);
        let to = at_offset(2 * DAY);
        let schedule_end_epoch = epoch_of(&from) + schedule_end;
        let sensor_epoch = epoch_of(&from) + sensor_offset;
        let schedule = vec![LightInterval {
            start: from.clone(),
            end: jiff::Timestamp::from_second(schedule_end_epoch).expect("valid").to_string(),
            on: true,
        }];
        let sensor = vec![LightInterval {
            start: jiff::Timestamp::from_second(sensor_epoch).expect("valid").to_string(),
            end: to.clone(),
            on: sensor_on,
        }];
        let resolved = resolve_light_periods(&from, &schedule, &sensor)
            .expect("a non-empty sensor always resolves");
        prop_assert_eq!(resolved.last().expect("sensor tail survives"), &sensor[0]);
        for interval in &resolved[..resolved.len() - 1] {
            prop_assert!(
                epoch_of(&interval.end) <= sensor_epoch,
                "the schedule stops at the first sensor reading"
            );
        }
        prop_assert_eq!(epoch_of(&resolved[0].start), epoch_of(&from));

        // An empty sensor defers to the schedule verbatim.
        prop_assert_eq!(resolve_light_periods(&from, &schedule, &[]), Some(schedule));
        // Nothing anywhere resolves to nothing.
        prop_assert_eq!(resolve_light_periods(&from, &[], &[]), None);
    }

    /// A reading is lit exactly when it compares above zero (NaN
    /// compares false, so it reads dark).
    #[test]
    fn positive_readings_are_lit(value in proptest::num::f64::ANY) {
        prop_assert_eq!(light_value_is_on(value), value > 0.0);
    }
}
