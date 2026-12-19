//! Property tests for `feed`: dose cells round-trip through their
//! chart text, and every label parser inverts its label.

mod common;

use common::config;
use leaflog_core::feed::{
    ActualTimeline, Dose, DoseUnit, FeedPlanDay, FeedSchedule, FittedDose, FittedPhase,
    ProductDoses, ScheduleProduct, ScheduleValidationError, TdsScale, fit_schedule, format_dose,
    parse_dose_text, this_week,
};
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
    let plain_day = FeedPlanDay {
        grow_day: 0,
        phase: FittedPhase::Veg,
        week: None,
        doses: Vec::new(),
    };
    assert!(!plain_day.is_protected(), "a veg day is droppable");
}

/// An empty grid reports empty; any filled cell — propagation, veg,
/// a partial flowering row, or the water tail — breaks the emptiness.
#[test]
fn product_doses_emptiness_follows_every_cell() {
    let blank = ProductDoses::empty();
    assert!(blank.is_empty());

    let propagation = ProductDoses {
        propagation: Some(Dose::new(1, 2)),
        ..ProductDoses::empty()
    };
    assert!(!propagation.is_empty());

    let veg = ProductDoses {
        veg: Some(Dose::new(1, 2)),
        ..ProductDoses::empty()
    };
    assert!(!veg.is_empty());

    let partial_flower = ProductDoses {
        flower: vec![None, Some(Dose::new(1, 2))],
        ..ProductDoses::empty()
    };
    assert!(
        !partial_flower.is_empty(),
        "a partially filled WK row counts"
    );

    let water = ProductDoses {
        water: Some(Dose::new(1, 2)),
        ..ProductDoses::empty()
    };
    assert!(!water.is_empty());
}

/// The schedule limits are inclusive maxima: exactly `MAX_FLOWER_WEEKS`
/// and exactly `MAX_PRODUCTS` validate; one past either rejects.
#[test]
fn schedule_limits_are_inclusive_maxima() {
    let minimal = FeedSchedule {
        id: String::new(),
        name: String::from("S"),
        source: None,
        flower_weeks: 1,
        products: Vec::new(),
        created_at: String::new(),
        updated_at: String::new(),
    };
    assert_eq!(minimal.validate(), Ok(()));

    let at_max_weeks = FeedSchedule {
        flower_weeks: FeedSchedule::MAX_FLOWER_WEEKS,
        ..minimal.clone()
    };
    assert_eq!(at_max_weeks.validate(), Ok(()));
    let zero_weeks = FeedSchedule {
        flower_weeks: 0,
        ..minimal.clone()
    };
    assert_eq!(
        zero_weeks.validate(),
        Err(ScheduleValidationError::FlowerWeeks)
    );
    let one_past = FeedSchedule {
        flower_weeks: FeedSchedule::MAX_FLOWER_WEEKS + 1,
        ..minimal.clone()
    };
    assert_eq!(
        one_past.validate(),
        Err(ScheduleValidationError::FlowerWeeks)
    );

    let product = |name: &str| ScheduleProduct {
        id: String::new(),
        name: name.to_owned(),
        unit: DoseUnit::Milliliters,
        group: String::new(),
        note: None,
        doses: ProductDoses::empty(),
    };
    let mut full = minimal.clone();
    full.products = (0..FeedSchedule::MAX_PRODUCTS)
        .map(|index| product(&format!("P{index}")))
        .collect();
    assert_eq!(full.validate(), Ok(()));
    full.products.push(product("one past"));
    assert_eq!(
        full.validate(),
        Err(ScheduleValidationError::TooManyProducts)
    );
}

/// `normalized` trims every text, drops blank rows and blank notes and
/// sources, clamps the week count, and pads/truncates the WK cells.
#[test]
fn normalized_trims_drops_and_pads() {
    let mut schedule = FeedSchedule {
        id: String::new(),
        name: String::from("  S "),
        source: Some(String::from("   ")),
        flower_weeks: 2,
        products: Vec::new(),
        created_at: String::new(),
        updated_at: String::new(),
    };
    let mut bloom = ScheduleProduct {
        id: String::new(),
        name: String::from("  Bloom "),
        unit: DoseUnit::Milliliters,
        group: String::from("  Bloom  "),
        note: Some(String::from("  feed weekly  ")),
        doses: ProductDoses {
            flower: vec![Some(Dose::new(500, 500))],
            ..ProductDoses::empty()
        },
    };
    schedule.products.push(bloom.clone());
    schedule.products.push(ScheduleProduct {
        name: String::from("   "),
        ..bloom.clone()
    });
    bloom.note = None;
    let clean = schedule.normalized();

    assert_eq!(clean.name, "S");
    assert_eq!(clean.source, None, "a blank source reads as none");
    assert_eq!(clean.flower_weeks, 2);
    assert_eq!(clean.products.len(), 1, "blank rows are dropped");
    assert_eq!(clean.products[0].name, "Bloom");
    assert_eq!(clean.products[0].group, "Bloom");
    assert_eq!(
        clean.products[0].note.as_deref(),
        Some("feed weekly"),
        "notes are trimmed, not dropped"
    );
    assert_eq!(
        clean.products[0].doses.flower,
        vec![Some(Dose::new(500, 500)), None],
        "WK cells pad out to the week count"
    );

    let mut blank_note = schedule.clone();
    blank_note
        .products
        .retain(|product| product.name.trim() == "Bloom");
    blank_note.products[0] = bloom;
    blank_note.products[0].note = Some(String::from("   "));
    assert_eq!(
        blank_note.normalized().products[0].note,
        None,
        "a whitespace note reads as plain"
    );
}

