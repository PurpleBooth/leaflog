//! History charts (spec §3): a series over the shaded recommended-band
//! corridor, fed by the grow history endpoint, with rolling chart
//! windows (24 h / 7 d / 30 d) owned by the Environment section's one
//! shared control. Every card — the continuous-role lines (temperature,
//! humidity, VPD, CO₂, light, soil moisture) and the pH/EC pair
//! scatters — renders through `ECharts` (SVG renderer) via the
//! option-builder seam, and every mounted chart joins one connect
//! group so a hover anywhere shows the crosshair everywhere. The
//! card-visibility rule: a role with
//! no binding (or, for the pH/EC log-detail roles, no entries) renders
//! no card at all. A dead binding is `bound: true`, so its card stays
//! and the env dashboard's No-data banner names it. A bound role whose
//! history fetch fails keeps its card too, in a degraded presentation
//! naming the failure — only unbound and dataless roles hide.

use crate::api;
use crate::api::{GrowHistory, SoilBand};
use crate::bindings::BindingsView;
use crate::chart_option::{self, SeriesName};
use crate::i18n::{t, t_string, use_i18n};
use crate::labels;
use crate::loader::{Loader, get};
use crate::theme_look::ChartLook;
use crate::ui;
use js_sys::{Function, Reflect};
use leaflog_core::format::DecimalStyle;
use leaflog_core::role::Role;
use leptos::prelude::*;
use leptos_i18n::td_string;
use serde::Serialize;
use wasm_bindgen::{JsCast, JsValue, closure::Closure};

/// The soil-moisture band editor: two percent inputs with save and
/// reset-to-default, stored under the `soil_moisture_band` settings
/// key. The chart card reads the same override for its corridor.
#[component]
pub fn BandEditor() -> impl IntoView {
    let i18n = use_i18n();
    let page = Loader::new(i18n, move || get::<serde_json::Value>(i18n, "api/settings"));
    let error = page.error();
    let min = RwSignal::<String>::new(String::new());
    let max = RwSignal::<String>::new(String::new());
    let stored = RwSignal::<bool>::new(false);
    let status = RwSignal::<Option<String>>::new(None);

    Effect::new(move |_| page.load());
    Effect::new(move |_| {
        if let Some(settings) = page.data().get() {
            let parsed = settings
                .get("soil_moisture_band")
                .and_then(|value| serde_json::from_value::<SoilBand>(value.clone()).ok());
            stored.set(parsed.is_some());
            if let Some(band) = parsed {
                min.set(format!("{}", band.min));
                max.set(format!("{}", band.max));
            }
        }
    });

    let save = move |reset: bool| {
        let payload = if reset {
            serde_json::json!({ "soil_moisture_band": null })
        } else {
            match (min.get().parse::<f64>().ok(), max.get().parse::<f64>().ok()) {
                (Some(min_value), Some(max_value))
                    if (0.0..=100.0).contains(&min_value)
                        && min_value <= max_value
                        && max_value <= 100.0 =>
                {
                    serde_json::json!({
                        "soil_moisture_band": { "min": min_value, "max": max_value }
                    })
                }
                _ => {
                    status.set(Some(
                        td_string!(i18n.get_locale_untracked(), env.band_invalid).into_owned(),
                    ));
                    return;
                }
            }
        };
        page.run(
            async move {
                api::put::<serde_json::Value, serde_json::Value>("api/settings", &payload).await
            },
            move |_: serde_json::Value| {
                let locale = i18n.get_locale_untracked();
                stored.set(!reset);
                status.set(Some(if reset {
                    td_string!(locale, env.band_reset).into_owned()
                } else {
                    td_string!(locale, env.band_saved).into_owned()
                }));
            },
        );
    };

    view! {
        <div class="flex flex-wrap items-end gap-2 my-1">
            <ui::Field label=Signal::derive(move || t_string!(i18n, env.band_min).into_owned())>
                <input class="input input-sm w-24" type="number" min="0" max="100"
                    prop:value=move || min.get()
                    on:input=move |ev| min.set(event_target_value(&ev))
                />
            </ui::Field>
            <ui::Field label=Signal::derive(move || t_string!(i18n, env.band_max).into_owned())>
                <input class="input input-sm w-24" type="number" min="0" max="100"
                    prop:value=move || max.get()
                    on:input=move |ev| max.set(event_target_value(&ev))
                />
            </ui::Field>
            <button class="btn btn-sm self-end" on:click=move |_| save(false)>
                {t!(i18n, env.apply_band)}
            </button>
            <Show when=move || stored.get() fallback=|| ()>
                <button class="btn btn-sm btn-ghost self-end" on:click=move |_| save(true)>
                    {t!(i18n, env.band_reset_button)}
                </button>
            </Show>
            {move || {
                status.get().map(|message| {
                    view! { <span class="text-base-content/70 text-sm">{message}</span> }
                })
            }}
        </div>
        <crate::ErrorIf error />
    }
}

