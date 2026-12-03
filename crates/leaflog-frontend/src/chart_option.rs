//! The `ECharts` option-builder seam (Light Cycle spec, tickets 02–04):
//! pure functions from the grow history response to an `ECharts`
//! option JSON, unit-tested without a DOM. The wasm component passes
//! the result to `echarts.setOption` via `serde-wasm-bindgen`;
//! `ECharts` only draws — every axis, unit, colour, and band decision
//! lives here, and this seam serves every chart in the app.

use crate::api::GrowHistory;
use crate::i18n::Locale;
use crate::labels::action_label_for_kind;
use crate::theme_look::ChartLook;
use leaflog_core::chart::ChartSeries;
use leaflog_core::role::Role;
use leaflog_core::units::UnitSystem;
use leptos_i18n::td_string;

/// How one role draws its series.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeriesKind {
    /// A plain line through the readings.
    Line,
    /// A staircase: each value holds until the next reading arrives
    /// (`step: "end"`). The binary light role.
    StepLine,
    /// Event dots: the input readings as dots plus the pair's runoff
    /// compare series as a second dot colour. The pH/EC pair roles.
    Scatter,
}

/// How one role draws: its value-axis unit label and series kind.
#[derive(Debug, Clone, Copy)]
pub struct ChartStyle {
    /// The value-axis name: the role's unit (`°C`, `%`, `kPa`,
    /// `ppm`, `µS/cm`), the dimensionless scale (`pH`), or the state
    /// pair for binary roles.
    pub axis_name: &'static str,
    /// Which series shape the role draws with.
    pub kind: SeriesKind,
}

/// The drawing style for one history role: the role's unit names the
/// value axis under the grow's unit system, and the light staircase
/// and the pH/EC pair scatters are the only non-line shapes.
#[must_use]
pub fn role_style(role: Role, system: UnitSystem) -> ChartStyle {
    let kind = if role == Role::Light {
        SeriesKind::StepLine
    } else if role.is_pair() {
        SeriesKind::Scatter
    } else {
        SeriesKind::Line
    };
    ChartStyle {
        axis_name: role.spec().unit.symbol(system),
        kind,
    }
}

/// The fixed value-axis label width every role's chart shares. The
/// section's charts join one `ECharts` connect group, and a connected
/// hover is broadcast in *pixels* — so every chart must draw the
/// same plot rectangle for the same pixels to land on the same
/// timestamp chart-to-chart. The grid therefore reserves a fixed
/// left gutter of this width plus the axis margin, instead of
/// `containLabel`, which measures each role's own label text and
/// drifts the plot origins apart. The fixed width also leaves room
/// for longer readings such as conductivity in µS/cm.
const CONNECT_LABEL_WIDTH: f64 = 96.0;

/// The height of the Day/Night strip under the time axis: one 8 px
/// word sits inside a 10 px block with a hairline of air above and
/// below it.
pub const STRIP_HEIGHT_PX: f64 = 10.0;
/// The Day/Night strip's height under a sparkline (D199): a hairline
/// with no room for a word, a hairline of air above it.
pub const SPARKLINE_STRIP_HEIGHT_PX: f64 = 3.0;
/// The sparkline plot's bottom inset: the hairline strip plus the air
/// above it.
const SPARKLINE_GRID_BOTTOM_PX: f64 = SPARKLINE_STRIP_HEIGHT_PX + 3.0;
/// The strip's inset from the chart's bottom edge; the x tick labels
/// take the 20 px beneath it.
const STRIP_BOTTOM_PX: f64 = 24.0;
/// The plot's bottom inset: the strip, a 4 px gap under the axis
/// line, and the tick-label line beneath (D198). The e2e helpers
/// read the same inset as the plot's lower edge.
pub const GRID_BOTTOM_PX: f64 = 38.0;
/// The x tick labels' offset from the axis line: clear of the strip
/// (4 px gap + 10 px strip + 4 px air).
const AXIS_LABEL_MARGIN_PX: f64 = 18.0;
/// The narrowest block that still gets its Day/Night word: "Night"
/// at the strip's 8 px font is about 24 px wide, plus air on both
/// sides. Narrower blocks draw unlabelled — the block itself says
/// which level it is (D198).
const STRIP_LABEL_MIN_PX: f64 = 36.0;
/// The strip words' font size in px (CSS px in the SVG).
pub const STRIP_FONT_PX: f64 = 8.0;
/// The faint raw line's opacity: the reading is visible under the
/// smoothed main line without competing with it (D197).
pub const RAW_LINE_OPACITY: f64 = 0.35;
/// The pair charts' main dots, px.
pub const MAIN_DOT_PX: i64 = 8;
/// The pair charts' raw dots, px.
pub const RAW_DOT_PX: i64 = 5;
/// The main line's stroke width (px); the raw line is one pixel.
pub const MAIN_LINE_WIDTH: i64 = 2;

/// The option for one history chart: a time axis spanning the whole
/// Chart window, a value axis labelled with the role's unit, gridlines,
/// the Target Band regions, the Day/Night strip under the axis, and
/// an axis-triggered hover tooltip. The tick and tooltip *text*
/// formatting is attached later, at the component layer, as wasm
/// closures over the card's role formatter. `plot_width` is the
/// plot's pixel width when the component has laid out (it decides
/// which strip blocks are wide enough for their word); `None`
/// suppresses every word.
#[must_use]
pub fn history_option(
    chart: &GrowHistory,
    look: &ChartLook,
    style: &ChartStyle,
    locale: Locale,
    plot_width: Option<f64>,
) -> serde_json::Value {
    let (y_min, y_max) = padded_range(chart);
    // An empty window has no values to label: with the padded fallback
    // range the axis draws "2 1 0 0 −0"-style degenerate ticks. The
    // frame stays (the window toggles keep their meaning), but the
    // value axis goes quiet — the hint line above the chart explains
    // why.
    let bare_axis = window_is_empty(chart);
    // The x axis spans the whole Chart window (the old SVG geometry put
    // the window edges at the canvas edges), so sparse data cannot
    // zoom the axis in and fake density. An unparseable window bound
    // would be a backend contract break; the axis then auto-scales.
    let (x_min, x_max) = window_bounds(chart);
    let mut series = match style.kind {
        SeriesKind::Scatter => scatter_series(chart, look, locale),
        SeriesKind::StepLine => vec![step_series(chart, look)],
        SeriesKind::Line => sensor_series(chart, look, locale),
    };
    // The tick series appends next, so the series indices ahead of it
    // stay stable (the pair charts keep Input/Runoff at 0/1). The
    // Day/Night strip appends last — array order is contract only, the
    // second grid is what puts it under the axis.
    if !chart.markers.is_empty() {
        series.push(marker_series(chart, look, y_min, y_max, locale));
    }
    if let Some(strip) = strip_series(chart, look, plot_width) {
        series.push(strip);
    }
    serde_json::json!({
        "animation": false,
        "grid": [
            {
                // Pixel-broadcast geometry: a fixed left gutter (label
                // width plus the axis margin) puts every role's plot
                // origin at the same x. `containLabel` would measure
                // each role's own label text and drift the origins
                // apart, so it stays off and the insets are explicit
                // and uniform.
                "left": CONNECT_LABEL_WIDTH + 14.0,
                "right": 16.0,
                "top": 36.0,
                "bottom": GRID_BOTTOM_PX,
            },
            {
                // The strip's own grid under the time axis: same x
                // extent, a 0..1 value range the blocks span.
                "left": CONNECT_LABEL_WIDTH + 14.0,
                "right": 16.0,
                "height": STRIP_HEIGHT_PX,
                "bottom": STRIP_BOTTOM_PX,
            },
        ],
        "tooltip": {
            "trigger": "axis",
            "confine": true,
            // The line crosshair is the connect group's shared
            // pointer: the section's charts all draw it at the same
            // timestamp.
            "axisPointer": { "type": "line" },
        },
        "xAxis": [
            {
                "type": "time",
                "min": x_min,
                "max": x_max,
                "axisLabel": {
                    "hideOverlap": true,
                    "color": look.ink,
                    "margin": AXIS_LABEL_MARGIN_PX,
                },
                "axisLine": { "lineStyle": { "color": look.muted } },
            },
            {
                // The strip's axis: the same window, drawn by nothing.
                "type": "time",
                "gridIndex": 1,
                "min": x_min,
                "max": x_max,
                "show": false,
                "axisPointer": { "show": false },
            },
        ],
        "yAxis": [
            {
                "type": "value",
                "name": if bare_axis { "" } else { style.axis_name },
                "nameTextStyle": { "color": look.ink, "align": "left" },
                "min": y_min,
                "max": y_max,
                "splitLine": { "show": true, "lineStyle": { "color": look.muted } },
                "axisLabel": {
                    "show": !bare_axis,
                    "hideOverlap": true,
                    "color": look.ink,
                    // Labels sit inside the fixed grid gutter; the box
                    // width (with truncation overflow) keeps a wider
                    // role label from spilling over the plot area.
                    "width": CONNECT_LABEL_WIDTH,
                    "overflow": "truncate",
                },
            },
            {
                // The strip's value range: the blocks are rectangles
                // spanning 0..1 on this axis.
                "type": "value",
                "gridIndex": 1,
                "min": 0,
                "max": 1,
                "show": false,
            },
        ],
        "series": series,
    })
}

/// The option for one environment tile's sparkline (D199): the Day
/// mean as the main line, the Reference reading's mean beside it when
/// one is bound with points, over a bare plot — no axes, no raw line,
/// no band wash, no markers — with a hairline Day/Night strip under
/// it. The axis tooltip stays the big charts' formatter. An empty Day
/// mean yields no series at all; `sparkline_is_empty` says so ahead
/// of time so the caller can leave the tile bare.
#[must_use]
pub fn sparkline_option(
    chart: &GrowHistory,
    look: &ChartLook,
    locale: Locale,
) -> serde_json::Value {
    let (x_min, x_max) = window_bounds(chart);
    let mut series = Vec::new();
    let mean = points_ms_data(&chart.mean);
    let mut values: Vec<f64> = Vec::new();
    if !mean.is_empty() {
        values.extend(mean.iter().map(|(_, value)| *value));
        series.push(main_series(SeriesName::Readings, look, &mean));
        if let Some(reference) = &chart.reference {
            values.extend(reference.mean.points.iter().map(|point| point.value));
        }
        series.extend(reference_mean_line(chart, look, locale));
        if let Some(strip) = strip_series(chart, look, None) {
            series.push(strip);
        }
    }
    let (y_min, y_max) = padded(&values);
    serde_json::json!({
        "animation": false,
        "grid": [
            { "left": 0.0, "right": 0.0, "top": 0.0, "bottom": SPARKLINE_GRID_BOTTOM_PX },
            {
                "left": 0.0,
                "right": 0.0,
                "height": SPARKLINE_STRIP_HEIGHT_PX,
                "bottom": 0.0,
            },
        ],
        "tooltip": { "trigger": "axis", "axisPointer": { "type": "line" } },
        "xAxis": [
            { "type": "time", "min": x_min, "max": x_max, "show": false },
            {
                "type": "time",
                "gridIndex": 1,
                "min": x_min,
                "max": x_max,
                "show": false,
                "axisPointer": { "show": false },
            },
        ],
        "yAxis": [
            { "type": "value", "min": y_min, "max": y_max, "show": false },
            { "type": "value", "gridIndex": 1, "min": 0, "max": 1, "show": false },
        ],
        "series": series,
    })
}

