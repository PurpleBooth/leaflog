//! Environment, lamp and coach dashboard tiles (M7).

use crate::ErrorIf;
use crate::api::{ApiFailure, CoachTip, TipCode};
use crate::i18n::{Locale, t, t_string, td_string, use_i18n};
use crate::labels;
use crate::live::{dead_entity, tile_class};
use crate::loader::{Loader, get};
use crate::ui;
use leaflog_core::Phase;
use leaflog_core::role::Role;
use leaflog_core::units::ReadingUnit;
use leptos::prelude::*;
use serde::Deserialize;

/// One binding's drift status.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct BindingStatus {
    /// Binding role.
    pub role: Role,
    /// Bound entity id.
    pub entity_id: String,
    /// Whether the entity currently reports data.
    pub available: bool,
}

/// The env snapshot from /api/grows/{id}/env.
#[derive(Debug, Clone, Deserialize)]
pub struct EnvSnapshot {
    /// Per-binding drift status (spec §4.1).
    pub bindings: Vec<BindingStatus>,
    /// The same status for every Reference reading (D196).
    #[serde(default)]
    pub references: Vec<BindingStatus>,
    /// Air temperature, °C.
    pub temperature_c: Option<f64>,
    /// Relative humidity, %.
    pub humidity_pct: Option<f64>,
    /// VPD, kPa.
    pub vpd_kpa: Option<f64>,
    /// VPD band for the phase.
    pub vpd_band: (f64, f64),
    /// RH window.
    pub rh_window: (f64, f64),
    /// Temperature thresholds; the live strip rechecks the streamed
    /// temperature against them.
    pub thresholds: Thresholds,
    /// Phase label (shown via coach; kept for future use)
    #[allow(dead_code)] // shown via coach; kept for future use
    pub phase: String,
    /// Whether temp is OK.
    pub temp_ok: Option<bool>,
    /// Whether humidity sits inside the RH window.
    pub humidity_ok: Option<bool>,
    /// Whether VPD is OK.
    pub vpd_ok: Option<bool>,
}

/// Temperature thresholds.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Thresholds {
    /// Floor, °C (see `thresholds` above).
    pub floor_c: f64,
    /// Ceiling, °C.
    pub ceiling_c: f64,
}

/// Lamp advice from /api/grows/{id}/lamp.
#[derive(Debug, Clone, Deserialize)]
pub struct LampAdvice {
    /// Height range, inches.
    pub height: HeightRange,
    /// Dim recommendation.
    pub dim_pct: Option<u8>,
    /// Why (English sentence assembly; kept as fallback).
    pub why: String,
    /// One stable wire code per sentence of [`LampAdvice::why`]; the
    /// catalog keys these (`env.lamp_*`), unknown codes fall back to
    /// the English `why`.
    pub why_codes: Vec<String>,
}

/// Height range.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct HeightRange {
    /// Min, inches.
    pub min_in: f64,
    /// Max, inches.
    pub max_in: f64,
}

/// Coach response from /api/grows/{id}/coach.
#[derive(Debug, Clone, Deserialize)]
pub struct CoachResponse {
    /// The phase the tips were computed for.
    pub phase: Phase,
    /// Tips.
    pub tips: Vec<CoachTip>,
    /// Equipment suggestions (will render as category chips).
    #[allow(dead_code)] // will render as category chips
    pub equipment_suggestions: Vec<String>,
    /// Light state the tips were computed for, so the frontend can
    /// localize the VPD lights-on/off wording.
    pub light_on: bool,
}