/// One windowed chart for one sensor role on the grow overview.
/// The role's unit renders axis and tooltip text (per the HA unit
/// system). Every role draws through the `ECharts` option-builder
/// seam: lines for the continuous roles, the staircase for the light,
/// and the pair scatter (input plus runoff) for pH/EC. The
/// card-visibility rule: while the first response is in flight, or
/// when it says the role is unbound (no sensor, or no pH/EC entries),
/// the card renders nothing at all — the overview shows only what the
/// grow has. A bound role whose history fetch fails keeps its card,
/// with a degraded banner naming the failure: a dead binding is the
/// only state the page may call "no data", so hiding a bound card
/// would lie about the grow. The chart keeps its last data until a
/// retry succeeds. The pH/EC log-detail roles have no binding row to
/// fall back on, so a failed first fetch for them keeps the
/// in-flight hiding. `children` render inside the card under the
/// chart (the soil card carries its band editor).
///
/// `shared_window` is the Environment section's window signal — the
/// section control owns the window for every card (the per-card
/// toggles are gone; one instrument panel, one window).
///
/// `shared_markers` is the section's log-event marker toggle — the
/// same rule: one switch in the section header moves every card.
#[component]
pub fn HistoryChart(
    grow_id: String,
    #[prop(default = Role::Temperature)] role: Role,
    shared_window: RwSignal<String>,
    shared_markers: RwSignal<bool>,
    #[prop(optional)] children: Option<ChildrenFn>,
) -> impl IntoView {
    let i18n = use_i18n();
    // The Chart window is read per load: the Effect below re-runs on
    // every window switch and loads the new window in place.
    let id = grow_id.clone();
    let page = Loader::new(i18n, move || {
        let id = id.clone();
        let window_label = shared_window.get_untracked();
        async move {
            get::<GrowHistory>(
                i18n,
                &format!(
                    "api/grows/{id}/history?role={}&window={window_label}",
                    role.label()
                ),
            )
            .await
        }
    });
    // The loader's data and failure text: a failure keeps the last
    // data and raises the degraded banner; a success clears it (the
    // chart recovered).
    let data = page.data();
    let fetch_failed = page.error();
    // The bound bit for a failed fetch, resolved against the bindings
    // endpoint (the response normally carries it). Only a role with a
    // binding row flips true, so the pH/EC log-detail roles stay
    // hidden on failure exactly as in flight.
    let fallback_bound = RwSignal::new(false);
    // The visibility bit: the card mounts once `bound` flips true and
    // unmounts if it ever flips false, without re-mounting on every
    // in-card refetch (a window switch keeps the card in place).
    let bound =
        Memo::new(move |_| data.get().is_some_and(|chart| chart.bound) || fallback_bound.get());

    Effect::new(move |_| {
        shared_window.get();
        page.load();
    });
    Effect::new(move |_| {
        // Keyed on the cycle ending, not on the error: a failed fallback
        // raises the same banner and must not ask again (D193).
        page.loading().get();
        if page.loading().get_untracked() {
            return;
        }
        if page.error().get_untracked().is_none() {
            fallback_bound.set(false);
            return;
        }
        // The response that would say `bound` never arrived; the
        // bindings endpoint is the independent source. A sensor role
        // with a binding keeps its card (degraded); an unbound one
        // stays hidden.
        page.side_get(
            format!("api/grows/{grow_id}/bindings"),
            move |bindings: BindingsView| {
                fallback_bound.set(bindings.bindings.contains_key(role.label()));
            },
        );
    });

    view! {
        // The card-visibility gate is a reactive block, not `Show`: the
        // card carries the children slot (the soil band editor), and a
        // `Show` children closure cannot call a children builder while
        // staying `Fn`. Returning `None` unmounts the card entirely.
        {move || {
            bound.get().then(|| {
                // The card builds per visibility activation; the
                // footer (the soil band editor) re-mounts with it
                // and its own signals re-run.
                let locale = i18n.get_locale();
                let footer = children.clone().map(|build| build());
                view! {
                    <div class=ui::card()>
                        <div class="flex flex-wrap items-baseline gap-2">
                            <h5 class="m-0 text-base font-semibold">{
                                labels::chart_title(locale, role)
                            }</h5>
                            <Show
                                when=move || data.get().is_some_and(|chart| chart.degraded)
                                fallback=|| ()
                            >
                                <span class="badge badge-warning badge-sm">{
                                    t_string!(i18n, env.snapshot_only)
                                }</span>
                            </Show>
                        </div>
                        {move || {
                            fetch_failed.get().map(|message| {
                                view! {
                                    <p class="alert alert-warning py-2 px-4 text-sm" role="alert">
                                        {t_string!(i18n, env.history_unavailable, message = message)}
                                    </p>
                                }
                            })
                        }}
                        // A window without readings renders an honest
                        // hint, not a frame of silence: the card says
                        // the quiet is data, not breakage. Target Bands
                        // never count as readings (ticket 07), so a
                        // banded-but-dataless window says so too.
                        {move || {
                            data.get()
                                .filter(chart_option::series_is_empty)
                                .map(|chart| {
                                    let hint = if chart.role.is_pair() {
                                        t_string!(i18n, env.no_feed_entries)
                                    } else {
                                        t_string!(i18n, env.no_readings)
                                    };
                                    view! {
                                        <p class="my-2 text-sm text-base-content/70">{hint}</p>
                                    }
                                })
                        }}
                        <EChartsHistory
                            data=data
                            markers=shared_markers
                        />
                        {footer}
                    </div>
                }
            })
        }}
    }
}