/// Whether `sparkline_option` has a line to draw: the Day mean carries
/// at least one point.
/// The Light Cycle editor's planned day (D201): the draft's staircase
/// over the Day/Night strip, nothing else.
#[must_use]
pub fn light_preview_option(chart: &GrowHistory, look: &ChartLook) -> serde_json::Value {
    let (x_min, x_max) = window_bounds(chart);
    let points = points_ms_data(&chart.series);
    let mut series = Vec::new();
    if !points.is_empty() {
        let mut line = main_series(SeriesName::Readings, look, &points);
        line["step"] = serde_json::json!("end");
        series.push(line);
        if let Some(strip) = strip_series(chart, look, None) {
            series.push(strip);
        }
    }
    serde_json::json!({
        "animation": false,
        "grid": [
            { "left": 0.0, "right": 0.0, "top": 0.0, "bottom": SPARKLINE_GRID_BOTTOM_PX },
            {
                "left": 0.0,
                "right": 0.0,
                "height": SPARKLINE_STRIP_HEIGHT_PX,
                "bottom": 0.0,
            },
        ],
        "tooltip": { "trigger": "axis", "axisPointer": { "type": "line" } },
        "xAxis": [
            { "type": "time", "min": x_min, "max": x_max, "show": false },
            {
                "type": "time",
                "gridIndex": 1,
                "min": x_min,
                "max": x_max,
                "show": false,
                "axisPointer": { "show": false },
            },
        ],
        "yAxis": [
            { "type": "value", "min": 0, "max": 100, "show": false },
            { "type": "value", "gridIndex": 1, "min": 0, "max": 1, "show": false },
        ],
        "series": series,
    })
}
#[must_use]
pub fn sparkline_is_empty(chart: &GrowHistory) -> bool {
    points_ms_data(&chart.mean).is_empty()
}

/// Whether the loaded window carries nothing drawable: no points, no
/// pair series, no reference series, no band segments. `history_option`
/// quiets the value axis for such a window, and the chart card shows a
/// hint line so the empty frame reads as data, not breakage. The
/// Day/Night strip is context, not data — it deliberately does not
/// count here (the hint "no readings" stays true, and a degenerate
/// value range never widens for chrome that lives on its own grid).
#[must_use]
pub fn window_is_empty(chart: &GrowHistory) -> bool {
    chart.series.points.is_empty()
        && chart
            .compare
            .as_ref()
            .is_none_or(|compare| compare.points.is_empty())
        && chart
            .reference
            .as_ref()
            .is_none_or(|reference| reference.series.points.is_empty())
        && chart.bands.is_empty()
}

/// Whether the loaded window holds no readings on either series —
/// the main series or its pair (ticket 07). This is the card hint's
/// question ("no readings in this window"), and the Target Bands
/// never answer it: they ride every temperature, humidity, VPD and
/// soil window regardless of data, so [`window_is_empty`] — the
/// quiet-axis question, "nothing drawable" — is a stricter test
/// the hint cannot key on. A banded window with zero readings keeps
/// its labelled axis and still says the quiet is data, not breakage.
#[must_use]
pub fn series_is_empty(chart: &GrowHistory) -> bool {
    chart.series.points.is_empty()
        && chart
            .compare
            .as_ref()
            .is_none_or(|compare| compare.points.is_empty())
}

/// The light staircase as a line: width-2 accent stroke, the Target
/// Band regions as `markArea`, and the staircase semantics — each
/// value holds until the next reading's x, then jumps. The schedule
/// is drawn as it is; nothing smooths it (D197).
fn step_series(chart: &GrowHistory, look: &ChartLook) -> serde_json::Value {
    let raw = points_ms_data(&chart.series);
    let mut series = main_series(SeriesName::Readings, look, &raw);
    // "end": from each reading the line holds that value until the
    // next reading's x, then steps — the old staircase semantics.
    series["step"] = serde_json::json!("end");
    series
}

/// A sensor role's lines (D197): the raw readings first — the same
/// accent at one pixel and a third of the ink — then the smoothed
/// main line over them, each with its wire id so the tooltip can tell
/// them apart. The Target Band regions ride the main line. A main
/// line without points (a response from before the mean existed)
/// draws no second series.
fn reference_series_name(locale: Locale, role: Role) -> String {
    td_string!(
        locale,
        binding.reference_series,
        role = crate::labels::binding_role_label(locale, role)
    )
}

/// The Reference reading's mean line: the main line's shape in the
/// secondary colour, named for its role (the tooltip reads the name).
/// `None` without a bound reference or without a smoothed point.
fn reference_mean_line(
    chart: &GrowHistory,
    look: &ChartLook,
    locale: Locale,
) -> Option<serde_json::Value> {
    let reference = chart.reference.as_ref()?;
    let mean = points_ms_data(&reference.mean);
    if mean.is_empty() {
        return None;
    }
    let mut line = main_series(SeriesName::Reference, look, &mean);
    line["name"] = serde_json::json!(reference_series_name(locale, chart.role));
    line["lineStyle"]["color"] = serde_json::json!(look.secondary);
    Some(line)
}

fn sensor_series(chart: &GrowHistory, look: &ChartLook, locale: Locale) -> Vec<serde_json::Value> {
    let raw = points_ms_data(&chart.series);
    let mut series = vec![raw_series(SeriesName::ReadingsRaw, look, &raw)];
    let mean = points_ms_data(&chart.mean);
    if mean.is_empty() {
        // No mean to draw: the raw line carries the band wash alone.
        series[0]["markArea"] = band_mark_area(chart, &look.primary);
    } else {
        series.push(main_series(SeriesName::Readings, look, &mean));
        series[1]["markArea"] = band_mark_area(chart, &look.primary);
    }
    if let Some(reference) = &chart.reference {
        let reference_raw = points_ms_data(&reference.series);
        if !reference_raw.is_empty() {
            let mut line = raw_series(SeriesName::ReferenceRaw, look, &reference_raw);
            line["name"] = serde_json::json!(reference_series_name(locale, chart.role));
            line["lineStyle"]["color"] = serde_json::json!(look.secondary);
            series.push(line);
        }
        series.extend(reference_mean_line(chart, look, locale));
    }
    series
}

/// The main line of a series: width-2 stroke in the accent colour,
/// no symbols (the tooltip is the reading surface).
fn main_series(id: SeriesName, look: &ChartLook, data: &[(i64, f64)]) -> serde_json::Value {
    serde_json::json!({
        "id": id.wire(),
        "name": id.wire(),
        "type": "line",
        "showSymbol": false,
        "lineStyle": { "width": MAIN_LINE_WIDTH, "color": look.primary },
        "data": data,
    })
}

/// The faint raw line under a main line: the same accent at one pixel
/// and `RAW_LINE_OPACITY` — the real values stay readable without
/// competing with the smoothed line.
fn raw_series(id: SeriesName, look: &ChartLook, data: &[(i64, f64)]) -> serde_json::Value {
    let mut series = main_series(id, look, data);
    series["lineStyle"] = serde_json::json!({
        "width": 1,
        "color": look.primary,
        "opacity": RAW_LINE_OPACITY,
    });
    series
}

/// The pair role's two dot series: the input readings in the accent
/// colour and the runoff compare beside them in the distinct compare
/// colour (the old `fill-primary` / `fill-secondary` pair). Named, so
/// the hover tooltip tells the two apart — the names come from the
/// catalog in the active locale (`env.input_series` /
/// `env.runoff_series`).
fn scatter_series(chart: &GrowHistory, look: &ChartLook, locale: Locale) -> Vec<serde_json::Value> {
    let input_name = td_string!(locale, env.input_series);
    let runoff_name = td_string!(locale, env.runoff_series);
    let input_raw = points_ms_data(&chart.series);
    let input_mean = points_ms_data(&chart.mean);
    let compare_raw = chart.compare.as_ref().map_or_else(Vec::new, points_ms_data);
    let compare_mean = points_ms_data(&chart.compare_mean);
    let input_mean_is_empty = input_mean.is_empty();
    let mut series = vec![
        scatter(
            SeriesName::Readings,
            input_name,
            &input_mean,
            &look.primary,
            MAIN_DOT_PX,
        ),
        scatter(
            SeriesName::ReadingsRaw,
            input_name,
            &input_raw,
            &look.primary,
            RAW_DOT_PX,
        ),
        scatter(
            SeriesName::Compare,
            runoff_name,
            &compare_mean,
            &look.secondary,
            MAIN_DOT_PX,
        ),
        scatter(
            SeriesName::CompareRaw,
            runoff_name,
            &compare_raw,
            &look.secondary,
            RAW_DOT_PX,
        ),
    ];
    let band_carrier = usize::from(input_mean_is_empty);
    series[band_carrier]["markArea"] = band_mark_area(chart, &look.primary);
    series
}

/// One scatter series of the pH/EC pairs: the main dots at full size
/// and the raw dots small and faint beneath them (D197).
fn scatter(
    id: SeriesName,
    name: &str,
    data: &[(i64, f64)],
    color: &str,
    size: i64,
) -> serde_json::Value {
    let raw = id == SeriesName::ReadingsRaw || id == SeriesName::CompareRaw;
    let mut series = serde_json::json!({
        "name": name,
        "id": id.wire(),
        "type": "scatter",
        "symbolSize": size,
        "itemStyle": { "color": color },
        "data": data,
    });
    if raw {
        series["itemStyle"]["opacity"] = serde_json::json!(RAW_LINE_OPACITY);
    }
    series
}

/// Maps one series' points to `[epoch ms, value]` pairs; points with
/// unparseable timestamps drop out.
fn points_ms_data(series: &ChartSeries) -> Vec<(i64, f64)> {
    series
        .points
        .iter()
        .filter_map(|point| {
            // Epoch ms (~1.7e12) travels through JSON.parse into an
            // f64 well below the 2^53 exact-integer bound.
            leaflog_core::chart::parse_epoch(&point.at).map(|at| (at * 1000, point.value))
        })
        .collect()
}

/// The axis bounds: the raw series, the pair compare, the Reference
/// reading and the band range padded 10 % — at least half a unit — so
/// nothing touches the frame. The old SVG geometry used the same
/// padding, and the compare series shares the scale (the runoff dots
/// must never sit off-axis); the reference line stays on the same
/// axis so the two readings compare at a glance (D196).
fn padded_range(chart: &GrowHistory) -> (f64, f64) {
    let mut values: Vec<f64> = chart
        .series
        .points
        .iter()
        .map(|point| point.value)
        .collect();
    if let Some(compare) = &chart.compare {
        values.extend(compare.points.iter().map(|point| point.value));
    }
    if let Some(reference) = &chart.reference {
        values.extend(reference.series.points.iter().map(|point| point.value));
    }
    for band in &chart.bands {
        values.push(band.min);
        values.push(band.max);
    }
    padded(&values)
}

/// The lowest and highest of `values` padded by a tenth of the span —
/// at least half a unit — so nothing touches the frame. Without a
/// finite value the range falls back to 0..1.
fn padded(values: &[f64]) -> (f64, f64) {
    let low = values.iter().copied().fold(f64::INFINITY, f64::min);
    let high = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let (low, high) = if low.is_finite() && high.is_finite() {
        (low, high)
    } else {
        (0.0, 1.0)
    };
    let padding = ((high - low) * 0.1).max(0.5);
    (low - padding, high + padding)
}

/// The Target Band regions as `ECharts` `markArea` pairs, clipped to the
/// window (the old SVG rects clipped the same way); segments fully
/// outside drop out. The tint rides on `opacity`, not an alpha colour,
/// so the runtime theme probe can supply any plain colour string.
fn band_mark_area(chart: &GrowHistory, accent: &str) -> serde_json::Value {
    // An unparseable window bound would be a backend contract break;
    // clip to nothing rather than drawing an unbounded region.
    let from = window_ms(&chart.series.from).unwrap_or(i64::MAX);
    let to = window_ms(&chart.series.to).unwrap_or(i64::MAX);
    let regions: Vec<[serde_json::Value; 2]> = chart
        .bands
        .iter()
        .filter_map(|band| {
            let start = window_ms(&band.start)?.clamp(from, to);
            let end = window_ms(&band.end)?.clamp(from, to);
            (start < end).then_some([
                serde_json::json!({ "xAxis": start, "yAxis": band.max }),
                serde_json::json!({ "xAxis": end, "yAxis": band.min }),
            ])
        })
        .collect();
    serde_json::json!({
        "silent": true,
        "itemStyle": { "opacity": 0.15, "color": accent },
        "data": regions,
    })
}

/// Parses a window/band timestamp to epoch ms; `None` on unparseable
/// input (the merge rule drops those, so the builder does too).
fn window_ms(at: &str) -> Option<i64> {
    leaflog_core::chart::parse_epoch(at).map(|seconds| seconds * 1000)
}

