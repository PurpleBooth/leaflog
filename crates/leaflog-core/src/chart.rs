//! Chart series engine (spec 2fe2dcc ticket 05).
//!
//! Merges Home Assistant history points with Leaflog's own
//! `sensor_snapshot` rows into one windowed series per sensor role,
//! and builds the per-phase band corridor (min/max presets) that the
//! chart draws behind the line. Pure: timestamps in, series out; no
//! I/O. Windows are rolling (24 h / 7 d / 30 d) ending at `now`.
//!
//! Boundary rule: the window is `[from, now]` inclusive on both ends.
//! Phase bands key off the phase each instant falls in (derived from
//! the grow's forecast windows), so pinned boundaries (ticket 02's
//! flip/harvest pins) step the corridor the moment they exist.

use serde::{Deserialize, Serialize};

use crate::Phase;
use crate::grows::ActionEntry;
use crate::role::Role;

/// The window behind a chart: the rolling day/week/month toggles
/// (24 h / 7 d / 30 d) or the grow's whole run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChartWindow {
    /// Rolling 24 hours.
    Day,
    /// Rolling 7 days.
    Week,
    /// Rolling 30 days.
    Month,
    /// The whole run: the grow's `started_on` date to now. Not a
    /// toggle; its length comes from [`ChartWindow::run_hours`].
    Run,
}

impl ChartWindow {
    /// The toggle windows in toggle order.
    #[must_use]
    pub const fn all() -> [Self; 3] {
        [Self::Day, Self::Week, Self::Month]
    }

    /// The window length in hours (24 / 168 / 720); 0 for the run,
    /// whose length is the grow's (D200).
    #[must_use]
    pub const fn hours(self) -> i64 {
        match self {
            Self::Day => 24,
            Self::Week => 24 * 7,
            Self::Month => 24 * 30,
            Self::Run => 0,
        }
    }

    /// The run window's length in hours for a grow that started on
    /// `started_on` (a calendar date) and ran until `now`: every
    /// whole hour from the start's midnight, plus the partial one.
    /// `None` when either timestamp does not parse or the start lies
    /// after `now`.
    #[must_use]
    pub fn run_hours(started_on: &str, now: &str) -> Option<i64> {
        let start = jiff::civil::Date::strptime("%Y-%m-%d", started_on)
            .ok()?
            .to_zoned_datetime(jiff::tz::TimeZone::UTC)
            .ok()?
            .timestamp()
            .as_second();
        let end: jiff::Timestamp = now.parse().ok()?;
        let seconds = end.as_second() - start;
        if seconds < 0 {
            return None;
        }
        Some((seconds + 3599) / 3600)
    }

    /// The API label (`day` / `week` / `month` / `run`).
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Day => "day",
            Self::Week => "week",
            Self::Month => "month",
            Self::Run => "run",
        }
    }

    /// Parses an API label; the inverse of [`ChartWindow::label`].
    #[must_use]
    pub fn parse(label: &str) -> Option<Self> {
        let candidate = match label {
            "day" => Self::Day,
            "week" => Self::Week,
            "month" => Self::Month,
            "run" => Self::Run,
            _ => return None,
        };
        Some(candidate)
    }
}

/// Where a series point came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PointSource {
    /// Home Assistant's history API.
    Ha,
    /// A Leaflog `sensor_snapshot` row captured at log time.
    Snapshot,
    /// Computed from other series (the derived VPD chart).
    Derived,
}

/// One raw (timestamp, value) input point; SI units, RFC 3339 UTC.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RawPoint {
    /// When the value was recorded, RFC 3339 UTC.
    pub at: String,
    /// The value in SI units (°C for temperature).
    pub value: f64,
}

/// One merged series point.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SeriesPoint {
    /// When the value was recorded, RFC 3339 UTC.
    pub at: String,
    /// The value in SI units.
    pub value: f64,
    /// Which capture path produced it.
    pub source: PointSource,
}

/// One corridor segment: the phase's min/max range between two
/// instants, already clipped to the window.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BandSegment {
    /// Segment start, RFC 3339 UTC (inclusive).
    pub start: String,
    /// Segment end, RFC 3339 UTC (the next segment's start, or the
    /// window end).
    pub end: String,
    /// Lower band edge in SI units.
    pub min: f64,
    /// Upper band edge in SI units.
    pub max: f64,
    /// The phase the segment belongs to.
    pub phase: Phase,
    /// Whether the grow lights were on during the segment. `None`
    /// when no light state applies: the unlit phases (drying,
    /// curing), or no schedule and no light history to speak of.
    pub light_on: Option<bool>,
}