/// The Chart window toggle group: three rolling windows ending now,
/// labelled 24h / 7d / 30d (the old "Day" collided with the Light
/// Cycle's day). The API labels stay `day` / `week` / `month`. The
/// Environment section's header control carries it — one window for
/// the whole instrument panel, no per-card toggles.
#[component]
pub(crate) fn WindowToggles(
    window: RwSignal<String>,
    #[prop(optional)] aria_label: Option<String>,
) -> impl IntoView {
    let i18n = use_i18n();
    let aria_label = aria_label.unwrap_or_else(|| t_string!(i18n, env.history_window).into_owned());
    view! {
        <div class="flex gap-1" role="group" aria-label=aria_label>
            {["day", "week", "month"]
                .into_iter()
                .map(|label| {
                    let caption = match label {
                        "day" => "24h",
                        "week" => "7d",
                        _ => "30d",
                    };
                    view! {
                        <button
                            class=move || if window.get() == label {
                                "btn btn-xs btn-primary"
                            } else {
                                "btn btn-xs"
                            }
                            on:click=move |_| window.set(label.to_owned())
                        >
                            {caption}
                        </button>
                    }
                })
                .collect::<Vec<_>>()}
        </div>
    }
}

/// The `ECharts`-drawn chart (ticket 02): a stable container div plus a
/// mount effect that feeds each loaded history response through the
/// pure option builder and drives `window.echarts` (SVG renderer) over
/// it. The axis and tooltip formatters are wasm closures handed to
/// `ECharts` through `Closure::into_js_value`, so the JS side owns their
/// lifetime and the GC reclaims them when the chart is disposed. No
/// application JavaScript exists — `js_sys` carries every call.
#[component]
fn EChartsHistory(data: RwSignal<Option<GrowHistory>>, markers: RwSignal<bool>) -> impl IntoView {
    let container = NodeRef::<leptos::html::Div>::new();
    let i18n = use_i18n();
    let instance = StoredValue::new_local(None::<JsValue>);
    let units = crate::presentation_units();

    Effect::new(move |_| {
        let Some(mut chart) = data.get() else { return };
        // The toggle hides the ticks by stripping the marker set
        // before the builder sees it (a hidden set renders no series).
        // Reading the signal here re-runs the effect on every flip.
        if !markers.get() {
            chart.markers.clear();
        }
        // Reading the locale here makes a locale swap rebuild the
        // option (series names, marker captions, decimal separators)
        // in the new language.
        let locale = i18n.get_locale();
        let decimal_style = crate::decimal_style(locale);
        let Some(el) = container.get() else { return };
        let system = units.get();
        let style = chart_option::role_style(chart.role, system);
        let unit = chart.role.spec().unit;
        let format_reading = move |value, style| unit.format(value, system, style);
        let option = chart_option::history_option(&chart, &ChartLook::resolve(), &style, locale);
        // serde_wasm_bindgen's default maps `serde_json::Value::Object`
        // through `serialize_map`, which produces a JS `Map` — and
        // `setOption` reads plain objects only, so a Map option renders
        // an empty chart. Maps become objects here; the tuple points
        // stay `[epoch_ms, value]` arrays.
        let serializer = serde_wasm_bindgen::Serializer::new().serialize_maps_as_objects(true);
        let Ok(option_js) = option.serialize(&serializer) else {
            return;
        };
        // Fresh closures per option build: setOption replaces the
        // previous references, and `into_js_value` lets the JS GC
        // reclaim each one once nothing points at it any more.
        let axis_labels = axis_label_closure(format_reading, decimal_style).into_js_value();
        let tooltip_html = tooltip_closure(format_reading, decimal_style).into_js_value();
        attach_formatters(&option_js, &axis_labels, &tooltip_html);
        if let Some(existing) = instance.get_value() {
            call_chart_method(
                &existing,
                "setOption",
                &[&option_js, &JsValue::from_bool(true)],
            );
        } else {
            let Some(echarts) = echarts_global() else {
                return;
            };
            let mounted = init_svg_chart(&echarts, el.as_ref());
            instance.set_value(Some(mounted.clone()));
            call_chart_method(
                &mounted,
                "setOption",
                &[&option_js, &JsValue::from_bool(true)],
            );
            label_svg_root(el.as_ref(), &format!("{} history", chart.role.label()));
            // The mounted chart joins the section's connect group so
            // a hover anywhere moves the crosshair on every chart at
            // the same timestamp — every remaining chart sits in one
            // of the section grids, so all of them join. The pixel
            // broadcast stays aligned because the shared y-label
            // gutter gives every plot the same pixel scale; a
            // different-scale card would translate the same pixels
            // to a different timestamp (the full-width light card
            // that once opted out is retired — D110).
            join_connect_group(&echarts, &mounted);
        }
    });

    let resize = window_event_listener(leptos::ev::resize, move |_| {
        if let Some(existing) = instance.get_value() {
            call_chart_method(&existing, "resize", &[]);
        }
    });
    on_cleanup(move || {
        if let Some(existing) = instance.get_value() {
            call_chart_method(&existing, "dispose", &[]);
        }
        instance.set_value(None);
        resize.remove();
    });

    view! { <div node_ref=container class="h-36 lg:h-44 w-full" /> }
}

