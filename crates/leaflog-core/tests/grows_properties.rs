//! Property tests for `grows`: the tolerance vocabulary round-trips
//! through its wire labels, calendar dates survive their sign and
//! shape rules, and yield summaries sum, gate and ratio exactly as
//! documented.

mod common;

use common::config;
use leaflog_core::grows::{
    GrowInput, GrowStatus, InputError, PhotoperiodType, Plant, Tolerance, YieldSummary,
};
use proptest::prelude::*;

/// A plant with the given harvest weights (None = not weighed).
fn plant(wet_g: Option<f64>, dry_g: Option<f64>, trimmed_g: Option<f64>) -> Plant {
    Plant {
        id: String::from("p1"),
        grow_id: String::from("g1"),
        name: String::from("NL #1"),
        wet_g,
        dry_g,
        trimmed_g,
        created_at: String::new(),
        updated_at: String::new(),
    }
}

/// A valid grow input differing only in its start date.
fn grow_input(started_on: &str) -> GrowInput {
    GrowInput {
        name: String::from("Spring run"),
        feed_schedule_id: None,
        planned_veg_weeks: None,
        strain_label: String::new(),
        photoperiod: PhotoperiodType::Photoperiod,
        heat_tolerance: Tolerance::Average,
        cold_tolerance: Tolerance::Average,
        light_tolerance: Tolerance::Average,
        real_watts: None,
        dimmable: true,
        substrate: String::from("soil"),
        started_on: started_on.to_owned(),
        status: GrowStatus::Active,
        notes: None,
    }
}

/// Either photoperiod behaviour.
fn any_photoperiod() -> impl Strategy<Value = PhotoperiodType> {
    prop_oneof![
        Just(PhotoperiodType::Photoperiod),
        Just(PhotoperiodType::Auto)
    ]
}

/// Any tolerance level.
fn any_tolerance() -> impl Strategy<Value = Tolerance> {
    prop_oneof![
        Just(Tolerance::Sensitive),
        Just(Tolerance::Average),
        Just(Tolerance::Tolerant),
    ]
}

proptest! {
    #![proptest_config(config())]

    /// Every vocabulary value parses back from its own wire label —
    /// the label list and the parser arms cannot drift apart.
    #[test]
    fn labels_parse_back_to_their_values(
        photoperiod in any_photoperiod(),
        tolerance in any_tolerance(),
    ) {
        prop_assert_eq!(PhotoperiodType::from_label(photoperiod.label()), Some(photoperiod));
        prop_assert_eq!(Tolerance::from_label(tolerance.label()), Some(tolerance));
    }

    /// Totals sum the weighed plants; when nothing was weighed every
    /// total is None, not zero. The wet-to-dry ratio exists exactly
    /// when both weights do and the dry weight is positive.
    #[test]
    fn yield_totals_gate_and_ratio(
        wet in proptest::option::of(1.0f64..500.0),
        dry in proptest::option::of(0.5f64..500.0),
        trimmed in proptest::option::of(1.0f64..200.0),
        second_wet in proptest::option::of(1.0f64..500.0),
    ) {
        let summary = YieldSummary::of(
            "g1",
            vec![plant(wet, dry, trimmed), plant(second_wet, None, None)],
        );
        let expected_wet = wet.map_or(second_wet, |first| Some(first + second_wet.unwrap_or(0.0)));
        prop_assert_eq!(summary.total_wet_g, expected_wet);
        prop_assert_eq!(summary.total_dry_g, dry);
        prop_assert_eq!(summary.total_trimmed_g, trimmed);
        prop_assert_eq!(summary.wet_to_dry_ratio, match (expected_wet, dry) {
            (Some(wet), Some(dry)) if dry > 0.0 => Some(wet / dry),
            _ => None,
        });
    }
}

/// The wire labels are database and API contracts: exact text.
#[test]
fn labels_are_exact_wire_text() {
    assert_eq!(PhotoperiodType::Photoperiod.label(), "photoperiod");
    assert_eq!(PhotoperiodType::Auto.label(), "auto");
    assert_eq!(Tolerance::Sensitive.label(), "sensitive");
    assert_eq!(Tolerance::Average.label(), "average");
    assert_eq!(Tolerance::Tolerant.label(), "tolerant");
    assert_eq!(GrowStatus::Active.label(), "active");
    assert_eq!(GrowStatus::Archived.label(), "archived");
}