/// A phase boundary: the phase runs from `start` until the next
/// span's start (the last span runs open-ended).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhaseSpan {
    /// When the phase begins, Unix seconds.
    pub start: i64,
    /// Which phase begins here.
    pub phase: Phase,
}

/// The merged windowed series for one role.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ChartSeries {
    /// Window start, RFC 3339 UTC (`now − window`), inclusive.
    pub from: String,
    /// Window end (the `now` the caller passed), inclusive.
    pub to: String,
    /// Points ascending by time; exact duplicates resolved in favour
    /// of snapshots (the app-verified capture path).
    pub points: Vec<SeriesPoint>,
}

/// Parses an RFC 3339 instant into Unix seconds; `None` when it does
/// not parse.
#[must_use]
pub fn parse_epoch(at: &str) -> Option<i64> {
    at.parse::<jiff::Timestamp>()
        .ok()
        .map(jiff::Timestamp::as_second)
}

/// Parses the numeric Unix-seconds timestamp Home Assistant's
/// `minimal_response` history puts in `lu`. Normalizing here keeps all
/// history consumers consistent with RFC 3339 full-state timestamps.
#[must_use]
pub fn parse_ha_epoch(value: f64) -> Option<i64> {
    if value.is_finite() && (0.0..=253_402_300_799.0).contains(&value) {
        // The explicit bound makes the fractional-second truncation safe.
        #[allow(clippy::cast_possible_truncation)]
        Some(value.floor() as i64)
    } else {
        None
    }
}

/// Formats Unix seconds back to an RFC 3339 UTC instant.
#[must_use]
pub fn format_epoch(seconds: i64) -> String {
    jiff::Timestamp::from_second(seconds)
        .map(|timestamp| timestamp.to_string())
        .unwrap_or_default()
}

/// The window start: `now − window`, RFC 3339 UTC. `None` when `now`
/// does not parse or the window is the run (D200), whose start is the
/// grow's `started_on`, not a span back from now.
#[must_use]
pub fn window_from(now: &str, window: ChartWindow) -> Option<String> {
    if window == ChartWindow::Run {
        return None;
    }
    window_from_hours(now, window.hours())
}

/// The start of a window `hours` long before `now`, RFC 3339 UTC.
/// `None` when `now` does not parse.
#[must_use]
pub fn window_from_hours(now: &str, hours: i64) -> Option<String> {
    let moment: jiff::Timestamp = now.parse().ok()?;
    let span = jiff::Span::new().hours(hours);
    Some((moment - span).to_string())
}

/// Merges HA history points and Leaflog snapshot rows into one
/// windowed series (rolling `[now − window, now]`, inclusive on both
/// ends).
///
/// Rules: points outside the window, with unparseable timestamps or
/// non-finite values are dropped; the output is ascending by time; an
/// exact timestamp tie between HA and a snapshot keeps the snapshot
/// (the app-verified capture path). An unparseable `now` yields an
/// empty series (fail closed).
#[must_use]
pub fn merge_series(
    now: &str,
    window: ChartWindow,
    ha: &[RawPoint],
    snapshots: &[RawPoint],
) -> ChartSeries {
    merge_series_span(now, window.hours(), ha, snapshots)
}

/// [`merge_series`] for an arbitrary span in hours, not one of the
/// chart toggles: the observed-reality window is three days
/// (D102).
#[must_use]
pub fn merge_series_span(
    now: &str,
    hours: i64,
    ha: &[RawPoint],
    snapshots: &[RawPoint],
) -> ChartSeries {
    let from = now
        .parse::<jiff::Timestamp>()
        .ok()
        .map(|moment| (moment - jiff::Span::new().hours(hours)).to_string())
        .unwrap_or_default();
    let Some(from_epoch) = parse_epoch(&from) else {
        return ChartSeries {
            from,
            to: now.to_owned(),
            points: Vec::new(),
        };
    };
    let to_epoch = parse_epoch(now).unwrap_or(from_epoch);

    // (epoch, preference, point): snapshots win exact ties, so they
    // sort first (lower rank) and dedup keeps them.
    let mut ordered: Vec<(i64, u8, SeriesPoint)> = Vec::new();
    for (batch, source, rank) in [
        (ha, PointSource::Ha, 1_u8),
        (snapshots, PointSource::Snapshot, 0_u8),
    ] {
        for raw in batch {
            let Some(epoch) = parse_epoch(&raw.at) else {
                continue;
            };
            if !raw.value.is_finite() || epoch < from_epoch || epoch > to_epoch {
                continue;
            }
            ordered.push((
                epoch,
                rank,
                SeriesPoint {
                    at: raw.at.clone(),
                    value: raw.value,
                    source,
                },
            ));
        }
    }
    ordered.sort_by_key(|(epoch, rank, _)| (*epoch, *rank));
    ordered.dedup_by(|later, kept| later.0 == kept.0);

    ChartSeries {
        from,
        to: now.to_owned(),
        points: ordered.into_iter().map(|(_, _, point)| point).collect(),
    }
}

