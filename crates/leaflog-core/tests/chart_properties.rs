//! Property tests for the chart series engine: window toggles,
//! epoch parsing, series merging, band tiling, VPD derivation and
//! event markers.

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
use leaflog_core::Phase;
use leaflog_core::chart::{
    self, ChartSeries, ChartWindow, EventMarker, PhaseSpan, PointSource, RawPoint, SeriesPoint,
};
use leaflog_core::grows::ActionEntry;
use leaflog_core::role::Role;
use proptest::prelude::*;

fn any_window() -> impl Strategy<Value = ChartWindow> {
    prop_oneof![
        Just(ChartWindow::Day),
        Just(ChartWindow::Week),
        Just(ChartWindow::Month),
        Just(ChartWindow::Run),
    ]
}

fn raw(at: &str, value: f64) -> RawPoint {
    RawPoint {
        at: at.to_owned(),
        value,
    }
}

/// A handful of timestamps spread around a base instant: some inside
/// a two-hour window, some outside it, plus unparseable ones.
fn scattered(base: i64) -> Vec<i64> {
    [-3 * 3600, -7200, -3600, -60, 0, 60, 3600, 7200, 3 * 3600]
        .into_iter()
        .map(|offset| base + offset)
        .collect()
}

/// A log entry reduced to what `event_markers` reads.
fn entry(kind: leaflog_core::actions::ActionType, at: &str) -> ActionEntry {
    use leaflog_core::actions::ActionDetails;
    ActionEntry {
        id: String::new(),
        grow_id: String::new(),
        plant_ids: Vec::new(),
        occurred_at: at.to_owned(),
        action_type: kind,
        phase: None,
        grow_day: 0,
        details: ActionDetails::default(),
        notes: None,
        appearance_tags: Vec::new(),
        created_at: String::new(),
        updated_at: String::new(),
    }
}

