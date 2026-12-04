//! The grow history chart pipeline: the pure half of the history
//! endpoint (grow-overview ticket 05) — no I/O.
//!
//! It folds a role's fetched source series into the charted series,
//! smooths the main line, resolves the window's light-state timeline
//! and builds the Target Band segments.
//!
//! Degradation follows the Dead binding rule: an unavailable Home
//! Assistant leaves the chart snapshot-only with `degraded: true`
//! instead of an error wall; a missing binding is an explicit
//! `bound: false` no-data state.

use serde::{Deserialize, Serialize};

use crate::Phase;
use crate::chart::{
    self, BandSegment, ChartSeries, ChartWindow, EventMarker, PhaseSpan, PointSource, SeriesPoint,
};
use crate::env;
use crate::forecast::PhaseWindow;
use crate::grows::Grow;
use crate::light_timeline::{self, LightInterval};
use crate::role::{BandStrategy, Role};

/// The merged chart payload for one role (`GET /api/grows/{id}/history`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GrowHistory {
    /// The requested role (echoed).
    pub role: Role,
    /// The requested window (echoed).
    pub window: ChartWindow,
    /// The merged windowed series (SI units, ascending by time) — the
    /// raw readings under the smoothed main line.
    pub series: ChartSeries,
    /// The smoothed main line: [`series`](Self::series) through
    /// [`rolling_mean`] over the window-scaled [`mean_window`]. Empty
    /// where the raw series is empty or the role is drawn as it is
    /// recorded (pairs, the light staircase).
    #[serde(default)]
    pub mean: ChartSeries,
    /// The pair role's second series (pH runoff next to input), when
    /// the role has one.
    pub compare: Option<ChartSeries>,
    /// The main line of the pair's second series (D197).
    #[serde(default)]
    pub compare_mean: ChartSeries,
    /// The role's Reference reading in the same window — present only
    /// when a reference binding exists and produced points (D196).
    #[serde(default)]
    pub reference: Option<ReferenceSeries>,
    /// Target Band segments clipped to the window (empty for roles
    /// without a band).
    pub bands: Vec<BandSegment>,
    /// The role's log-event markers inside the window, ascending by
    /// time (each renders as one tick glyph; ticket 04).
    pub markers: Vec<EventMarker>,
    /// The window's light timeline — Lights-On and Lights-Off Periods,
    /// observed or schedule-derived, as a full partition of the window
    /// (empty when neither source resolves; D198).
    #[serde(default)]
    pub light: Vec<LightInterval>,
    /// Home Assistant's history was unavailable, so the chart is
    /// snapshot-only (the Dead binding rule).
    pub degraded: bool,
    /// Whether the grow binds the sensor(s) this role needs. False is
    /// an explicit no-sensor state, never a data error.
    pub bound: bool,
}

/// A role's Reference reading in a chart window: the reference
/// binding's raw series and its smoothed main line (D196).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReferenceSeries {
    /// The reference entity's merged windowed series (raw readings).
    pub series: ChartSeries,
    /// [`series`](Self::series) through [`rolling_mean`].
    pub mean: ChartSeries,
}

/// One source role's merged windowed series plus its fetch state: the
/// input [`reduce_response`] folds, in `RoleSpec::sources` order.
#[derive(Debug, Clone)]
pub struct SourceSeries {
    /// The merged windowed series (empty when the source produced
    /// nothing).
    pub series: ChartSeries,
    /// Home Assistant's history was unavailable for this source.
    pub degraded: bool,
    /// Whether the grow binds this source (for a log-detail source:
    /// whether it has any point).
    pub bound: bool,
}

/// The series half of a history response: what [`reduce_response`]
/// folds a chart role's sources into.
#[derive(Debug, Clone)]
pub struct ReducedSeries {
    /// The charted series.
    pub series: ChartSeries,
    /// The pair role's runoff series, when the role has one.
    pub compare: Option<ChartSeries>,
    /// Any source the chart reads degraded (pairs never do: their
    /// points come from the log).
    pub degraded: bool,
    /// Whether every source the chart reads is bound.
    pub bound: bool,
}