/// Builds the band corridor for one window: each phase span overlapping
/// `[from, to]` becomes a segment of its corridor range, clipped to the
/// window, stepping exactly at the span boundaries.
///
/// `corridor` maps a phase to its `(min, max)` preset, or `None` when
/// the role has no corridor (the bands list stays empty). The last
/// span runs open-ended until the window end.
#[must_use]
pub fn build_bands(
    from: &str,
    to: &str,
    points: &[(i64, f64)],
    spans: &[PhaseSpan],
    corridor: impl Fn(Phase, Option<f64>) -> Option<(f64, f64)>,
) -> Vec<BandSegment> {
    let Some(from_epoch) = parse_epoch(from) else {
        return Vec::new();
    };
    let Some(to_epoch) = parse_epoch(to) else {
        return Vec::new();
    };
    let mut sorted: Vec<&PhaseSpan> = spans.iter().collect();
    sorted.sort_by_key(|span| span.start);

    let mut bands = Vec::new();
    for (index, span) in sorted.iter().enumerate() {
        // A span ends where the next begins; the last runs to the
        // window end.
        let span_end = sorted.get(index + 1).map_or(to_epoch, |next| next.start);
        let segment_start = span.start.max(from_epoch);
        let segment_end = span_end.min(to_epoch);
        if segment_start > segment_end {
            continue;
        }
        // The segment's mean point value gives context-dependent
        // corridors their input (an RH window needs the mean
        // temperature); None when the segment carries no points.
        let mut sum = 0.0;
        let mut count = 0;
        for &(at, value) in points {
            if at >= segment_start && at <= segment_end {
                sum += value;
                count += 1;
            }
        }
        let mean = if count == 0 {
            None
        } else {
            let mean = sum / f64::from(u32::try_from(count).unwrap_or(u32::MAX));
            Some(mean)
        };
        let Some((min, max)) = corridor(span.phase, mean) else {
            continue;
        };
        bands.push(BandSegment {
            start: format_epoch(segment_start),
            end: format_epoch(segment_end),
            min,
            max,
            phase: span.phase,
            light_on: None,
        });
    }
    bands
}

/// Tolerance for pairing a humidity point to a temperature point when
/// deriving the VPD series (five minutes).
pub const VPD_PAIRING_TOLERANCE_SECS: i64 = 300;

/// Derives the VPD series from the merged temperature and humidity
/// series.
///
/// Each temperature point pairs with the nearest-in-time humidity
/// point within [`VPD_PAIRING_TOLERANCE_SECS`] and converts via
/// [`crate::env::vpd_kpa`]; unpaired points drop out. The window
/// bounds copy the temperature series.
#[must_use]
pub fn derive_vpd_series(
    temperature: &ChartSeries,
    humidity: &ChartSeries,
    leaf_offset_c: f64,
) -> ChartSeries {
    let rh_points: Vec<(i64, f64)> = humidity
        .points
        .iter()
        .filter_map(|point| parse_epoch(&point.at).map(|at| (at, point.value)))
        .collect();
    let points = temperature
        .points
        .iter()
        .filter_map(|point| {
            let at = parse_epoch(&point.at)?;
            let nearest = rh_points
                .iter()
                .min_by_key(|(rh_at, _)| (rh_at - at).abs())?;
            if (nearest.0 - at).abs() > VPD_PAIRING_TOLERANCE_SECS {
                return None;
            }
            Some(SeriesPoint {
                at: point.at.clone(),
                value: crate::env::vpd_kpa(point.value, nearest.1, leaf_offset_c),
                source: PointSource::Derived,
            })
        })
        .collect();
    ChartSeries {
        from: temperature.from.clone(),
        to: temperature.to.clone(),
        points,
    }
}

/// One log-event marker: an action-log event a chart annotates with
/// a tick glyph (spec 2fe2dcc ticket 04).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventMarker {
    /// When the event happened, RFC 3339 UTC.
    pub at: String,
    /// What happened: the action's stable `snake_case` wire label
    /// (`water`, `lights`, ...). The chart tooltip names the event via
    /// the UI caption for that label.
    pub kind: String,
}

/// Which chart group a role renders in.
///
/// A role's membership is its [`RoleSpec`](crate::role::RoleSpec)
/// row's `group`: the backend gates its Air-group light-timeline work
/// on it and the frontend lays out its card grid from it, so a role's
/// group lives in exactly one place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChartGroup {
    /// Above-ground concerns: temperature, humidity, VPD, CO₂. Air
    /// charts shade their nights and share the crosshair group.
    Air,
    /// Below-ground concerns: soil moisture, pH, EC, mounted lazily
    /// below the Air cards.
    RootZone,
    /// Not charted in the environment section: light, the reservoir
    /// roles and the log-detail roles.
    Untracked,
}

