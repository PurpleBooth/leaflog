//! The grow history chart endpoint (grow-overview ticket 05).
//!
//! The handler binds the grow's roles to their sources and merges
//! Home Assistant's history API with Leaflog's own log-time sensor
//! snapshots per source; the core pipeline folds the series and
//! derives the Target Band segments, the light-state timeline and the
//! markers (D176).
//!
//! Degradation follows the Dead binding rule: when Home Assistant is
//! unreachable the chart serves snapshot-only points with
//! `degraded: true` instead of an error wall; a missing binding is an
//! explicit `bound: false` no-data state.

use axum::extract::{Path, Query, State};
use axum::routing::get;
use axum::{Json, Router};
use leaflog_core::chart::{self, ChartSeries, ChartWindow, EventMarker, PhaseSpan, RawPoint};
use leaflog_core::chart_pipeline::{
    GrowHistory, ReducedSeries, ReferenceSeries, SourceSeries, build_role_bands, mean_series,
    phase_spans, reduce_response, resolve_light_timeline,
};
use leaflog_core::grows::Grow;
use leaflog_core::role::Role;
use serde::Deserialize;
use serde_json::Value;

use crate::api::ApiError;
use crate::app::AppState;
use crate::store;

/// The chart routes; merged into the API router.
pub fn router() -> Router<AppState> {
    Router::new().route("/api/grows/{id}/history", get(grow_history))
}

/// Loads one history response's log-event markers from the store.
///
/// # Errors
///
/// Returns an [`ApiError`] on store failures.
async fn history_markers(
    db: &crate::db::Db,
    grow_id: &str,
    role: Role,
    from: &str,
    now: &str,
) -> Result<Vec<EventMarker>, ApiError> {
    let grow_id = grow_id.to_owned();
    let from = from.to_owned();
    let now = now.to_owned();
    db.with(move |conn| -> Result<Vec<EventMarker>, ApiError> {
        // SPEC review a2: the window filter runs before the scan
        // limit, so the newest rows the cap admits are the window's
        // newest — out-of-window entries cannot crowd a marker out.
        let entries =
            store::actions::list_in_window(conn, &grow_id, &from, &now, MARKER_SCAN_LIMIT)?;
        Ok(chart::event_markers(role, &from, &now, &entries))
    })
    .await
}

/// Newest in-window action-log rows the marker scan reads.
///
/// The window filter runs first, so the cap bounds each chart's
/// marker budget, never its reach: rows outside the requested window
/// cannot crowd an in-window marker out. The log page fetches 200;
/// 1000 leaves room for a heavy log's window. An in-window log
/// longer than this still truncates, newest first.
pub const MARKER_SCAN_LIMIT: u32 = 1000;
/// The longest whole run a chart answers for (D200): one year of
/// history is the most HA fetches in one request.
pub const MAX_RUN_HOURS: i64 = 24 * 366;

/// Query of `GET /api/grows/{id}/history`.
#[derive(Debug, Default, Deserialize)]
struct HistoryQuery {
    /// Sensor role to chart (`temperature`, ...); required. The
    /// derived `vpd` role computes from the temperature and humidity
    /// series.
    role: Option<String>,
    /// Rolling window: `day`, `week` or `month`; required.
    window: Option<String>,
}

/// The forecast windows and start date the corridor is built from,
/// plus each role's storage half.
#[derive(Debug)]
struct LoadedGrow {
    /// The grow row (its planned veg weeks drive the forecast).
    grow: Grow,
    /// The grow's forecast phase windows (the corridor source).
    windows: Vec<leaflog_core::forecast::PhaseWindow>,
    /// Per-role binding + snapshot points, in the role's sources
    /// order (VPD and humidity carry two).
    roles: Vec<(Role, RolePoints)>,
    /// The light role's binding + snapshot points, for the bound-light
    /// staircase. Loaded for every chart: the stepped bands and the
    /// Day/Night strip (D198) both read it.
    light: RolePoints,
    /// The charted role's Reference reading (D196): its binding and
    /// snapshot points, when a reference entity is bound.
    reference: Option<RolePoints>,
    /// The user's soil-moisture band override, when stored (else the
    /// core default applies).
    soil_band: Option<(f64, f64)>,
}