/// The connect-group id the section's history charts share: hovering
/// any chart moves the axis pointer and shows the role-scoped tooltip
/// on every chart in the group at the same timestamp. The shared
/// y-label gutter the option builder emits keeps the pixel broadcast
/// aligned across the plots.
const CONNECT_GROUP: &str = "leaflog-env-history";

/// Joins a mounted chart instance to the section's connect group: the
/// instance's `group` property names it, and `echarts.connect`
/// registers the group so hover actions broadcast. Both are
/// idempotent, so the per-mount repetition is safe; a disposed
/// instance leaves the group with its registration.
fn join_connect_group(echarts: &js_sys::Object, instance: &JsValue) {
    let group = JsValue::from_str(CONNECT_GROUP);
    let _ = Reflect::set(instance, &JsValue::from_str("group"), &group);
    let Some(connect) = Reflect::get(echarts, &JsValue::from_str("connect"))
        .ok()
        .and_then(|value| value.dyn_into::<Function>().ok())
    else {
        return;
    };
    let _ = connect.call1(echarts, &group);
}

/// Reads `window.echarts`; `None` when the bundle script did not load
/// (the build pipeline wires it, so this is a degraded fallback).
fn echarts_global() -> Option<js_sys::Object> {
    Reflect::get(&js_sys::global(), &JsValue::from_str("echarts"))
        .ok()
        .and_then(|value| value.dyn_into::<js_sys::Object>().ok())
}