/// Folds a chart role's fetched sources into the response's series
/// half.
///
/// A pair role's input side decides the no-data state and the
/// runoff side rides along as the compare; the humidity chart's own
/// fetch decides its state (the temperature series only feeds the
/// band); the derived VPD and every plain role are degraded when any
/// source degraded and bound only when all are.
#[must_use]
pub fn reduce_response(
    role: Role,
    mut sources: Vec<SourceSeries>,
    now: &str,
    hours: i64,
) -> ReducedSeries {
    let empty = || empty_series(now, hours);
    if role.is_pair() {
        let bound = sources.first().is_some_and(|source| source.bound);
        let compare = sources.pop().map(|source| source.series);
        let series = sources.pop().map_or_else(empty, |source| source.series);
        return ReducedSeries {
            series,
            compare,
            degraded: false,
            bound,
        };
    }
    if role == Role::Humidity {
        let humidity = sources.into_iter().next();
        return ReducedSeries {
            series: humidity
                .as_ref()
                .map_or_else(empty, |source| source.series.clone()),
            compare: None,
            degraded: humidity.as_ref().is_some_and(|source| source.degraded),
            bound: humidity.as_ref().is_some_and(|source| source.bound),
        };
    }
    let mut degraded = false;
    let mut bound = true;
    for source in &sources {
        degraded |= source.degraded;
        bound &= source.bound;
    }
    let series = if role == Role::Vpd {
        let mut sources = sources.into_iter();
        let temperature = sources.next().map_or_else(empty, |source| source.series);
        let humidity = sources.next().map_or_else(empty, |source| source.series);
        chart::derive_vpd_series(&temperature, &humidity, env::DEFAULT_LEAF_OFFSET_C)
    } else {
        sources
            .into_iter()
            .last()
            .map_or_else(empty, |source| source.series)
    };
    ReducedSeries {
        series,
        compare: None,
        degraded,
        bound,
    }
}

/// The smoothing window of a Chart window: 30 minutes for the 24 h
/// chart, 6 hours for 7 d and 24 hours for 30 d (D197).
#[must_use]
pub const fn mean_window(window: ChartWindow) -> i64 {
    match window {
        ChartWindow::Day => 30 * 60,
        ChartWindow::Week => 6 * 60 * 60,
        ChartWindow::Month | ChartWindow::Run => 24 * 60 * 60,
    }
}

/// The centred, time-based rolling mean of `(unix second, value)`
/// points in time order (D197).
///
/// Every point keeps its timestamp and takes the mean of the points
/// within half a `window` (seconds) on either side, itself included.
/// A gap longer than half the window is never bridged — no point of
/// one side lies within half a window of the other — and where the window
/// reaches past the series' edge it averages the points it holds. A
/// window holding a single point is that point, exactly, whatever the
/// running sum has accumulated before it.
#[must_use]
pub fn rolling_mean(points: &[(i64, f64)], window: i64) -> Vec<(i64, f64)> {
    let half = window / 2;
    let (mut lo, mut hi) = (0, 0);
    let (mut sum, mut count) = (0.0_f64, 0_usize);
    points
        .iter()
        .map(|&(at, _)| {
            while hi < points.len() && points[hi].0 <= at + half {
                sum += points[hi].1;
                count += 1;
                hi += 1;
            }
            while lo < hi && points[lo].0 < at - half {
                sum -= points[lo].1;
                count -= 1;
                lo += 1;
            }
            if count == 1 {
                return (at, points[lo].1);
            }
            // A window holds far fewer points than f64's exact range.
            #[allow(clippy::cast_precision_loss)]
            let mean = sum / count as f64;
            (at, mean)
        })
        .collect()
}

/// The smoothed main line of a chart series: [`rolling_mean`] over
/// [`mean_window`] of the Chart window, keeping every point's
/// timestamp and window bounds. Points without a parseable time are
/// dropped.
#[must_use]
pub fn smooth(series: &ChartSeries, window: ChartWindow) -> ChartSeries {
    let kept: Vec<(i64, SeriesPoint)> = series
        .points
        .iter()
        .filter_map(|point| chart::parse_epoch(&point.at).map(|at| (at, point.clone())))
        .collect();
    let raw: Vec<(i64, f64)> = kept.iter().map(|(at, point)| (*at, point.value)).collect();
    ChartSeries {
        from: series.from.clone(),
        to: series.to.clone(),
        points: rolling_mean(&raw, mean_window(window))
            .into_iter()
            .zip(kept)
            .map(|((_, value), (_, point))| SeriesPoint {
                at: point.at,
                value,
                source: PointSource::Derived,
            })
            .collect(),
    }
}