/// The log-event markers as one scatter series of narrow vertical
/// ticks: `rect` symbols 2×12 in the muted gridline colour — geometry
/// carries the event, not a new hue (the Phase Accent Rule). Ticks
/// anchor just above the axis floor so they never cross the line.
/// Markers with unparseable timestamps drop out (the merge rule).
fn marker_series(
    chart: &GrowHistory,
    look: &ChartLook,
    y_min: f64,
    y_max: f64,
    locale: Locale,
) -> serde_json::Value {
    let floor = 0.05_f64.mul_add(y_max - y_min, y_min);
    let data: Vec<serde_json::Value> = chart
        .markers
        .iter()
        .filter_map(|marker| {
            window_ms(&marker.at).map(|at| {
                serde_json::json!({
                    "value": [at, floor],
                    "name": action_label_for_kind(locale, &marker.kind),
                })
            })
        })
        .collect();
    serde_json::json!({
        "id": SeriesName::Events.wire(),
        "name": SeriesName::Events.wire(),
        "type": "scatter",
        "symbol": "rect",
        "symbolSize": [2, 12],
        "itemStyle": { "color": look.muted },
        "data": data,
    })
}

/// The plot's inner width for a measured container, from the grid's
/// fixed insets — what the strip's label rule is scaled by.
#[must_use]
pub fn plot_width_for(container_px: f64) -> Option<f64> {
    let width = container_px - (CONNECT_LABEL_WIDTH + 14.0 + 16.0);
    (width.is_finite() && width > 0.0).then_some(width)
}

/// The catalogue words a chart draws outside its series: the Day and
/// Night labels of the strip and the raw/mean markers of the tooltip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChartWords {
    /// The strip's word for a Lights-On block.
    pub day: String,
    /// The strip's word for a Lights-Off block.
    pub night: String,
    /// The tooltip's marker for the raw line.
    pub raw: String,
    /// The tooltip's marker for the smoothed main line.
    pub mean: String,
}

impl ChartWords {
    /// Reads the four words out of the catalogue for `locale`.
    #[must_use]
    pub fn for_locale(locale: Locale) -> Self {
        Self {
            day: td_string!(locale, chart.day).to_string(),
            night: td_string!(locale, chart.night).to_string(),
            raw: td_string!(locale, chart.raw).to_string(),
            mean: td_string!(locale, chart.mean).to_string(),
        }
    }
}

/// One tooltip param, already routed: which of the chart's own series
/// it came from, the display name `ECharts` attaches, and the point.
#[derive(Debug, Clone, PartialEq)]
pub struct TooltipEntry {
    /// The chart's own series id, when the param carries one.
    pub series: Option<SeriesName>,
    /// The param's `seriesName` (the reference reading's catalogue name).
    pub name: Option<String>,
    /// The marker's event name, when the param is an event.
    pub event: Option<String>,
    /// The hovered epoch ms.
    pub at: f64,
    /// The reading at that time.
    pub reading: f64,
}

/// The wire ids the option builder gives its own series — tokens
/// `ECharts` hands back in the tooltip (`seriesId`), never displayed.
/// Every series carries one so the tooltip routes by id, not by a
/// displayed name: the Reference reading's displayed name is the
/// catalogue's "<Role> · reference" (the legend line), the pairs'
/// names are the catalogue's Input/Runoff, and `ECharts` fills
/// synthetic `seriesN` names for unnamed series, which used to leak
/// into the tooltip as a bogus prefix (D135). The markers travel under
/// [`SeriesName::Events`] so the tooltip names the event instead of
/// formatting the tick's placement y as a reading. The strip's id
/// exists for the e2e selectors and debugging; its tooltip is off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeriesName {
    /// The smoothed main line of a sensor chart (and the staircase).
    Readings,
    /// The raw readings under the main line.
    ReadingsRaw,
    /// The pair's runoff dots: the smoothed main series.
    Compare,
    /// The pair's runoff dots: the raw readings.
    CompareRaw,
    /// The Reference reading's smoothed line.
    Reference,
    /// The Reference reading's raw line.
    ReferenceRaw,
    /// The log-event markers.
    Events,
    /// The Day/Night strip.
    Strip,
}

impl SeriesName {
    /// The token as it travels on the wire.
    #[must_use]
    pub const fn wire(self) -> &'static str {
        match self {
            Self::Readings => "Readings",
            Self::ReadingsRaw => "Readings raw",
            Self::Compare => "Compare",
            Self::CompareRaw => "Compare raw",
            Self::Reference => "Reference",
            Self::ReferenceRaw => "Reference raw",
            Self::Events => "Events",
            Self::Strip => "Strip",
        }
    }

    /// The builder series a tooltip entry names; `None` for any other
    /// id (the pair scatter's input and runoff).
    #[must_use]
    pub fn from_wire(id: &str) -> Option<Self> {
        match id {
            "Readings" => Some(Self::Readings),
            "Readings raw" => Some(Self::ReadingsRaw),
            "Compare" => Some(Self::Compare),
            "Compare raw" => Some(Self::CompareRaw),
            "Reference" => Some(Self::Reference),
            "Reference raw" => Some(Self::ReferenceRaw),
            "Events" => Some(Self::Events),
            "Strip" => Some(Self::Strip),
            _ => None,
        }
    }
}

/// One Day/Night strip block in epoch ms: `[start, end)` and whether
/// the lights were on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StripPiece {
    /// The block's start, inclusive (epoch ms).
    pub start: i64,
    /// The block's end, exclusive (epoch ms).
    pub end: i64,
    /// `true` for a Lights-On Period (Day), `false` for Night.
    pub on: bool,
}

/// The Day/Night strip as a `custom` series on the second grid
/// (D198): one rectangle per Lights-On/Off Period, Night filled in
/// the base-300 tone and Day left transparent, each carrying its
/// Day/Night word when its block is at least `STRIP_LABEL_MIN_PX`
/// wide at the laid-out plot width. The data rows are
/// `[start_ms, end_ms, on, labelled]`; the wasm `renderItem` the
/// component attaches draws them. The series is silent and kept out
/// of the axis tooltip — the hover's own line says Day or Night
/// instead. `None` without a light timeline.
#[must_use]
#[allow(clippy::cast_precision_loss)] // epoch ms always fit an f64; see docs/DECISIONS.md
pub fn strip_series(
    chart: &GrowHistory,
    look: &ChartLook,
    plot_width: Option<f64>,
) -> Option<serde_json::Value> {
    let pieces = strip_pieces(chart);
    if pieces.is_empty() {
        return None;
    }
    let label_px = plot_width
        .filter(|width| width.is_finite() && *width > 0.0)
        .map(|width| {
            // Window spans sit far below f64's exact-integer range.
            let span = window_ms(&chart.series.to)
                .zip(window_ms(&chart.series.from))
                .map_or(1, |(to, from)| (to - from).max(1)) as f64;
            width / span
        });
    let data: Vec<[serde_json::Value; 4]> = pieces
        .iter()
        .map(|piece| {
            let labelled = label_px.is_some_and(|px_per_ms| {
                // Block widths sit far below f64's exact-integer range.
                (piece.end - piece.start) as f64 * px_per_ms >= STRIP_LABEL_MIN_PX
            });
            [
                serde_json::json!(piece.start),
                serde_json::json!(piece.end),
                serde_json::json!(u8::from(piece.on)),
                serde_json::json!(u8::from(labelled)),
            ]
        })
        .collect();
    Some(serde_json::json!({
        "id": SeriesName::Strip.wire(),
        "name": SeriesName::Strip.wire(),
        "type": "custom",
        "xAxisIndex": 1,
        "yAxisIndex": 1,
        "silent": true,
        "tooltip": { "show": false },
        "clip": true,
        "itemStyle": { "color": look.strip },
        "data": data,
    }))
}

/// The window's Day and Night blocks: the resolved Light Cycle's
/// intervals clipped to the window, sorted, and butt-joined
/// same-state stretches merged so no antialiasing seam cuts a
/// continuous night. Segments fully outside drop; unparseable bounds
/// drop (the merge rule). An unparseable window edge clips to
/// nothing rather than drawing an unbounded block (the band rule).
#[must_use]
pub fn strip_pieces(chart: &GrowHistory) -> Vec<StripPiece> {
    let Some((from, to)) = (window_ms(&chart.series.from)).zip(window_ms(&chart.series.to)) else {
        return Vec::new();
    };
    let mut pieces: Vec<StripPiece> = chart
        .light
        .iter()
        .filter_map(|interval| {
            let start = window_ms(&interval.start)?.clamp(from, to);
            let end = window_ms(&interval.end)?.clamp(from, to);
            (start < end).then_some(StripPiece {
                start,
                end,
                on: interval.on,
            })
        })
        .collect();
    pieces.sort_by_key(|piece| piece.start);
    let mut merged: Vec<StripPiece> = Vec::with_capacity(pieces.len());
    for piece in pieces {
        let same_level = merged.last().is_some_and(|last| last.on == piece.on);
        let touching = merged.last().is_some_and(|last| piece.start <= last.end);
        match merged.last_mut() {
            Some(last) if same_level && touching => {
                last.end = last.end.max(piece.end);
            }
            _ => merged.push(piece),
        }
    }
    merged
}

/// Whether the lights were on at an epoch-ms instant, per the strip's
/// blocks; `None` outside every block or without a light timeline.
#[must_use]
#[allow(clippy::cast_precision_loss)] // epoch ms always fit an f64; see docs/DECISIONS.md
pub fn lights_on_at(pieces: &[StripPiece], at_ms: f64) -> Option<bool> {
    if !at_ms.is_finite() {
        return None;
    }
    pieces
        .iter()
        .find(|piece| piece.start as f64 <= at_ms && at_ms < piece.end as f64)
        .map(|piece| piece.on)
}

/// The x-axis bounds: the Chart window in epoch ms, so the axis always
/// spans the full window. `null` bounds let `ECharts` auto-scale when
/// the backend contract breaks (unparseable window edges).
fn window_bounds(chart: &GrowHistory) -> (serde_json::Value, serde_json::Value) {
    let bound =
        |at: &str| window_ms(at).map_or(serde_json::Value::Null, |ms| serde_json::json!(ms));
    (bound(&chart.series.from), bound(&chart.series.to))
}

#[cfg(test)]
mod tests {
    use super::{
        CONNECT_LABEL_WIDTH, ChartStyle, GRID_BOTTOM_PX, MAIN_DOT_PX, RAW_DOT_PX, RAW_LINE_OPACITY,
        SPARKLINE_STRIP_HEIGHT_PX, STRIP_HEIGHT_PX, SeriesKind, SeriesName, StripPiece,
        history_option, light_preview_option, lights_on_at, role_style, series_is_empty,
        sparkline_is_empty, sparkline_option, strip_pieces, window_is_empty,
    };
    use crate::api::GrowHistory;
    use crate::api::ReferenceSeries;
    use crate::i18n::Locale;
    use crate::labels::action_label_for_kind;
    use crate::theme_look::ChartLook;
    use leaflog_core::Phase;
    use leaflog_core::chart::ChartWindow;
    use leaflog_core::chart::{BandSegment, ChartSeries, EventMarker, PointSource, SeriesPoint};
    use leaflog_core::light_timeline::LightInterval;
    use leaflog_core::role::Role;
    use leaflog_core::units::UnitSystem;

    /// A dark palette, distinct from the fallback in every slot so a
    /// test can tell which look the option threaded through.
    fn dark_look() -> ChartLook {
        ChartLook {
            primary: "#9ccc65".to_owned(),
            secondary: "#8a9a5b".to_owned(),
            ink: "#e1e1e1".to_owned(),
            muted: "#e1e1e180".to_owned(),
            strip: "#2c422a".to_owned(),
        }
    }

    /// The style one role renders with.
    fn style(role: Role) -> ChartStyle {
        role_style(role, UnitSystem::Metric)
    }

    /// A loaded chart with two points, one band, and a 24-hour window.
    fn sample_history() -> GrowHistory {
        sample_for_role(Role::Temperature)
    }

    /// An empty series over the sample window.
    fn no_points() -> ChartSeries {
        ChartSeries {
            from: "2026-11-16T00:00:00+00:00".to_owned(),
            to: "2026-11-16T01:00:00+00:00".to_owned(),
            points: Vec::new(),
        }
    }