/// The lamp advice why-sentence, reassembled from the wire codes; an
/// unknown code falls back to the English assembly.
fn lamp_why(
    locale: Locale,
    advice: &LampAdvice,
    system: leaflog_core::units::UnitSystem,
) -> String {
    let rise = length_range(locale, system, 2.0, 4.0);
    let step = leaflog_core::units::length_preferred(
        leaflog_core::units::inches_to_cm(2.0),
        system,
        crate::decimal_style(locale),
    );
    let mut out = String::new();
    for code in &advice.why_codes {
        let line = match code.as_str() {
            "dimmed_closer" => td_string!(locale, env.lamp_dimmed_closer).to_owned(),
            "canopy_hot_dim" => {
                td_string!(locale, env.lamp_canopy_hot_dim, distance = step.as_str()).into_owned()
            }
            "canopy_hot_raise" => {
                td_string!(locale, env.lamp_canopy_hot_raise, distance = step.as_str()).into_owned()
            }
            "stretch_raise" => {
                td_string!(locale, env.lamp_stretch_raise, distance = rise.as_str()).into_owned()
            }
            "stress_dim" => td_string!(locale, env.lamp_stress_dim).to_owned(),
            "stress_raise" => {
                td_string!(locale, env.lamp_stress_raise, distance = rise.as_str()).into_owned()
            }
            "light_sensitive" => td_string!(locale, env.lamp_light_sensitive).to_owned(),
            "light_tolerant" => td_string!(locale, env.lamp_light_tolerant).to_owned(),
            // Unknown wire code: keep the backend's English assembly.
            _ => return advice.why.clone(),
        };
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(&line);
    }
    out
}

fn length_range(
    locale: Locale,
    system: leaflog_core::units::UnitSystem,
    min_in: f64,
    max_in: f64,
) -> String {
    let unit = leaflog_core::units::Measure::Length;
    let rounded = |value| {
        leaflog_core::format::format_decimal(
            unit.display_value(leaflog_core::units::inches_to_cm(value), system),
            0,
            crate::decimal_style(locale),
        )
    };
    format!(
        "{}–{} {}",
        rounded(min_in),
        rounded(max_in),
        unit.symbol(system)
    )
}

/// One coach tip's lines from the catalogue, keyed by the tip's code
/// (D195). A parameter the response does not carry (older responses,
/// e2e mocks) falls back to the value the frontend computed itself
/// before the wire carried parameters.
fn coach_tip_lines(
    locale: Locale,
    phase: Phase,
    tip: &CoachTip,
    light_on: bool,
    system: leaflog_core::units::UnitSystem,
) -> (String, String) {
    let params = tip.params;
    match tip.code {
        TipCode::VpdBand => {
            let band = leaflog_core::env::vpd_band(phase);
            let min = params.vpd_min_kpa.unwrap_or(band.0);
            let max = params.vpd_max_kpa.unwrap_or(band.1);
            let state = if light_on {
                td_string!(locale, env.tip.vpd_when_on).to_owned()
            } else {
                td_string!(locale, env.tip.vpd_when_off).to_owned()
            };
            let title = format!(
                "{}{}",
                td_string!(
                    locale,
                    env.tip.vpd_band,
                    min = format!("{min:.1}"),
                    max = format!("{max:.1}")
                ),
                state
            );
            // The VPD tip's why sentence is gone (D137): the title
            // carries the whole message, so no why line renders.
            (title, String::new())
        }
        TipCode::CocoFertigate => (
            td_string!(locale, env.tip.coco_fertigate).to_owned(),
            td_string!(locale, env.tip.coco_fertigate_why).to_owned(),
        ),
        TipCode::CocoRunoffEc => (
            td_string!(locale, env.tip.coco_runoff_ec).to_owned(),
            td_string!(locale, env.tip.coco_runoff_ec_why).to_owned(),
        ),
        TipCode::HydroReservoir => (
            td_string!(locale, env.tip.hydro_reservoir).to_owned(),
            td_string!(locale, env.tip.hydro_reservoir_why).to_owned(),
        ),
        TipCode::SoilWetDry => (
            td_string!(
                locale,
                env.tip.soil_wet_dry,
                distance = length_range(
                    locale,
                    system,
                    params.length_min_in.unwrap_or(1.0),
                    params.length_max_in.unwrap_or(2.0)
                )
            )
            .into_owned(),
            String::new(),
        ),
        TipCode::FlowerLateRh => (
            td_string!(locale, env.tip.flower_late_rh).to_owned(),
            td_string!(locale, env.tip.flower_late_rh_why).to_owned(),
        ),
        TipCode::FlowerStretch => (
            td_string!(
                locale,
                env.tip.flower_stretch,
                distance = length_range(
                    locale,
                    system,
                    params.length_min_in.unwrap_or(2.0),
                    params.length_max_in.unwrap_or(4.0)
                )
            )
            .into_owned(),
            td_string!(locale, env.tip.flower_stretch_why).to_owned(),
        ),
        TipCode::SeedlingRh => (
            td_string!(locale, env.tip.seedling_rh).to_owned(),
            td_string!(locale, env.tip.seedling_rh_why).to_owned(),
        ),
        TipCode::DryingConditions => (
            td_string!(
                locale,
                env.tip.drying_conditions,
                temperature = temperature_range(
                    locale,
                    system,
                    params.temp_min_c.unwrap_or(15.6),
                    params.temp_max_c.unwrap_or(20.0)
                )
            )
            .into_owned(),
            td_string!(locale, env.tip.drying_conditions_why).to_owned(),
        ),
        TipCode::CuringJars => (
            td_string!(locale, env.tip.curing_jars).to_owned(),
            td_string!(locale, env.tip.curing_jars_why).to_owned(),
        ),
    }
}

