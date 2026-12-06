//! Property tests for the chart pipeline: rolling means, smoothing,
//! phase spans and role band dispatch.

mod common;
/// Unix seconds of a sane charting range (2002..=2039 keeps every
/// wire form parseable and far from `Timestamp`'s bounds).
fn arb_epoch() -> impl proptest::prelude::Strategy<Value = i64> {
    1_000_000_000_i64..=2_200_000_000
}

/// An RFC 3339 UTC instant for a Unix-second epoch.
fn rfc3339(epoch: i64) -> String {
    jiff::Timestamp::from_second(epoch)
        .expect("range keeps timestamps valid")
        .to_string()
}

use common::config;
use leaflog_core::chart::{ChartSeries, ChartWindow, PointSource, SeriesPoint};
use leaflog_core::chart_pipeline::{self, mean_series, mean_window, rolling_mean, smooth};
use leaflog_core::forecast::PhaseWindow;
use leaflog_core::role::Role;
use proptest::prelude::*;

/// Ascending in-window `(epoch, value)` points: a base instant plus
/// strictly increasing gaps, so rolling windows see time-ordered
/// input as the pipeline contract requires.
fn ascending_points(base: i64, count: usize, gap: i64) -> Vec<(i64, f64)> {
    (0..count)
        .map(|i| {
            let index = i64::try_from(i).unwrap_or(0);
            (
                base + index * gap,
                f64::from(u32::try_from(i).unwrap_or(0)) + 1.0,
            )
        })
        .collect()
}

/// A flower window and its neighbours as raw phase windows: plain
/// grow-day fields, no forecast engine involved.
fn windows(starts: [(i64, leaflog_core::Phase); 4]) -> Vec<PhaseWindow> {
    starts
        .into_iter()
        .map(|(likely_start, phase)| PhaseWindow {
            phase,
            earliest_start: likely_start,
            likely_start,
            latest_start: likely_start,
            earliest_end: likely_start,
            likely_end: likely_start,
            latest_end: likely_start,
            actual_start: false,
        })
        .collect()
}