/// One role's storage half: the binding and the role's snapshot
/// points.
#[derive(Debug)]
pub(crate) struct RolePoints {
    pub(crate) bound: bool,
    pub(crate) entity_id: Option<String>,
    pub(crate) snapshots: Vec<RawPoint>,
}

/// Parses one raw sensor state into a series value. The `light` role
/// reads binary states as 1/0; everything else parses numerically
/// (states a numeric sensor would never report drop out). The grow's
/// dead-light stance (D159) extends only the light arm: with it set,
/// a dead state — what a plug-driven light reports while its radio
/// is off — parses as lights-off instead of dropping out.
fn parse_value(role: Role, state: &str, dead_light_as_off: bool) -> Option<f64> {
    let reading = crate::ha::Reading::parse(state);
    if role == Role::Light {
        reading.light_value(dead_light_as_off)
    } else {
        reading.number()
    }
}

/// Loads a pH/EC role's points from the grow's feed and water
/// entries' structured details. Bound means at least one point exists
/// (there is no sensor behind this role).
fn load_detail_role(
    conn: &rusqlite::Connection,
    grow_id: &str,
    field: &str,
) -> Result<RolePoints, ApiError> {
    let snapshots: Vec<RawPoint> = store::actions::detail_rows(conn, grow_id)?
        .into_iter()
        .filter_map(|(at, details)| {
            let value = serde_json::from_str::<Value>(&details)
                .ok()?
                .get(field)?
                .as_f64()?;
            Some(RawPoint { at, value })
        })
        .collect();
    let bound = !snapshots.is_empty();
    Ok(RolePoints {
        bound,
        entity_id: None,
        snapshots,
    })
}

/// Parses one role's snapshots into series points; the storage half
/// of both of a role's bindings.
fn snapshot_points(
    role: Role,
    snapshots: Vec<store::sensors::SensorSnapshot>,
    dead_light_as_off: bool,
) -> Vec<RawPoint> {
    snapshots
        .into_iter()
        .filter_map(|snapshot| {
            let value = parse_value(role, &snapshot.state, dead_light_as_off)?;
            let value = if role == Role::Temperature {
                leaflog_core::units::sensor_celsius(value, Some(snapshot.unit.as_deref()?))?
            } else {
                value
            };
            Some(RawPoint {
                at: snapshot.captured_at,
                value,
            })
        })
        .collect()
}

/// Loads one role's storage half: the binding and the role's snapshot
/// points (pH/EC roles read their points from log-entry details).
/// `dead_light_as_off` is the grow's dead-light stance (D159); it
/// only matters for the light role's snapshots.
pub(crate) fn load_role(
    conn: &rusqlite::Connection,
    grow_id: &str,
    role: Role,
    dead_light_as_off: bool,
) -> Result<RolePoints, ApiError> {
    if let Some(field) = role.spec().detail_field {
        return load_detail_role(conn, grow_id, field);
    }
    let bindings = store::sensors::list(conn, grow_id)?;
    let entity_id = bindings.get(role.label()).cloned();
    let snapshots = snapshot_points(
        role,
        store::sensors::snapshots_for_role(conn, grow_id, role.label())?,
        dead_light_as_off,
    );
    Ok(RolePoints {
        bound: entity_id.is_some(),
        entity_id,
        snapshots,
    })
}

/// Loads the charted role's Reference reading (D196): the reference
/// binding and its snapshots. `None` when no reference entity is
/// bound — the chart then carries no second series at all.
fn load_reference(
    conn: &rusqlite::Connection,
    grow_id: &str,
    role: Role,
    dead_light_as_off: bool,
) -> Result<Option<RolePoints>, ApiError> {
    let references = store::sensors::list_references(conn, grow_id)?;
    let entity_id = references.get(role.label()).cloned();
    let Some(entity_id) = entity_id else {
        return Ok(None);
    };
    let snapshots = snapshot_points(
        role,
        store::sensors::reference_snapshots_for_role(conn, grow_id, role.label())?,
        dead_light_as_off,
    );
    Ok(Some(RolePoints {
        bound: true,
        entity_id: Some(entity_id),
        snapshots,
    }))
}