    /// A smoothed main line over the sample window: the raw points,
    /// each averaged with a neighbour.
    fn smoothed_points() -> ChartSeries {
        ChartSeries {
            from: "2026-11-16T00:00:00+00:00".to_owned(),
            to: "2026-11-16T01:00:00+00:00".to_owned(),
            points: vec![
                SeriesPoint {
                    at: "2026-11-16T00:10:00+00:00".to_owned(),
                    value: 21.7,
                    source: PointSource::Derived,
                },
                SeriesPoint {
                    at: "2026-11-16T00:50:00+00:00".to_owned(),
                    value: 24.1,
                    source: PointSource::Derived,
                },
            ],
        }
    }

    /// The series with the main line's wire id: the smoothed line of a
    /// sensor chart, the staircase of the light chart.
    fn main_line(option: &serde_json::Value) -> &serde_json::Value {
        option["series"]
            .as_array()
            .expect("series array")
            .iter()
            .find(|series| series["id"] == SeriesName::Readings.wire())
            .or_else(|| {
                option["series"].as_array().and_then(|series| {
                    series
                        .iter()
                        .find(|series| series["id"] == SeriesName::ReadingsRaw.wire())
                })
            })
            .expect("the main line is in the option")
    }

    /// The same window with a different role echoed back.
    fn sample_for_role(role: Role) -> GrowHistory {
        GrowHistory {
            role,
            window: ChartWindow::Day,
            series: ChartSeries {
                from: "2026-11-16T00:00:00+00:00".to_owned(),
                to: "2026-11-16T01:00:00+00:00".to_owned(),
                points: vec![
                    SeriesPoint {
                        at: "2026-11-16T00:10:00+00:00".to_owned(),
                        value: 21.5,
                        source: PointSource::Ha,
                    },
                    SeriesPoint {
                        at: "2026-11-16T00:50:00+00:00".to_owned(),
                        value: 24.5,
                        source: PointSource::Ha,
                    },
                ],
            },
            mean: no_points(),
            compare: None,
            compare_mean: no_points(),
            reference: None,
            bands: Vec::new(),
            markers: Vec::new(),
            light: Vec::new(),
            degraded: false,
            bound: true,
        }
    }

    #[test]
    fn connected_charts_share_one_plot_geometry_and_a_line_crosshair() {
        // The section's charts join one `ECharts` connect group, and a
        // connected hover is broadcast in pixels. Every role's chart
        // must therefore draw the same plot rectangle: a fixed left
        // gutter for the value-axis labels pins the plot origin at
        // the same x on every card. `containLabel` would instead
        // measure each role's own label text and drift the origins
        // apart (measured: 61 px between the temperature and humidity
        // cards), so the same pixels would land on different
        // timestamps chart-to-chart. The axis pointer is pinned to
        // the line crosshair the group contract names.
        for role in [Role::Temperature, Role::Humidity, Role::Ph] {
            let option = history_option(
                &sample_for_role(role),
                &ChartLook::fallback(),
                &style(role),
                Locale::en,
                Some(600.0),
            );
            assert_eq!(
                option["grid"][0]["left"],
                serde_json::json!(CONNECT_LABEL_WIDTH + 14.0),
                "{}: the shared left gutter pins the plot origin",
                role.label()
            );
            assert_eq!(
                option["grid"][0]["containLabel"],
                serde_json::json!(null),
                "{}: containLabel would pad each plot origin by its own label width",
                role.label()
            );
            assert_eq!(
                option["yAxis"][0]["axisLabel"]["width"],
                serde_json::json!(CONNECT_LABEL_WIDTH),
                "{}: the shared y-label gutter",
                role.label()
            );
            assert_eq!(option["yAxis"][0]["axisLabel"]["overflow"], "truncate");
            assert_eq!(option["tooltip"]["axisPointer"]["type"], "line");
        }
    }

    #[test]
    fn the_option_labels_axes_and_gridlines_and_arms_the_tooltip() {
        let option = history_option(
            &sample_history(),
            &ChartLook::fallback(),
            &style(Role::Temperature),
            Locale::en,
            Some(600.0),
        );
        assert_eq!(option["xAxis"][0]["type"], "time");
        assert_eq!(option["xAxis"][0]["axisLabel"]["hideOverlap"], true);
        assert_eq!(option["yAxis"][0]["type"], "value");
        assert_eq!(option["yAxis"][0]["name"], "°C");
        assert_eq!(option["yAxis"][0]["splitLine"]["show"], true);
        assert_eq!(option["tooltip"]["trigger"], "axis");
        assert_eq!(option["series"][0]["type"], "line");
    }

    #[test]
    fn the_x_axis_spans_the_whole_chart_window() {
        let option = history_option(
            &sample_history(),
            &ChartLook::fallback(),
            &style(Role::Temperature),
            Locale::en,
            Some(600.0),
        );
        assert_eq!(
            option["xAxis"][0]["min"].as_i64(),
            Some(1_794_787_200_000),
            "window start anchors the time axis"
        );
        assert_eq!(
            option["xAxis"][0]["max"].as_i64(),
            Some(1_794_790_800_000),
            "window end anchors the time axis"
        );
    }

    #[test]
    fn an_unparseable_window_falls_back_to_auto_scaling() {
        let mut broken = sample_history();
        broken.series.from = "not-a-timestamp".to_owned();
        let option = history_option(
            &broken,
            &ChartLook::fallback(),
            &style(Role::Temperature),
            Locale::en,
            Some(600.0),
        );
        assert!(
            option["xAxis"][0]["min"].is_null(),
            "broken window start auto-scales"
        );
        assert!(
            option["xAxis"][0]["max"].as_i64().is_some(),
            "the intact window end still pins the axis"
        );
    }

    #[test]
    fn the_value_range_keeps_headroom_above_the_peak() {
        let option = history_option(
            &sample_history(),
            &ChartLook::fallback(),
            &style(Role::Temperature),
            Locale::en,
            Some(600.0),
        );
        let y_max = option["yAxis"][0]["max"].as_f64().expect("explicit max");
        assert!(y_max > 24.5, "axis must clear the peak reading: {y_max}");
        let y_min = option["yAxis"][0]["min"].as_f64().expect("explicit min");
        assert!(y_min < 21.5, "axis must sit under the low reading: {y_min}");
    }

    #[test]
    fn a_flat_series_still_gets_padded_bounds() {
        let mut flat = sample_history();
        for point in &mut flat.series.points {
            point.value = 21.0;
        }
        let option = history_option(
            &flat,
            &ChartLook::fallback(),
            &style(Role::Temperature),
            Locale::en,
            Some(600.0),
        );
        let y_max = option["yAxis"][0]["max"].as_f64().expect("explicit max");
        let y_min = option["yAxis"][0]["min"].as_f64().expect("explicit min");
        assert!(
            y_max > 21.0 && y_min < 21.0,
            "flat line needs room: {y_min}..{y_max}"
        );
    }

    #[test]
    fn an_empty_window_quiets_the_value_axis_until_something_is_drawable() {
        let mut empty = sample_history();
        empty.series.points = Vec::new();
        assert!(window_is_empty(&empty));
        let option = history_option(
            &empty,
            &ChartLook::fallback(),
            &style(Role::Ec),
            Locale::en,
            Some(600.0),
        );
        assert_eq!(
            option["yAxis"][0]["name"], "",
            "no unit label on an empty window"
        );
        assert_eq!(
            option["yAxis"][0]["axisLabel"]["show"], false,
            "the degenerate tick labels hide on an empty window"
        );
        // Any drawable content — even bands alone — restores the axis.
        empty.bands = vec![BandSegment {
            start: "2026-11-16T00:00:00+00:00".to_owned(),
            end: "2026-11-16T01:00:00+00:00".to_owned(),
            min: 20.0,
            max: 26.0,
            phase: Phase::Vegetative,
            light_on: None,
        }];
        assert!(!window_is_empty(&empty));
        let option = history_option(
            &empty,
            &ChartLook::fallback(),
            &style(Role::Ec),
            Locale::en,
            Some(600.0),
        );
        assert_eq!(option["yAxis"][0]["name"], "µS/cm");
        assert_eq!(option["yAxis"][0]["axisLabel"]["show"], true);
    }

    #[test]
    fn bands_alone_do_not_make_a_window_with_readings() {
        // Target Bands ride every temperature, humidity, VPD and
        // soil window, so "nothing drawable" and "no readings yet"
        // are different questions (ticket 07): the quiet axis keys
        // on the drawable, the card's hint on the readings.
        let mut banded = sample_history();
        banded.series.points = Vec::new();
        banded.bands = vec![BandSegment {
            start: "2026-11-16T00:00:00+00:00".to_owned(),
            end: "2026-11-16T01:00:00+00:00".to_owned(),
            min: 20.0,
            max: 26.0,
            phase: Phase::Vegetative,
            light_on: None,
        }];
        assert!(!window_is_empty(&banded), "the band is drawable");
        assert!(series_is_empty(&banded), "yet no reading exists");
    }

    #[test]
    fn readings_on_either_series_answer_the_hint() {
        // A pair chart (input beside runoff) is only empty when both
        // sides are quiet; one point on either side is a reading.
        let mut paired = sample_for_role(Role::Ph);
        paired.series.points = Vec::new();
        assert!(series_is_empty(&paired), "both sides quiet");
        paired.compare = Some(ChartSeries {
            from: paired.series.from.clone(),
            to: paired.series.to.clone(),
            points: vec![SeriesPoint {
                at: "2026-11-16T00:30:00+00:00".to_owned(),
                value: 6.8,
                source: PointSource::Snapshot,
            }],
        });
        assert!(!series_is_empty(&paired), "a runoff point is a reading");
    }

    #[test]
    fn band_segments_render_as_mark_area_regions() {
        let mut banded = sample_history();
        banded.bands = vec![BandSegment {
            start: "2026-11-16T00:00:00+00:00".to_owned(),
            end: "2026-11-16T01:00:00+00:00".to_owned(),
            min: 20.0,
            max: 26.0,
            phase: Phase::Vegetative,
            light_on: None,
        }];
        let option = history_option(
            &banded,
            &ChartLook::fallback(),
            &style(Role::Temperature),
            Locale::en,
            Some(600.0),
        );
        let area = &main_line(&option)["markArea"];
        let region = &area["data"][0];
        assert_eq!(
            region[0]["xAxis"].as_i64(),
            Some(1_794_787_200_000),
            "band start, epoch ms"
        );
        assert_eq!(region[0]["yAxis"].as_f64(), Some(26.0), "band top");
        assert_eq!(
            region[1]["xAxis"].as_i64(),
            Some(1_794_790_800_000),
            "band end, epoch ms"
        );
        assert_eq!(region[1]["yAxis"].as_f64(), Some(20.0), "band bottom");
        assert_eq!(
            area["itemStyle"]["opacity"].as_f64(),
            Some(0.15),
            "band tint"
        );
    }

    #[test]
    fn band_segments_outside_the_window_drop_out() {
        let mut banded = sample_history();
        banded.bands = vec![
            // Fully before the window start.
            BandSegment {
                start: "2026-11-15T00:00:00+00:00".to_owned(),
                end: "2026-11-15T12:00:00+00:00".to_owned(),
                min: 20.0,
                max: 26.0,
                phase: Phase::Vegetative,
                light_on: None,
            },
            // Half in: must clip to the window edge.
            BandSegment {
                start: "2026-11-15T12:30:00+00:00".to_owned(),
                end: "2026-11-16T00:20:00+00:00".to_owned(),
                min: 20.0,
                max: 26.0,
                phase: Phase::Vegetative,
                light_on: None,
            },
        ];
        let option = history_option(
            &banded,
            &ChartLook::fallback(),
            &style(Role::Temperature),
            Locale::en,
            Some(600.0),
        );
        let regions = main_line(&option)["markArea"]["data"]
            .as_array()
            .expect("mark area data");
        assert_eq!(regions.len(), 1, "out-of-window segment dropped");
        assert_eq!(
            regions[0][0]["xAxis"].as_i64(),
            Some(1_794_787_200_000),
            "clipped to the window start"
        );
    }