proptest! {
    #![proptest_config(config())]

    /// Every chart window's label parses back to the window, its
    /// serde wire form is that same label, and unknown labels never
    /// parse.
    #[test]
    fn window_labels_round_trip(window in any_window()) {
        prop_assert_eq!(ChartWindow::parse(window.label()), Some(window));
        let json = serde_json::to_string(&window).unwrap();
        let expected = format!("\"{}\"", window.label());
        prop_assert_eq!(json.as_str(), expected.as_str());
        prop_assert_eq!(serde_json::from_str::<ChartWindow>(&json).ok(), Some(window));
        for unknown in ["", "Hourly", "DAY", "run "] {
            prop_assert_eq!(ChartWindow::parse(unknown), None);
        }
    }

    /// Unix seconds format to RFC 3339 and parse back exactly, and
    /// the fixed-width format orders as the seconds do.
    #[test]
    fn epochs_round_trip_and_stay_ordered(first in arb_epoch(), step in 1_i64..1_000_000) {
        let second = first + step;
        prop_assert_eq!(chart::parse_epoch(&rfc3339(first)), Some(first));
        let rendered = chart::format_epoch(first);
        prop_assert_eq!(chart::parse_epoch(&rendered), Some(first));
        prop_assert!(chart::format_epoch(first) < chart::format_epoch(second));
    }

    /// Home Assistant's numeric epochs normalise to their floor inside
    /// the accepted range and fail closed outside it or non-finite.
    #[test]
    fn ha_epochs_floor_and_reject(value in -1.0e12f64..2.6e12) {
        let accepted = value.is_finite() && (0.0..=253_402_300_799.0).contains(&value);
        let parsed = chart::parse_ha_epoch(value);
        if accepted {
            prop_assert_eq!(parsed, Some(value.floor() as i64));
        } else {
            prop_assert_eq!(parsed, None);
        }
    }

    /// A merged series keeps exactly the finite, parseable, in-window
    /// points, ascending and unique by instant, with the window
    /// bounds derived from `now`; future readings, readings before
    /// the window, unparseable times and non-finite values drop.
    #[test]
    fn merged_series_keeps_only_window_points(now in arb_epoch(), hours in 4_i64..=336) {
        let now_text = rfc3339(now);
        let from_epoch = now - hours * 3600;
        // Five readings inside the window (up to three hours back,
        // now itself included), one a minute into the future, plus
        // unparseable times.
        let in_window = scattered(now).into_iter().map(|at| raw(&rfc3339(at), 21.5));
        let out_of_window = [
            raw(&rfc3339(from_epoch - 1), 1.0),
            raw(&rfc3339(now + 1), 2.0),
        ];
        let unparseable = [
            raw("not a time", 3.0),
            raw("2026-13-99T99:99:99Z", 4.0),
        ];
        let ha: Vec<RawPoint> = in_window.chain(out_of_window).chain(unparseable).collect();
        let snapshots = [
            raw(&rfc3339(now - 30), 20.0),
            raw(&rfc3339(now), f64::NAN),
            raw(&rfc3339(now - 30), f64::INFINITY),
        ];

        let series = chart::merge_series_span(&now_text, hours, &ha, &snapshots);
        prop_assert_eq!(&series.from, &rfc3339(from_epoch));
        prop_assert_eq!(&series.to, &now_text);
        let mut previous: Option<i64> = None;
        for point in &series.points {
            let epoch = chart::parse_epoch(&point.at).expect("kept points parse");
            prop_assert!(epoch >= from_epoch && epoch <= now, "point at {} left the window", point.at);
            prop_assert!(point.value.is_finite(), "kept a non-finite value");
            if let Some(previous) = previous {
                prop_assert!(epoch > previous, "points not strictly ascending at {}", point.at);
            }
            previous = Some(epoch);
        }
        prop_assert_eq!(
            series.points.len(),
            6,
            "five scattered readings and one snapshot stay"
        );
        prop_assert!(series.points.iter().any(|point| point.source == PointSource::Snapshot));
    }

    /// An exact timestamp tie between HA history and a snapshot keeps
    /// the snapshot: the app-verified capture path.
    #[test]
    fn exact_ties_keep_the_snapshot(at in arb_epoch(), ha_value in -100.0f64..100.0, snap_value in -100.0f64..100.0) {
        let text = rfc3339(at);
        let series = chart::merge_series(
            &rfc3339(at + 3600),
            ChartWindow::Day,
            &[raw(&text, ha_value)],
            &[raw(&text, snap_value)],
        );
        prop_assert_eq!(series.points.len(), 1);
        prop_assert_eq!(series.points.first().map(|p| p.source), Some(PointSource::Snapshot));
    }

    /// An unparseable `now` fails closed to an empty series.
    #[test]
    fn unparseable_now_yields_an_empty_series(hours in 1_i64..=336) {
        let series = chart::merge_series_span("nope", hours, &[raw(&rfc3339(0), 1.0)], &[]);
        prop_assert!(series.points.is_empty());
    }

    /// Band segments clip to the window, step exactly at span
    /// boundaries, and carry their span's phase and corridor range.
    #[test]
    fn bands_tile_the_window(
        from in arb_epoch(),
        span_days in 1_i64..=30,
        starts in prop::collection::vec(arb_epoch(), 2..=4),
    ) {
        let to = from + span_days * 86_400;
        // Ascending, in-window span starts, one phase each.
        let mut sorted: Vec<i64> = starts
            .into_iter()
            .map(|start| start.max(from + 1).min(to - 1))
            .collect();
        sorted.sort_unstable();
        sorted.dedup();
        let phases = [Phase::Vegetative, Phase::Flower, Phase::Drying, Phase::Curing];
        let spans: Vec<PhaseSpan> = sorted
            .into_iter()
            .zip(phases.iter().cycle())
            .map(|(start, &phase)| PhaseSpan { start, phase })
            .collect();
        prop_assert!(!spans.is_empty());

        let points: Vec<(i64, f64)> = (0_i64..10).map(|i| (from + i * 3600, f64::from(u32::try_from(i).unwrap_or(0)))).collect();
        let bands = chart::build_bands(&rfc3339(from), &rfc3339(to), &points, &spans, |_, _| {
            Some((0.0, 10.0))
        });
        prop_assert_eq!(bands.len(), spans.len(), "one segment per span");
        for (index, segment) in bands.iter().enumerate() {
            prop_assert_eq!(segment.min, 0.0);
            prop_assert_eq!(segment.max, 10.0);
            prop_assert_eq!(segment.phase, spans[index].phase);
            prop_assert!(segment.start < segment.end, "segment {index} is not empty");
            if index == 0 {
                prop_assert_eq!(&segment.start, &rfc3339(spans[0].start));
            } else {
                // Segments step exactly at span boundaries.
                prop_assert_eq!(&bands[index - 1].end, &segment.start);
                prop_assert_eq!(chart::parse_epoch(&segment.start), Some(spans[index].start));
            }
        }
        prop_assert_eq!(&bands.last().expect("spans overlap the window").end, &rfc3339(to));

        // A corridor that answers nothing leaves no bands.
        prop_assert!(chart::build_bands(&rfc3339(from), &rfc3339(to), &points, &spans, |_, _| None).is_empty());
        // Unparseable bounds fail closed.
        prop_assert!(chart::build_bands("nope", &rfc3339(to), &points, &spans, |_, _| Some((0.0, 1.0))).is_empty());
    }

    /// Deriving VPD pairs each temperature point with a humidity
    /// reading at the same instant: saturated air reads zero, the
    /// window bounds copy the temperature series, points beyond the
    /// pairing tolerance drop out.
    #[test]
    fn vpd_derivation_pairs_within_the_tolerance(
        base in arb_epoch(),
        count in 1_usize..=8,
        leaf_offset in -5.0f64..=0.0,
    ) {
        let temp_points: Vec<SeriesPoint> = (0..count)
            .map(|i| SeriesPoint {
                at: rfc3339(base + i64::try_from(i).unwrap_or(0) * 3600),
                value: 24.0,
                source: PointSource::Ha,
            })
            .collect();
        let temperature = ChartSeries {
            from: rfc3339(base),
            to: rfc3339(base + 86_400),
            points: temp_points.clone(),
        };

        // Saturated air at every temperature point: VPD clamps to
        // zero (a leaf no warmer than the air leaves no deficit).
        let humidity = ChartSeries {
            from: temperature.from.clone(),
            to: temperature.to.clone(),
            points: temp_points
                .iter()
                .map(|point| SeriesPoint { value: 100.0, ..point.clone() })
                .collect(),
        };
        let derived = chart::derive_vpd_series(&temperature, &humidity, leaf_offset);
        prop_assert_eq!(&derived.from, &temperature.from);
        prop_assert_eq!(&derived.to, &temperature.to);
        prop_assert_eq!(derived.points.len(), temp_points.len());
        for (point, temperature) in derived.points.iter().zip(&temp_points) {
            prop_assert_eq!(point.at.as_str(), temperature.at.as_str());
            prop_assert_eq!(point.value, 0.0);
            prop_assert_eq!(point.source, PointSource::Derived);
        }

        // Humidity a full day before every temperature: nothing pairs
        // (the scatter gap is hours wide, a day is far outside the
        // tolerance from every direction).
        let far = ChartSeries {
            from: temperature.from.clone(),
            to: temperature.to.clone(),
            points: temp_points
                .iter()
                .map(|point| SeriesPoint {
                    at: rfc3339(
                        chart::parse_epoch(&point.at).unwrap_or(0) - 86_400,
                    ),
                    ..point.clone()
                })
                .collect(),
        };
        prop_assert!(chart::derive_vpd_series(&temperature, &far, leaf_offset).points.is_empty());
    }

    /// Event markers keep only the role's kinds inside the window,
    /// ascending by time; unparseable bounds fail closed.
    #[test]
    fn event_markers_filter_and_order(
        base in arb_epoch(),
        role in prop_oneof![Just(Role::Temperature), Just(Role::Ph)],
    ) {
        use leaflog_core::actions::ActionType;
        let kinds = role.spec().markers;
        let entries: Vec<ActionEntry> = (0_i64..12)
            .map(|i| {
                let kind = [
                    ActionType::Water,
                    ActionType::Lights,
                    ActionType::Feed,
                    ActionType::Flip,
                ][i.rem_euclid(4) as usize];
                entry(kind, &rfc3339(base - i * 1800))
            })
            .collect();
        let from = rfc3339(base - 3600);
        let to = rfc3339(base + 1800);
        let markers = chart::event_markers(role, &from, &to, &entries);
        let mut previous: Option<i64> = None;
        for marker in &markers {
            let epoch = chart::parse_epoch(&marker.at).expect("markers parse");
            prop_assert!(epoch >= base - 3600 && epoch <= base + 1800, "marker left the window");
            prop_assert!(kinds.iter().any(|k| k.label() == marker.kind), "marker kind {} is not the role's", marker.kind);
            if let Some(previous) = previous {
                prop_assert!(epoch >= previous, "markers not ascending");
            }
            previous = Some(epoch);
        }
        prop_assert!(markers.len() <= 3, "only in-window events of the role's kinds stay");
        prop_assert!(chart::event_markers(role, "nope", &to, &entries).is_empty());
    }

    /// The tooltip stamp is the instant truncated to the minute, in
    /// UTC; non-finite or absurd epoch-ms readings fail closed.
    #[test]
    fn utc_minute_stamp_truncates_to_the_minute(base in 1_000_000_i64..2_000_000, fraction in 0_i64..60_000) {
        let stamp = chart::utc_minute_stamp(f64::from(u32::try_from(base * 1000 + fraction).unwrap_or(u32::MAX)))
            .expect("in-range epochs stamp");
        let reading_second = (base * 1000 + fraction) / 1000;
        let minute_floor = reading_second - reading_second.rem_euclid(60);
        prop_assert!(stamp.ends_with(" UTC"));
        let parsed = jiff::civil::DateTime::strptime("%Y-%m-%d %H:%M", stamp.trim_end_matches(" UTC"))
            .ok()
            .and_then(|datetime| datetime.to_zoned_datetime(jiff::tz::TimeZone::UTC).ok())
            .map(|zoned| zoned.timestamp().as_second());
        prop_assert_eq!(parsed, Some(minute_floor));

        for absurd in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1.0e20] {
            prop_assert_eq!(chart::utc_minute_stamp(absurd), None);
        }
    }

    /// Every kept point of a merged round-trips through serde with
    /// its source tag.
    #[test]
    fn series_wire_form_round_trips(now in arb_epoch()) {
        let series = chart::merge_series(
            &rfc3339(now + 3600),
            ChartWindow::Day,
            &[raw(&rfc3339(now), 21.5)],
            &[],
        );
        let json = serde_json::to_string(&series).unwrap();
        let parsed: ChartSeries = serde_json::from_str(&json).unwrap();
        prop_assert_eq!(parsed, series);
        let marker = EventMarker {
            at: rfc3339(now),
            kind: "water".to_owned(),
        };
        let json = serde_json::to_string(&marker).unwrap();
        prop_assert_eq!(serde_json::from_str::<EventMarker>(&json).ok(), Some(marker));
    }
}