/// The main line of a charted role: [`rolling_mean`] over the Chart
/// window (D197).
///
/// Light's on/off staircase is read step by step, so its main line
/// stays empty and the raw series is what the chart draws.
#[must_use]
pub fn mean_series(role: Role, series: &ChartSeries, window: ChartWindow) -> ChartSeries {
    if role == Role::Light {
        ChartSeries {
            from: series.from.clone(),
            to: series.to.clone(),
            points: Vec::new(),
        }
    } else {
        smooth(series, window)
    }
}

/// Maps a grow's forecast windows to phase boundaries.
///
/// Each window's likely start becomes the local midnight (in
/// `tz_name`) of `started_on + likely_start` days, as Unix seconds.
/// Built once per request; every band reads the same list (D189).
///
/// Windows must be the forecast engine's chronological output. Fail
/// closed: an unparseable start date, unknown zone or absurd window
/// yields an empty list (the caller serves no bands).
#[must_use]
pub fn phase_spans(started_on: &str, tz_name: &str, windows: &[PhaseWindow]) -> Vec<PhaseSpan> {
    let Ok(zone) = jiff::tz::TimeZone::get(tz_name) else {
        return Vec::new();
    };
    let Ok(start) = started_on.parse::<jiff::civil::Date>() else {
        return Vec::new();
    };
    let mut spans = Vec::with_capacity(windows.len());
    for window in windows {
        let Ok(day) = start.checked_add(jiff::Span::new().days(window.likely_start)) else {
            continue;
        };
        let Ok(midnight) = day.at(0, 0, 0, 0).to_zoned_datetime(zone.clone()) else {
            continue;
        };
        spans.push(PhaseSpan {
            start: midnight.timestamp().as_second(),
            phase: window.phase,
        });
    }
    spans
}

/// Resolves the window's light-state timeline; `None` when neither
/// source yields one.
///
/// The bound light entity's real staircase wins wherever it has
/// readings; the Light Cycle schedule fills the gaps (and the whole
/// window when unbound).
#[must_use]
pub fn resolve_light_timeline(
    staircase: &[(i64, f64)],
    grow: &Grow,
    tz: &str,
    windows: &[PhaseWindow],
    from: &str,
    to: &str,
) -> Option<Vec<LightInterval>> {
    let schedule = light_timeline::schedule_light_periods(
        from,
        to,
        tz,
        &grow.started_on,
        windows,
        &grow.light_cycle.unwrap_or_default(),
        grow.photoperiod,
    );
    let sensor = light_timeline::sensor_light_periods(from, to, staircase);
    light_timeline::resolve_light_periods(from, &schedule, &sensor)
}

/// Builds the history response's Target Band segments for one role,
/// per its [`BandStrategy`]: the band input anchors the segments and
/// the light-stepped strategies solve at each piece's mean.
#[must_use]
pub fn build_role_bands(
    role: Role,
    series: &ChartSeries,
    band_points: &[(i64, f64)],
    spans: &[PhaseSpan],
    light_periods: Option<&[LightInterval]>,
    grow: &Grow,
    soil_band: Option<(f64, f64)>,
) -> Vec<BandSegment> {
    match role.spec().band {
        BandStrategy::Bare => Vec::new(),
        BandStrategy::TemperatureTolerance => {
            // The same thresholds the env snapshot's temp_ok checks;
            // one segment per phase span, no light state.
            let band = env::temperature_target_band(grow.heat_tolerance, grow.cold_tolerance);
            chart::build_bands(&series.from, &series.to, band_points, spans, |_, _| {
                Some(band)
            })
        }
        BandStrategy::SoilCorridor => {
            let default = env::SOIL_MOISTURE_BAND;
            let band = soil_band.unwrap_or((default.min, default.max));
            chart::build_bands(&series.from, &series.to, band_points, spans, |_, _| {
                Some(band)
            })
        }
        BandStrategy::HumidityWindow => light_timeline::build_light_bands(
            &series.from,
            &series.to,
            band_points,
            spans,
            light_periods,
            humidity_corridor,
        ),
        BandStrategy::VpdCorridor => light_timeline::build_light_bands(
            &series.from,
            &series.to,
            band_points,
            spans,
            light_periods,
            |phase, light_on, mean| Some(vpd_corridor(phase, light_on, mean)),
        ),
    }
}