/// The role-relevant action-log events inside `[from, to]`
/// (inclusive on both ends), ascending by time: the markers a chart
/// draws as ticks behind its series.
///
/// Events outside the window, with unparseable timestamps or of kinds
/// the role does not take are dropped; unparseable window bounds yield
/// no markers (fail closed, like [`merge_series`]).
#[must_use]
pub fn event_markers(
    role: Role,
    from: &str,
    to: &str,
    entries: &[ActionEntry],
) -> Vec<EventMarker> {
    let (Some(from_epoch), Some(to_epoch)) = (parse_epoch(from), parse_epoch(to)) else {
        return Vec::new();
    };
    let kinds = role.spec().markers;
    let mut markers: Vec<(i64, EventMarker)> = entries
        .iter()
        .filter(|entry| kinds.contains(&entry.action_type))
        .filter_map(|entry| {
            let epoch = parse_epoch(&entry.occurred_at)?;
            (from_epoch <= epoch && epoch <= to_epoch).then(|| {
                (
                    epoch,
                    EventMarker {
                        at: entry.occurred_at.clone(),
                        kind: entry.action_type.label().to_owned(),
                    },
                )
            })
        })
        .collect();
    markers.sort_by_key(|(epoch, _)| *epoch);
    markers.into_iter().map(|(_, marker)| marker).collect()
}