/// Every parser arm is reachable: unknown labels read as none.
#[test]
fn from_label_accepts_every_arm_and_rejects_unknowns() {
    for (label, expected) in [
        ("photoperiod", Some(PhotoperiodType::Photoperiod)),
        ("auto", Some(PhotoperiodType::Auto)),
    ] {
        assert_eq!(PhotoperiodType::from_label(label), expected);
    }
    for (label, expected) in [
        ("sensitive", Some(Tolerance::Sensitive)),
        ("average", Some(Tolerance::Average)),
        ("tolerant", Some(Tolerance::Tolerant)),
    ] {
        assert_eq!(Tolerance::from_label(label), expected);
    }
    assert_eq!(PhotoperiodType::from_label(""), None);
    assert_eq!(PhotoperiodType::from_label("xyzzy"), None);
    assert_eq!(Tolerance::from_label("xyzzy"), None);
}

/// An absent `dimmable` key parses as true (D075), not false.
#[test]
fn absent_dimmable_parses_as_true() {
    let input: GrowInput = serde_json::from_str(
        r#"{"name":"NL","substrate":"soil","started_on":"2026-03-01","status":"active","notes":null}"#,
    )
    .expect("a minimal grow input deserializes");
    assert!(input.dimmable);
}

/// `started_on` must be a `YYYY-MM-DD` calendar date; a signed year
/// is accepted (D191) and one wrong separator is rejected even when
/// the other reads fine.
#[test]
fn started_on_must_be_a_calendar_date() {
    assert_eq!(grow_input("2026-03-01").validate(), Ok(()));
    assert_eq!(grow_input("-2026-03-01").validate(), Ok(()));
    assert_eq!(
        grow_input("2026-13-01").validate(),
        Err(InputError::StartedOn)
    );
    assert_eq!(
        grow_input("2026x03-01").validate(),
        Err(InputError::StartedOn)
    );
    assert_eq!(
        grow_input("2026/03-01").validate(),
        Err(InputError::StartedOn),
        "one wrong separator is rejected even with the other intact"
    );
    assert_eq!(
        grow_input("2026-03/01").validate(),
        Err(InputError::StartedOn)
    );
}

/// Totals are None when nothing was weighed — not zero — and the
/// ratio needs a strictly positive dry weight.
#[test]
fn yield_edges_stay_unweighed_and_ratio_gates() {
    let unweighed = YieldSummary::of("g1", vec![plant(None, None, None)]);
    assert_eq!(unweighed.total_wet_g, None);
    assert_eq!(unweighed.total_dry_g, None);
    assert_eq!(unweighed.total_trimmed_g, None);
    assert_eq!(unweighed.wet_to_dry_ratio, None);

    let weighed = YieldSummary::of(
        "g1",
        vec![
            plant(Some(100.0), Some(50.0), Some(10.0)),
            plant(Some(20.0), None, Some(5.0)),
        ],
    );
    assert_eq!(weighed.total_wet_g, Some(120.0));
    assert_eq!(weighed.total_dry_g, Some(50.0));
    assert_eq!(weighed.total_trimmed_g, Some(15.0));
    assert_eq!(weighed.wet_to_dry_ratio, Some(2.4));

    // A zero or negative dry weight has no meaningful ratio.
    let zero_dry = YieldSummary::of("g1", vec![plant(Some(100.0), Some(0.0), None)]);
    assert_eq!(zero_dry.wet_to_dry_ratio, None);
    let negative_dry = YieldSummary::of("g1", vec![plant(Some(100.0), Some(-5.0), None)]);
    assert_eq!(negative_dry.wet_to_dry_ratio, None);
    let missing_dry = YieldSummary::of("g1", vec![plant(Some(100.0), None, None)]);
    assert_eq!(missing_dry.wet_to_dry_ratio, None);
}