    #[test]
    fn an_empty_series_still_frames_the_bands() {
        let mut banded = sample_history();
        banded.series.points = Vec::new();
        banded.bands = vec![BandSegment {
            start: "2026-11-16T00:00:00+00:00".to_owned(),
            end: "2026-11-16T01:00:00+00:00".to_owned(),
            min: 20.0,
            max: 26.0,
            phase: Phase::Vegetative,
            light_on: None,
        }];
        let option = history_option(
            &banded,
            &ChartLook::fallback(),
            &style(Role::Temperature),
            Locale::en,
            Some(600.0),
        );
        let y_max = option["yAxis"][0]["max"].as_f64().expect("explicit max");
        let y_min = option["yAxis"][0]["min"].as_f64().expect("explicit min");
        assert!(
            y_min < 20.0 && y_max > 26.0,
            "band frames the axis: {y_min}..{y_max}"
        );
        assert_eq!(
            option["series"][0]["data"].as_array().map(Vec::len),
            Some(0),
            "no phantom points"
        );
    }

    #[test]
    fn a_window_without_data_or_bands_still_gets_a_sane_axis() {
        let mut empty = sample_history();
        empty.series.points = Vec::new();
        let option = history_option(
            &empty,
            &ChartLook::fallback(),
            &style(Role::Temperature),
            Locale::en,
            Some(600.0),
        );
        let y_max = option["yAxis"][0]["max"].as_f64().expect("explicit max");
        let y_min = option["yAxis"][0]["min"].as_f64().expect("explicit min");
        assert!(y_min < y_max, "axis stays sane: {y_min}..{y_max}");
        let regions = main_line(&option)["markArea"]["data"]
            .as_array()
            .expect("mark area data");
        assert!(regions.is_empty(), "no bands, no regions");
    }

    #[test]
    fn the_theme_look_colours_line_band_and_axis_chrome() {
        let mut banded = sample_history();
        banded.bands = vec![BandSegment {
            start: "2026-11-16T00:00:00+00:00".to_owned(),
            end: "2026-11-16T01:00:00+00:00".to_owned(),
            min: 20.0,
            max: 26.0,
            phase: Phase::Vegetative,
            light_on: None,
        }];
        let option = history_option(
            &banded,
            &ChartLook::fallback(),
            &style(Role::Temperature),
            Locale::en,
            Some(600.0),
        );
        assert_eq!(option["series"][0]["lineStyle"]["color"], "#2e7d4f");
        assert_eq!(
            main_line(&option)["markArea"]["itemStyle"]["color"],
            "#2e7d4f"
        );
        assert_eq!(option["yAxis"][0]["axisLabel"]["color"], "#1d2b1f");
        assert_eq!(
            option["yAxis"][0]["splitLine"]["lineStyle"]["color"],
            "#1d2b1f80"
        );
        assert_eq!(option["xAxis"][0]["axisLabel"]["color"], "#1d2b1f");
    }

    /// A light-history sample: one off→on→off staircase across the
    /// window (binary role, values 0/1).
    fn light_history() -> GrowHistory {
        let mut chart = sample_for_role(Role::Light);
        chart.series.points = vec![
            SeriesPoint {
                at: "2026-11-16T00:10:00+00:00".to_owned(),
                value: 0.0,
                source: PointSource::Ha,
            },
            SeriesPoint {
                at: "2026-11-16T00:30:00+00:00".to_owned(),
                value: 1.0,
                source: PointSource::Ha,
            },
            SeriesPoint {
                at: "2026-11-16T00:50:00+00:00".to_owned(),
                value: 0.0,
                source: PointSource::Ha,
            },
        ];
        chart
    }

    #[test]
    fn each_role_labels_its_value_axis_with_its_unit() {
        assert_eq!(style(Role::Temperature).axis_name, "°C");
        assert_eq!(style(Role::Humidity).axis_name, "%");
        assert_eq!(style(Role::Vpd).axis_name, "kPa");
        assert_eq!(style(Role::Co2).axis_name, "ppm");
        assert_eq!(style(Role::SoilMoisture).axis_name, "%");
        assert_eq!(style(Role::Light).axis_name, "on / off");
        assert_eq!(
            role_style(Role::Temperature, UnitSystem::Imperial).axis_name,
            "°F"
        );
    }

    #[test]
    fn the_axis_name_reaches_the_option() {
        let option = history_option(
            &sample_for_role(Role::Vpd),
            &ChartLook::fallback(),
            &style(Role::Vpd),
            Locale::en,
            Some(600.0),
        );
        assert_eq!(option["yAxis"][0]["name"], "kPa");
    }

    #[test]
    fn each_role_maps_to_its_drawing_kind() {
        assert_eq!(style(Role::Temperature).kind, SeriesKind::Line);
        assert_eq!(style(Role::Humidity).kind, SeriesKind::Line);
        assert_eq!(style(Role::Vpd).kind, SeriesKind::Line);
        assert_eq!(style(Role::Co2).kind, SeriesKind::Line);
        assert_eq!(style(Role::SoilMoisture).kind, SeriesKind::Line);
        assert_eq!(style(Role::Light).kind, SeriesKind::StepLine);
        assert_eq!(style(Role::Ph).kind, SeriesKind::Scatter);
        assert_eq!(style(Role::Ec).kind, SeriesKind::Scatter);
    }

    /// A pH pair sample: one input reading and one runoff reading in
    /// the same window (the feed-entry detail fields).
    fn pair_history() -> GrowHistory {
        let mut chart = sample_for_role(Role::Ph);
        chart.series.points = vec![SeriesPoint {
            at: "2026-11-16T00:10:00+00:00".to_owned(),
            value: 6.2,
            source: PointSource::Ha,
        }];
        chart.compare = Some(ChartSeries {
            from: "2026-11-16T00:00:00+00:00".to_owned(),
            to: "2026-11-16T01:00:00+00:00".to_owned(),
            points: vec![SeriesPoint {
                at: "2026-11-16T00:10:00+00:00".to_owned(),
                value: 6.8,
                source: PointSource::Ha,
            }],
        });
        chart.mean = chart.series.clone();
        chart.compare_mean = chart.compare.clone().unwrap_or_default();
        chart
    }

    #[test]
    fn the_pair_roles_draw_mean_dots_over_faint_raw_dots_in_two_colours() {
        for role in [Role::Ph, Role::Ec] {
            let option = history_option(
                &pair_history(),
                &ChartLook::fallback(),
                &style(role),
                Locale::en,
                Some(600.0),
            );
            let series = option["series"].as_array().expect("series");
            assert_eq!(
                series.len(),
                4,
                "{}: mean and raw dots per side",
                role.label()
            );
            let [input, input_raw, runoff, runoff_raw] =
                [&series[0], &series[1], &series[2], &series[3]];
            assert_eq!(input["id"], "Readings", "{} input mean dots", role.label());
            assert_eq!(input["name"], "Input");
            assert_eq!(input["type"], "scatter");
            assert_eq!(input["symbolSize"], MAIN_DOT_PX);
            assert_eq!(
                input["itemStyle"]["color"],
                "#2e7d4f",
                "{} input dots carry the accent",
                role.label()
            );
            assert!(
                input["markArea"].is_object(),
                "the main dots carry the bands"
            );
            assert_eq!(input_raw["id"], "Readings raw");
            assert_eq!(input_raw["name"], "Input");
            assert_eq!(input_raw["symbolSize"], RAW_DOT_PX);
            assert_eq!(input_raw["itemStyle"]["opacity"], RAW_LINE_OPACITY);
            assert_eq!(runoff["id"], "Compare", "{} runoff mean dots", role.label());
            assert_eq!(runoff["name"], "Runoff");
            assert_eq!(runoff["symbolSize"], MAIN_DOT_PX);
            assert_eq!(
                runoff["itemStyle"]["color"],
                "#4c5f4e",
                "{} runoff dots carry the distinct compare colour",
                role.label()
            );
            assert_eq!(runoff_raw["id"], "Compare raw");
            assert_eq!(runoff_raw["symbolSize"], RAW_DOT_PX);
            assert_eq!(runoff_raw["itemStyle"]["opacity"], RAW_LINE_OPACITY);
        }
    }

    #[test]
    fn a_pair_response_without_means_keeps_its_raw_dots_and_the_band_wash() {
        let mut chart = pair_history();
        chart.mean = no_points();
        chart.compare_mean = no_points();
        let option = history_option(
            &chart,
            &ChartLook::fallback(),
            &style(Role::Ph),
            Locale::en,
            Some(600.0),
        );
        let series = option["series"].as_array().expect("series");
        assert!(
            series[1]["markArea"].is_object(),
            "the raw dots carry the wash"
        );
        assert_eq!(
            series[0]["data"].as_array().map(Vec::len),
            Some(0),
            "no mean dots without a mean"
        );
    }

    #[test]
    fn the_pair_scatter_data_are_epoch_ms_value_pairs() {
        let option = history_option(
            &pair_history(),
            &ChartLook::fallback(),
            &style(Role::Ph),
            Locale::en,
            Some(600.0),
        );
        let input = &option["series"][1]["data"][0];
        assert_eq!(
            input[0].as_f64(),
            Some(1_794_787_800_000.0),
            "input reading, epoch ms"
        );
        assert_eq!(input[1].as_f64(), Some(6.2), "the input pH");
        let runoff = &option["series"][3]["data"][0];
        assert_eq!(runoff[0].as_f64(), Some(1_794_787_800_000.0));
        assert_eq!(runoff[1].as_f64(), Some(6.8), "the runoff pH");
    }

    #[test]
    fn runoff_values_join_the_value_axis_range() {
        let option = history_option(
            &pair_history(),
            &ChartLook::fallback(),
            &style(Role::Ph),
            Locale::en,
            Some(600.0),
        );
        let y_max = option["yAxis"][0]["max"].as_f64().expect("explicit max");
        let y_min = option["yAxis"][0]["min"].as_f64().expect("explicit min");
        assert!(
            y_max > 6.8,
            "the axis must clear the runoff peak, not just the input: {y_max}"
        );
        assert!(
            y_min < 6.2,
            "the axis sits under the input reading: {y_min}"
        );
    }

    #[test]
    fn a_pair_without_runoff_still_draws_the_input_series() {
        let mut alone = pair_history();
        alone.compare = None;
        alone.compare_mean = no_points();
        let option = history_option(
            &alone,
            &ChartLook::fallback(),
            &style(Role::Ph),
            Locale::en,
            Some(600.0),
        );
        let runoff = option["series"][2]["data"].as_array().expect("runoff data");
        let runoff_raw = option["series"][3]["data"]
            .as_array()
            .expect("runoff raw data");
        assert!(
            runoff.is_empty() && runoff_raw.is_empty(),
            "no runoff, no runoff dots"
        );
        let input = option["series"][0]["data"].as_array().expect("input data");
        let input_raw = option["series"][1]["data"]
            .as_array()
            .expect("input raw data");
        assert_eq!(input.len(), 1, "the input dots survive alone");
        assert_eq!(input_raw.len(), 1);
    }

    #[test]
    fn each_pair_role_labels_its_axis_with_its_unit() {
        assert_eq!(style(Role::Ph).axis_name, "pH", "pH is dimensionless");
        assert_eq!(style(Role::Ec).axis_name, "µS/cm", "EC is canonical µS/cm");
        let option = history_option(
            &pair_history(),
            &ChartLook::fallback(),
            &style(Role::Ec),
            Locale::en,
            Some(600.0),
        );
        assert_eq!(option["yAxis"][0]["name"], "µS/cm");
    }

    #[test]
    fn the_staircase_holds_each_value_until_the_next_reading() {
        let option = history_option(
            &light_history(),
            &ChartLook::fallback(),
            &style(Role::Light),
            Locale::en,
            Some(600.0),
        );
        // `step: "end"`: from each reading the line runs horizontally
        // at its value until the next reading's x, then jumps — the
        // old `step_points` semantics, so an off at 00:10 draws on/1.0
        // only from 00:30.
        assert_eq!(option["series"][0]["step"], "end");
    }

    #[test]
    fn a_continuous_role_draws_a_plain_line_without_a_step_marker() {
        let option = history_option(
            &sample_history(),
            &ChartLook::fallback(),
            &style(Role::Humidity),
            Locale::en,
            Some(600.0),
        );
        assert!(
            option["series"][0]["step"].is_null(),
            "no step key on plain lines"
        );
        assert_eq!(option["series"][0]["showSymbol"], false);
        assert_eq!(option["series"][0]["type"], "line");
    }