/// The RH window holding the phase's VPD band, solved at the piece's
/// mean temperature with the matching leaf offset (the sourced night
/// band in the dark); no points, no honest window.
fn humidity_corridor(
    phase: Phase,
    light_on: Option<bool>,
    mean: Option<f64>,
) -> Option<(f64, f64)> {
    let dark = light_on == Some(false);
    let band = if dark {
        env::night_vpd_band(phase).map_or_else(
            || env::vpd_band(phase),
            |night| (night.min_kpa, night.max_kpa),
        )
    } else {
        env::vpd_band(phase)
    };
    let offset = if dark {
        env::NIGHT_LEAF_OFFSET_C
    } else {
        env::DEFAULT_LEAF_OFFSET_C
    };
    mean.map(|mean| env::rh_window(mean, offset, band))
}

/// The phase's VPD corridor: the day presets while lit (and when the
/// light state is unknown — today's behaviour), the sourced night
/// presets in the dark.
fn vpd_corridor(phase: Phase, light_on: Option<bool>, _mean: Option<f64>) -> (f64, f64) {
    let day = env::vpd_band(phase);
    let night = (light_on == Some(false))
        .then(|| env::night_vpd_band(phase))
        .flatten();
    night.map_or(day, |band| (band.min_kpa, band.max_kpa))
}

/// An empty series covering the requested window (a source whose
/// storage or fetch produced nothing).
fn empty_series(now: &str, hours: i64) -> ChartSeries {
    chart::merge_series_span(now, hours, &[], &[])
}

#[cfg(test)]
mod tests {
    use super::{
        SourceSeries, build_role_bands, mean_series, mean_window, phase_spans, reduce_response,
        resolve_light_timeline, rolling_mean, smooth,
    };
    use crate::Phase;
    use crate::chart::{self, ChartWindow, PhaseSpan, PointSource, RawPoint};
    use crate::env;
    use crate::forecast::PhaseWindow;
    use crate::grows::Grow;
    use crate::light_timeline::LightInterval;
    use crate::role::{BandStrategy, Role};

    const NOW: &str = "2026-11-16T12:00:00Z";
    const DAY: ChartWindow = ChartWindow::Day;
    const FROM: &str = "2026-11-15T12:00:00Z";

    fn source(value: Option<f64>, degraded: bool, bound: bool) -> SourceSeries {
        let points = value
            .map(|value| RawPoint {
                at: "2026-11-16T08:00:00Z".to_owned(),
                value,
            })
            .into_iter()
            .collect::<Vec<_>>();
        SourceSeries {
            series: chart::merge_series(NOW, DAY, &points, &[]),
            degraded,
            bound,
        }
    }

    fn only_value(series: &chart::ChartSeries) -> Option<f64> {
        series.points.first().map(|point| point.value)
    }

    #[test]
    fn pairs_chart_the_input_and_ride_the_runoff_as_compare() {
        let reduced = reduce_response(
            Role::Ph,
            vec![
                source(Some(6.2), true, true),
                source(Some(5.8), false, false),
            ],
            NOW,
            24,
        );
        assert_eq!(only_value(&reduced.series), Some(6.2));
        assert_eq!(reduced.compare.as_ref().and_then(only_value), Some(5.8));
        assert!(!reduced.degraded);
        assert!(reduced.bound);
        // No sources: an empty windowed series, never degraded, unbound.
        let reduced = reduce_response(Role::Ph, vec![], NOW, 24);
        assert_eq!(
            (reduced.series.from.as_str(), reduced.series.to.as_str()),
            (FROM, NOW)
        );
        assert!(!reduced.bound);
    }