/// Parses a stored soil-moisture band override: an object with
/// 0 ≤ min ≤ max ≤ 100. Anything else (including `null` — the reset
/// value) falls back to the core default.
fn parse_soil_band(value: &Value) -> Option<(f64, f64)> {
    let min = value.get("min")?.as_f64()?;
    let max = value.get("max")?.as_f64()?;
    if !(0.0..=100.0).contains(&min) || !(min..=100.0).contains(&max) {
        return None;
    }
    Some((min, max))
}

/// The DB half of the chart: the grow, its forecast windows, the
/// wanted roles' points, the light role's binding (the bound-light
/// staircase) and the charted role's Reference reading, in one
/// connection pass.
fn load_grow_db(
    conn: &rusqlite::Connection,
    grow_id: &str,
    wanted: &[Role],
    role: Role,
) -> Result<LoadedGrow, ApiError> {
    let grow = store::grows::get(conn, grow_id)?;
    let windows = crate::timeline::windows(conn, &grow)?;
    let stance = grow.light_unavailable_as_off;
    let mut roles = Vec::with_capacity(wanted.len());
    for wanted_role in wanted {
        let points = load_role(conn, &grow.id, *wanted_role, stance)?;
        roles.push((*wanted_role, points));
    }
    let light = load_role(conn, &grow.id, Role::Light, stance)?;
    let reference = load_reference(conn, &grow.id, role, stance)?;
    let soil_band = store::settings::get(conn, "soil_moisture_band")
        .ok()
        .and_then(|value| parse_soil_band(&value));
    Ok(LoadedGrow {
        grow,
        windows,
        roles,
        light,
        reference,
        soil_band,
    })
}

/// Fetches HA history per source role and merges each with its
/// snapshots.
async fn fetch_role_series(
    state: &AppState,
    loaded: &LoadedGrow,
    hours: u32,
    now: &str,
) -> Vec<SourceSeries> {
    // The roles' history requests are independent: a slow or timing-out
    // HA must not make the chart wait once per role. The grow's
    // dead-light stance (D159) rides along for the light role's
    // binary staircase; other roles parse numerically regardless.
    let stance = loaded.grow.light_unavailable_as_off;
    futures_util::future::join_all(loaded.roles.iter().map(|(role, points)| async {
        let mut ha_points = Vec::new();
        let mut degraded = false;
        if let Some(entity_id) = &points.entity_id {
            match state.ha.history(entity_id, hours).await {
                Ok(value) => ha_points = ha_history_points(*role, &value, stance),
                Err(_) => degraded = true,
            }
        }
        SourceSeries {
            series: chart::merge_series_span(now, i64::from(hours), &ha_points, &points.snapshots),
            degraded,
            bound: points.bound,
        }
    }))
    .await
}

/// The light role's staircase as `(epoch, value)` pairs, for the
/// sensor-wins light timeline. A failed HA fetch contributes nothing —
/// the Light Cycle schedule covers the window instead, and the chart
/// is not marked degraded (the charted role's own fetch decides that).
async fn fetch_light_staircase(
    state: &AppState,
    loaded: &LoadedGrow,
    hours: u32,
    now: &str,
) -> Vec<(i64, f64)> {
    let points = &loaded.light;
    let ha_points = if let Some(entity_id) = &points.entity_id
        && let Ok(value) = state.ha.history(entity_id, hours).await
    {
        ha_history_points(Role::Light, &value, loaded.grow.light_unavailable_as_off)
    } else {
        Vec::new()
    };
    let merged = chart::merge_series_span(now, i64::from(hours), &ha_points, &points.snapshots);
    series_points(&merged)
}