fn temperature_range(
    locale: Locale,
    system: leaflog_core::units::UnitSystem,
    min_c: f64,
    max_c: f64,
) -> String {
    let rounded = |celsius| {
        leaflog_core::format::format_decimal(
            leaflog_core::units::temperature_value(celsius, system),
            0,
            crate::decimal_style(locale),
        )
    };
    format!(
        "{}–{} {}",
        rounded(min_c),
        rounded(max_c),
        leaflog_core::units::temperature_symbol(system)
    )
}

/// The phase coach card: the heading names the phase and every tip
/// renders from the catalogue by its code (D195).
#[component]
#[allow(clippy::needless_pass_by_value)] // Leptos component prop contract; see docs/DECISIONS.md
pub fn CoachCard(coach: CoachResponse) -> impl IntoView {
    let i18n = use_i18n();
    let units = crate::presentation_units();
    move || {
        let locale = i18n.get_locale();
        let heading = labels::phase_label(locale, coach.phase);
        view! {
            <div class=ui::card()>
                <h4>{t_string!(i18n, env.coach_heading, phase = heading)}</h4>
                // Hairline dividers between tips: a loud
                // colored border per tip is chrome shouting
                // where quiet structure reads the list.
                <ul class="list-none m-0 p-0 divide-y divide-base-300">
                    {coach.tips.iter().map(|tip| {
                        let (title, why) =
                            coach_tip_lines(locale, coach.phase, tip, coach.light_on, units.get());
                        // Tips whose why sentence is gone
                        // (D137) render the title only —
                        // no empty paragraph gap.
                        let why_line = (!why.is_empty()).then(|| {
                            view! {
                                <p class="text-base-content/70 text-sm">{why}</p>
                            }
                        });
                        view! {
                            <li class="py-2 first:pt-0 last:pb-0">
                                <span>{title}</span>
                                {why_line}
                            </li>
                        }
                    }).collect::<Vec<_>>()}
                </ul>
            </div>
        }
    }
}