    #[test]
    fn humidity_rides_its_own_fetch_not_its_band_input() {
        let reduced = reduce_response(
            Role::Humidity,
            vec![
                source(Some(50.0), true, true),
                source(Some(25.0), false, false),
            ],
            NOW,
            24,
        );
        assert_eq!(only_value(&reduced.series), Some(50.0));
        assert!(reduced.degraded);
        assert!(reduced.bound);
        let reduced = reduce_response(
            Role::Humidity,
            vec![source(None, false, false), source(Some(25.0), true, true)],
            NOW,
            24,
        );
        assert!(!reduced.degraded);
        assert!(!reduced.bound);
    }

    #[test]
    fn plain_roles_fold_their_sources_and_vpd_derives_from_both() {
        let reduced = reduce_response(Role::Light, vec![source(Some(1.0), true, false)], NOW, 24);
        assert_eq!(only_value(&reduced.series), Some(1.0));
        assert!(reduced.degraded);
        assert!(!reduced.bound);
        let reduced = reduce_response(Role::Temperature, vec![source(None, false, true)], NOW, 24);
        assert!(!reduced.degraded);
        assert!(reduced.bound);

        let temperature = source(Some(25.0), false, true);
        let humidity = source(Some(50.0), true, true);
        let derived = chart::derive_vpd_series(
            &temperature.series,
            &humidity.series,
            env::DEFAULT_LEAF_OFFSET_C,
        );
        let reduced = reduce_response(Role::Vpd, vec![temperature, humidity], NOW, 24);
        assert_eq!(only_value(&reduced.series), only_value(&derived));
        assert!(reduced.degraded);
        assert!(reduced.bound);
        let reduced = reduce_response(Role::Vpd, vec![], NOW, 24);
        assert_eq!(reduced.series.points, []);
        assert!(!reduced.degraded);
        assert!(reduced.bound);
    }

    fn sample_grow(tolerances: &str) -> Grow {
        let heat = if tolerances == "heat" {
            "sensitive"
        } else {
            "average"
        };
        let cold = if tolerances == "cold" {
            "sensitive"
        } else {
            "average"
        };
        serde_json::from_value(serde_json::json!({
            "id": "g1", "name": "Grow", "substrate": "coco", "started_on": "2026-11-01",
            "status": "active", "created_at": "2026-11-01T00:00:00Z",
            "updated_at": "2026-11-01T00:00:00Z",
            "heat_tolerance": heat, "cold_tolerance": cold
        }))
        .unwrap()
    }

    fn phase_window(phase: Phase, likely_start: i64) -> PhaseWindow {
        PhaseWindow {
            phase,
            earliest_start: likely_start,
            likely_start,
            latest_start: likely_start,
            earliest_end: likely_start + 1,
            likely_end: likely_start + 1,
            latest_end: likely_start + 1,
            actual_start: false,
        }
    }

    /// One window starting on the sample grow's first day.
    fn windows(phase: Phase) -> Vec<PhaseWindow> {
        vec![phase_window(phase, 0)]
    }

    /// That window projected onto the sample grow, in UTC.
    fn spans(phase: Phase) -> Vec<PhaseSpan> {
        phase_spans(&sample_grow("average").started_on, "UTC", &windows(phase))
    }

    #[test]
    fn phase_spans_anchor_to_local_midnight_in_the_grow_zone() {
        // Window starts are grow-day offsets; each span begins at that
        // day's midnight in the grow's zone. Berlin in November is
        // UTC+1, so 2026-11-01 00:00 local is 2026-10-31T23:00Z.
        let windows = [
            phase_window(Phase::Germination, 0),
            phase_window(Phase::Seedling, 5),
        ];
        let spans = phase_spans("2026-11-01", "Europe/Berlin", &windows);
        assert_eq!(spans.len(), 2);
        assert_eq!(spans[0].phase, Phase::Germination);
        assert_eq!(spans[0].start, 1_793_487_600);
        assert_eq!(spans[1].phase, Phase::Seedling);
        // Five days later: 2026-11-06 00:00 local is 2026-11-05T23:00Z.
        assert_eq!(
            spans[1].start,
            chart::parse_epoch("2026-11-05T23:00:00Z").unwrap()
        );
    }