/// Calls `echarts.init` with the SVG renderer forced (the only
/// supported renderer; the canvas painter is excluded at bundle level).
fn init_svg_chart(echarts: &js_sys::Object, el: &JsValue) -> JsValue {
    let Some(init) = Reflect::get(echarts, &JsValue::from_str("init"))
        .ok()
        .and_then(|value| value.dyn_into::<Function>().ok())
    else {
        return JsValue::UNDEFINED;
    };
    let options = js_sys::Object::new();
    let _ = js_sys::Reflect::set(
        &options,
        &JsValue::from_str("renderer"),
        &JsValue::from_str("svg"),
    );
    init.call3(&JsValue::UNDEFINED, el, &JsValue::UNDEFINED, &options)
        .unwrap_or(JsValue::UNDEFINED)
}

/// Calls a method on the chart instance with the given arguments,
/// ignoring failures (a disposed instance must not panic the app).
/// `setOption` passes `notMerge: true`: the marker toggle changes the
/// series list, and a merged update would keep the stale series — a
/// full replace is always correct because every rebuild carries the
/// complete option (nothing stateful like dataZoom lives on these
/// charts).
fn call_chart_method(instance: &JsValue, name: &str, arguments: &[&JsValue]) {
    let Ok(method) = Reflect::get(instance, &JsValue::from_str(name)) else {
        return;
    };
    let Some(function) = method.dyn_ref::<Function>() else {
        return;
    };
    let args = js_sys::Array::from_iter(arguments.iter().map(|value| (*value).clone()));
    let _ = function.apply(instance, &args);
}

/// Attaches the wasm formatter closures: the value-axis label renderer
/// and the hover tooltip. The builder emits one value-axis object and
/// pre-creates the `axisLabel` and `tooltip` targets, so a missing path
/// would mean the builder seam broke; the skip just leaves `ECharts`'s
/// default formatting.
fn attach_formatters(option: &JsValue, axis_labels: &JsValue, tooltip_html: &JsValue) {
    let Ok(y_axis) = Reflect::get(option, &JsValue::from_str("yAxis")) else {
        return;
    };
    set_child_property(&y_axis, "axisLabel", "formatter", axis_labels);
    set_child_property(option, "tooltip", "formatter", tooltip_html);
}

/// Sets `target[child_key].[property] = value`, skipping silently when
/// the builder's structure is missing (`ECharts` then keeps defaults).
fn set_child_property(target: &JsValue, child_key: &str, property: &str, value: &JsValue) {
    if let Ok(child) = Reflect::get(target, &JsValue::from_str(child_key)) {
        let _ = js_sys::Reflect::set(&child, &JsValue::from_str(property), value);
    }
}

/// Marks the SVG root `ECharts` rendered as the chart's accessible
/// image, preserving the aria-label contract the hand-rolled SVG held.
fn label_svg_root(container: &JsValue, label: &str) {
    let Ok(element) = container.clone().dyn_into::<web_sys::Element>() else {
        return;
    };
    if let Ok(Some(svg)) = element.query_selector("svg") {
        let _ = svg.set_attribute("role", "img");
        let _ = svg.set_attribute("aria-label", label);
    }
}

/// The value-axis label closure: raw tick value in, localized string
/// out (`format_reading` is the role-unit formatter the card gets
/// as a prop; `style` is the locale's decimal style, captured at the
/// option build).
fn axis_label_closure(
    format_value: impl Fn(f64, DecimalStyle) -> String + Copy + 'static,
    style: DecimalStyle,
) -> Closure<dyn Fn(JsValue, JsValue) -> JsValue> {
    Closure::new(move |value: JsValue, _index: JsValue| {
        JsValue::from_str(&format_value(value.as_f64().unwrap_or(0.0), style))
    })
}