/// Group labels come out distinct, non-empty and in first-seen order.
#[test]
fn groups_are_distinct_and_drop_the_empty_label() {
    let product = |name: &str, group: &str| ScheduleProduct {
        id: String::new(),
        name: name.to_owned(),
        unit: DoseUnit::Milliliters,
        group: group.to_owned(),
        note: None,
        doses: ProductDoses::empty(),
    };
    let schedule = FeedSchedule {
        id: String::new(),
        name: String::from("S"),
        source: None,
        flower_weeks: 1,
        products: vec![
            product("A", "Bloom"),
            product("B", "Bloom"),
            product("C", ""),
        ],
        created_at: String::new(),
        updated_at: String::new(),
    };
    assert_eq!(schedule.groups(), vec![String::from("Bloom")]);
}

/// The week context reads only the segment today sits in, dedupes by
/// product name, and reports the flush countdown up to (not into) it.
#[test]
fn this_week_collects_the_matching_segment_and_flush_countdown() {
    let dose = |name: &str| FittedDose {
        name: name.to_owned(),
        unit: DoseUnit::Milliliters,
        group: String::new(),
        note: None,
        dose: Dose::new(1, 2),
    };
    let day =
        |grow_day: u16, phase: FittedPhase, week: Option<u8>, doses: Vec<FittedDose>| FeedPlanDay {
            grow_day,
            phase,
            week,
            doses,
        };
    let days = vec![
        day(0, FittedPhase::Propagation, None, vec![dose("Root")]),
        day(1, FittedPhase::Veg, None, vec![dose("Grow")]),
        day(2, FittedPhase::Flower, Some(1), vec![dose("Bloom1")]),
        day(3, FittedPhase::Flower, Some(2), vec![dose("Bloom2")]),
        day(4, FittedPhase::Flower, Some(3), vec![dose("Bloom3")]),
        day(10, FittedPhase::Water, None, vec![dose("Kelp")]),
    ];
    fn names(week: &leaflog_core::feed::ThisWeek) -> Vec<&str> {
        week.doses.iter().map(|dose| dose.name.as_str()).collect()
    }

    let propagation = this_week(&days, 0, None).expect("today inside the plan");
    assert_eq!(names(&propagation), ["Root"]);
    let veg = this_week(&days, 1, None).expect("today inside the plan");
    assert_eq!(names(&veg), ["Grow"]);
    let flower = this_week(&days, 3, None).expect("today inside the plan");
    assert_eq!(
        names(&flower),
        ["Bloom2"],
        "a flower day reads its whole chart week"
    );
    assert_eq!(flower.week, Some(2));
    assert_eq!(flower.total_weeks, Some(3));

    let before_flush = this_week(&days, 3, None).expect("today inside the plan");
    assert_eq!(before_flush.flush_start_day, Some(10));
    assert_eq!(before_flush.days_until_flush, Some(7));
    let in_flush = this_week(&days, 10, None).expect("today inside the plan");
    assert_eq!(in_flush.phase, FittedPhase::Water);
    assert_eq!(
        in_flush.days_until_flush, None,
        "the countdown ends once the flush starts"
    );
    assert_eq!(
        in_flush
            .doses
            .iter()
            .map(|d| d.name.as_str())
            .collect::<Vec<_>>(),
        ["Kelp"]
    );
}

/// Doses repeat across a segment's days; the week view dedupes them
/// by product name in chart order.
#[test]
fn this_week_dedupes_doses_by_product_name() {
    let dose = |name: &str| FittedDose {
        name: name.to_owned(),
        unit: DoseUnit::Grams,
        group: String::new(),
        note: None,
        dose: Dose::new(1, 2),
    };
    let day = |grow_day: u16, doses: Vec<FittedDose>| FeedPlanDay {
        grow_day,
        phase: FittedPhase::Veg,
        week: None,
        doses,
    };
    let days = vec![
        day(0, vec![dose("Grow"), dose("Bloom")]),
        day(1, vec![dose("Grow"), dose("Micro")]),
        day(2, vec![dose("Grow")]),
    ];
    let monday = this_week(&days, 0, None).expect("today inside the plan");
    assert_eq!(
        monday
            .doses
            .iter()
            .map(|d| d.name.as_str())
            .collect::<Vec<_>>(),
        ["Grow", "Bloom", "Micro"],
        "the segment's whole dose set appears once each, in first-seen order"
    );
    let wednesday = this_week(&days, 2, None).expect("today inside the plan");
    assert_eq!(
        wednesday
            .doses
            .iter()
            .map(|d| d.name.as_str())
            .collect::<Vec<_>>(),
        ["Grow", "Bloom", "Micro"],
        "the veg segment always reads as its whole dose set"
    );
}

/// A zero-week chart fits no flowering segment — the days come only
/// from the seedling, veg and water parts.
#[test]
fn a_zero_week_schedule_skips_the_flower_segment() {
    let schedule = FeedSchedule {
        id: String::new(),
        name: String::from("S"),
        source: None,
        flower_weeks: 0,
        products: Vec::new(),
        created_at: String::new(),
        updated_at: String::new(),
    };
    let actual = ActualTimeline {
        seedling_days: 2,
        veg_days: 3,
        flower_days: 5,
        flush_days: 1,
    };
    let fit = fit_schedule(&schedule, &actual);
    assert!(
        fit.days.iter().all(|day| day.phase != FittedPhase::Flower),
        "no chart weeks means no flowering days"
    );
    assert!(fit.days.iter().any(|day| day.phase == FittedPhase::Water));
    assert_eq!(
        fit.actual_total_days,
        2 + 3 + 1,
        "the skipped flower segment contributes no days"
    );
}