    #[test]
    fn phase_spans_respect_summer_time() {
        // Berlin 2026-06-01 is UTC+2: local midnight is 22:00Z the day
        // before.
        let windows = [phase_window(Phase::Vegetative, 0)];
        let spans = phase_spans("2026-06-01", "Europe/Berlin", &windows);
        assert_eq!(spans.len(), 1);
        assert_eq!(
            spans[0].start,
            chart::parse_epoch("2026-05-31T22:00:00Z").unwrap()
        );
    }

    #[test]
    fn phase_spans_fail_closed_on_unknown_zone_or_date() {
        let windows = [phase_window(Phase::Germination, 0)];
        assert_eq!(
            phase_spans("2026-11-01", "Mars/Olympus", &windows),
            Vec::new()
        );
        assert_eq!(phase_spans("soon", "Europe/Berlin", &windows), Vec::new());
    }

    fn band_edges(bands: &[chart::BandSegment]) -> Vec<(f64, f64, Option<bool>)> {
        bands
            .iter()
            .map(|band| (band.min, band.max, band.light_on))
            .collect()
    }

    #[test]
    fn bare_roles_shade_nothing_and_temperature_shades_its_tolerance_band() {
        let series = source(Some(24.0), false, true).series;
        let points = [(chart::parse_epoch("2026-11-16T08:00:00Z").unwrap(), 24.0)];
        let grow = sample_grow("average");
        for role in [
            Role::Co2,
            Role::Ph,
            Role::Ec,
            Role::Light,
            Role::ReservoirPh,
        ] {
            assert_eq!(role.spec().band, BandStrategy::Bare);
            assert!(
                build_role_bands(
                    role,
                    &series,
                    &points,
                    &spans(Phase::Flower),
                    None,
                    &grow,
                    None
                )
                .is_empty(),
                "{}",
                role.label()
            );
        }
        let bands = build_role_bands(
            Role::Temperature,
            &series,
            &points,
            &spans(Phase::Flower),
            None,
            &grow,
            None,
        );
        let expected = env::temperature_target_band(
            crate::grows::Tolerance::Average,
            crate::grows::Tolerance::Average,
        );
        assert_eq!(band_edges(&bands), vec![(expected.0, expected.1, None)]);
        let shifted = build_role_bands(
            Role::Temperature,
            &series,
            &points,
            &spans(Phase::Flower),
            None,
            &sample_grow("cold"),
            None,
        );
        assert_ne!(band_edges(&shifted), band_edges(&bands));
    }

    #[test]
    fn soil_shades_the_override_or_the_sourced_default() {
        let series = source(Some(50.0), false, true).series;
        let points = [(chart::parse_epoch("2026-11-16T08:00:00Z").unwrap(), 50.0)];
        let grow = sample_grow("average");
        let default = build_role_bands(
            Role::SoilMoisture,
            &series,
            &points,
            &spans(Phase::Flower),
            None,
            &grow,
            None,
        );
        assert_eq!(
            band_edges(&default),
            vec![(
                env::SOIL_MOISTURE_BAND.min,
                env::SOIL_MOISTURE_BAND.max,
                None
            )]
        );
        let overridden = build_role_bands(
            Role::SoilMoisture,
            &series,
            &points,
            &spans(Phase::Flower),
            None,
            &grow,
            Some((25.0, 45.0)),
        );
        assert_eq!(band_edges(&overridden), vec![(25.0, 45.0, None)]);
    }