/// The hover tooltip closure: one line of `value — time (UTC)` per
/// series entry, joined with line breaks. With the axis trigger
/// `ECharts` passes an array of series entries; the series data are
/// `[epoch ms, value]` pairs. Named entries (the pair scatter's input
/// and runoff) get a `name:` prefix; unnamed single-series charts keep
/// the plain `value — time` line they always showed.
fn tooltip_closure(
    format_value: impl Fn(f64, DecimalStyle) -> String + Copy + 'static,
    style: DecimalStyle,
) -> Closure<dyn Fn(JsValue, JsValue, JsValue) -> JsValue> {
    Closure::new(
        move |params: JsValue, _ticket: JsValue, _callback: JsValue| {
            let mut lines: Vec<String> = Vec::new();
            if let Ok(entries) = params.dyn_into::<js_sys::Array>() {
                entries.for_each(&mut |entry: JsValue, _index, _array| {
                    if let Some(line) = tooltip_line(&entry, format_value, style) {
                        lines.push(line);
                    }
                });
            }
            JsValue::from_str(&lines.join("<br/>"))
        },
    )
}

/// One tooltip line for one series entry: its `[epoch ms, value]`
/// pair and wire names, rendered through [`tooltip_text`]. Entries
/// without a usable pair drop out.
fn tooltip_line(
    entry: &JsValue,
    format_value: impl Fn(f64, DecimalStyle) -> String,
    style: DecimalStyle,
) -> Option<String> {
    let value = Reflect::get(entry, &JsValue::from_str("value")).ok()?;
    let pair = value.dyn_into::<js_sys::Array>().ok()?;
    let at = pair.get(0).as_f64().unwrap_or(0.0);
    let reading = pair.get(1).as_f64().unwrap_or(0.0);
    let text = |key: &str| {
        Reflect::get(entry, &JsValue::from_str(key))
            .ok()
            .and_then(|value| value.as_string())
    };
    Some(tooltip_text(
        text("seriesName").as_deref(),
        text("name").as_deref(),
        &utc_minutes(at),
        &format_value(reading, style),
    ))
}

/// Routes one tooltip entry by its wire series name (D193). The main
/// line ([`SeriesName::Readings`]) renders plain — `value — time` —
/// because the card title already names the role; a log-event tick
/// ([`SeriesName::Events`]) names its event instead, its y position
/// being placement geometry, not a reading. Any other named series
/// (the pair scatter's input and runoff) earns a `name:` prefix; an
/// unnamed entry keeps the plain line.
fn tooltip_text(
    series_name: Option<&str>,
    event: Option<&str>,
    stamp: &str,
    reading_text: &str,
) -> String {
    let series = series_name.and_then(SeriesName::from_wire);
    if series == Some(SeriesName::Events) {
        let event = event.filter(|event| !event.is_empty()).unwrap_or("Event");
        return format!("{event} — {stamp}");
    }
    let line = format!("{reading_text} — {stamp}");
    match series_name.filter(|_| series != Some(SeriesName::Readings)) {
        Some(name) if !name.is_empty() => format!("{name}: {line}"),
        _ => line,
    }
}

/// Formats an epoch-ms tooltip timestamp: `2026-11-16 14:03 UTC`.
#[must_use]
fn utc_minutes(epoch_ms: f64) -> String {
    let iso = js_sys::Date::new(&JsValue::from_f64(epoch_ms))
        .to_iso_string()
        .as_string()
        .unwrap_or_default();
    let date = iso.get(..16).unwrap_or_default().replace('T', " ");
    format!("{date} UTC")
}

#[cfg(test)]
mod tests {
    use super::tooltip_text;

    const STAMP: &str = "2026-11-16 14:03 UTC";

    fn line(reading: &str) -> String {
        format!("{reading} — {STAMP}")
    }

    #[test]
    fn tooltip_routes_by_wire_series_name() {
        assert_eq!(
            tooltip_text(Some("Readings"), None, STAMP, "21.5"),
            line("21.5")
        );
        assert_eq!(
            tooltip_text(Some("Events"), Some("Water"), STAMP, "0"),
            format!("Water — {STAMP}")
        );
        assert_eq!(
            tooltip_text(Some("Events"), None, STAMP, "0"),
            format!("Event — {STAMP}")
        );
        assert_eq!(
            tooltip_text(Some("Input"), None, STAMP, "6.3"),
            format!("Input: {}", line("6.3"))
        );
        assert_eq!(tooltip_text(None, None, STAMP, "6.3"), line("6.3"));
        assert_eq!(tooltip_text(Some(""), None, STAMP, "6.3"), line("6.3"));
    }
}