    #[test]
    fn the_series_data_are_epoch_ms_value_pairs() {
        let option = history_option(
            &light_history(),
            &ChartLook::fallback(),
            &style(Role::Light),
            Locale::en,
            Some(600.0),
        );
        let data = option["series"][0]["data"].as_array().expect("series data");
        assert_eq!(data.len(), 3);
        let first = &data[0];
        assert_eq!(
            first[0].as_f64(),
            Some(1_794_787_800_000.0),
            "window epoch seconds to ms"
        );
        assert_eq!(first[1].as_f64(), Some(0.0), "the off reading");
    }

    #[test]
    fn a_co2_style_chart_without_bands_renders_a_clean_frame() {
        // CO₂ stays bare (env-section ticket 06): the backend emits no
        // Target Band, so empty bands must leave no markArea regions
        // and still yield a sane axis.
        let mut co2 = sample_for_role(Role::Co2);
        co2.bands = Vec::new();
        let option = history_option(
            &co2,
            &ChartLook::fallback(),
            &style(Role::Co2),
            Locale::en,
            Some(600.0),
        );
        assert_eq!(option["yAxis"][0]["name"], "ppm");
        let regions = main_line(&option)["markArea"]["data"]
            .as_array()
            .expect("mark area data");
        assert!(regions.is_empty(), "no bands, no regions");
        let y_max = option["yAxis"][0]["max"].as_f64().expect("explicit max");
        let y_min = option["yAxis"][0]["min"].as_f64().expect("explicit min");
        assert!(y_min < y_max, "axis stays sane: {y_min}..{y_max}");
    }

    #[test]
    fn the_soil_band_frames_its_corridor_on_a_percent_axis() {
        let mut soil = sample_for_role(Role::SoilMoisture);
        soil.bands = vec![BandSegment {
            start: "2026-11-16T00:00:00+00:00".to_owned(),
            end: "2026-11-16T01:00:00+00:00".to_owned(),
            min: 25.0,
            max: 45.0,
            phase: Phase::Vegetative,
            light_on: None,
        }];
        let option = history_option(
            &soil,
            &ChartLook::fallback(),
            &style(Role::SoilMoisture),
            Locale::en,
            Some(600.0),
        );
        assert_eq!(option["yAxis"][0]["name"], "%");
        let region = &main_line(&option)["markArea"]["data"][0];
        assert_eq!(region[0]["yAxis"].as_f64(), Some(45.0), "band top");
        assert_eq!(region[1]["yAxis"].as_f64(), Some(25.0), "band bottom");
    }

    // --- Stepped day/night bands (Light Cycle spec, ticket 07) ---

    /// A night segment and a day segment with the germ-phase VPD
    /// ranges the backend emits (env-section ticket 06): different
    /// ranges, stepping at the boundary.
    fn stepped_bands() -> Vec<BandSegment> {
        vec![
            BandSegment {
                start: "2026-11-16T00:00:00+00:00".to_owned(),
                end: "2026-11-16T00:30:00+00:00".to_owned(),
                min: 0.5,
                max: 0.9,
                phase: Phase::Germination,
                light_on: Some(false),
            },
            BandSegment {
                start: "2026-11-16T00:30:00+00:00".to_owned(),
                end: "2026-11-16T01:00:00+00:00".to_owned(),
                min: 0.4,
                max: 0.8,
                phase: Phase::Germination,
                light_on: Some(true),
            },
        ]
    }

    #[test]
    fn stepped_bands_render_one_region_per_segment_with_its_own_range() {
        let mut stepped = sample_for_role(Role::Vpd);
        stepped.bands = stepped_bands();
        let option = history_option(
            &stepped,
            &ChartLook::fallback(),
            &style(Role::Vpd),
            Locale::en,
            Some(600.0),
        );
        let regions = main_line(&option)["markArea"]["data"]
            .as_array()
            .expect("mark area data");
        assert_eq!(regions.len(), 2, "one region per stepped segment");
        // Night first: its ceiling (0.9) sits above the day's (0.8).
        assert_eq!(regions[0][0]["yAxis"].as_f64(), Some(0.9));
        assert_eq!(regions[0][1]["yAxis"].as_f64(), Some(0.5));
        assert_eq!(
            regions[0][0]["xAxis"].as_i64(),
            Some(1_794_787_200_000),
            "night region starts at the window"
        );
        assert_eq!(regions[1][0]["yAxis"].as_f64(), Some(0.8));
        assert_eq!(regions[1][1]["yAxis"].as_f64(), Some(0.4));
        assert_eq!(
            regions[1][0]["xAxis"].as_i64(),
            Some(1_794_789_000_000),
            "day region starts at the step"
        );
        assert_eq!(
            regions[1][1]["xAxis"].as_i64(),
            Some(1_794_790_800_000),
            "day region ends at the window end"
        );
    }

    #[test]
    #[allow(clippy::float_cmp)] // literal band edges compared for inequality, on purpose
    fn many_varying_segments_all_reach_the_renderer() {
        // A month window makes the backend emit dozens of alternating
        // segments; none may collapse into another or drop out.
        let mut stepped = sample_for_role(Role::Vpd);
        stepped.series.from = "2026-11-16T00:00:00+00:00".to_owned();
        stepped.series.to = "2026-11-20T00:00:00+00:00".to_owned();
        // Four days of 12 h day/night alternation: 8 contiguous
        // segments of varying heights.
        stepped.bands = (0..8)
            .map(|step| BandSegment {
                start: format!(
                    "2026-11-{}T{:02}:00:00+00:00",
                    16 + step / 2,
                    (step % 2) * 12
                ),
                end: format!(
                    "2026-11-{}T{:02}:00:00+00:00",
                    16 + (step + 1) / 2,
                    ((step + 1) % 2) * 12
                ),
                min: if step % 2 == 0 { 0.5 } else { 0.4 },
                max: if step % 2 == 0 { 0.9 } else { 0.8 },
                phase: Phase::Germination,
                light_on: Some(step % 2 == 1),
            })
            .collect();
        let option = history_option(
            &stepped,
            &ChartLook::fallback(),
            &style(Role::Vpd),
            Locale::en,
            Some(600.0),
        );
        let regions = main_line(&option)["markArea"]["data"]
            .as_array()
            .expect("mark area data");
        assert_eq!(regions.len(), 8, "every segment draws as its own region");
        let ceilings: Vec<_> = regions
            .iter()
            .map(|region| region[0]["yAxis"].as_f64().unwrap())
            .collect();
        assert!(
            ceilings.windows(2).any(|pair| pair[0] != pair[1]),
            "the region heights vary between day and night"
        );
    }

    // --- Temperature Target Band (env-section ticket 06) ---

    #[test]
    fn the_flat_temperature_band_tints_with_the_look_in_both_themes() {
        // The tolerance band is flat (no light state) and carries the
        // resolved accent at the fixed band opacity in either theme:
        // a light look and a dark look both tint the region with
        // their own accent.
        let mut banded = sample_history();
        banded.bands = vec![BandSegment {
            start: "2026-11-16T00:00:00+00:00".to_owned(),
            end: "2026-11-16T01:00:00+00:00".to_owned(),
            min: 15.6,
            max: 26.7,
            phase: Phase::Germination,
            light_on: None,
        }];
        for theme_look in [ChartLook::fallback(), dark_look()] {
            let option = history_option(
                &banded,
                &theme_look,
                &style(Role::Temperature),
                Locale::en,
                Some(600.0),
            );
            let area = &main_line(&option)["markArea"];
            assert_eq!(
                area["itemStyle"]["color"].as_str(),
                Some(theme_look.primary.as_str()),
                "the band tint follows the resolved accent"
            );
            assert_eq!(
                area["itemStyle"]["opacity"].as_f64(),
                Some(0.15),
                "the tint opacity is theme-independent"
            );
            let regions = area["data"].as_array().expect("mark area data");
            assert_eq!(regions.len(), 1, "one region for the flat band");
        }
    }

    // ── Log-event markers (ticket 04) ───────────────────────────

    /// A chart carrying two log-event markers inside its window.
    fn history_with_markers(role: Role) -> GrowHistory {
        let mut chart = sample_for_role(role);
        chart.markers = vec![
            EventMarker {
                at: "2026-11-16T00:20:00+00:00".to_owned(),
                kind: "lights".to_owned(),
            },
            EventMarker {
                at: "2026-11-16T00:40:00+00:00".to_owned(),
                kind: "phase_change".to_owned(),
            },
        ];
        chart
    }

    #[test]
    fn markers_render_as_one_muted_tick_series_at_the_axis_floor() {
        let option = history_option(
            &history_with_markers(Role::Temperature),
            &ChartLook::fallback(),
            &style(Role::Temperature),
            Locale::en,
            Some(600.0),
        );
        let series = option["series"].as_array().expect("series array");
        assert_eq!(series.len(), 2, "the tick series appends after the line");
        let ticks = &series[1];
        assert_eq!(ticks["name"], "Events");
        assert_eq!(ticks["type"], "scatter");
        assert_eq!(ticks["symbol"], "rect");
        assert_eq!(ticks["symbolSize"], serde_json::json!([2, 12]));
        assert_eq!(
            ticks["itemStyle"]["color"], "#1d2b1f80",
            "ticks wear the muted gridline colour, not a new hue"
        );
        let data = ticks["data"].as_array().expect("tick data");
        assert_eq!(data.len(), 2, "both in-window markers draw");
        let y_min = option["yAxis"][0]["min"].as_f64().expect("axis min");
        let y_max = option["yAxis"][0]["max"].as_f64().expect("axis max");
        let floor = 0.05_f64.mul_add(y_max - y_min, y_min);
        assert_eq!(
            data[0]["value"][0],
            serde_json::json!(1_794_788_400_000_i64)
        );
        assert_eq!(data[0]["value"][1].as_f64(), Some(floor));
        assert_eq!(data[0]["name"], "Lights");
        assert_eq!(data[1]["name"], "Phase change");
    }

    #[test]
    fn charts_without_markers_stay_marker_free() {
        let plain = history_option(
            &sample_history(),
            &ChartLook::fallback(),
            &style(Role::Temperature),
            Locale::en,
            Some(600.0),
        );
        assert_eq!(plain["series"].as_array().expect("series").len(), 1);
        // A hidden marker set is stripped before the builder sees it.
        let mut hidden = history_with_markers(Role::Temperature);
        hidden.markers.clear();
        let stripped = history_option(
            &hidden,
            &ChartLook::fallback(),
            &style(Role::Temperature),
            Locale::en,
            Some(600.0),
        );
        assert_eq!(stripped["series"].as_array().expect("series").len(), 1);
    }

    #[test]
    fn marker_ticks_follow_the_theme_muted_colour_in_both_themes() {
        for theme_look in [ChartLook::fallback(), dark_look()] {
            let option = history_option(
                &history_with_markers(Role::Temperature),
                &theme_look,
                &style(Role::Temperature),
                Locale::en,
                Some(600.0),
            );
            assert_eq!(
                option["series"][1]["itemStyle"]["color"].as_str(),
                Some(theme_look.muted.as_str()),
                "the tick colour follows the resolved muted tone"
            );
        }
    }

    #[test]
    fn pair_charts_append_the_ticks_after_their_two_series() {
        let option = history_option(
            &history_with_markers(Role::Ph),
            &ChartLook::fallback(),
            &style(Role::Ph),
            Locale::en,
            Some(600.0),
        );
        let series = option["series"].as_array().expect("series array");
        assert_eq!(
            series.len(),
            5,
            "input mean and raw, runoff mean and raw, ticks"
        );
        assert_eq!(series[0]["name"], "Input");
        assert_eq!(series[2]["name"], "Runoff");
        assert_eq!(series[4]["name"], "Events");
    }

    #[test]
    fn marker_ticks_drop_unparseable_timestamps() {
        let mut broken = history_with_markers(Role::SoilMoisture);
        broken.markers[0].at = "not-a-timestamp".to_owned();
        let option = history_option(
            &broken,
            &ChartLook::fallback(),
            &style(Role::SoilMoisture),
            Locale::en,
            Some(600.0),
        );
        let data = option["series"][1]["data"].as_array().expect("tick data");
        assert_eq!(data.len(), 1, "only the parseable marker draws");
    }