    #[test]
    fn light_stepped_corridors_solve_at_the_mean_and_step_in_the_dark() {
        let grow = sample_grow("average");
        let at = chart::parse_epoch("2026-11-16T08:00:00Z").unwrap();
        let vpd_series = source(Some(1.2), false, true).series;
        let day = env::vpd_band(Phase::Flower);
        let lit = [(at, 1.2)];
        let bands = build_role_bands(
            Role::Vpd,
            &vpd_series,
            &lit,
            &spans(Phase::Flower),
            None,
            &grow,
            None,
        );
        assert_eq!(band_edges(&bands), vec![(day.0, day.1, None)]);
        let dark = [LightInterval {
            start: FROM.to_owned(),
            end: NOW.to_owned(),
            on: false,
        }];
        let bands = build_role_bands(
            Role::Vpd,
            &vpd_series,
            &lit,
            &spans(Phase::Flower),
            Some(&dark),
            &grow,
            None,
        );
        let night = env::night_vpd_band(Phase::Flower).expect("flower has a night band");
        assert_eq!(
            band_edges(&bands),
            vec![(night.min_kpa, night.max_kpa, Some(false))]
        );

        let humidity_series = source(Some(60.0), false, true).series;
        let warm = [(at, 24.0)];
        let bands = build_role_bands(
            Role::Humidity,
            &humidity_series,
            &warm,
            &spans(Phase::Flower),
            None,
            &grow,
            None,
        );
        let window = env::rh_window(24.0, env::DEFAULT_LEAF_OFFSET_C, day);
        assert_eq!(band_edges(&bands), vec![(window.0, window.1, None)]);
        let cold = [(at, 10.0)];
        let bands = build_role_bands(
            Role::Humidity,
            &humidity_series,
            &cold,
            &spans(Phase::Flower),
            None,
            &grow,
            None,
        );
        let cold_window = env::rh_window(10.0, env::DEFAULT_LEAF_OFFSET_C, day);
        assert_eq!(
            band_edges(&bands),
            vec![(cold_window.0, cold_window.1, None)]
        );
        let bands = build_role_bands(
            Role::Humidity,
            &humidity_series,
            &[],
            &spans(Phase::Flower),
            None,
            &grow,
            None,
        );
        assert!(bands.is_empty(), "no points, no honest window");
    }

    #[test]
    fn the_light_timeline_fills_from_the_schedule_where_the_sensor_is_silent() {
        let grow = sample_grow("average");
        let windows = windows(Phase::Flower);
        let at = chart::parse_epoch("2026-11-16T08:00:00Z").unwrap();
        let timeline = resolve_light_timeline(&[(at, 1.0)], &grow, "UTC", &windows, FROM, NOW)
            .expect("schedule");
        assert!(timeline.iter().any(|interval| interval.on));
        assert!(
            timeline
                .iter()
                .all(|interval| interval.start.as_str() >= FROM && interval.end.as_str() <= NOW)
        );
        let sensor_first = timeline.first().expect("non-empty");
        assert!(
            chart::parse_epoch(&sensor_first.start).unwrap() <= at && sensor_first.on,
            "the lit reading wins where it has data"
        );
        assert!(resolve_light_timeline(&[], &grow, "UTC", &windows, "not-a-time", NOW).is_none());
    }

    const MINUTE: i64 = 60;

    fn hourly(start: i64, count: i64, value: f64) -> Vec<(i64, f64)> {
        (0..count).map(|i| (start + i * 3_600, value)).collect()
    }

    #[test]
    fn mean_window_scales_with_the_chart_window() {
        assert_eq!(mean_window(ChartWindow::Day), 30 * MINUTE);
        assert_eq!(mean_window(ChartWindow::Week), 6 * 3_600);
        assert_eq!(mean_window(ChartWindow::Month), 24 * 3_600);
        assert_eq!(mean_window(ChartWindow::Run), 24 * 3_600);
    }

    #[test]
    fn rolling_mean_keeps_the_timestamps_and_averages_within_half_a_window() {
        assert_eq!(rolling_mean(&[], 60), vec![]);
        assert_eq!(rolling_mean(&[(10, 4.0)], 60), vec![(10, 4.0)]);
        let points = [
            (0, 1.0),
            (600, 2.0),
            (1_200, 3.0),
            (1_800, 4.0),
            (99_999, 100.0),
        ];
        assert_eq!(
            rolling_mean(&points, 1_200),
            // (0): 1, 2 → 1.5; (600): 1, 2, 3 (±600 inclusive); (1 200): 2, 3, 4;
            // (1 800): 3, 4 → 3.5; the far point stands alone.
            vec![
                (0, 1.5),
                (600, 2.0),
                (1_200, 3.0),
                (1_800, 3.5),
                (99_999, 100.0)
            ]
        );
    }

    #[test]
    fn rolling_mean_does_not_bridge_a_gap_longer_than_the_window() {
        let mut points = hourly(0, 4, 10.0);
        points.extend(hourly(4 * 3_600 + 48 * 3_600, 4, 30.0));
        let mean = rolling_mean(&points, 3_600);
        assert!(
            mean.iter()
                .all(|(_, value)| (value - 10.0).abs() < 1e-9 || (value - 30.0).abs() < 1e-9)
        );
        assert_eq!(mean[3], (3 * 3_600, 10.0), "the edge of the first side");
        assert_eq!(mean[4].1, 30.0, "the far side of the gap");
    }