/// The Reference reading's series (D196): the reference entity's HA
/// history merged with its snapshots. `None` when nothing is bound or
/// the window holds no point — a reference without data draws
/// nothing. A failed HA fetch contributes no points and never marks
/// the chart degraded (the tent series decides that).
async fn fetch_reference_series(
    state: &AppState,
    loaded: &LoadedGrow,
    role: Role,
    hours: u32,
    now: &str,
) -> Option<ChartSeries> {
    let points = loaded.reference.as_ref()?;
    let ha_points = if let Some(entity_id) = &points.entity_id
        && let Ok(value) = state.ha.history(entity_id, hours).await
    {
        ha_history_points(role, &value, loaded.grow.light_unavailable_as_off)
    } else {
        Vec::new()
    };
    let series = chart::merge_series_span(now, i64::from(hours), &ha_points, &points.snapshots);
    (!series.points.is_empty()).then_some(series)
}

/// The epochs of a series' points — the band builder's mean input.
pub(crate) fn series_points(series: &ChartSeries) -> Vec<(i64, f64)> {
    series
        .points
        .iter()
        .filter_map(|point| Some((chart::parse_epoch(&point.at)?, point.value)))
        .collect()
}

#[allow(clippy::needless_pass_by_value)] // Axum handler extractor contract; see docs/DECISIONS.md
async fn grow_history(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<HistoryQuery>,
) -> Result<Json<GrowHistory>, ApiError> {
    let role_label = query
        .role
        .ok_or_else(|| ApiError::BadRequest("role query parameter is required".to_owned()))?;
    // The charted roles are the table's: the bindable ones, the derived
    // VPD and the pH/EC pairs. The log-detail roles the pairs read are
    // sources, never charts.
    let role = Role::from_label(&role_label)
        .filter(|role| Role::CHARTABLE.contains(role))
        .ok_or_else(|| ApiError::BadRequest(format!("unknown role {role_label}")))?;
    let window_label = query
        .window
        .ok_or_else(|| ApiError::BadRequest("window query parameter is required".to_owned()))?;
    let window = ChartWindow::parse(&window_label)
        .ok_or_else(|| ApiError::BadRequest("window must be day, week, month or run".to_owned()))?;
    let tz = crate::app::canonical_timezone(&state).await;

    // Every chart shares the light timeline: the stepped bands read
    // it directly, and every chart draws its Day/Night strip from it
    // (D198). The timeline resolves after the series: its window is
    // the series' own.
    let sources = role.spec().sources;
    let id_for_db = id.clone();
    let loaded = state
        .db
        .with(move |conn| load_grow_db(conn, &id_for_db, sources, role))
        .await?;

    // HA history per bound entity (never the token itself). A failure
    // degrades the chart to snapshot-only points instead of surfacing
    // an error wall (the Dead binding rule).
    let now = crate::db::now_rfc3339();
    let span_hours = match window {
        ChartWindow::Run => {
            let hours = ChartWindow::run_hours(&loaded.grow.started_on, &now)
                .ok_or_else(|| ApiError::BadRequest("run start date is invalid".to_owned()))?;
            if hours > MAX_RUN_HOURS {
                return Err(ApiError::BadRequest("run longer than a year".to_owned()));
            }
            hours
        }
        _ => window.hours(),
    };
    let hours = u32::try_from(span_hours)
        .map_err(|_| ApiError::BadRequest("window must be day, week, month or run".to_owned()))?;
    // The charted role's series, its Reference reading and the light
    // staircase fetch concurrently: three HA round trips never queue.
    let (fetched, reference_series, staircase) = tokio::join!(
        fetch_role_series(&state, &loaded, hours, &now),
        fetch_reference_series(&state, &loaded, role, hours, &now),
        fetch_light_staircase(&state, &loaded, hours, &now),
    );
    // The humidity band solves at the temperature series' points —
    // its second source — pulled off before the reduce consumes the
    // fetched series.
    let humidity_band_points = fetched
        .get(1)
        .map_or_else(Vec::new, |source| series_points(&source.series));

    // Pair roles carry [input, runoff]: the input side decides the
    // no-data state. The humidity chart's degraded/bound state rides
    // on its own role; the temperature series only feeds the band.
    let ReducedSeries {
        series,
        compare,
        degraded,
        bound,
    } = reduce_response(role, fetched, &now, span_hours);

    // The windows are the one Phase lookup (D189): projected to
    // boundaries once, every band below reads the same list.
    let spans: Vec<PhaseSpan> = phase_spans(&loaded.grow.started_on, &tz, &loaded.windows);

    // The light-state timeline: the bound light entity's real history
    // wins wherever it has readings; the Light Cycle schedule fills
    // the gaps (and the whole window when unbound). Every chart needs
    // it — the stepped bands and the Day/Night strip alike.
    let light = resolve_light_timeline(
        &staircase,
        &loaded.grow,
        &tz,
        &loaded.windows,
        &series.from,
        &series.to,
    )
    .unwrap_or_default();

    // The humidity band solves at the temperature series' points;
    // every other role's band input is its own series (the VPD
    // corridor ignores the mean, and the temperature closure below
    // ignores it too — the points still anchor the segments).
    let band_points = if role == Role::Humidity {
        humidity_band_points
    } else {
        series_points(&series)
    };

    let bands = build_role_bands(
        role,
        &series,
        &band_points,
        &spans,
        Some(&light),
        &loaded.grow,
        loaded.soil_band,
    );

    // The log-event markers come from the action log, not the sensor
    // stores, so they load in their own small pass after the chart
    // pass — same window, same `now`.
    let from = chart::window_from_hours(&now, span_hours).unwrap_or_default();
    let markers = history_markers(&state.db, &id, role, &from, &now).await?;

    // The main line is the window-scaled mean of the raw series
    // (D197), computed here where the series are merged; the
    // Reference reading gets the same smoothing and rides along only
    // when it has data in the window.
    let mean = mean_series(role, &series, window);
    let compare_mean = compare
        .as_ref()
        .map_or_else(leaflog_core::chart::ChartSeries::default, |series| {
            mean_series(role, series, window)
        });
    let reference = reference_series.map(|series| {
        let mean = mean_series(role, &series, window);
        ReferenceSeries { series, mean }
    });

    Ok(Json(GrowHistory {
        role,
        window,
        series,
        mean,
        compare,
        compare_mean,
        reference,
        bands,
        markers,
        light,
        degraded,
        bound,
    }))
}

