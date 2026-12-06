//! Property tests for `feed`: dose cells round-trip through their
//! chart text, and every label parser inverts its label.

mod common;

use common::config;
use leaflog_core::feed::{Dose, DoseUnit, FittedPhase, TdsScale, format_dose, parse_dose_text};
use leaflog_core::format::DecimalStyle;
use proptest::prelude::*;

/// Every dose unit.
const UNITS: [DoseUnit; 2] = [DoseUnit::Milliliters, DoseUnit::Grams];

/// Every decimal style.
const STYLES: [DecimalStyle; 2] = [DecimalStyle::Dot, DecimalStyle::Comma];

/// Doses small enough that their display text never needs a group
/// separator (the chart-text parser does not strip those).
fn any_dose_steps() -> impl Strategy<Value = (u32, u32)> {
    (0_u32..999_999, 0_u32..999_999)
}

proptest! {
    #![proptest_config(config())]

    /// A dose renders as chart text and parses back to itself, in
    /// every unit and decimal style.
    #[test]
    fn dose_text_round_trips(steps in any_dose_steps(), unit in 0usize..2, style in 0usize..2) {
        let dose = Dose::new(steps.0, steps.1);
        let text = format_dose(dose, STYLES[style]);
        prop_assert_eq!(parse_dose_text(&text, UNITS[unit]), Some(dose));
    }

    /// A swapped chart cell (`3–1`) normalises to ascending bounds.
    #[test]
    fn swapped_cells_normalise_to_ascending_bounds(low in 0u32..1000, high in 0u32..1000) {
        let (low, high) = (low.min(high), low.max(high));
        let text = format!("{high}-{low}");
        prop_assert_eq!(
            parse_dose_text(&text, DoseUnit::Milliliters),
            Some(Dose::new(low * 1000, high * 1000))
        );
    }

    /// `Dose::new` is order-insensitive and always ascending.
    #[test]
    fn dose_new_is_symmetric_and_ascending(steps in any_dose_steps()) {
        let straight = Dose::new(steps.0, steps.1);
        let swapped = Dose::new(steps.1, steps.0);
        prop_assert_eq!(straight, swapped);
        prop_assert!(straight.min <= straight.max);
    }

    /// Every dose unit parses back from its own wire label.
    #[test]
    fn dose_unit_labels_round_trip(unit in 0usize..2) {
        let unit = UNITS[unit];
        prop_assert_eq!(DoseUnit::from_label(unit.label()), unit);
    }

    /// Every fitted phase parses back from its own wire label.
    #[test]
    fn fitted_phase_labels_round_trip(phase in 0usize..4) {
        let phase = [
            FittedPhase::Propagation,
            FittedPhase::Veg,
            FittedPhase::Flower,
            FittedPhase::Water,
        ][phase];
        prop_assert_eq!(FittedPhase::from_label(phase.label()), phase);
    }
}

/// The tolerant spellings (comma decimals, every dash, `..`) read the
/// same as the canonical dotted form.
#[test]
fn tolerant_spellings_match_the_canonical_text() {
    let unit = DoseUnit::Milliliters;
    let expected = Some(Dose::new(1500, 2500));
    assert_eq!(parse_dose_text("1.5-2.5", unit), expected);
    assert_eq!(parse_dose_text("1,5-2,5", unit), expected);
    assert_eq!(parse_dose_text("1.5–2.5", unit), expected);
    assert_eq!(parse_dose_text("1.5—2.5", unit), expected);
    assert_eq!(parse_dose_text("1.5−2.5", unit), expected);
    assert_eq!(parse_dose_text(" 1.5 - 2.5 ", unit), expected);
    assert_eq!(parse_dose_text("2..3", unit), Some(Dose::new(2000, 3000)));
    assert_eq!(parse_dose_text("1,5", unit), Some(Dose::new(1500, 1500)));
}

/// A blank or lone-dash cell is "no dose".
#[test]
fn blank_cells_mean_no_dose() {
    let unit = DoseUnit::Milliliters;
    assert_eq!(parse_dose_text("", unit), None);
    assert_eq!(parse_dose_text("   ", unit), None);
    assert_eq!(parse_dose_text("-", unit), None);
    assert_eq!(parse_dose_text("—", unit), None);
    assert_eq!(parse_dose_text("..", unit), None);
}

/// Non-finite halves are rejected (NaN slips past `parse`, so the
/// finiteness guard is the only defense); a zero bound is fine.
#[test]
fn absurd_cells_mean_no_dose() {
    let unit = DoseUnit::Milliliters;
    assert_eq!(parse_dose_text("nan-1", unit), None);
    assert_eq!(parse_dose_text("1-nan", unit), None);
    assert_eq!(parse_dose_text("inf-1", unit), None);
    assert_eq!(parse_dose_text("0-5", unit), Some(Dose::new(0, 5000)));
    assert_eq!(parse_dose_text("0", unit), Some(Dose::new(0, 0)));
}

/// The display suffixes and TDS labels are UI contracts: exact text.
#[test]
fn display_suffixes_and_tds_labels_are_exact() {
    assert_eq!(DoseUnit::Milliliters.display(), "ml/L");
    assert_eq!(DoseUnit::Grams.display(), "g/L");
    assert_eq!(TdsScale::Half.label(), "0.5 (NaCl / 500)");
    assert_eq!(TdsScale::Scale442.label(), "0.64 (442)");
    assert_eq!(TdsScale::Seven.label(), "0.7 (700)");
}

/// Only the WATER tail is protected from drops.
#[test]
fn only_water_is_protected() {
    assert!(FittedPhase::Water.is_protected());
    assert!(!FittedPhase::Propagation.is_protected());
    assert!(!FittedPhase::Veg.is_protected());
    assert!(!FittedPhase::Flower.is_protected());
}