    #[test]
    fn rolling_mean_leaves_a_gap_between_half_a_window_and_a_window_unbridged() {
        let mut points = hourly(0, 4, 10.0);
        points.extend(hourly(3 * 3_600 + 2_700, 4, 30.0));
        let mean = rolling_mean(&points, 3_600);
        assert_eq!(
            mean[3].1, 10.0,
            "three quarters of a window away is out of reach"
        );
        assert_eq!(mean[4].1, 30.0, "on both sides of the gap");
    }

    #[test]
    fn rolling_mean_blends_across_a_gap_shorter_than_the_window() {
        let mut points = hourly(0, 4, 10.0);
        points.extend(hourly(3 * 3_600 + 1_800, 4, 30.0));
        let mean = rolling_mean(&points, 2 * 3_600);
        assert_eq!(mean[3].0, 3 * 3_600);
        assert!(
            mean[3].1 > 10.0 && mean[3].1 < 30.0,
            "the last point before a short gap sees the other side: {}",
            mean[3].1
        );
        assert!(mean[4].1 > 10.0 && mean[4].1 < 30.0);
        assert_eq!(
            mean[0].1, 10.0,
            "the series' edge averages only its own side"
        );
        assert_eq!(mean[7].1, 30.0);
    }

    #[test]
    fn rolling_mean_averages_what_it_has_at_the_edges() {
        let points = [(0, 2.0), (600, 4.0), (30_000, 100.0)];
        assert_eq!(
            rolling_mean(&points, 1_200),
            vec![(0, 3.0), (600, 3.0), (30_000, 100.0)]
        );
    }

    #[test]
    fn smooth_marks_the_main_line_derived_and_keeps_the_window() {
        let raw = chart::merge_series(
            NOW,
            DAY,
            &[
                RawPoint {
                    at: "2026-11-16T08:00:00Z".to_owned(),
                    value: 20.0,
                },
                RawPoint {
                    at: "2026-11-16T09:00:00Z".to_owned(),
                    value: 22.0,
                },
            ],
            &[],
        );
        let mean = smooth(&raw, ChartWindow::Month);
        assert_eq!(mean.from, raw.from);
        assert_eq!(mean.to, raw.to);
        assert_eq!(
            mean.points
                .iter()
                .map(|point| (point.at.as_str(), point.value))
                .collect::<Vec<_>>(),
            vec![
                ("2026-11-16T08:00:00Z", 21.0),
                ("2026-11-16T09:00:00Z", 21.0)
            ]
        );
        assert!(
            mean.points
                .iter()
                .all(|point| point.source == PointSource::Derived)
        );
        assert!(
            smooth(&raw, ChartWindow::Day)
                .points
                .iter()
                .map(|point| point.value)
                .eq([20.0, 22.0])
        );
        let empty = chart::ChartSeries {
            from: FROM.to_owned(),
            to: NOW.to_owned(),
            points: Vec::new(),
        };
        assert_eq!(smooth(&empty, DAY).points, Vec::new());
    }

    #[test]
    fn the_light_staircase_carries_no_smoothed_line() {
        let raw = chart::merge_series(
            NOW,
            DAY,
            &[RawPoint {
                at: "2026-11-16T08:00:00Z".to_owned(),
                value: 20.0,
            }],
            &[],
        );
        let staircase = mean_series(Role::Light, &raw, ChartWindow::Day);
        assert!(staircase.points.is_empty(), "Light stays unsmoothed");
        assert_eq!(
            (staircase.from.as_str(), staircase.to.as_str()),
            (raw.from.as_str(), raw.to.as_str())
        );
        for role in [
            Role::Temperature,
            Role::Humidity,
            Role::Vpd,
            Role::SoilMoisture,
            Role::Co2,
            Role::Ph,
            Role::Ec,
        ] {
            assert_eq!(
                mean_series(role, &raw, ChartWindow::Day).points.len(),
                1,
                "{role:?} draws its mean"
            );
        }
    }
}