proptest! {
    #![proptest_config(config())]

    /// The rolling mean keeps every timestamp, one output per input,
    /// all finite.
    #[test]
    fn rolling_mean_keeps_every_timestamp(
        base in arb_epoch(),
        count in 1_usize..=24,
        gap in 1_i64..=1200,
        window in 1_i64..=43_200,
    ) {
        let points = ascending_points(base, count, gap);
        let smoothed = rolling_mean(&points, window);
        prop_assert_eq!(smoothed.len(), points.len());
        for ((smoothed_at, smoothed_value), (at, _)) in smoothed.iter().zip(&points) {
            prop_assert_eq!(smoothed_at, at);
            prop_assert!(smoothed_value.is_finite());
        }
    }

    /// A constant series rolls to the same constant: averaging
    /// neighbours cannot move a flat line (beyond float rounding).
    #[test]
    fn rolling_mean_of_a_constant_series_is_constant(
        base in arb_epoch(),
        count in 1_usize..=24,
        gap in 1_i64..=1200,
        window in 1_i64..=43_200,
        value in -100.0f64..100.0,
    ) {
        let points: Vec<(i64, f64)> = ascending_points(base, count, gap)
            .into_iter()
            .map(|(at, _)| (at, value))
            .collect();
        for (_, smoothed) in rolling_mean(&points, window) {
            let tolerance = 1e-9 + value.abs() * 1e-12;
            prop_assert!((smoothed - value).abs() <= tolerance, "{smoothed} != {value}");
        }
    }

    /// A gap wider than half the window is never bridged: both sides
    /// of the gap read exactly themselves.
    #[test]
    fn rolling_mean_never_bridges_a_gap(base in arb_epoch(), window in 2_i64..=43_200) {
        let values = [-7.5, 42.0];
        let points: Vec<(i64, f64)> = values
            .into_iter()
            .enumerate()
            .map(|(i, value)| (base + i64::try_from(i).unwrap_or(0) * (window + 1), value))
            .collect();
        let smoothed = rolling_mean(&points, window);
        for ((_, smoothed), value) in smoothed.iter().zip(&values) {
            prop_assert_eq!(smoothed, value);
        }
    }

    /// Smoothing keeps the window bounds and every parseable
    /// timestamp, drops unparseable ones, and marks the line derived.
    #[test]
    fn smooth_preserves_bounds_and_marks_derived(base in arb_epoch()) {
        let points = vec![
            SeriesPoint { at: rfc3339(base), value: 1.0, source: PointSource::Ha },
            SeriesPoint { at: "not a time".to_owned(), value: 2.0, source: PointSource::Ha },
            SeriesPoint { at: rfc3339(base + 3600), value: 3.0, source: PointSource::Snapshot },
        ];
        let series = ChartSeries {
            from: rfc3339(base - 3600),
            to: rfc3339(base + 7200),
            points,
        };
        let window = ChartWindow::Week;
        let smoothed = smooth(&series, window);
        prop_assert_eq!(&smoothed.from, &series.from);
        prop_assert_eq!(&smoothed.to, &series.to);
        prop_assert_eq!(smoothed.points.len(), 2, "the unparseable point drops");
        for point in &smoothed.points {
            prop_assert_eq!(point.source, PointSource::Derived);
        }
        let first_at = rfc3339(base);
        let last_at = rfc3339(base + 3600);
        prop_assert_eq!(smoothed.points.first().map(|p| p.at.as_str()), Some(first_at.as_str()));
        prop_assert_eq!(smoothed.points.last().map(|p| p.at.as_str()), Some(last_at.as_str()));
        // The generated `window` seconds ride along through the
        // rolling call itself (mean_window(Week) is a constant).
        let raw: Vec<(i64, f64)> = [(base, 1.0), (base + 3600, 3.0)].to_vec();
        let expected = rolling_mean(&raw, mean_window(window));
        for (point, (_, value)) in smoothed.points.iter().zip(&expected) {
            prop_assert_eq!(point.value, *value);
        }
    }

    /// Light's staircase stays raw (empty main line, bounds kept);
    /// every other role smooths.
    #[test]
    fn mean_series_leaves_light_raw(base in arb_epoch()) {
        let series = ChartSeries {
            from: rfc3339(base - 3600),
            to: rfc3339(base + 3600),
            points: vec![SeriesPoint {
                at: rfc3339(base),
                value: 1.0,
                source: PointSource::Ha,
            }],
        };
        let light = mean_series(Role::Light, &series, ChartWindow::Day);
        prop_assert_eq!(&light.from, &series.from);
        prop_assert_eq!(&light.to, &series.to);
        prop_assert!(light.points.is_empty());
        for role in [Role::Temperature, Role::Ph] {
            prop_assert_eq!(mean_series(role, &series, ChartWindow::Day), smooth(&series, ChartWindow::Day));
        }
    }

    /// Phase spans fail closed on an unknown zone or start date, and
    /// map valid windows to ascending UTC midnights.
    #[test]
    fn phase_spans_fail_closed_and_map_midnights(day in 0_i64..=400) {
        let chain = windows([
            (0, leaflog_core::Phase::Germination),
            (1, leaflog_core::Phase::Seedling),
            (day.max(14), leaflog_core::Phase::Vegetative),
            (day.max(14) + 21, leaflog_core::Phase::Flower),
        ]);
        prop_assert!(chart_pipeline::phase_spans("2026-03-01", "Not/AZone", &chain).is_empty());
        prop_assert!(chart_pipeline::phase_spans("not a date", "UTC", &chain).is_empty());

        let spans = chart_pipeline::phase_spans("2026-03-01", "UTC", &chain);
        prop_assert_eq!(spans.len(), chain.len(), "every plain window maps");
        let mut previous: Option<i64> = None;
        for (span, window) in spans.iter().zip(&chain) {
            prop_assert_eq!(span.phase, window.phase);
            let midnight = jiff::civil::date(2026, 3, 1)
                .checked_add(jiff::Span::new().days(window.likely_start))
                .ok()
                .and_then(|date| date.at(0, 0, 0, 0).to_zoned_datetime(jiff::tz::TimeZone::UTC).ok())
                .map(|zoned| zoned.timestamp().as_second());
            prop_assert_eq!(Some(span.start), midnight);
            if let Some(previous) = previous {
                prop_assert!(span.start > previous, "spans not ascending");
            }
            previous = Some(span.start);
        }
    }
}

/// The smoothing window grows with the chart window; the run window
/// smooths like the month.
#[test]
fn mean_window_scales_with_the_chart_window() {
    assert!(mean_window(ChartWindow::Day) < mean_window(ChartWindow::Week));
    assert!(mean_window(ChartWindow::Week) < mean_window(ChartWindow::Month));
    assert_eq!(
        mean_window(ChartWindow::Run),
        mean_window(ChartWindow::Month)
    );
}

#[test]
fn rolling_mean_includes_points_on_the_window_edge() {
    // half-window = 2: the reading at +2s sits exactly on the edge
    // of the first point's window and must be averaged in, not
    // excluded — each point's mean covers both.
    let points = [(0_i64, 1.0), (2_i64, 3.0)];
    assert_eq!(
        chart_pipeline::rolling_mean(&points, 4),
        vec![(0, 2.0), (2, 2.0)]
    );
}