/// HA epoch parsing accepts exactly the finite, in-range seconds
/// window; anything else is refused, and -0.0 floors to zero.
#[test]
fn ha_epochs_reject_out_of_range_and_non_finite_input() {
    assert_eq!(chart::parse_ha_epoch(-1.0), None);
    assert_eq!(chart::parse_ha_epoch(f64::NAN), None);
    assert_eq!(chart::parse_ha_epoch(f64::INFINITY), None);
    assert_eq!(
        chart::parse_ha_epoch(253_402_300_800.0),
        None,
        "one second past the epoch ceiling is refused"
    );
    assert_eq!(chart::parse_ha_epoch(-0.0), Some(0));
    assert_eq!(
        chart::parse_ha_epoch(253_402_300_799.0),
        Some(253_402_300_799),
        "the ceiling itself is accepted"
    );
    assert_eq!(
        chart::parse_ha_epoch(253_402_300_799.5),
        None,
        "anything above the exact ceiling is refused"
    );
}

/// A humidity reading exactly at the pairing tolerance still pairs
/// with its temperature point — the tolerance is inclusive.
#[test]
fn vpd_pairs_readings_exactly_at_the_tolerance() {
    let temperature = ChartSeries {
        from: rfc3339(1_000_000),
        to: rfc3339(1_000_000 + 3_600),
        points: vec![SeriesPoint {
            at: rfc3339(1_000_000),
            value: 25.0,
            source: PointSource::Ha,
        }],
    };
    let humidity = ChartSeries {
        from: rfc3339(1_000_000),
        to: rfc3339(1_000_000 + 3_600),
        points: vec![SeriesPoint {
            at: rfc3339(1_000_000 + chart::VPD_PAIRING_TOLERANCE_SECS),
            value: 60.0,
            source: PointSource::Ha,
        }],
    };
    let derived = chart::derive_vpd_series(&temperature, &humidity, -2.0);
    assert_eq!(derived.points.len(), 1, "the boundary reading pairs");
}