    #[test]
    fn marker_labels_name_events_and_echo_unknown_kinds() {
        assert_eq!(action_label_for_kind(Locale::en, "water"), "Water");
        assert_eq!(action_label_for_kind(Locale::en, "feed"), "Feed");
        assert_eq!(
            action_label_for_kind(Locale::en, "transplant"),
            "Transplant"
        );
        assert_eq!(action_label_for_kind(Locale::en, "lights"), "Lights");
        assert_eq!(
            action_label_for_kind(Locale::en, "light_change"),
            "Light change"
        );
        assert_eq!(action_label_for_kind(Locale::en, "flip"), "Flip 12/12");
        assert_eq!(
            action_label_for_kind(Locale::en, "phase_change"),
            "Phase change"
        );
        assert_eq!(
            action_label_for_kind(Locale::en, "seeds popped"),
            "seeds popped"
        );
        assert_eq!(action_label_for_kind(Locale::de, "water"), "Gießen");
        assert_eq!(action_label_for_kind(Locale::en, "mystery"), "mystery");
    }

    // ── Smoothed main line (D197) ─────────────────────────────

    fn sensor_history(role: Role) -> GrowHistory {
        let mut chart = sample_for_role(role);
        chart.mean = smoothed_points();
        chart
    }

    #[test]
    fn a_sensor_chart_draws_the_raw_line_under_the_smoothed_main_line() {
        let option = history_option(
            &sensor_history(Role::Temperature),
            &ChartLook::fallback(),
            &style(Role::Temperature),
            Locale::en,
            Some(600.0),
        );
        let series = option["series"].as_array().expect("series array");
        assert_eq!(
            series.len(),
            2,
            "raw, main — nothing else without markers or strip"
        );
        let raw = &series[0];
        assert_eq!(raw["id"], SeriesName::ReadingsRaw.wire());
        assert_eq!(raw["type"], "line");
        assert_eq!(raw["showSymbol"], false);
        assert_eq!(raw["lineStyle"]["width"], 1);
        assert_eq!(
            raw["lineStyle"]["color"], "#2e7d4f",
            "the raw line shares the accent"
        );
        assert_eq!(raw["lineStyle"]["opacity"], RAW_LINE_OPACITY);
        assert_eq!(
            raw["data"][0],
            serde_json::json!([1_794_787_800_000_i64, 21.5])
        );
        let main = main_line(&option);
        assert_eq!(main["lineStyle"]["width"], 2);
        assert_eq!(main["lineStyle"]["color"], "#2e7d4f");
        assert!(
            main["lineStyle"].get("opacity").is_none(),
            "the main line is full ink"
        );
        assert_eq!(
            main["data"][0],
            serde_json::json!([1_794_787_800_000_i64, 21.7])
        );
        // The band wash rides the main line, as it rode the one line before.
        assert_eq!(main["markArea"]["silent"], true);
    }

    #[test]
    fn a_main_line_without_points_leaves_the_raw_line_and_the_bands() {
        let option = history_option(
            &sample_for_role(Role::Temperature),
            &ChartLook::fallback(),
            &style(Role::Temperature),
            Locale::en,
            Some(600.0),
        );
        let series = option["series"].as_array().expect("series array");
        assert_eq!(series.len(), 1, "no mean, no second line");
        assert_eq!(series[0]["id"], SeriesName::ReadingsRaw.wire());
        assert_eq!(
            series[0]["markArea"]["silent"], true,
            "the raw line carries the bands alone"
        );
    }

    #[test]
    fn the_light_staircase_stays_one_unsmoothed_line() {
        let option = history_option(
            &sensor_history(Role::Light),
            &ChartLook::fallback(),
            &style(Role::Light),
            Locale::en,
            Some(600.0),
        );
        let series = option["series"].as_array().expect("series array");
        assert_eq!(series.len(), 1, "the schedule draws as it is");
        assert_eq!(series[0]["id"], SeriesName::Readings.wire());
        assert_eq!(series[0]["step"], "end");
        assert_eq!(
            series[0]["data"][0][1], 21.5,
            "the raw reading, not the mean"
        );
    }

    #[test]
    fn the_reference_reading_draws_two_secondary_lines_only_when_bound_with_points() {
        let mut chart = sensor_history(Role::Temperature);
        chart.reference = Some(ReferenceSeries {
            series: ChartSeries {
                from: chart.series.from.clone(),
                to: chart.series.to.clone(),
                points: vec![SeriesPoint {
                    at: "2026-11-16T00:30:00+00:00".to_owned(),
                    value: 17.9,
                    source: PointSource::Ha,
                }],
            },
            mean: no_points(),
        });
        let option = history_option(
            &chart,
            &dark_look(),
            &style(Role::Temperature),
            Locale::en,
            Some(600.0),
        );
        let series = option["series"].as_array().expect("series array");
        assert_eq!(series.len(), 3, "tent raw, tent mean, reference raw");
        let reference = &series[2];
        assert_eq!(reference["id"], SeriesName::ReferenceRaw.wire());
        assert_eq!(reference["name"], "Temperature · reference");
        assert_eq!(
            reference["lineStyle"]["color"], "#8a9a5b",
            "the secondary colour"
        );
        assert_eq!(reference["lineStyle"]["opacity"], RAW_LINE_OPACITY);
        // The reference reading sits on the tent axis: the range takes it in.
        assert!(option["yAxis"][0]["min"].as_f64().expect("min") < 17.9);

        chart.reference.as_mut().expect("reference").mean = ChartSeries {
            from: chart.series.from.clone(),
            to: chart.series.to.clone(),
            points: vec![SeriesPoint {
                at: "2026-11-16T00:30:00+00:00".to_owned(),
                value: 17.9,
                source: PointSource::Derived,
            }],
        };
        let option = history_option(
            &chart,
            &dark_look(),
            &style(Role::Temperature),
            Locale::en,
            Some(600.0),
        );
        let series = option["series"].as_array().expect("series array");
        assert_eq!(
            series.len(),
            4,
            "tent raw, tent mean, reference raw, reference mean"
        );
        assert_eq!(series[3]["id"], SeriesName::Reference.wire());
        assert_eq!(series[3]["name"], "Temperature · reference");
        assert_eq!(series[3]["lineStyle"]["color"], "#8a9a5b");
        assert_eq!(series[3]["lineStyle"]["width"], 2);
        assert!(series[3]["lineStyle"].get("opacity").is_none());

        // Empty reference points: nothing, no empty slot.
        chart
            .reference
            .as_mut()
            .expect("reference")
            .series
            .points
            .clear();
        chart
            .reference
            .as_mut()
            .expect("reference")
            .mean
            .points
            .clear();
        let option = history_option(
            &chart,
            &dark_look(),
            &style(Role::Temperature),
            Locale::en,
            Some(600.0),
        );
        assert_eq!(option["series"].as_array().expect("series array").len(), 2);
        assert_eq!(
            history_option(
                &sensor_history(Role::Temperature),
                &dark_look(),
                &style(Role::Temperature),
                Locale::en,
                Some(600.0),
            )["series"]
                .as_array()
                .expect("series array")
                .len(),
            2,
            "unbound: no reference series"
        );
    }

    #[test]
    fn a_reference_reading_alone_keeps_the_value_axis_labelled() {
        let mut chart = sample_for_role(Role::Temperature);
        chart.series.points.clear();
        chart.reference = Some(ReferenceSeries {
            series: smoothed_points(),
            mean: no_points(),
        });
        assert!(
            !window_is_empty(&chart),
            "the reference line is drawable data"
        );
        assert!(
            series_is_empty(&chart),
            "the hint still speaks of the tent readings"
        );
    }

    // ── Day/Night strip (D198) ─────────────────────────────────

    fn light(start: &str, end: &str, on: bool) -> LightInterval {
        LightInterval {
            start: start.to_owned(),
            end: end.to_owned(),
            on,
        }
    }

    /// A dark interval across `[start, end)`.
    fn dark(start: &str, end: &str) -> LightInterval {
        light(start, end, false)
    }

    /// The sample window's Light Cycle: night over the first 20
    /// minutes, day over the next 20, night over the last 20.
    fn history_with_light() -> GrowHistory {
        let mut chart = sensor_history(Role::Temperature);
        chart.light = vec![
            dark("2026-11-16T00:00:00+00:00", "2026-11-16T00:20:00+00:00"),
            light(
                "2026-11-16T00:20:00+00:00",
                "2026-11-16T00:40:00+00:00",
                true,
            ),
            dark("2026-11-16T00:40:00+00:00", "2026-11-16T01:00:00+00:00"),
        ];
        chart
    }

    #[test]
    fn the_strip_is_a_silent_custom_series_on_its_own_grid_under_the_axis() {
        let option = history_option(
            &history_with_light(),
            &ChartLook::fallback(),
            &style(Role::Temperature),
            Locale::en,
            Some(600.0),
        );
        let grid = option["grid"].as_array().expect("two grids");
        assert_eq!(
            grid[0]["bottom"], GRID_BOTTOM_PX,
            "the plot ends above the strip"
        );
        assert_eq!(grid[1]["height"], STRIP_HEIGHT_PX);
        assert_eq!(grid[1]["bottom"], 24.0);
        assert_eq!(
            grid[1]["left"], grid[0]["left"],
            "the strip shares the plot's x origin"
        );
        assert_eq!(grid[1]["right"], grid[0]["right"]);
        assert_eq!(
            option["xAxis"][0]["axisLabel"]["margin"], 18.0,
            "labels clear the strip"
        );
        assert_eq!(option["xAxis"][1]["gridIndex"], 1);
        assert_eq!(option["xAxis"][1]["show"], false);
        assert_eq!(option["xAxis"][1]["min"], option["xAxis"][0]["min"]);
        assert_eq!(option["xAxis"][1]["max"], option["xAxis"][0]["max"]);
        assert_eq!(option["yAxis"][1]["gridIndex"], 1);
        assert_eq!(option["yAxis"][1]["show"], false);

        let series = option["series"].as_array().expect("series array");
        assert_eq!(series.len(), 3, "raw, main, strip — the strip appends last");
        let strip = &series[2];
        assert_eq!(strip["id"], SeriesName::Strip.wire());
        assert_eq!(strip["type"], "custom");
        assert_eq!(strip["xAxisIndex"], 1);
        assert_eq!(strip["yAxisIndex"], 1);
        assert_eq!(strip["silent"], true);
        assert_eq!(
            strip["tooltip"]["show"], false,
            "kept out of the axis tooltip"
        );
        assert_eq!(
            strip["itemStyle"]["color"], "#dbe5da",
            "Night wears base-300"
        );
        // 600 px over an hour: 20 minutes = 200 px, every block wide
        // enough for its word. Row = [start, end, on, labelled].
        assert_eq!(
            strip["data"],
            serde_json::json!([
                [1_794_787_200_000_i64, 1_794_788_400_000_i64, 0, 1],
                [1_794_788_400_000_i64, 1_794_789_600_000_i64, 1, 1],
                [1_794_789_600_000_i64, 1_794_790_800_000_i64, 0, 1],
            ])
        );
    }

    #[test]
    fn narrow_blocks_and_unknown_widths_draw_without_their_word() {
        // 100 px over an hour: a 20-minute block is 33 px, under the
        // 36 px a word needs — the blocks draw, unlabelled.
        let narrow = history_option(
            &history_with_light(),
            &ChartLook::fallback(),
            &style(Role::Temperature),
            Locale::en,
            Some(100.0),
        );
        let data = narrow["series"][2]["data"].as_array().expect("strip rows");
        assert_eq!(data.len(), 3);
        assert!(
            data.iter().all(|row| row[3] == 0),
            "no block wide enough: {data:?}"
        );
        // A wide plot labels the same blocks.
        let wide = history_option(
            &history_with_light(),
            &ChartLook::fallback(),
            &style(Role::Temperature),
            Locale::en,
            Some(1200.0),
        );
        let data = wide["series"][2]["data"].as_array().expect("strip rows");
        assert!(
            data.iter().all(|row| row[3] == 1),
            "every block wide enough: {data:?}"
        );
        // No laid-out width (before mount): words stay off.
        let unknown = history_option(
            &history_with_light(),
            &ChartLook::fallback(),
            &style(Role::Temperature),
            Locale::en,
            None,
        );
        let data = unknown["series"][2]["data"].as_array().expect("strip rows");
        assert!(data.iter().all(|row| row[3] == 0));
    }