/// The combined env + lamp + coach dashboard for one grow.
/// One environment-strip tile: the uppercase micro-label, the big
/// value, an optional quiet band footnote, and the role's day
/// sparkline (D199). The tile is a wrapping flex row: the label and
/// the warning mark share the first line, and the value/band/sparkline
/// carry `w-full` to force their own lines. The caller decides the
/// tile recipe (plain [`ui::tile`] vs the live threshold colouring). A
/// dead binding renders a small warning mark beside the label (spec
/// §4.1's "no data, never in range", surfaced per tile since D146): the
/// mark is a link to the grow edit page — where the binding flow lives
/// — and its tooltip names the dead entity id, so the data the tile is
/// missing stays one hover away.
#[component]
#[allow(clippy::must_use_candidate)] // #[component] macro drops #[must_use]; see docs/DECISIONS.md
pub(crate) fn EnvTile(
    /// Full class list for the tile div (recipe + colouring).
    class: String,
    /// The uppercase micro-label caption.
    label: String,
    /// The merged or snapshot value, already formatted.
    value: String,
    /// Optional corridor footnote under the value (D136).
    #[prop(optional)]
    band: Option<String>,
    /// The dead binding's entity id, when this tile's role is bound
    /// but its entity currently reports no data. `None` renders no
    /// mark — always passed (the strip computes it per role).
    dead_entity: Option<String>,
    /// The role's live Reference reading, already formatted (D196);
    /// `None` when no reference is bound or it reports nothing.
    #[prop(optional_no_strip)]
    reference: Option<String>,
    /// Where the warning mark leads: the grow edit page, where the
    /// binding flow lives.
    edit_href: String,
    /// The grow whose day history the sparkline reads.
    grow_id: String,
    /// The quantity the tile shows; the sparkline's history role.
    role: Role,
) -> impl IntoView {
    let i18n = use_i18n();
    // The mark builds before the view: its accessible name needs the
    // localised hint with the entity id baked in, and the closure
    // clones what it captures so the outer render stays `FnMut`.
    let mark = dead_entity.map(|entity_id| {
        // The hint closes over its own clone of the id: two attribute
        // closures (title + aria-label) share one moved String.
        let hint_entity = entity_id.clone();
        view! {
            <a
                class="link dead-mark text-xs font-bold"
                title={move || t_string!(i18n, env.dead_binding_hint, entity = hint_entity.clone())}
                aria-label={move || t_string!(i18n, env.dead_binding_hint, entity = entity_id.clone())}
                href=edit_href
            >
                "⚠"
            </a>
        }
    });
    view! {
        <div class=class>
            <span class="text-xs uppercase tracking-wide text-base-content/70">{label}</span>
            {mark}
            <span class="w-full text-lg font-semibold">
                {value}
                {reference.map_or_else(
                    || ().into_any(),
                    |reference| {
                        view! { <span class="ml-1 text-xs font-normal text-base-content/70">{reference}</span> }
                            .into_any()
                    },
                )}
            </span>
            {band.map_or_else(
                || ().into_any(),
                |band| {
                    view! { <span class="w-full text-xs text-base-content/70">{band}</span> }
                        .into_any()
                },
            )}
            <crate::chart::Sparkline grow_id role />
        </div>
    }
}

/// The dashboard's three requests as one load cycle (D180).
#[derive(Debug, Clone)]
struct Dashboard {
    env: EnvSnapshot,
    lamp: LampAdvice,
    coach: CoachResponse,
}