/// Extracts the plottable points from an entity's typed history: a
/// state the role cannot read (a sensor reporting `unavailable`, a
/// temperature in a unit Leaflog does not know) is a gap. The grow's
/// dead-light stance (D159) narrows that for the light role: a dead
/// state becomes a lights-off point instead.
#[must_use]
pub(crate) fn ha_history_points(
    role: Role,
    history: &[crate::ha::HistoryPoint],
    dead_light_as_off: bool,
) -> Vec<RawPoint> {
    history
        .iter()
        .filter_map(|point| {
            let value = if role == Role::Light {
                point.reading.light_value(dead_light_as_off)
            } else {
                point.reading.number()
            }?;
            let value = if role == Role::Temperature {
                leaflog_core::units::sensor_celsius(value, point.unit.as_deref())?
            } else {
                value
            };
            Some(RawPoint {
                at: point.at.clone(),
                value,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{ha_history_points, parse_value};
    use crate::ha::{HistoryPoint, Reading};
    use leaflog_core::chart::RawPoint;
    use leaflog_core::role::Role;
    use serde_json::json;

    fn point(at: &str, reading: Reading, unit: Option<&str>) -> HistoryPoint {
        HistoryPoint {
            at: at.to_owned(),
            reading,
            unit: unit.map(str::to_owned),
        }
    }

    #[test]
    fn temperature_history_converts_each_point_by_its_reported_unit() {
        let history = [
            point("2026-11-08T10:00:00Z", Reading::Number(77.0), Some("°F")),
            point("2026-11-08T11:00:00Z", Reading::Number(86.0), Some("°F")),
            point("2026-11-08T12:00:00Z", Reading::Number(300.15), Some("K")),
            point("2026-11-08T13:00:00Z", Reading::Number(50.0), Some("%")),
            point("2026-11-08T14:00:00Z", Reading::Unavailable, Some("°C")),
        ];
        let points = ha_history_points(Role::Temperature, &history, false);
        assert_eq!(points.len(), 3);
        for (point, celsius) in points.iter().zip([25.0, 30.0, 27.0]) {
            assert!((point.value - celsius).abs() < 1e-9);
        }
        assert_eq!(points[0].at, "2026-11-08T10:00:00Z");
        // Other roles keep the raw number whatever the unit says.
        let humidity = ha_history_points(
            Role::Humidity,
            &[point(
                "2026-11-08T10:00:00Z",
                Reading::Number(50.0),
                Some("%"),
            )],
            false,
        );
        assert_eq!(
            humidity,
            vec![RawPoint {
                at: "2026-11-08T10:00:00Z".to_owned(),
                value: 50.0
            }]
        );
    }

    #[test]
    fn light_states_parse_as_one_and_zero() {
        assert_eq!(parse_value(Role::Light, "on", false), Some(1.0));
        assert_eq!(parse_value(Role::Light, "OFF", false), Some(0.0));
        assert_eq!(parse_value(Role::Light, "unavailable", false), None);
        // Numeric light states (a dimmer's percentage) still parse.
        assert_eq!(parse_value(Role::Light, "42", false), Some(42.0));
        // Other roles stay strictly numeric.
        assert_eq!(parse_value(Role::Temperature, "on", false), None);
    }

    #[test]
    fn dead_light_states_follow_the_grow_stance() {
        // Stance off (D159's default): a dead state is no reading —
        // today's behaviour, hold-last-state staircases included.
        assert_eq!(parse_value(Role::Light, "unavailable", false), None);
        assert_eq!(parse_value(Role::Light, "unknown", false), None);
        // Stance on: the bound light's dead states read as
        // lights-off (the plug hardware that drops its radio while
        // off, spec §4.2).
        assert_eq!(parse_value(Role::Light, "unavailable", true), Some(0.0));
        assert_eq!(parse_value(Role::Light, "unknown", true), Some(0.0));
        // The stance never rewrites a live reading.
        assert_eq!(parse_value(Role::Light, "on", true), Some(1.0));
        assert_eq!(parse_value(Role::Light, "OFF", true), Some(0.0));
        assert_eq!(parse_value(Role::Light, "42", true), Some(42.0));
        // And it stays a light-role rule: other roles never gain a
        // dead-as-zero read.
        assert_eq!(parse_value(Role::Temperature, "unavailable", true), None);
        assert_eq!(parse_value(Role::Humidity, "unknown", true), None);
    }

    #[test]
    fn dead_light_history_yields_dark_points_under_the_stance() {
        let history = [
            point("2026-11-08T12:00:00Z", Reading::Binary(true), None),
            point("2026-11-08T14:00:00Z", Reading::Unavailable, None),
            point("2026-11-08T20:00:00Z", Reading::Binary(true), None),
        ];
        // Stance off: the dead stretch is simply missing (a held
        // staircase — today's behaviour).
        let off = ha_history_points(Role::Light, &history, false);
        assert_eq!(off.len(), 2);
        // Stance on: the dead stretch is dark.
        let stance = ha_history_points(Role::Light, &history, true);
        assert_eq!(stance.len(), 3);
        assert_eq!(stance[1].value, 0.0);
        assert_eq!(stance[1].at, "2026-11-08T14:00:00Z");
        // The stance never turns another role's history into points.
        assert_eq!(
            ha_history_points(Role::Temperature, &history, true),
            Vec::new()
        );
    }

    #[test]
    fn soil_band_overrides_validate_and_reset_to_default() {
        use super::parse_soil_band;
        assert_eq!(
            parse_soil_band(&json!({"min": 25.0, "max": 45.0})),
            Some((25.0, 45.0))
        );
        // Out of range, inverted, null (the reset value) and garbage
        // all fall back to the sourced default.
        assert_eq!(parse_soil_band(&json!({"min": 45.0, "max": 25.0})), None);
        assert_eq!(parse_soil_band(&json!({"min": -1.0, "max": 45.0})), None);
        assert_eq!(parse_soil_band(&json!(null)), None);
        assert_eq!(parse_soil_band(&json!("nope")), None);
    }
}
