//! Property tests for `history`: yield rows merge per label, skip
//! unweighed grows and sort ascending, and boundary accuracy reads
//! its predictions from the flower window.

mod common;

use common::config;
use leaflog_core::Phase;
use leaflog_core::forecast::{Actuals, PhaseWindow};
use leaflog_core::grows::{Plant, YieldSummary};
use leaflog_core::history::{BoundaryAccuracy, aggregate_yields, boundary_accuracy};
use proptest::prelude::*;
use proptest::proptest;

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

/// The flower window the boundary reader anchors on.
fn flower_window(likely_start: i64, likely_end: i64) -> PhaseWindow {
    PhaseWindow {
        phase: Phase::Flower,
        earliest_start: likely_start - 3,
        likely_start,
        latest_start: likely_start + 3,
        earliest_end: likely_end - 3,
        likely_end,
        latest_end: likely_end + 3,
        actual_start: false,
    }
}

proptest! {
    #![proptest_config(config())]

    /// Boundary accuracy compares each logged boundary with the
    /// flower window's predicted day; the delta is actual minus
    /// predicted, and harvest anchors on the window's end.
    #[test]
    fn boundary_accuracy_reads_the_flower_window(
        flower_start in 10_i64..40,
        flower_len in 30_i64..90,
        flip in 5_i64..100,
        harvest in 20_i64..160,
    ) {
        let flower_end = flower_start + flower_len;
        let windows = vec![flower_window(flower_start, flower_end)];
        let actuals = Actuals {
            flip_day: Some(flip),
            harvest_day: Some(harvest),
            ..Actuals::default()
        };
        let rows = boundary_accuracy(&windows, &actuals);
        prop_assert_eq!(rows.len(), 2);
        prop_assert_eq!(rows[0], BoundaryAccuracy::new("flip", flower_start, flip));
        prop_assert_eq!(rows[1], BoundaryAccuracy::new("harvest", flower_end, harvest));
    }
}

/// Same-label rows merge (summing each weight and counting grows),
/// grows with no weighed plant are skipped, and the report sorts by
/// label.
#[test]
fn yield_rows_merge_skip_and_sort() {
    let entries = vec![
        (
            String::from("alpha"),
            YieldSummary::of("a1", vec![plant(Some(10.0), Some(4.0), Some(1.0))]),
        ),
        (
            String::from("Zulu"),
            YieldSummary::of("z1", vec![plant(None, Some(30.0), None)]),
        ),
        (
            String::from("alpha"),
            YieldSummary::of("a2", vec![plant(Some(2.5), Some(0.5), Some(0.25))]),
        ),
        (
            String::from("skipped"),
            YieldSummary::of("s1", vec![plant(None, None, None)]),
        ),
    ];

    let rows = aggregate_yields(&entries);
    assert_eq!(rows.len(), 2, "unweighed grows vanish, labels merge");
    assert_eq!(rows[0].label, "Zulu", "ascending byte order: 'Z' < 'a'");
    assert_eq!(rows[0].total_wet_g, 0.0);
    assert_eq!(rows[0].total_dry_g, 30.0);
    assert_eq!(rows[0].grows, 1);
    assert_eq!(rows[1].label, "alpha");
    assert_eq!(rows[1].total_wet_g, 12.5);
    assert_eq!(rows[1].total_dry_g, 4.5);
    assert_eq!(rows[1].total_trimmed_g, 1.25);
    assert_eq!(rows[1].grows, 2);
}

/// No flower window means no boundary rows; each missing actual
/// drops its row; the flip row precedes the harvest row.
#[test]
fn boundary_accuracy_needs_a_flower_window_and_both_actuals() {
    let vegetative_only = vec![PhaseWindow {
        phase: Phase::Vegetative,
        earliest_start: 7,
        likely_start: 10,
        latest_start: 13,
        earliest_end: 37,
        likely_end: 40,
        latest_end: 43,
        actual_start: false,
    }];
    let no_flower = boundary_accuracy(&vegetative_only, &Actuals::default());
    assert!(no_flower.is_empty());

    let windows = vec![flower_window(20, 80)];
    let only_flip = Actuals {
        flip_day: Some(25),
        ..Actuals::default()
    };
    let rows = boundary_accuracy(&windows, &only_flip);
    assert_eq!(rows, vec![BoundaryAccuracy::new("flip", 20, 25)]);

    let only_harvest = Actuals {
        harvest_day: Some(90),
        ..Actuals::default()
    };
    let rows = boundary_accuracy(&windows, &only_harvest);
    assert_eq!(rows, vec![BoundaryAccuracy::new("harvest", 80, 90)]);

    let no_actuals = boundary_accuracy(&windows, &Actuals::default());
    assert!(no_actuals.is_empty());
}
