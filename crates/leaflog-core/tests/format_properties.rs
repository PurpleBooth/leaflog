//! Property tests for `format`: the two decimal styles are the same
//! number with the separators swapped, and the text always parses
//! back.

mod common;

use common::config;
use leaflog_core::format::{DecimalStyle, format_decimal};
use proptest::prelude::*;

/// `1.234,5` is `1,234.5` with the two separators swapped: the two
/// styles must agree under that character exchange.
fn swap_separators(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '.' => ',',
            ',' => '.',
            other => other,
        })
        .collect()
}

/// Strips every separator (group or decimal), leaving digits and
/// sign: the two styles' common digit string.
fn strip_separators(text: &str) -> String {
    text.chars().filter(|c| !matches!(c, '.' | ',')).collect()
}

/// Strips only the Dot style's group separator, leaving the decimal
/// point: the number the digits spell.
fn strip_groups(text: &str) -> String {
    text.chars().filter(|c| *c != ',').collect()
}

proptest! {
    #![proptest_config(config())]

    /// The Comma style is the Dot style with `.` and `,` exchanged.
    #[test]
    fn decimal_styles_are_separator_swaps(value in -1e12f64..1e12, decimals in 0usize..=6) {
        let dot = format_decimal(value, decimals, DecimalStyle::Dot);
        let comma = format_decimal(value, decimals, DecimalStyle::Comma);
        prop_assert_eq!(swap_separators(&dot), comma);
    }

    /// Both styles spell the same digit string (Rust's own `{:.*}`
    /// rendering) once their separators are stripped.
    #[test]
    fn both_styles_carry_the_same_digits(value in -1e12f64..1e12, decimals in 0usize..=6) {
        for style in [DecimalStyle::Dot, DecimalStyle::Comma] {
            let rendered = format!("{value:.*}", decimals);
            let formatted = format_decimal(value, decimals, style);
            prop_assert_eq!(strip_separators(&formatted), strip_separators(&rendered));
        }
    }

    /// The fraction carries exactly the requested number of digits.
    #[test]
    fn fraction_carries_the_requested_digits(value in -1e12f64..1e12, decimals in 1usize..=6) {
        for style in [DecimalStyle::Dot, DecimalStyle::Comma] {
            let formatted = format_decimal(value, decimals, style);
            let decimal = match style {
                DecimalStyle::Dot => '.',
                DecimalStyle::Comma => ',',
            };
            let after = formatted.rsplit(decimal).next().expect("a fraction exists");
            prop_assert_eq!(after.len(), decimals, "fraction {:?} in {:?}", after, formatted);
            prop_assert!(after.chars().all(|c| c.is_ascii_digit()));
        }
    }

    /// The Dot rendering with its group separators removed parses
    /// back to the value it came from (grouping is decoration; the
    /// decimal point is the number).
    #[test]
    fn digits_parse_back(value in -1e9f64..1e9, decimals in 3usize..=9) {
        let formatted = format_decimal(value, decimals, DecimalStyle::Dot);
        let stripped = strip_groups(&formatted);
        let parsed: f64 = stripped.parse().expect("digits always parse");
        let tolerance = 10f64.powi(-(decimals as i32)) + value.abs() * 1e-12;
        prop_assert!(
            (parsed - value).abs() <= tolerance,
            "{parsed} != {value} (±{tolerance})"
        );
    }
}