    #[test]
    fn strip_blocks_clip_to_the_window_and_drop_what_fell_out() {
        let mut chart = sample_for_role(Role::Temperature);
        chart.light = vec![
            // A whole day before the window: nothing to draw.
            light(
                "2026-11-15T12:00:00+00:00",
                "2026-11-15T13:00:00+00:00",
                false,
            ),
            // Overhangs the window start: clamps to the edge.
            light(
                "2026-11-15T23:30:00+00:00",
                "2026-11-16T00:10:00+00:00",
                true,
            ),
            // Unparseable bound: drops out, never panics.
            LightInterval {
                start: "not-a-timestamp".to_owned(),
                end: "2026-11-16T00:50:00+00:00".to_owned(),
                on: true,
            },
            // Overhangs the window end: clamps.
            dark("2026-11-16T00:50:00+00:00", "2026-11-16T02:00:00+00:00"),
        ];
        assert_eq!(
            strip_pieces(&chart),
            vec![
                StripPiece {
                    start: 1_794_787_200_000,
                    end: 1_794_787_800_000,
                    on: true
                },
                StripPiece {
                    start: 1_794_790_200_000,
                    end: 1_794_790_800_000,
                    on: false
                },
            ]
        );
        assert_eq!(
            lights_on_at(&strip_pieces(&chart), 1_794_787_500_000.0),
            Some(true)
        );
        assert_eq!(
            lights_on_at(&strip_pieces(&chart), 1_794_788_000_000.0),
            None,
            "between blocks: no answer"
        );
        assert_eq!(lights_on_at(&[], 0.0), None);
    }

    #[test]
    fn butt_joined_same_state_blocks_merge_into_one() {
        let mut chart = sample_for_role(Role::Temperature);
        chart.light = vec![
            dark("2026-11-16T00:00:00+00:00", "2026-11-16T00:20:00+00:00"),
            dark("2026-11-16T00:20:00+00:00", "2026-11-16T00:40:00+00:00"),
            light(
                "2026-11-16T00:40:00+00:00",
                "2026-11-16T01:00:00+00:00",
                true,
            ),
        ];
        let pieces = strip_pieces(&chart);
        assert_eq!(pieces.len(), 2, "one seam-free night, then the day");
        assert_eq!(pieces[0].start, 1_794_787_200_000);
        assert_eq!(pieces[0].end, 1_794_789_600_000);
        assert!(!pieces[0].on);
        assert!(pieces[1].on);
    }

    #[test]
    fn without_a_light_timeline_no_strip_series_joins() {
        let option = history_option(
            &sensor_history(Role::Temperature),
            &ChartLook::fallback(),
            &style(Role::Temperature),
            Locale::en,
            Some(600.0),
        );
        assert_eq!(option["series"].as_array().expect("series array").len(), 2);
        assert_eq!(
            option["grid"].as_array().expect("grids").len(),
            2,
            "the frame keeps its strip grid"
        );
    }

    #[test]
    fn the_strip_appends_after_the_marker_ticks() {
        let mut chart = history_with_markers(Role::Temperature);
        chart.mean = smoothed_points();
        chart.light = history_with_light().light;
        let option = history_option(
            &chart,
            &ChartLook::fallback(),
            &style(Role::Temperature),
            Locale::en,
            Some(600.0),
        );
        let series = option["series"].as_array().expect("series array");
        assert_eq!(series.len(), 4, "raw, main, ticks, strip");
        assert_eq!(series[2]["id"], SeriesName::Events.wire());
        assert_eq!(series[3]["id"], SeriesName::Strip.wire());
    }

    #[test]
    fn the_strip_alone_keeps_the_empty_window_honest() {
        // Only a light timeline, no readings and no bands: the value
        // axis stays quiet (the strip is context, not data — the hint
        // line keeps telling the truth), the blocks still draw, and the
        // y range keeps its degenerate-window fallback.
        let mut chart = sample_for_role(Role::Temperature);
        chart.series.points.clear();
        chart.bands.clear();
        chart.light = history_with_light().light;
        assert!(window_is_empty(&chart));
        let option = history_option(
            &chart,
            &ChartLook::fallback(),
            &style(Role::Temperature),
            Locale::en,
            Some(600.0),
        );
        assert_eq!(option["yAxis"][0]["axisLabel"]["show"], false);
        let mut bare = chart.clone();
        bare.light.clear();
        let bare_option = history_option(
            &bare,
            &ChartLook::fallback(),
            &style(Role::Temperature),
            Locale::en,
            Some(600.0),
        );
        assert_eq!(option["yAxis"][0]["min"], bare_option["yAxis"][0]["min"]);
        assert_eq!(option["yAxis"][0]["max"], bare_option["yAxis"][0]["max"]);
        assert_eq!(option["series"][1]["id"], SeriesName::Strip.wire());
    }

    #[test]
    fn the_main_line_travels_under_its_wire_id() {
        // Unnamed, the renderer fills a synthetic `seriesN` name and
        // the tooltip used to leak that token as a prefix (D135). Every
        // builder series carries a wire id the tooltip routes by.
        let option = history_option(
            &sensor_history(Role::Temperature),
            &ChartLook::fallback(),
            &style(Role::Temperature),
            Locale::en,
            Some(600.0),
        );
        assert_eq!(option["series"][0]["id"], SeriesName::ReadingsRaw.wire());
        assert_eq!(main_line(&option)["id"], SeriesName::Readings.wire());
        let pair = history_option(
            &sample_for_role(Role::Ph),
            &ChartLook::fallback(),
            &style(Role::Ph),
            Locale::en,
            Some(600.0),
        );
        assert_eq!(pair["series"][0]["id"], SeriesName::Readings.wire());
        assert_eq!(pair["series"][1]["id"], SeriesName::ReadingsRaw.wire());
        assert_eq!(pair["series"][2]["id"], SeriesName::Compare.wire());
        assert_eq!(pair["series"][3]["id"], SeriesName::CompareRaw.wire());
    }

    /// A reference reading with a smoothed line of two points and no
    /// raw points: the sparkline's second line.
    fn history_with_reference_mean() -> GrowHistory {
        let mut chart = history_with_light();
        chart.reference = Some(ReferenceSeries {
            series: no_points(),
            mean: ChartSeries {
                from: chart.series.from.clone(),
                to: chart.series.to.clone(),
                points: vec![
                    SeriesPoint {
                        at: "2026-11-16T00:10:00+00:00".to_owned(),
                        value: 17.0,
                        source: PointSource::Derived,
                    },
                    SeriesPoint {
                        at: "2026-11-16T00:50:00+00:00".to_owned(),
                        value: 18.1,
                        source: PointSource::Derived,
                    },
                ],
            },
        });
        chart
    }

    fn series_ids(option: &serde_json::Value) -> Vec<&str> {
        option["series"]
            .as_array()
            .expect("series array")
            .iter()
            .map(|series| series["id"].as_str().expect("wire id"))
            .collect()
    }

    #[test]
    fn a_sparkline_draws_the_day_mean_the_reference_mean_and_a_three_pixel_strip() {
        let option = sparkline_option(&history_with_reference_mean(), &dark_look(), Locale::en);

        assert_eq!(series_ids(&option), ["Readings", "Reference", "Strip"]);
        let series = option["series"].as_array().expect("series array");
        assert_eq!(series[0]["lineStyle"]["color"], "#9ccc65");
        assert_eq!(series[0]["lineStyle"]["width"], 2);
        assert_eq!(
            series[0]["data"],
            serde_json::json!([[1_794_787_800_000_i64, 21.7], [1_794_790_200_000_i64, 24.1]])
        );
        assert_eq!(series[1]["lineStyle"]["color"], "#8a9a5b");
        assert_eq!(series[1]["name"], "Temperature · reference");
        assert_eq!(
            series[1]["data"],
            serde_json::json!([[1_794_787_800_000_i64, 17.0], [1_794_790_200_000_i64, 18.1]])
        );
        for line in series {
            assert!(line.get("markArea").is_none(), "no band wash: {line}");
            assert!(line.get("markPoint").is_none(), "no markers: {line}");
        }

        assert_eq!(option["grid"][1]["height"], SPARKLINE_STRIP_HEIGHT_PX);
        assert_eq!(SPARKLINE_STRIP_HEIGHT_PX, 3.0);
        assert_eq!(option["xAxis"][0]["show"], false);
        assert_eq!(option["xAxis"][1]["show"], false);
        assert_eq!(option["yAxis"][0]["show"], false);
        assert_eq!(option["yAxis"][1]["show"], false);
        assert_eq!(option["xAxis"][0]["min"], 1_794_787_200_000_i64);
        assert_eq!(option["xAxis"][0]["max"], 1_794_790_800_000_i64);
        assert_eq!(option["tooltip"]["trigger"], "axis");

        let low = option["yAxis"][0]["min"].as_f64().expect("min");
        let high = option["yAxis"][0]["max"].as_f64().expect("max");
        assert!((low - 16.29).abs() < 1e-9, "low {low}");
        assert!((high - 24.81).abs() < 1e-9, "high {high}");

        let strip = &series[2];
        assert_eq!(strip["type"], "custom");
        assert_eq!(strip["xAxisIndex"], 1);
        assert_eq!(strip["silent"], true);
        assert_eq!(strip["itemStyle"]["color"], "#2c422a");
        let rows = strip["data"].as_array().expect("strip rows");
        assert_eq!(rows.len(), 3);
        assert!(rows.iter().all(|row| row[3] == 0), "{rows:?}");
    }

    #[test]
    fn the_light_preview_draws_the_planned_staircase_over_the_strip() {
        let mut chart = history_with_light();
        chart.series.points = chart
            .light
            .iter()
            .map(|interval| leaflog_core::chart::SeriesPoint {
                at: interval.start.clone(),
                value: if interval.on { 100.0 } else { 0.0 },
                source: leaflog_core::chart::PointSource::Derived,
            })
            .collect();
        chart.series.from = chart.series.points[0].at.clone();
        chart.series.to = chart.light.last().expect("light").end.clone();
        chart.mean = leaflog_core::chart::ChartSeries::default();
        let option = light_preview_option(&chart, &dark_look());
        assert_eq!(series_ids(&option), ["Readings", "Strip"]);
        let series = option["series"].as_array().expect("series array");
        assert_eq!(series[0]["type"], "line");
        assert_eq!(series[0]["step"], "end");
        assert_eq!(series[0]["showSymbol"], false);
        assert_eq!(series[0]["lineStyle"]["color"], "#9ccc65");
        let data = series[0]["data"].as_array().expect("staircase points");
        assert_eq!(data.len(), chart.light.len());
        for (point, interval) in data.iter().zip(&chart.light) {
            assert_eq!(point[1], if interval.on { 100.0 } else { 0.0 });
        }
        assert!(
            chart.light.iter().any(|interval| interval.on),
            "the fixture has a lit block"
        );
        assert_eq!(
            data[0][0],
            leaflog_core::chart::parse_epoch(&chart.light[0].start).expect("epoch") * 1000
        );
        assert_eq!(option["yAxis"][0]["min"], 0);
        assert_eq!(option["yAxis"][0]["max"], 100);
        assert_eq!(option["grid"][1]["height"], SPARKLINE_STRIP_HEIGHT_PX);
        let strip = &series[1];
        assert_eq!(strip["type"], "custom");
        assert_eq!(strip["xAxisIndex"], 1);
        let rows = strip["data"].as_array().expect("strip rows");
        assert_eq!(rows.len(), chart.light.len());
        chart.series.points.clear();
        assert_eq!(
            series_ids(&light_preview_option(&chart, &dark_look())),
            Vec::<String>::new()
        );
    }
    #[test]
    fn a_sparkline_without_a_reference_or_light_timeline_draws_its_mean_alone() {
        let option = sparkline_option(&sensor_history(Role::Humidity), &dark_look(), Locale::en);
        assert_eq!(series_ids(&option), ["Readings"]);
        assert_eq!(option["grid"].as_array().expect("grids").len(), 2);
    }

    #[test]
    fn an_empty_day_mean_leaves_the_sparkline_without_series() {
        let mut chart = history_with_reference_mean();
        chart.mean = no_points();
        assert!(sparkline_is_empty(&chart));
        let option = sparkline_option(&chart, &dark_look(), Locale::en);
        assert_eq!(series_ids(&option), Vec::<&str>::new());
        assert!(!sparkline_is_empty(&sensor_history(Role::Co2)));
    }
}