#[component]
#[allow(clippy::too_many_lines)]
// declarative view code, not logic; see docs/DECISIONS.md
// Component prop; Leptos takes owned props.
#[allow(clippy::needless_pass_by_value)] // Leptos component prop contract; see docs/DECISIONS.md
pub fn EnvDashboard(grow_id: String) -> impl IntoView {
    let units = crate::presentation_units();
    let i18n = use_i18n();
    let id = grow_id.clone();
    let dashboard = Loader::new(i18n, move || {
        let id = id.clone();
        async move {
            let base = format!("api/grows/{id}");
            Ok::<_, ApiFailure>(Dashboard {
                env: get(i18n, &format!("{base}/env")).await?,
                lamp: get(i18n, &format!("{base}/lamp")).await?,
                coach: get(i18n, &format!("{base}/coach")).await?,
            })
        }
    });
    let data = dashboard.data();
    let env = Signal::derive(move || data.get().map(|current| current.env));
    let lamp = Signal::derive(move || data.get().map(|current| current.lamp));
    let coach = Signal::derive(move || data.get().map(|current| current.coach));
    let error = dashboard.error();
    // One EventSource per page: the env strip renders the streamed
    // values on top of the fetched snapshot (live values, ticket 02).
    let live = crate::live::subscribe_live();
    let edit_href = crate::route_href(&format!("/grows/{grow_id}/edit"));

    Effect::new(move |_| dashboard.load());

    view! {
        <div class="my-4 grid gap-4">
            <ErrorIf error />

            <div id="env-strip" class="grid gap-2 grid-cols-1 min-[360px]:grid-cols-2 lg:grid-cols-5">
                {move || {
                    let Some(e) = env.get() else { return Vec::<_>::new() };
                    // Streamed values override the snapshot's; without a
                    // live reading the backend values stand (live.rs).
                    // The tile colours read the same merged values, so
                    // they track the live stream too.
                    let v = crate::live::strip_values(&e, live.get().as_ref());
                    let style = crate::decimal_style(i18n.get_locale());
                    let temp_display = v.temperature_c
                        .map_or_else(|| "—".to_owned(), |value| leaflog_core::units::temp_preferred(value, units.get(), style));
                    let rh_display = v.humidity_pct
                        .map_or_else(|| "—".to_owned(), |value| ReadingUnit::Percent.format(value, units.get(), style));
                    let vpd_display = v.vpd_kpa
                        .map_or_else(|| "—".to_owned(), |value| ReadingUnit::Kilopascal.format(value, units.get(), style));
                    let co2_display = v.co2_ppm
                        .map_or_else(|| "—".to_owned(), |value| ReadingUnit::PartsPerMillion.format(value, units.get(), style));
                    let soil_display = v.soil_moisture_pct
                        .map_or_else(|| "—".to_owned(), |value| ReadingUnit::Percent.format(value, units.get(), style));
                    let temp_reference = v.temperature_reference_c
                        .map(|value| leaflog_core::units::temp_preferred(value, units.get(), style));
                    let rh_reference = v.humidity_reference_pct
                        .map(|value| ReadingUnit::Percent.format(value, units.get(), style));
                    let co2_reference = v.co2_reference_ppm
                        .map(|value| ReadingUnit::PartsPerMillion.format(value, units.get(), style));
                    let soil_reference = v.soil_moisture_reference_pct
                        .map(|value| ReadingUnit::Percent.format(value, units.get(), style));
                    // The colours come from the merged StripValues, not
                    // the page-load snapshot: a live push that crosses
                    // the threshold recolours the tile on the spot.
                    let temp_class = tile_class(v.temp_ok);
                    let humidity_class = tile_class(v.humidity_ok);
                    let vpd_class = tile_class(v.vpd_ok);
                    // Entity drift, per tile (spec §4.1, D146): a role
                    // whose bound entity is dead marks its own tile
                    // instead of a page-wide banner. VPD derives from
                    // temperature + humidity, so either of those marks
                    // explains its missing value; unbound roles are
                    // the not-measured card's word, not dead data.
                    let dead_temp = dead_entity(&e.bindings, Role::Temperature);
                    let dead_humidity = dead_entity(&e.bindings, Role::Humidity);
                    let dead_co2 = dead_entity(&e.bindings, Role::Co2);
                    let dead_soil = dead_entity(&e.bindings, Role::SoilMoisture);
                    // The phase's RH window rides under the LF reading
                    // the same way the VPD band rides under VPD (D136):
                    // one tile per quantity, the corridor as a footnote.
                    // No RH can satisfy the band at this temperature
                    // (cold room): a dash, not "0–0 %".
                    let rh_band = if leaflog_core::env::rh_window_is_empty(v.rh_window) {
                        "—".to_owned()
                    } else {
                        format!(
                            "{}{}–{} %",
                            t_string!(i18n, env.band_prefix),
                            leaflog_core::format::format_decimal(v.rh_window.0, 0, style),
                            leaflog_core::format::format_decimal(v.rh_window.1, 0, style)
                        )
                    };
                    let vpd_band = format!(
                        "{}{}–{}",
                        t_string!(i18n, env.band_prefix),
                        leaflog_core::format::format_decimal(e.vpd_band.0, 1, style),
                        leaflog_core::format::format_decimal(e.vpd_band.1, 1, style)
                    );
                    vec![
                        view! {
                            <EnvTile
                                class=temp_class.to_string()
                                label=t_string!(i18n, env.temp).into_owned()
                                value=temp_display
                                reference=temp_reference
                                dead_entity=dead_temp
                                edit_href=edit_href.clone()
                                grow_id=grow_id.clone()
                                role=Role::Temperature
                            />
                        }
                            .into_any(),
                        view! {
                            <EnvTile
                                class=humidity_class.to_string()
                                label=t_string!(i18n, env.rh).into_owned()
                                value=rh_display
                                reference=rh_reference
                                band=rh_band
                                dead_entity=dead_humidity
                                edit_href=edit_href.clone()
                                grow_id=grow_id.clone()
                                role=Role::Humidity
                            />
                        }
                            .into_any(),
                        view! {
                            <EnvTile
                                class=vpd_class.to_string()
                                label=t_string!(i18n, env.vpd_tile).into_owned()
                                value=vpd_display
                                band=vpd_band
                                dead_entity=None
                                edit_href=edit_href.clone()
                                grow_id=grow_id.clone()
                                role=Role::Vpd
                            />
                        }
                            .into_any(),
                        view! {
                            <EnvTile
                                class=format!("{} flex flex-wrap gap-x-1 gap-y-0.5", ui::tile())
                                label=t_string!(i18n, env.co2_tile).into_owned()
                                value=co2_display
                                reference=co2_reference
                                dead_entity=dead_co2
                                edit_href=edit_href.clone()
                                grow_id=grow_id.clone()
                                role=Role::Co2
                            />
                        }
                            .into_any(),
                        view! {
                            <EnvTile
                                class=format!("{} flex flex-wrap gap-x-1 gap-y-0.5", ui::tile())
                                label=t_string!(i18n, env.soil_tile).into_owned()
                                value=soil_display
                                reference=soil_reference
                                dead_entity=dead_soil
                                edit_href=edit_href.clone()
                                grow_id=grow_id.clone()
                                role=Role::SoilMoisture
                            />
                        }
                            .into_any(),
                    ]
                }}
            </div>

            // Lamp advice and phase coach pair on wide screens — two
            // cards with one short fact each stop wasting a full row
            // of whitespace each. Explicit base track, same reasoning
            // as the history grid in grows.rs.
            <div class=ui::CARD_GRID>
                {move || {
                    lamp.get().map(|advice| {
                        let locale = i18n.get_locale();
                        view! {
                            <div class=ui::card()>
                                <h4>{t!(i18n, env.lamp_height)}</h4>
                                <p>{t_string!(
                                    i18n,
                                    env.lamp_range,
                                    range = length_range(locale, units.get(), advice.height.min_in, advice.height.max_in),
                                )}</p>
                                {advice.dim_pct.map(|d| view! { <p class="text-base-content/70">{t_string!(i18n, env.dim_to, pct = d.to_string())}</p> })}
                                <p class="text-base-content/70 text-sm">{lamp_why(locale, &advice, units.get())}</p>
                            </div>
                        }
                    })
                }}

                {move || coach.get().map(|c| view! { <CoachCard coach=c /> })}
            </div>
        </div>
    }
}
