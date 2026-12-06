//! Property tests for `tz`: `HH:MM` parsing and the quiet-hours
//! window.

mod common;

use common::config;
use leaflog_core::tz::{QuietHours, parse_hhmm};
use proptest::prelude::*;

proptest! {
    #![proptest_config(config())]

    /// Every minute of the day round-trips through its `HH:MM` text.
    #[test]
    fn hhmm_text_round_trips(minutes in 0u32..1440) {
        let text = format!("{:02}:{:02}", minutes / 60, minutes % 60);
        prop_assert_eq!(parse_hhmm(&text), Some(minutes));
    }

    /// A single-digit hour stays parseable (what a hand-typed
    /// `<input type="time">` can yield); minutes keep two digits.
    #[test]
    fn hhmm_accepts_a_single_digit_hour(minutes in 0u32..600) {
        let text = format!("{}:{:02}", minutes / 60, minutes % 60);
        prop_assert_eq!(parse_hhmm(&text), Some(minutes));
    }

    /// Hours past 23 never parse, whatever the minutes.
    #[test]
    fn hhmm_rejects_out_of_range_hours(hour in 24u32..99, minute in 0u32..60) {
        prop_assert_eq!(parse_hhmm(&format!("{hour:02}:{minute:02}")), None);
    }

    /// Minutes past 59 never parse, whatever the hour.
    #[test]
    fn hhmm_rejects_out_of_range_minutes(hour in 0u32..24, minute in 60u32..99) {
        prop_assert_eq!(parse_hhmm(&format!("{hour:02}:{minute:02}")), None);
    }

    /// A quiet-hours window covers exactly `(end − start) mod 1440`
    /// minutes of the day — half-open day windows and midnight-wrapping
    /// windows — or all 1440 minutes when the bounds are equal (the
    /// degenerate always-quiet case).
    #[test]
    fn window_covers_its_length_in_minutes(start in 0u32..1440, end in 0u32..1440) {
        let window = QuietHours { start_minutes: start, end_minutes: end };
        let covered = (0..1440).filter(|&minute| window.contains(minute)).count();
        let expected = if start == end {
            1440
        } else {
            ((end + 1440 - start) % 1440) as usize
        };
        prop_assert_eq!(covered, expected);
    }

    /// The start minute is always quiet and the end minute never is
    /// (start inclusive, end exclusive); equal bounds are quiet all
    /// day.
    #[test]
    fn start_is_quiet_and_end_is_not(start in 0u32..1440, end in 0u32..1440) {
        let window = QuietHours { start_minutes: start, end_minutes: end };
        prop_assert!(window.contains(start), "{start} is the inclusive start");
        if start == end {
            prop_assert!(window.contains(end), "equal bounds are always quiet");
        } else {
            prop_assert!(!window.contains(end), "{end} is the exclusive end");
        }
    }
}
