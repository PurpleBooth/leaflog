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

use crate::Locale;
use crate::api;
use crate::api::{GrowHistory, SoilBand};
use crate::bindings::BindingsView;
use crate::chart_option::{self, ChartWords, SeriesName, StripPiece, TooltipEntry};
use crate::i18n::{t, t_string, use_i18n};
use crate::labels;
use crate::loader::{Loader, get};
use crate::theme_look::ChartLook;
use crate::ui;
use js_sys::{Function, Reflect};
use leaflog_core::Phase;
use leaflog_core::format::DecimalStyle;
use leaflog_core::role::Role;
use leptos::prelude::*;
use leptos_i18n::td_string;
use serde::Serialize;
use std::cell::RefCell;
use std::collections::HashMap;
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
                            <h5 class="m-0 text-base font-semibold">
                                {labels::chart_title(locale, role)}
                            </h5>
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
    // The plot's laid-out width after a resize; the strip's Day/Night
    // words depend on it, so a new width rebuilds the option.
    let resized_width = RwSignal::new(None::<f64>);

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
        let width = resized_width.get().unwrap_or_else(|| {
            el.dyn_ref::<web_sys::HtmlElement>()
                .map_or(0.0, container_width)
        });
        let look = ChartLook::resolve();
        let option = chart_option::history_option(
            &chart,
            &look,
            &style,
            locale,
            chart_option::plot_width_for(width),
        );
        let axis_labels = axis_label_closure(format_reading, decimal_style).into_js_value();
        let tooltip_html = tooltip_closure(
            format_reading,
            decimal_style,
            chart_option::strip_pieces(&chart),
            ChartWords::for_locale(locale),
        )
        .into_js_value();
        let strip_painter = strip_render_item(&look, locale).into_js_value();
        let Some(mounted) = mount_chart(
            instance,
            el.as_ref(),
            &option,
            Some(&axis_labels),
            &tooltip_html,
            &strip_painter,
            &format!("{} history", chart.role.label()),
        ) else {
            return;
        };
        {
            // The mounted chart joins the section's connect group so
            // a hover anywhere moves the crosshair on every chart at
            // the same timestamp — every remaining chart sits in one
            // of the section grids, so all of them join. The pixel
            // broadcast stays aligned because the shared y-label
            // gutter gives every plot the same pixel scale; a
            // different-scale card would translate the same pixels
            // to a different timestamp (the full-width light card
            // that once opted out is retired — D110).
            join_connect_group(&mounted);
        }
    });

    let resize = window_event_listener(leptos::ev::resize, move |_| {
        if let Some(existing) = instance.get_value() {
            call_chart_method(&existing, "resize", &[]);
        }
        // A new width re-labels the strip; the same width leaves the
        // option alone.
        if let Some(width) = container
            .get()
            .and_then(|el| el.dyn_ref::<web_sys::HtmlElement>().map(container_width))
            .filter(|width| {
                resized_width
                    .get()
                    .is_some_and(|before| (before - width).abs() > 0.5)
            })
        {
            resized_width.set(Some(width));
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

thread_local! {
    static SPARKLINES: RefCell<HashMap<(String, Role), (f64, GrowHistory)>> = RefCell::new(HashMap::new());
}
const SPARKLINE_TTL_MS: f64 = 60_000.0;

fn cached_sparkline(key: &(String, Role)) -> Option<GrowHistory> {
    SPARKLINES.with(|cache| {
        cache
            .borrow()
            .get(key)
            .filter(|(loaded_at, _)| js_sys::Date::now() - loaded_at < SPARKLINE_TTL_MS)
            .map(|(_, chart)| chart.clone())
    })
}

#[cfg(all(test, target_arch = "wasm32"))]
pub fn forget_sparklines() {
    SPARKLINES.with(|cache| cache.borrow_mut().clear());
}

fn remember_sparkline(key: (String, Role), chart: GrowHistory) {
    SPARKLINES.with(|cache| {
        cache.borrow_mut().insert(key, (js_sys::Date::now(), chart));
    });
}

/// One grow's day sparkline (D199; since D202 it rides a running
/// grow's card on the Grows page): the Day mean line of the role's
/// day history, the Reference reading's mean beside it and a hairline
/// Day/Night strip under it, mounted through the same path as the big
/// charts and hovering through the same tooltip. An optional caption
/// (the role's tile label) sits above the picture. The history is
/// fetched once when the component mounts; while the fetch is in
/// flight the tile holds the mounted height so a row of sparklines
/// keeps the card's layout, and a failed or empty fetch renders
/// nothing at all — caption included — so a grow with nothing bound
/// shows no row. Live pushes leave the picture alone.
#[component]
#[allow(clippy::must_use_candidate)] // #[component] macro drops #[must_use]; see docs/DECISIONS.md
pub(crate) fn Sparkline(
    grow_id: String,
    role: Role,
    /// The uppercase micro-label above the picture, when the sparkline
    /// sits somewhere without a tile of its own.
    #[prop(optional)]
    caption: Option<String>,
) -> impl IntoView {
    let i18n = use_i18n();
    let units = crate::presentation_units();
    let container = NodeRef::<leptos::html::Div>::new();
    let instance = StoredValue::new_local(None::<JsValue>);
    let history = RwSignal::new(None::<GrowHistory>);
    // A fetch that failed, as opposed to one still in flight: the
    // tile holds its height only for the latter.
    let failed = RwSignal::new(false);
    Effect::new(move |_| {
        let key = (grow_id.clone(), role);
        if let Some(chart) = cached_sparkline(&key) {
            history.set(Some(chart));
            return;
        }
        let path = format!(
            "api/grows/{grow_id}/history?role={}&window=day",
            role.label()
        );
        wasm_bindgen_futures::spawn_local(async move {
            match get::<GrowHistory>(i18n, &path).await {
                Ok(chart) => {
                    remember_sparkline(key, chart.clone());
                    history.set(Some(chart));
                }
                Err(_) => failed.set(true),
            }
        });
    });
    Effect::new(move |_| {
        let Some(chart) = history.get() else { return };
        let Some(el) = container.get() else { return };
        let locale = i18n.get_locale();
        let decimal_style = crate::decimal_style(locale);
        let system = units.get();
        let unit = chart.role.spec().unit;
        let format_reading = move |value, style| unit.format(value, system, style);
        let look = ChartLook::resolve();
        let option = chart_option::sparkline_option(&chart, &look, locale);
        let tooltip_html = tooltip_closure(
            format_reading,
            decimal_style,
            chart_option::strip_pieces(&chart),
            ChartWords::for_locale(locale),
        )
        .into_js_value();
        let strip_painter = strip_render_item(&look, locale).into_js_value();
        mount_chart(
            instance,
            el.as_ref(),
            &option,
            None,
            &tooltip_html,
            &strip_painter,
            &format!("{} sparkline", chart.role.label()),
        );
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
    view! {
        {move || {
            match history.get() {
                Some(chart) if chart_option::sparkline_is_empty(&chart) => ().into_any(),
                // A failed fetch, like an empty one, leaves no tile.
                None if failed.get() => ().into_any(),
                // In flight: a blank tile of the mounted height (the
                // caption line over the picture), so a row of these
                // keeps the card's layout until the pictures arrive and
                // falls back only when every tile came back empty.
                None => view! { <div class="h-[3.5rem]" /> }.into_any(),
                Some(_) => view! {
                    // min-w-0: a grid cell may shrink below its
                    // content, and ECharts pins the picture's
                    // last width on its own root — without it a
                    // card could never narrow after a sparkline
                    // had drawn (the resize handler re-measures
                    // the still-wide cell).
                    <div class="w-full min-w-0">
                        {caption.clone().map(|caption| {
                            view! {
                                <span class="block text-xs uppercase tracking-wide text-base-content/70">
                                    {caption}
                                </span>
                            }
                        })}
                        <div node_ref=container class="h-10 w-full" />
                    </div>
                }
                .into_any(),
            }
        }}
    }
}

/// The connect-group id the section's history charts share: hovering
/// any chart moves the axis pointer and shows the role-scoped tooltip
/// on every chart in the group at the same timestamp. The shared
/// y-label gutter the option builder emits keeps the pixel broadcast
/// aligned across the plots.
/// The Light Cycle editor's preview (D201): one phase's planned day
/// from the draft, rebuilt as the grower types.
#[component]
pub(crate) fn LightPreview(
    cycle: Memo<leaflog_core::light_cycle::LightCycle>,
    phase: Phase,
    photoperiod: Signal<leaflog_core::grows::PhotoperiodType>,
    label: String,
) -> impl IntoView {
    let i18n = use_i18n();
    let units = crate::presentation_units();
    let container = NodeRef::<leptos::html::Div>::new();
    let instance = StoredValue::new_local(None::<JsValue>);
    let intervals = Memo::new(move |_| {
        leaflog_core::light_cycle::day_light_intervals(
            &cycle.get(),
            phase,
            photoperiod.get(),
            local_midnight(),
        )
    });
    Effect::new(move |_| {
        let intervals = intervals.get();
        let Some(el) = container.get() else { return };
        let locale = i18n.get_locale();
        let decimal_style = crate::decimal_style(locale);
        let system = units.get();
        let unit = Role::Light.spec().unit;
        let format_reading = move |value, style| unit.format(value, system, style);
        let chart = preview_history(&intervals);
        let look = ChartLook::resolve();
        let option = chart_option::light_preview_option(&chart, &look);
        let tooltip_html = tooltip_closure(
            format_reading,
            decimal_style,
            chart_option::strip_pieces(&chart),
            ChartWords::for_locale(locale),
        )
        .into_js_value();
        let strip_painter = strip_render_item(&look, locale).into_js_value();
        mount_chart(
            instance,
            el.as_ref(),
            &option,
            None,
            &tooltip_html,
            &strip_painter,
            &label,
        );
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
    view! {
        {move || {
            (!intervals.get().is_empty())
                .then(|| view! { <div node_ref=container class="h-10 w-full mt-1" /> })
        }}
    }
}

/// The synthetic history of a planned day: the staircase points the
/// step line holds ("end"), the same intervals as the strip's pieces.
fn preview_history(intervals: &[(i64, i64, bool)]) -> GrowHistory {
    let from = intervals.first().map_or_else(String::new, |interval| {
        leaflog_core::chart::format_epoch(interval.0)
    });
    let to = intervals.last().map_or_else(String::new, |interval| {
        leaflog_core::chart::format_epoch(interval.1)
    });
    let points = intervals
        .iter()
        .map(|interval| leaflog_core::chart::SeriesPoint {
            at: leaflog_core::chart::format_epoch(interval.0),
            value: if interval.2 { 100.0 } else { 0.0 },
            source: leaflog_core::chart::PointSource::Derived,
        })
        .chain(
            intervals
                .last()
                .map(|interval| leaflog_core::chart::SeriesPoint {
                    at: leaflog_core::chart::format_epoch(interval.1),
                    value: if interval.2 { 100.0 } else { 0.0 },
                    source: leaflog_core::chart::PointSource::Derived,
                }),
        )
        .collect();
    let light = intervals
        .iter()
        .map(|interval| leaflog_core::light_timeline::LightInterval {
            start: leaflog_core::chart::format_epoch(interval.0),
            end: leaflog_core::chart::format_epoch(interval.1),
            on: interval.2,
        })
        .collect();
    GrowHistory {
        role: Role::Light,
        window: leaflog_core::chart::ChartWindow::Day,
        series: leaflog_core::chart::ChartSeries { from, to, points },
        mean: leaflog_core::chart::ChartSeries::default(),
        compare: None,
        compare_mean: leaflog_core::chart::ChartSeries::default(),
        reference: None,
        bands: Vec::new(),
        markers: Vec::new(),
        light,
        degraded: false,
        bound: true,
    }
}

/// The browser's local midnight as epoch seconds: the preview's day
/// starts where the grower's does.
#[allow(clippy::cast_possible_truncation)] // epoch seconds fit an i64; see docs/DECISIONS.md
fn local_midnight() -> i64 {
    let now = js_sys::Date::new_0();
    now.set_hours(0);
    now.set_minutes(0);
    now.set_seconds(0);
    now.set_milliseconds(0);
    (now.get_time() / 1000.0) as i64
}

const CONNECT_GROUP: &str = "leaflog-env-history";

/// Joins a mounted chart instance to the section's connect group: the
/// instance's `group` property names it, and `echarts.connect`
/// registers the group so hover actions broadcast.
fn join_connect_group(instance: &JsValue) {
    let Some(echarts) = echarts_global() else {
        return;
    };
    let group = JsValue::from_str(CONNECT_GROUP);
    let _ = Reflect::set(instance, &JsValue::from_str("group"), &group);
    let Some(connect) = Reflect::get(&echarts, &JsValue::from_str("connect"))
        .ok()
        .and_then(|value| value.dyn_into::<Function>().ok())
    else {
        return;
    };
    let _ = connect.call1(&echarts, &group);
}

/// The one mount path of every chart (ADR 0001): the option becomes
/// plain JS objects, the formatter closures attach, and an existing
/// instance takes `setOption` (after its strip is emptied) while a fresh
/// container gets the SVG renderer and a labelled svg root. Returns the
/// instance, or `None`
/// when the option failed to serialize or the bundle's `window.echarts`
/// is missing. `axis_labels` is the reading axis's label closure; a
/// chart without an axis passes `None`.
fn mount_chart(
    instance: StoredValue<Option<JsValue>, leptos::reactive::owner::LocalStorage>,
    el: &JsValue,
    option: &serde_json::Value,
    axis_labels: Option<&JsValue>,
    tooltip_html: &JsValue,
    strip_painter: &JsValue,
    label: &str,
) -> Option<JsValue> {
    // serde_wasm_bindgen's default maps `serde_json::Value::Object`
    // through `serialize_map`, which produces a JS `Map` — and
    // `setOption` reads plain objects only, so a Map option renders
    // an empty chart. Maps become objects here; the tuple points
    // stay `[epoch_ms, value]` arrays.
    let serializer = serde_wasm_bindgen::Serializer::new().serialize_maps_as_objects(true);
    let Ok(option_js) = option.serialize(&serializer) else {
        return None;
    };
    attach_formatters(&option_js, axis_labels, tooltip_html);
    attach_render_item(&option_js, strip_painter);
    let mounted = if let Some(existing) = instance.get_value() {
        // The strip empties before the option replaces it: ECharts keeps
        // a stale block of a custom series that shrank under
        // setOption(notMerge) (D198).
        let clear =
            serde_json::json!({ "series": [{ "id": SeriesName::Strip.wire(), "data": [] }] });
        if let Ok(clear_js) = clear.serialize(&serializer) {
            call_chart_method(&existing, "setOption", &[&clear_js]);
        }
        existing
    } else {
        let echarts = echarts_global()?;
        let mounted = init_svg_chart(&echarts, el);
        instance.set_value(Some(mounted.clone()));
        label_svg_root(el, label);
        mounted
    };
    call_chart_method(
        &mounted,
        "setOption",
        &[&option_js, &JsValue::from_bool(true)],
    );
    Some(mounted)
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

/// Attaches the wasm formatter closures: the hover tooltip and, when
/// the chart has a reading axis, that axis's label renderer (the
/// first of the two y axes the builders emit; the strip axis stays
/// bare). The builder pre-creates the `axisLabel` and `tooltip`
/// targets, so a missing path would mean the builder seam broke; the
/// skip just leaves `ECharts`'s default formatting.
fn attach_formatters(option: &JsValue, axis_labels: Option<&JsValue>, tooltip_html: &JsValue) {
    let reading_axis = Reflect::get(option, &JsValue::from_str("yAxis"))
        .ok()
        .and_then(|axes| axes.dyn_into::<js_sys::Array>().ok())
        .map(|axes| axes.get(0));
    if let (Some(y_axis), Some(axis_labels)) = (reading_axis, axis_labels) {
        set_child_property(&y_axis, "axisLabel", "formatter", axis_labels);
    }
    set_child_property(option, "tooltip", "formatter", tooltip_html);
}

fn container_width(el: &web_sys::HtmlElement) -> f64 {
    f64::from(el.offset_width())
}

/// Hands the strip's `renderItem` to the custom series the builder
/// emitted (`id` "Strip"); a missing series (no light timeline) or a
/// failed lookup simply leaves the strip undrawn.
fn attach_render_item(option: &JsValue, render_item: &JsValue) {
    let series = Reflect::get(option, &JsValue::from_str("series"))
        .ok()
        .and_then(|series| series.dyn_into::<js_sys::Array>().ok());
    let Some(series) = series else { return };
    for index in 0..series.length() {
        {
            let candidate = series.get(index);
            let id = Reflect::get(&candidate, &JsValue::from_str("id"))
                .ok()
                .and_then(|id| id.as_string());
            if id.as_deref() == Some(chart_option::SeriesName::Strip.wire()) {
                let _ = Reflect::set(&candidate, &JsValue::from_str("renderItem"), render_item);
            }
        }
    }
}

/// The strip's painter: one row `[start_ms, end_ms, on, labelled]`
/// becomes a group of a Night rectangle (Day blocks stay transparent)
/// and, when flagged, the block's word centred in it. `api.coord`
/// maps the row's time edges and the strip's 0..1 range to pixels.
fn strip_render_item(
    look: &ChartLook,
    locale: Locale,
) -> Closure<dyn Fn(JsValue, JsValue) -> JsValue> {
    let night_fill = look.strip.clone();
    let ink = look.ink.clone();
    let day_word = ChartWords::for_locale(locale).day;
    let night_word = ChartWords::for_locale(locale).night;
    Closure::new(move |_params: JsValue, api: JsValue| -> JsValue {
        let value = |dim: f64| -> f64 {
            Reflect::get(&api, &JsValue::from_str("value"))
                .ok()
                .and_then(|value| value.dyn_into::<Function>().ok())
                .and_then(|value| value.call1(&api, &JsValue::from_f64(dim)).ok())
                .and_then(|value| value.as_f64())
                .unwrap_or(0.0)
        };
        let coord = |x: f64, y: f64| -> Option<(f64, f64)> {
            let point = js_sys::Array::of2(&JsValue::from_f64(x), &JsValue::from_f64(y));
            let called = Reflect::get(&api, &JsValue::from_str("coord"))
                .ok()
                .and_then(|coord| coord.dyn_into::<Function>().ok())?
                .call1(&api, &point)
                .ok()?;
            let pair = called.dyn_into::<js_sys::Array>().ok()?;
            Some((pair.get(0).as_f64()?, pair.get(1).as_f64()?))
        };
        let (start, end, on, labelled) =
            (value(0.0), value(1.0), value(2.0) > 0.5, value(3.0) > 0.5);
        let Some((left, bottom)) = coord(start, 0.0) else {
            return JsValue::NULL;
        };
        let Some((right, top)) = coord(end, 1.0) else {
            return JsValue::NULL;
        };
        let (x, y) = (left, top);
        let (width, height) = (right - left, bottom - top);
        let mut children: Vec<serde_json::Value> = Vec::new();
        if !on {
            children.push(serde_json::json!({
                "type": "rect",
                "shape": { "x": x, "y": y, "width": width, "height": height },
                "style": { "fill": night_fill },
            }));
        }
        if labelled {
            children.push(serde_json::json!({
                "type": "text",
                "style": {
                    "x": x + width / 2.0,
                    "y": y + height / 2.0,
                    "text": if on { day_word.as_str() } else { night_word.as_str() },
                    "fill": ink,
                    "fontSize": chart_option::STRIP_FONT_PX,
                    "fontFamily": "sans-serif",
                    "align": "center",
                    "verticalAlign": "middle",
                },
            }));
        }
        serde_json::json!({ "type": "group", "children": children })
            .serialize(&serde_wasm_bindgen::Serializer::new().serialize_maps_as_objects(true))
            .unwrap_or(JsValue::NULL)
    })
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

/// The hover tooltip closure: a stamp line, then one line per series
/// entry, joined with line breaks. With the axis trigger `ECharts`
/// passes an array of series entries; the series data are
/// `[epoch ms, value]` pairs and every builder series carries its wire
/// id. [`render_tooltip`] lays the lines out.
fn tooltip_closure(
    format_value: impl Fn(f64, DecimalStyle) -> String + Copy + 'static,
    style: DecimalStyle,
    pieces: Vec<StripPiece>,
    words: ChartWords,
) -> Closure<dyn Fn(JsValue, JsValue, JsValue) -> JsValue> {
    Closure::new(
        move |params: JsValue, _ticket: JsValue, _callback: JsValue| {
            let mut entries: Vec<TooltipEntry> = Vec::new();
            let mut at_ms: Option<f64> = None;
            if let Ok(list) = params.dyn_into::<js_sys::Array>() {
                list.for_each(&mut |entry: JsValue, _index, _array| {
                    if at_ms.is_none() {
                        at_ms = Reflect::get(&entry, &JsValue::from_str("axisValue"))
                            .ok()
                            .and_then(|value| value.as_f64());
                    }
                    if let Some(parsed) = tooltip_entry(&entry) {
                        entries.push(parsed);
                    }
                });
            }
            let hovered = at_ms.and_then(|at| chart_option::lights_on_at(&pieces, at));
            JsValue::from_str(&render_tooltip(
                &entries,
                at_ms,
                hovered,
                &words,
                format_value,
                style,
            ))
        },
    )
}

/// The catalogue name of a pair's side, when the entry carries one;
/// the sensor lines carry their wire token, which says nothing.
fn side(entry: &TooltipEntry) -> Option<&str> {
    entry
        .name
        .as_deref()
        .filter(|name| !name.is_empty() && SeriesName::from_wire(name).is_none())
}

/// One tooltip entry: its `[epoch ms, value]` pair and wire id.
/// Entries without a usable pair drop out.
fn tooltip_entry(entry: &JsValue) -> Option<TooltipEntry> {
    let value = Reflect::get(entry, &JsValue::from_str("value")).ok()?;
    let pair = value.dyn_into::<js_sys::Array>().ok()?;
    let at = pair.get(0).as_f64()?;
    let reading = pair.get(1).as_f64()?;
    let text = |key: &str| {
        Reflect::get(entry, &JsValue::from_str(key))
            .ok()
            .and_then(|value| value.as_string())
    };
    Some(TooltipEntry {
        series: text("seriesId")
            .or_else(|| text("seriesName"))
            .as_deref()
            .and_then(SeriesName::from_wire),
        name: text("seriesName"),
        event: text("name"),
        at,
        reading,
    })
}

/// Lays the tooltip out (D193, D197, D198): the hovered time with its
/// Day/Night word when the chart has a light timeline; then per entry
/// the tent reading's mean and raw lines, the Reference reading's lines
/// under its catalogue name, the pair's `Input: 6.3` lines (the stamp
/// heads the tooltip now), and the bare event word for a marker tick —
/// its y position is placement geometry, not a reading.
#[must_use]
pub fn render_tooltip(
    entries: &[TooltipEntry],
    at_ms: Option<f64>,
    lights_on: Option<bool>,
    words: &ChartWords,
    format_value: impl Fn(f64, DecimalStyle) -> String,
    style: DecimalStyle,
) -> String {
    let mut lines: Vec<String> = Vec::new();
    if let Some(at) = at_ms {
        let stamp = utc_minutes(at);
        lines.push(match lights_on {
            Some(true) => format!("{stamp} — {}", words.day),
            Some(false) => format!("{stamp} — {}", words.night),
            None => stamp,
        });
    }
    // The main line first, its raw line under it; the reference pair
    // after the tent's; everything else in encounter order.
    let order = |entry: &TooltipEntry| match entry.series {
        Some(SeriesName::Readings) => 0,
        Some(SeriesName::ReadingsRaw) => 1,
        Some(SeriesName::Compare) => 2,
        Some(SeriesName::CompareRaw) => 3,
        Some(SeriesName::Reference) => 4,
        Some(SeriesName::ReferenceRaw) => 5,
        Some(SeriesName::Events) | None => 6,
        Some(SeriesName::Strip) => 7,
    };
    let mut entries: Vec<&TooltipEntry> = entries.iter().collect();
    entries.sort_by_key(|entry| order(entry));
    for entry in entries {
        let reading = format_value(entry.reading, style);
        let worded = |word: &str| {
            Some(side(entry).map_or_else(
                || format!("{word} {reading}"),
                |side| format!("{side} · {word} {reading}"),
            ))
        };
        let line = match entry.series {
            Some(SeriesName::Readings | SeriesName::Compare) => worded(&words.mean),
            Some(SeriesName::ReadingsRaw | SeriesName::CompareRaw) => worded(&words.raw),
            Some(SeriesName::Reference) => entry
                .name
                .as_deref()
                .filter(|name| !name.is_empty())
                .map(|name| format!("{name}: {} {reading}", words.mean)),
            Some(SeriesName::ReferenceRaw) => entry
                .name
                .as_deref()
                .filter(|name| !name.is_empty())
                .map(|name| format!("{name}: {} {reading}", words.raw)),
            Some(SeriesName::Events) => Some(
                entry
                    .event
                    .clone()
                    .filter(|event| !event.is_empty())
                    .unwrap_or_else(|| "Event".to_owned()),
            ),
            Some(SeriesName::Strip) => None,
            None => Some(
                entry
                    .name
                    .as_deref()
                    .filter(|name| !name.is_empty())
                    .map_or_else(|| reading.clone(), |name| format!("{name}: {reading}")),
            ),
        };
        lines.extend(line);
    }
    lines.join("<br/>")
}

/// Formats an epoch-ms tooltip timestamp: `2026-11-16 14:03 UTC`.
#[must_use]
fn utc_minutes(epoch_ms: f64) -> String {
    leaflog_core::chart::utc_minute_stamp(epoch_ms).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::utc_minutes;
    use super::{TooltipEntry, render_tooltip};
    use crate::chart_option::{ChartWords, SeriesName};
    use crate::i18n::Locale;
    use leaflog_core::format::DecimalStyle;

    fn entry(series: Option<&str>, name: Option<&str>, reading: f64) -> TooltipEntry {
        TooltipEntry {
            series: series.and_then(SeriesName::from_wire),
            name: name.map(str::to_owned),
            event: None,
            at: 1_794_787_400_000.0,
            reading,
        }
    }

    fn format_value(value: f64, _style: DecimalStyle) -> String {
        format!("{value} °C")
    }

    #[test]
    fn tooltip_routes_by_wire_series_id() {
        let words = ChartWords::for_locale(Locale::en);
        let style = DecimalStyle::Dot;
        let stamp = "2026-11-16 00:03 UTC";
        // Tent mean and raw under one stamp; no light timeline: no word.
        let text = render_tooltip(
            &[
                entry(Some("Readings raw"), Some("Readings raw"), 21.6),
                entry(Some("Readings"), Some("Readings"), 21.3),
            ],
            Some(1_794_787_400_000.0),
            None,
            &words,
            format_value,
            style,
        );
        assert_eq!(text, format!("{stamp}<br/>mean 21.3 °C<br/>raw 21.6 °C"));
        assert_eq!(words.day, "Day");
        assert_eq!(words.night, "Night");
        assert_eq!(ChartWords::for_locale(Locale::de).mean, "Mittel");
        assert_eq!(ChartWords::for_locale(Locale::de).raw, "Rohwert");
    }

    #[test]
    fn the_stamp_carries_the_day_or_night_word_and_the_reference_its_name() {
        let words = ChartWords::for_locale(Locale::en);
        let style = DecimalStyle::Dot;
        let text = render_tooltip(
            &[
                entry(Some("Readings raw"), Some("Readings raw"), 21.6),
                entry(Some("Readings"), Some("Readings"), 21.3),
                entry(Some("Reference raw"), Some("Temperature · reference"), 17.9),
                entry(Some("Reference"), Some("Temperature · reference"), 18.1),
            ],
            Some(1_794_787_400_000.0),
            Some(false),
            &words,
            format_value,
            style,
        );
        assert_eq!(
            text,
            "2026-11-16 00:03 UTC — Night<br/>mean 21.3 °C<br/>raw 21.6 °C<br/>\
             Temperature · reference: mean 18.1 °C<br/>Temperature · reference: raw 17.9 °C"
        );
        let day = render_tooltip(
            &[entry(Some("Readings"), Some("Readings"), 21.3)],
            Some(1_794_787_400_000.0),
            Some(true),
            &words,
            format_value,
            style,
        );
        assert!(day.starts_with("2026-11-16 00:03 UTC — Day<br/>"));
    }

    #[test]
    fn pairs_events_and_the_strip_keep_their_own_shapes() {
        let words = ChartWords::for_locale(Locale::en);
        let style = DecimalStyle::Dot;
        let mut tick = entry(Some("Events"), Some("Events"), 0.0);
        tick.event = Some("Water".to_owned());
        let text = render_tooltip(
            &[
                entry(Some("Readings raw"), Some("Input"), 6.3),
                entry(Some("Readings"), Some("Input"), 6.2),
                entry(Some("Compare raw"), Some("Runoff"), 6.9),
                entry(Some("Events"), Some("Events"), 0.0),
                tick,
                entry(Some("Strip"), Some("Strip"), 1.0),
            ],
            Some(1_794_787_400_000.0),
            Some(true),
            &words,
            format_value,
            style,
        );
        assert_eq!(
            text,
            "2026-11-16 00:03 UTC — Day<br/>Input · mean 6.2 °C<br/>Input · raw 6.3 °C<br/>Runoff · raw 6.9 °C<br/>Event<br/>Water"
        );
        assert_eq!(
            render_tooltip(&[], None, None, &words, format_value, style),
            ""
        );
        assert_eq!(
            render_tooltip(
                &[entry(None, None, 6.3)],
                None,
                None,
                &words,
                format_value,
                style
            ),
            "6.3 °C"
        );
    }

    #[test]
    fn the_stamp_is_utc_to_the_minute() {
        assert_eq!(utc_minutes(1_794_787_400_000.0), "2026-11-16 00:03 UTC");
    }
}

#[cfg(test)]
mod preview_tests {
    use super::preview_history;

    #[test]
    fn the_staircase_ends_on_the_last_interval_so_the_line_reaches_the_edge() {
        let midnight = 1_793_827_200; // 2026-11-05T00:00:00Z
        let hour = 3_600;
        let chart = preview_history(&[
            (midnight, midnight + 6 * hour, false),
            (midnight + 6 * hour, midnight + 24 * hour, true),
        ]);
        let values: Vec<f64> = chart
            .series
            .points
            .iter()
            .map(|point| point.value)
            .collect();
        assert_eq!(values, [0.0, 100.0, 100.0]);
        assert_eq!(
            chart.series.points.last().map(|point| point.at.clone()),
            Some(chart.series.to.clone())
        );
        let lit_all_day = preview_history(&[(midnight, midnight + 24 * hour, true)]);
        assert_eq!(lit_all_day.series.points.len(), 2);
        assert_eq!(preview_history(&[]).series.points.len(), 0);
    }
}