/// `2026-11-16 14:03 UTC` for an epoch-ms reading: the stamp a chart
/// tooltip prints, UTC to the minute so every chart of a grow agrees.
#[must_use]
#[allow(clippy::cast_possible_truncation)]
// the rounded value fits i64 for every millisecond jiff accepts, and
// anything else is rejected by `from_millisecond` below
pub fn utc_minute_stamp(epoch_ms: f64) -> Option<String> {
    if !epoch_ms.is_finite() {
        return None;
    }
    let stamp = jiff::Timestamp::from_millisecond(epoch_ms.round() as i64)
        .ok()?
        .to_zoned_datetime(jiff::tz::TimeZone::UTC)
        .strftime("%Y-%m-%d %H:%M")
        .to_string();
    Some(format!("{stamp} UTC"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_utc_stamp_stops_at_the_minute() {
        assert_eq!(
            super::utc_minute_stamp(1_794_787_400_000.4),
            Some("2026-11-16 00:03 UTC".to_owned())
        );
        assert!(super::utc_minute_stamp(f64::NAN).is_none());
        assert!(super::utc_minute_stamp(1.0e20).is_none());
    }

    use super::*;
    use crate::actions::ActionType;

    const NOW: &str = "2026-11-16T12:00:00Z";

    fn point(at: &str, value: f64) -> RawPoint {
        RawPoint {
            at: at.to_owned(),
            value,
        }
    }

    #[test]
    fn window_toggles_map_to_rolling_hours() {
        assert_eq!(ChartWindow::Day.hours(), 24);
        assert_eq!(ChartWindow::Week.hours(), 24 * 7);
        assert_eq!(ChartWindow::Month.hours(), 24 * 30);
        for window in ChartWindow::all() {
            assert_eq!(ChartWindow::parse(window.label()), Some(window));
        }
        assert_eq!(ChartWindow::parse("year"), None);
    }

    #[test]
    fn window_start_is_exactly_n_hours_before_now() {
        // Worked example: 2026-11-16T12:00Z minus 24 h is 2026-11-15T12:00Z.
        let from = window_from(NOW, ChartWindow::Day).unwrap();
        assert_eq!(parse_epoch(&from), parse_epoch("2026-11-15T12:00:00Z"));
        let week = window_from(NOW, ChartWindow::Week).unwrap();
        assert_eq!(parse_epoch(&week), parse_epoch("2026-11-09T12:00:00Z"));
        assert_eq!(window_from("not-a-time", ChartWindow::Day), None);
    }

    #[test]
    fn the_run_window_spans_the_grow_and_is_no_toggle() {
        assert_eq!(ChartWindow::parse("run"), Some(ChartWindow::Run));
        assert_eq!(ChartWindow::Run.label(), "run");
        assert_eq!(ChartWindow::Run.hours(), 0);
        assert!(!ChartWindow::all().contains(&ChartWindow::Run));
        assert_eq!(window_from(NOW, ChartWindow::Run), None);
        assert_eq!(ChartWindow::run_hours("2026-11-16", NOW), Some(12));
        assert_eq!(
            ChartWindow::run_hours("2026-11-14", "2026-11-16T12:01:00Z"),
            Some(61)
        );
        assert_eq!(
            ChartWindow::run_hours("2026-11-16", "2026-11-16T00:00:00Z"),
            Some(0)
        );
        assert_eq!(ChartWindow::run_hours("2026-11-17", NOW), None);
        assert_eq!(ChartWindow::run_hours("garbage", NOW), None);
        assert_eq!(ChartWindow::run_hours("2026-11-16", "garbage"), None);
    }

    /// The chart wire types carry their enums as the lowercase labels
    /// (D174): the frontend deserializes these same definitions, so the
    /// labels are the contract.
    #[test]
    fn wire_enums_serialize_as_their_labels() {
        let segment = BandSegment {
            start: "2026-11-16T00:00:00Z".to_owned(),
            end: "2026-11-16T01:00:00Z".to_owned(),
            min: 0.4,
            max: 0.8,
            phase: Phase::Flower,
            light_on: None,
        };
        assert_eq!(
            serde_json::to_string(&segment).expect("serializes"),
            r#"{"start":"2026-11-16T00:00:00Z","end":"2026-11-16T01:00:00Z","min":0.4,"max":0.8,"phase":"flower","light_on":null}"#
        );
        let point = SeriesPoint {
            at: "2026-11-16T00:00:00Z".to_owned(),
            value: 21.0,
            source: PointSource::Snapshot,
        };
        assert_eq!(
            serde_json::to_string(&point).expect("serializes"),
            r#"{"at":"2026-11-16T00:00:00Z","value":21.0,"source":"snapshot"}"#
        );
    }

    #[test]
    fn merge_combines_sources_ascending_inside_window() {
        let ha = [
            point("2026-11-15T18:00:00Z", 21.0),
            point("2026-11-16T06:00:00Z", 23.5),
        ];
        let snapshots = [point("2026-11-15T20:00:00Z", 22.0)];
        let series = merge_series(NOW, ChartWindow::Day, &ha, &snapshots);
        let at: Vec<&str> = series.points.iter().map(|p| p.at.as_str()).collect();
        assert_eq!(
            at,
            [
                "2026-11-15T18:00:00Z",
                "2026-11-15T20:00:00Z",
                "2026-11-16T06:00:00Z"
            ]
        );
        assert_eq!(series.points[0].source, PointSource::Ha);
        assert_eq!(series.points[1].source, PointSource::Snapshot);
        // Window edges echo back for the chart's x scale.
        assert_eq!(
            parse_epoch(&series.from),
            parse_epoch("2026-11-15T12:00:00Z")
        );
        assert_eq!(parse_epoch(&series.to), parse_epoch(NOW));
    }

    #[test]
    fn merge_drops_points_outside_the_window() {
        // Rolling window is [now − 24 h, now]: both edges inclusive.
        let ha = [
            point("2026-11-15T12:00:00Z", 20.0), // exactly from: kept
            point("2026-11-16T12:00:00Z", 24.0), // exactly to: kept
            point("2026-11-15T11:59:59Z", 19.0), // one second early: dropped
            point("2026-11-16T12:00:01Z", 25.0), // one second late: dropped
        ];
        let series = merge_series(NOW, ChartWindow::Day, &ha, &[]);
        let values: Vec<f64> = series.points.iter().map(|p| p.value).collect();
        assert_eq!(values, [20.0, 24.0]);
    }

    #[test]
    fn merge_resolves_exact_ties_in_favour_of_snapshots() {
        let ha = [point("2026-11-16T08:00:00Z", 99.0)];
        let snapshots = [point("2026-11-16T08:00:00Z", 22.5)];
        let series = merge_series(NOW, ChartWindow::Day, &ha, &snapshots);
        assert_eq!(series.points.len(), 1);
        assert_eq!(series.points[0].value, 22.5);
        assert_eq!(series.points[0].source, PointSource::Snapshot);
    }

    #[test]
    fn merge_drops_unparseable_and_non_finite_points() {
        let ha = [
            point("not-a-timestamp", 21.0),
            point("2026-11-16T06:00:00Z", f64::NAN),
            point("2026-11-16T07:00:00Z", 22.0),
        ];
        let series = merge_series(NOW, ChartWindow::Day, &ha, &[]);
        assert_eq!(series.points.len(), 1);
        assert_eq!(series.points[0].value, 22.0);
    }

    #[test]
    fn merge_fails_closed_on_an_unparseable_now() {
        let ha = [point("2026-11-16T06:00:00Z", 22.0)];
        let series = merge_series("garbage", ChartWindow::Day, &ha, &[]);
        assert_eq!(series.points, Vec::new());
    }

    // --- band corridor ---

    fn span(start: &str, phase: Phase) -> PhaseSpan {
        PhaseSpan {
            start: parse_epoch(start).expect("a test instant"),
            phase,
        }
    }

    #[test]
    fn bands_step_at_phase_boundaries_inside_the_window() {
        let spans = [
            span("2026-11-10T00:00:00Z", Phase::Vegetative),
            span("2026-11-14T00:00:00Z", Phase::Flower),
        ];
        let from = "2026-11-12T00:00:00Z";
        let to = "2026-11-16T00:00:00Z";
        let corridor = |phase: Phase, _mean: Option<f64>| match phase {
            Phase::Vegetative => Some((20.0, 28.0)),
            Phase::Flower => Some((18.0, 26.0)),
            _ => None,
        };
        let bands = build_bands(from, to, &[], &spans, corridor);
        assert_eq!(bands.len(), 2);
        // The vegetative band is clipped to the window start; the
        // flower band starts exactly at the boundary and runs to the
        // window end. Segments butt-join with no gap.
        assert_eq!(parse_epoch(&bands[0].start), parse_epoch(from));
        assert_eq!(
            parse_epoch(&bands[0].end),
            parse_epoch("2026-11-14T00:00:00Z")
        );
        assert_eq!(bands[0].phase, Phase::Vegetative);
        assert_eq!((bands[0].min, bands[0].max), (20.0, 28.0));
        assert_eq!(
            parse_epoch(&bands[1].start),
            parse_epoch("2026-11-14T00:00:00Z")
        );
        assert_eq!(parse_epoch(&bands[1].end), parse_epoch(to));
        assert_eq!(bands[1].phase, Phase::Flower);
        assert_eq!((bands[1].min, bands[1].max), (18.0, 26.0));
        assert_eq!(bands[0].end, bands[1].start);
    }

    #[test]
    fn bands_skip_roles_without_a_corridor() {
        let spans = [span("2026-11-10T00:00:00Z", Phase::Flower)];
        let bands = build_bands(
            "2026-11-12T00:00:00Z",
            "2026-11-16T00:00:00Z",
            &[],
            &spans,
            |_, _| None,
        );
        assert_eq!(bands, Vec::new());
    }

    #[test]
    fn bands_ignore_spans_that_never_overlap_the_window() {
        // A span starting after the window end contributes nothing.
        let spans = [span("2026-12-01T00:00:00Z", Phase::Curing)];
        let bands = build_bands(
            "2026-11-12T00:00:00Z",
            "2026-11-16T00:00:00Z",
            &[],
            &spans,
            |_, _| Some((10.0, 30.0)),
        );
        assert_eq!(bands, Vec::new());
    }

    #[test]
    fn bands_cover_the_window_from_a_span_that_started_before_it() {
        let spans = [span("2026-11-01T00:00:00Z", Phase::Germination)];
        let bands = build_bands(
            "2026-11-12T00:00:00Z",
            "2026-11-16T00:00:00Z",
            &[],
            &spans,
            |_, _| Some((21.0, 26.7)),
        );
        assert_eq!(bands.len(), 1);
        assert_eq!(
            parse_epoch(&bands[0].start),
            parse_epoch("2026-11-12T00:00:00Z")
        );
        assert_eq!(
            parse_epoch(&bands[0].end),
            parse_epoch("2026-11-16T00:00:00Z")
        );
        assert_eq!(bands[0].phase, Phase::Germination);
    }

    #[test]
    fn bands_fail_closed_on_unparseable_window_edges() {
        let spans = [span("2026-11-10T00:00:00Z", Phase::Flower)];
        let corridor = |_, _| Some((0.0, 1.0));
        assert_eq!(
            build_bands("garbage", "2026-11-16T00:00:00Z", &[], &spans, corridor),
            Vec::new()
        );
        assert_eq!(
            build_bands("2026-11-12T00:00:00Z", "garbage", &[], &spans, corridor),
            Vec::new()
        );
    }

    #[test]
    fn bands_average_segment_points_into_a_mean_dependent_corridor() {
        // Every segment emits its band — even a zero-length one — and
        // the corridor tracks each segment's own mean: points exactly
        // on a segment edge count for that segment, points outside the
        // window count for nobody.
        let spans = [
            span("2026-11-12T00:00:00Z", Phase::Vegetative),
            span("2026-11-14T00:00:00Z", Phase::Flower),
            span("2026-11-16T00:00:00Z", Phase::Curing),
        ];
        let from = parse_epoch("2026-11-12T00:00:00Z").expect("parseable");
        let flower_start = parse_epoch("2026-11-14T00:00:00Z").expect("parseable");
        let points = [
            (from - 3600, 12.0),
            (from, 24.0),
            (from + 3600, 26.0),
            (flower_start, 22.0),
            (flower_start + 3600, 26.0),
        ];
        let corridor = |phase: Phase, mean: Option<f64>| match (phase, mean) {
            (Phase::Vegetative, Some(mean)) => Some((mean - 2.0, mean + 2.0)),
            (Phase::Flower, Some(mean)) => Some((mean - 1.0, mean + 1.0)),
            (Phase::Curing, None) => Some((5.0, 9.0)),
            _ => None,
        };
        let bands = build_bands(
            "2026-11-12T00:00:00Z",
            "2026-11-16T00:00:00Z",
            &points,
            &spans,
            corridor,
        );
        assert_eq!(
            bands.len(),
            3,
            "even the zero-length segment keeps its corridor"
        );
        // Vegetative mean (24 + 26 + 22) / 3 = 24: the pre-window
        // point (12.0) and the post-segment point (26.0 at +1 h past
        // the flower edge) stay out of it.
        assert_eq!((bands[0].min, bands[0].max), (22.0, 26.0));
        // Flower mean (22 + 26) / 2 = 24 — the edge point counts for
        // both segments it borders.
        assert_eq!((bands[1].min, bands[1].max), (23.0, 25.0));
        // The zero-length curing band at the window end keeps its
        // static corridor even though no reading falls inside it.
        assert_eq!(bands[2].phase, Phase::Curing);
        assert_eq!(bands[2].start, bands[2].end);
        assert_eq!((bands[2].min, bands[2].max), (5.0, 9.0));
    }

    // ── Log-event markers (ticket 5a8eb6a) ──────────────────────────

    fn entry(
        action_type: crate::actions::ActionType,
        occurred_at: &str,
    ) -> crate::grows::ActionEntry {
        crate::grows::ActionEntry {
            id: format!("id-{occurred_at}"),
            grow_id: "grow".to_owned(),
            plant_ids: Vec::new(),
            occurred_at: occurred_at.to_owned(),
            action_type,
            phase: None,
            grow_day: 0,
            details: crate::actions::ActionDetails::default(),
            notes: None,
            appearance_tags: Vec::new(),
            created_at: occurred_at.to_owned(),
            updated_at: occurred_at.to_owned(),
        }
    }

    #[test]
    fn event_markers_pick_role_kinds_inside_the_window_ascending() {
        let entries = [
            entry(ActionType::Water, "2026-11-16T08:30:00Z"),
            entry(ActionType::Note, "2026-11-16T09:00:00Z"),
            entry(ActionType::Feed, "2026-11-16T09:15:00Z"),
            entry(ActionType::Water, "2026-11-14T06:00:00Z"),
            entry(ActionType::Transplant, "2026-11-15T12:00:00Z"),
            entry(ActionType::Water, "2026-11-16T12:00:00Z"),
            entry(ActionType::Transplant, "not-a-time"),
        ];
        let markers = event_markers(Role::SoilMoisture, "2026-11-15T12:00:00Z", NOW, &entries);
        // Ascending, window ends inclusive, notes and unparseable
        // timestamps dropped.
        assert_eq!(
            markers,
            vec![
                EventMarker {
                    at: "2026-11-15T12:00:00Z".to_owned(),
                    kind: "transplant".to_owned()
                },
                EventMarker {
                    at: "2026-11-16T08:30:00Z".to_owned(),
                    kind: "water".to_owned()
                },
                EventMarker {
                    at: "2026-11-16T09:15:00Z".to_owned(),
                    kind: "feed".to_owned()
                },
                EventMarker {
                    at: "2026-11-16T12:00:00Z".to_owned(),
                    kind: "water".to_owned()
                },
            ]
        );
    }

    #[test]
    fn air_roles_mark_light_and_phase_events_only() {
        let entries = [
            entry(ActionType::Lights, "2026-11-16T06:00:00Z"),
            entry(ActionType::Water, "2026-11-16T07:00:00Z"),
            entry(ActionType::Flip, "2026-11-16T05:00:00Z"),
            entry(ActionType::PhaseChange, "2026-11-16T04:00:00Z"),
            entry(ActionType::LightChange, "2026-11-16T03:00:00Z"),
            entry(ActionType::Harvest, "2026-11-16T02:00:00Z"),
        ];
        let markers = event_markers(Role::Temperature, "2026-11-15T12:00:00Z", NOW, &entries);
        let kinds: Vec<&str> = markers.iter().map(|marker| marker.kind.as_str()).collect();
        assert_eq!(kinds, ["light_change", "phase_change", "flip", "lights"]);
    }

    #[test]
    fn event_markers_fail_closed_on_unparseable_window_bounds() {
        let entries = [entry(ActionType::Water, "2026-11-16T08:30:00Z")];
        assert_eq!(
            event_markers(Role::SoilMoisture, "not-a-time", NOW, &entries),
            Vec::new()
        );
        assert_eq!(
            event_markers(Role::SoilMoisture, "2026-11-15T12:00:00Z", "soon", &entries),
            Vec::new()
        );
    }
}

#[cfg(test)]
mod vpd_derive_tests {
    use super::{
        ChartWindow, PointSource, RawPoint, VPD_PAIRING_TOLERANCE_SECS, derive_vpd_series,
        merge_series, merge_series_span, parse_epoch,
    };

    const NOW: &str = "2026-11-16T12:00:00Z";

    fn point(at: &str, value: f64) -> RawPoint {
        RawPoint {
            at: at.to_owned(),
            value,
        }
    }

    #[test]
    fn vpd_pairs_within_the_tolerance_and_drops_strays() {
        let temp_series = merge_series(
            NOW,
            ChartWindow::Day,
            &[
                point("2026-11-15T18:00:00Z", 24.0),
                point("2026-11-15T18:10:00Z", 25.0), // pairs with 18:08 RH
                point("2026-11-15T18:20:00Z", 26.0), // no RH within 5 min: dropped
            ],
            &[],
        );
        let rh_series = merge_series(
            NOW,
            ChartWindow::Day,
            &[
                point("2026-11-15T17:56:00Z", 60.0), // 4 min from 18:00: pairs
                point("2026-11-15T18:08:00Z", 50.0),
            ],
            &[],
        );
        let derived = derive_vpd_series(&temp_series, &rh_series, -2.0);
        assert_eq!(derived.points.len(), 2);
        assert_eq!(derived.points[0].source, PointSource::Derived);
        assert!(derived.points[0].value > 0.0);
        assert!(
            derived.points[1].value > derived.points[0].value,
            "warmer and drier is a higher vpd"
        );
    }

    #[test]
    fn vpd_is_zero_at_saturation() {
        // 100 % RH with a zero leaf offset saturates the air: VPD 0.
        let temp_series = merge_series(
            NOW,
            ChartWindow::Day,
            &[point("2026-11-15T18:00:00Z", 20.0)],
            &[],
        );
        let rh_series = merge_series(
            NOW,
            ChartWindow::Day,
            &[point("2026-11-15T18:00:00Z", 100.0)],
            &[],
        );
        let derived = derive_vpd_series(&temp_series, &rh_series, 0.0);
        assert_eq!(derived.points.len(), 1);
        assert_eq!(derived.points[0].value, 0.0);

        // With a negative leaf offset the raw difference goes below
        // zero (the leaf's saturation pressure sits under the air's
        // actual vapour pressure); the derivation clamps at zero so no
        // consumer can see a negative VPD.
        let offsets = [
            crate::env::DEFAULT_LEAF_OFFSET_C,
            crate::env::NIGHT_LEAF_OFFSET_C,
        ];
        for offset in offsets {
            let derived = derive_vpd_series(&temp_series, &rh_series, offset);
            assert_eq!(derived.points.len(), 1);
            assert_eq!(
                derived.points[0].value, 0.0,
                "saturation at offset {offset} must clamp at zero"
            );
        }
    }

    #[test]
    fn window_bounds_copy_the_temperature_series() {
        let temp_series = merge_series(
            NOW,
            ChartWindow::Day,
            &[point("2026-11-15T18:00:00Z", 24.0)],
            &[],
        );
        let rh_series = merge_series(
            NOW,
            ChartWindow::Day,
            &[point("2026-11-15T18:00:00Z", 60.0)],
            &[],
        );
        let derived = derive_vpd_series(&temp_series, &rh_series, -2.0);
        assert_eq!(parse_epoch(&derived.from), parse_epoch(&temp_series.from));
        assert_eq!(parse_epoch(&derived.to), parse_epoch(&temp_series.to));
    }

    #[test]
    fn pairing_tolerance_is_five_minutes() {
        assert_eq!(VPD_PAIRING_TOLERANCE_SECS, 300);
    }

    #[test]
    fn merge_series_span_windows_arbitrary_hour_spans() {
        // The 72 h observed-reality window (D102): a point 71 h old
        // stays, one 73 h old drops, windowed on the span, not a
        // ChartWindow variant.
        let kept = merge_series_span(NOW, 72, &[point("2026-11-13T13:00:00Z", 1.0)], &[]);
        assert_eq!(kept.points.len(), 1);
        let dropped = merge_series_span(NOW, 72, &[point("2026-11-13T11:00:00Z", 1.0)], &[]);
        assert_eq!(dropped.points, Vec::new());
    }
}
