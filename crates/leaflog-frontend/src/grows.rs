//! Grows UI (spec §4.2, §4.3, §4.15): the Grows page — the app's home
//! (D202): grow list/creation, the history band and each grow's accuracy
//! and sparklines — and the grow detail page with the quick-add bar (D167),
//! the entry draft it opens (D178), the timeline, plant management and the
//! photo gallery (uploads ride the Foto form, D144).

use crate::phase_pick::{self, picker_phases};
use crate::quick_add::{QuickAddBar, QuickAddDialog, pickers};
use leaflog_core::Phase;
use leaflog_core::actions::{ActionDetails, ActionType, FactField, FactSpec, FactUnit, FactValue};
use leaflog_core::grows::{
    ActionEntry, ActionInput, Grow, GrowInput, GrowStatus, PhotoperiodType, Plant, PlantInput,
    Tolerance,
};
use leaflog_core::role::Role;
use leptos::prelude::*;
use leptos_router::components::A;
use leptos_router::hooks::use_params_map;
use wasm_bindgen::JsCast;

use crate::ErrorIf;
use crate::api::{self, ApiFailure};
use crate::chart::Sparkline;
use crate::entry_draft::EntryDraft;
use crate::env_section::{EnvironmentSection, LazyCharts};
use crate::feed::FeedSection;
use crate::gantt::GanttTimeline;
use crate::history::{BoundaryFacts, HistoryBand, HistoryReport, YieldAggregates};
use crate::i18n::{Locale, t, t_string, td_string, use_i18n};
use crate::labels;
use crate::last_used;
use crate::loader::{Loader, get};
use crate::non_empty;
use crate::onboarding::OnboardingWizard;
use crate::route_href;
use crate::schedules::ScheduleSummary;
use crate::ui;
use crate::ui::{CardTitle, Chip, EmptyState, Fact, FactGrid, UndoBanner};

/// The phase-picker form's element id; the quick-add dialog's Set-phase
/// entry moves focus here.
pub const PHASE_PICKER_ID: &str = "phase-picker";

/// The Grows page — the app's home since D202 (it absorbed the former
/// History page): the history summary band, one card per grow (running
/// grows carry their day sparklines, every grow its plan accuracy and
/// "start next run") and the yield aggregates below. Creating
/// a grow stays a header action; with no grows at all the page is the
/// onboarding wizard.
#[component]
#[allow(clippy::too_many_lines)] // declarative view code, not logic; see docs/DECISIONS.md
pub fn GrowsPage() -> impl IntoView {
    let i18n = use_i18n();
    // The grow list is the page's load; the history report rides beside
    // it through `side_get` (D193), so a failed report raises the banner
    // while the cards still render, and a failed list keeps its cards.
    let overview = Loader::new(i18n, move || get::<Vec<Grow>>(i18n, "api/grows"));
    let report = RwSignal::<Option<HistoryReport>>::new(None);
    let grows = Signal::derive(move || overview.data().get().unwrap_or_default());
    let history = Signal::derive(move || report.get().unwrap_or_default());
    let error = overview.error();
    let loading = Signal::derive(move || !overview.settled().get() || overview.busy().get());
    let form_open = RwSignal::<bool>::new(false);
    let draft = RwSignal::<GrowInput>::new(empty_grow());

    Effect::new(move |_| overview.load());
    // Keyed on the revision: the first run, a refresh and the in-place
    // Retry each ask once — `refresh` bumps the revision before it
    // loads, so the pair shares one cycle and a superseded answer is
    // dropped either way.
    Effect::new(move |_| {
        overview.revision().get();
        overview.side_get("api/history", move |loaded: HistoryReport| {
            report.set(Some(loaded));
        });
    });

    // prevent_default first — see docs/DECISIONS.md D061.
    let save = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        overview.run(
            async move { api::post::<GrowInput, Grow>("api/grows", &draft.get_untracked()).await },
            move |_| {
                form_open.set(false);
                overview.refresh();
            },
        );
    };
    let next_run = move |grow_id: String| {
        overview.run(
            async move {
                api::post_empty::<serde_json::Value>(&format!("api/grows/{grow_id}/next-run")).await
            },
            move |_| overview.refresh(),
        );
    };

    view! {
        <section>
            <ui::PageHeader>
                <h2>{t!(i18n, page.grows_heading)}</h2>
                <button class="btn btn-primary btn-sm" on:click=move |_| {
                    draft.set(empty_grow());
                    form_open.set(true);
                }>{t!(i18n, grows.start_grow)}</button>
            </ui::PageHeader>

            <ErrorIf error />

            <Show when=move || error.get().is_some()>
                // A retry keeps the old banner up while its requests
                // run, so the button stays visible through the stall
                // (the loader gates the click on both states).
                <button class="btn btn-sm mt-2" on:click=move |_| overview.retry()>
                    {t!(i18n, grows.retry)}
                </button>
            </Show>

            <Show when=move || form_open.get()>
                <form class={format!("{} my-4", ui::card())} on:submit=save>
                    <CardTitle title=Signal::derive(move || t_string!(i18n, grows.new_grow).into_owned()) />
                    <GrowForm draft />
                    <div class="flex flex-wrap gap-2 mt-4">
                        <button class="btn btn-primary btn-sm" type="submit">{t!(i18n, grows.save)}</button>
                        <button class="btn btn-sm" type="button" on:click=move |_| form_open.set(false)>{t!(i18n, grows.cancel)}</button>
                    </div>
                </form>
            </Show>

            // The band and the aggregates speak about grows that exist —
            // with none they would only repeat zeros over the wizard —
            // and only once the report arrived: a failed report leaves
            // them out beside its banner rather than showing zeros.
            <Show when=move || !grows.get().is_empty() && report.get().is_some()>
                <HistoryBand report=history />
            </Show>

            <ul class="mt-4 grid gap-4">
                {move || {
                    let report = history.get();
                    grows
                        .get()
                        .into_iter()
                        .map(|grow| {
                            let locale = i18n.get_locale();
                            let substrate = labels::substrate_label(locale, &grow.substrate)
                                .into_owned();
                            // Same wording the edit form offers, so a
                            // card and its form never disagree.
                            let photoperiod = match grow.photoperiod {
                                PhotoperiodType::Auto => {
                                    td_string!(locale, form.autoflower).into_owned()
                                }
                                PhotoperiodType::Photoperiod => {
                                    td_string!(locale, form.photoperiodic).into_owned()
                                }
                            };
                            let grow_id = grow.id.clone();
                            let running = grow.status == GrowStatus::Active;
                            // Every grow has a row; the lookup only
                            // guards a report that lags behind the list.
                            let boundaries = report
                                .accuracy
                                .iter()
                                .find(|row| row.grow_id == grow.id)
                                .map(|row| row.boundaries.clone());
                            view! {
                                <li class=ui::card()>
                                    <div class="flex flex-wrap items-baseline gap-2">
                                        {substrate_glyph(&grow.substrate).map(|glyph| view! {
                                            <span aria-hidden="true">{glyph}</span>
                                        })}
                                        <A href=route_href(&format!("/grows/{}", grow.id))>
                                            <strong>{grow.name.clone()}</strong>
                                        </A>
                                        <Chip>{labels::status_label(locale, grow.status)}</Chip>
                                    </div>
                                    <div class="mt-1 text-sm text-base-content/70 flex flex-wrap gap-x-3">
                                        {(!grow.strain_label.is_empty()).then(|| view! {
                                            <span>{grow.strain_label.clone()}</span>
                                        })}
                                        <span>{photoperiod}</span>
                                        <span>{substrate}</span>
                                    </div>
                                    <p class="text-base-content/70 text-sm mt-1">{t!(
                                        i18n,
                                        grows.started,
                                        date = grow.started_on,
                                    )}</p>
                                    {running.then(|| view! { <RunningSparklines grow_id=grow_id.clone() /> })}
                                    {boundaries.map(|boundaries| view! { <BoundaryFacts boundaries /> })}
                                    <div class="flex flex-wrap gap-2 mt-4">
                                        <button
                                            class="btn btn-sm"
                                            type="button"
                                            on:click=move |_| next_run(grow_id.clone())
                                        >
                                            {t!(i18n, history.start_next_run)}
                                        </button>
                                    </div>
                                </li>
                            }
                        })
                        .collect::<Vec<_>>()
                }}
            </ul>
            <Show when=move || !grows.get().is_empty() && report.get().is_some()>
                <YieldAggregates report=history />
            </Show>
            <Show when=move || loading.get()>
                <p class="py-6 text-center text-base-content/70">{t!(i18n, grows.loading)}</p>
            </Show>
            <Show
                when=move || {
                    !loading.get()
                        && grows.get().is_empty()
                        && error.get().is_none()
                }
            >
                // The no-grows page carries the onboarding wizard (nav
                // rework 2026-11-22): first-run users land here, the
                // wizard and the empty line tell the same story —
                // nothing grown yet — and the wizard's restart card
                // covers the dismissed case.
                <OnboardingWizard />
                <EmptyState>{t!(i18n, grows.empty)}</EmptyState>
            </Show>
        </section>
    }
}

/// The roles a running grow's card charts: the environment strip's
/// five tiles, in strip order (D199, on the card since D202).
const SPARKLINE_ROLES: [Role; 5] = [
    Role::Temperature,
    Role::Humidity,
    Role::Vpd,
    Role::Co2,
    Role::SoilMoisture,
];

/// A running grow's day sparklines (D199, on the card since D202): the
/// five charted roles side by side, each under its environment-tile
/// label, mounted once the card scrolls into view (the landing opens
/// with one card per grow, and five day-history requests per card
/// below the fold are not worth a first paint). A role without a bound
/// sensor or without a day of readings leaves an empty cell instead of
/// a picture.
#[component]
fn RunningSparklines(grow_id: String) -> impl IntoView {
    let i18n = use_i18n();
    view! {
        // The reserve is the mounted row exactly — the top margin
        // plus a tile (its 1rem caption line over the 2.5rem picture,
        // which each sparkline holds while its fetch is in flight) —
        // so the mount swaps a blank for the picture and nothing
        // below the row moves. The sparklines carry their own height
        // from the mount on, so the reserve can go with it: a grow
        // with nothing bound drops the row once its five fetches
        // answer empty.
        <LazyCharts reserve="mt-3 min-h-[3.5rem]" release_reserve=true>
            <div class="mt-3 grid grid-cols-3 gap-3 sm:grid-cols-5">
                {SPARKLINE_ROLES
                    .iter()
                    .map(|role| {
                        let caption = match role {
                            Role::Temperature => t_string!(i18n, env.temp),
                            Role::Humidity => t_string!(i18n, env.rh),
                            Role::Vpd => t_string!(i18n, env.vpd_tile),
                            Role::Co2 => t_string!(i18n, env.co2_tile),
                            Role::SoilMoisture => t_string!(i18n, env.soil_tile),
                            other => other.label(),
                        }
                        .to_owned();
                        view! { <Sparkline grow_id=grow_id.clone() role=*role caption /> }
                    })
                    .collect::<Vec<_>>()}
            </div>
        </LazyCharts>
    }
}

/// Test-only shim: [`timeline_entry_in_zone`] with an empty zone.
#[cfg(all(test, target_arch = "wasm32"))]
pub fn timeline_entry(
    locale: Locale,
    entry: ActionEntry,
    on_delete: impl Fn(ActionEntry) + Copy + Send + Sync + 'static,
) -> impl IntoView {
    timeline_entry_in_zone(locale, entry, on_delete, String::new())
}

/// One manual diary entry as a card: action label, the day badge the
/// phase-day split pins (e2e 17), the phase badge, structured facts
/// when any are set, notes, appearance tags and the local stamp. The
/// wall clock uses the grow's canonical timezone; `on_delete` is the
/// shared delete-with-undo callback.
#[allow(clippy::needless_pass_by_value)] // the zone is retained by Leptos's view closure
pub fn timeline_entry_in_zone(
    locale: Locale,
    entry: ActionEntry,
    on_delete: impl Fn(ActionEntry) + Copy + Send + Sync + 'static,
    timezone: String,
) -> impl IntoView {
    // The delete row keeps a full copy for the undo replay; the view
    // consumes the rest by move so nothing is cloned twice.
    let row = entry.clone();
    let tags = entry.appearance_tags;
    let facts = entry.details;
    let units = crate::presentation_units();
    let notes = entry.notes;
    let delete_label = td_string!(locale, entries.delete).into_owned();
    let entry_anchor = format!("entry-{}", entry.id);
    view! {
        <li id=entry_anchor class="border-l-2 border-primary/30 py-1 pl-3">
            <div class="flex flex-wrap items-baseline gap-2">
                <strong>{labels::action_label(locale, entry.action_type)}</strong>
                <Chip>{td_string!(
                    locale,
                    grow.day,
                    day = entry.grow_day.to_string(),
                )}</Chip>
                {entry.phase.map(|phase| view! {
                    <Chip>{labels::phase_label(locale, phase)}</Chip>
                })}
                <button
                    class="btn btn-ghost btn-sm min-h-11 min-w-11 ml-auto self-center"
                    type="button"
                    aria-label=delete_label
                    on:click=move |_| on_delete(row.clone())
                >
                    {"×"}
                </button>
            </div>
            {facts.has_facts().then(move || {
                let rows = FactField::all()
                    .into_iter()
                    .filter_map(|field| {
                        let value = facts.get(field).filter(FactValue::is_set)?;
                        let spec = field.spec();
                        let wide = matches!(spec.unit, FactUnit::Text)
                            .then_some("col-span-full whitespace-pre-line")
                            .unwrap_or("");
                        Some(view! {
                            <Fact
                                label=Signal::derive(move || {
                                    labels::fact_label(locale, field, units.get())
                                })
                                class=wide
                            >
                                {move || spec.format(&value, units.get(), crate::decimal_style(locale))}
                            </Fact>
                        })
                    })
                    .collect::<Vec<_>>();
                view! { <FactGrid>{rows}</FactGrid> }
            })}
            {notes.map(|notes| view! {
                <p class="mt-2 text-base-content/70">{notes}</p>
            })}
            {(!tags.is_empty()).then(move || {
                view! {
                    <p class="flex flex-wrap gap-1.5 mt-2">
                        {tags
                            .iter()
                            .map(|tag| {
                                let label = labels::appearance_label(locale, tag);
                                view! { <span class="badge badge-sm badge-ghost">{label}</span> }
                            })
                            .collect::<Vec<_>>()}
                    </p>
                }
            })}
            <p class="text-base-content/70 text-sm">
                {local_stamp(&entry.occurred_at, &timezone, locale)}
            </p>
        </li>
    }
}

/// The `/grows/:id` route: reads the path id and renders the overview.
#[component]
pub fn GrowsRoute() -> impl IntoView {
    let params = use_params_map();
    let grow_id = Signal::derive(move || params.get().get("id").unwrap_or_default());
    view! { <GrowDetail grow_id /> }
}

/// The grow overview page's bundle: one load cycle fetches all four
/// requests and takes the first failure (D180).
#[derive(Debug, Clone)]
struct Detail {
    grow: Grow,
    plants: Vec<Plant>,
    actions: Vec<ActionEntry>,
    forecast: api::Forecast,
}

impl Detail {
    #[allow(clippy::future_not_send)] // see docs/DECISIONS.md
    async fn fetch(id: String, i18n: leptos_i18n::I18nContext<Locale>) -> Result<Self, ApiFailure> {
        let base = format!("api/grows/{id}");
        Ok(Self {
            grow: get(i18n, &base).await?,
            plants: get(i18n, &format!("{base}/plants")).await?,
            actions: get(i18n, &format!("{base}/actions?limit=200")).await?,
            // The phase-day badge rides the same refresh, so a new
            // phase pick re-anchors it without a reload.
            forecast: get(i18n, &format!("{base}/forecast")).await?,
        })
    }
}

/// The grow overview page: logging loop, environment (live tiles and
/// history charts under one shared window control, env-section
/// ticket 01), forecast, feed schedule, timeline, plants and the photo
/// gallery (upload through the quick-add Foto form, D144).
/// Configuration lives on the edit page (grow-page rework ticket 01),
/// reached through the header's Edit control.
#[component]
#[allow(clippy::too_many_lines)] // declarative view code, not logic; see docs/DECISIONS.md
pub fn GrowDetail(grow_id: Signal<String>) -> impl IntoView {
    let i18n = use_i18n();
    let detail = Loader::new(i18n, move || Detail::fetch(grow_id.get_untracked(), i18n));
    let detail_data = detail.data();
    let grow = Signal::derive(move || detail_data.get().map(|current| current.grow));
    let plants = Signal::derive(move || {
        detail_data
            .get()
            .map_or_else(Vec::new, |current| current.plants)
    });
    // Evidence for the environment section's lazy reservation: the
    // pH/EC charts read the action log, so any log entry carrying a
    // pH/EC reading means a Root zone chart can render even with no
    // sensor bound (see EnvironmentSection).
    let has_feed_log = Signal::derive(move || {
        detail_data.with(|current| {
            current.as_ref().is_some_and(|current| {
                current.actions.iter().any(|entry| {
                    FactField::all().into_iter().any(|field| {
                        matches!(field.spec().unit, FactUnit::Ph | FactUnit::MicroSiemens)
                            && entry.details.get(field).is_some()
                    })
                })
            })
        })
    });
    let selected_plants = RwSignal::<Vec<String>>::new(Vec::new());
    let timezone = RwSignal::new(String::new());
    let forecast = Signal::derive(move || detail_data.get().map(|current| current.forecast));
    let error = detail.error();
    let entry = EntryDraft::new(timezone, selected_plants, error);
    let (pick, pick_phase_action) = pickers(entry);

    // The phase picker (D073): the grow's photoperiod toggle decides
    // the Flowering mapping — a photoperiod grow records the flip, an
    // autoflower the generic Phase-change. Unset defaults to
    // photoperiod semantics.
    let grow_photoperiod = Signal::derive(move || {
        grow.get()
            .as_ref()
            .map(|current| current.photoperiod)
            .unwrap_or_default()
    });

    // Every successful grow mutation refreshes the story too. The
    // story skips an unchanged revision to avoid repeated history calls.
    let refresh = move || detail.refresh();
    Effect::new(move |_| {
        grow_id.track();
        refresh();
    });

    // prevent_default first — see docs/DECISIONS.md D061.
    let save_action = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        entry.save(grow_id.get(), refresh);
    };

    // Recording a phase pick writes the transition event (D073); the
    // forecast, bands, coach, lamp advice and day-count target follow
    // on the next refresh.
    let save_pick = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let Some(phase) = entry.phase_pick().get() else {
            return;
        };
        let id = grow_id.get();
        let photoperiod = grow_photoperiod.get();
        let when = entry.pick_date().get();
        let day = if when.is_empty() {
            leaflog_core::tz::local_datetime_minutes_now(&timezone.get_untracked())
                .unwrap_or_default()
        } else {
            when
        };
        let date = day.get(..10).unwrap_or_default().to_owned();
        let input = phase_pick::pick_input(phase, photoperiod, format!("{date}T12:00:00"));
        detail.run(
            async move {
                api::post::<ActionInput, ActionEntry>(
                    &format!("api/grows/{id}/actions?local_time=true"),
                    &input,
                )
                .await
            },
            move |_| {
                entry.close_phase_pick();
                detail.refresh();
            },
        );
    };

    let add_plant = move |_ev: leptos::ev::MouseEvent| {
        let id = grow_id.get();
        let name = t_string!(
            i18n,
            grow.plant_default_name,
            count = plants.get().len() + 1
        );
        detail.run(
            async move {
                api::post::<PlantInput, Plant>(
                    &format!("api/grows/{id}/plants"),
                    &PlantInput {
                        name,
                        wet_g: None,
                        dry_g: None,
                        trimmed_g: None,
                    },
                )
                .await
            },
            move |_| refresh(),
        );
    };

    view! {
        <section>
            {move || {
                grow.get().map_or_else(
                    || ().into_any(),
                    |current| {
                        let strain_label = current.strain_label.clone();
                        let archived = current.status == GrowStatus::Archived;
                        view! {
                            <div>
                                // One left-aligned quiet cluster: name ·
                                // glyph + medium · strain label, with the
                                // status badge joining it. The actions sit
                                // on the same wrap row, pushed right:
                                // quick add is the page's primary loop, edit
                                // the rare one. An unlabelled grow leaves the
                                // label slot empty — no placeholder.
                                <div class="flex flex-wrap items-center gap-x-2 gap-y-2">
                                    <div class="flex flex-wrap items-center gap-2">
                                        <h2>{current.name.clone()}</h2>
                                        <Chip>
                                            {substrate_glyph(&current.substrate).map(|glyph| view! {
                                                <span aria-hidden="true">{glyph}</span>
                                            })}
                                            {labels::substrate_label(i18n.get_locale(), &current.substrate)}
                                        </Chip>
                                        {(!strain_label.is_empty()).then(|| {
                                            let label = strain_label.clone();
                                            view! { <Chip>{label}</Chip> }
                                        })}
                                        {move || {
                                            forecast.get().map(|data| view! {
                                                <Chip id="phase-day">
                                                    {labels::phase_label(i18n.get_locale(), data.phase)}
                                                    {" · "}
                                                    {td_string!(i18n.get_locale(), grow.day, day = data.phase_day.to_string())}
                                                </Chip>
                                            })
                                        }}
                                        {archived
                                            .then(|| {
                                                let status = labels::status_label(
                                                    i18n.get_locale(),
                                                    current.status,
                                                );
                                                view! { <Chip>{status}</Chip> }
                                            })}
                                    </div>
                                    <div class="flex items-center gap-2 ml-auto">
                                        <QuickAddBar pick entry dock=false />
                                        <A href=route_href(&format!("/grows/{}/edit", current.id))
                                            attr:class="btn btn-sm"
                                        >
                                            {t!(i18n, grow.edit)}
                                        </A>
                                    </div>
                                </div>
                                <p class="m-0 text-sm text-base-content/70">
                                    {t!(i18n, grows.started, date = current.started_on)}
                                </p>
                                {current.notes.map(|notes| view! {
                                    <p class="text-base-content/70">{notes}</p>
                                })}
                            </div>
                        }
                        .into_any()
                    },
                )
            }}

            <ErrorIf error />

            <QuickAddDialog pick pick_phase=pick_phase_action entry />

            // The chosen entry form opens directly under the header —
            // the loop is pick, fill, log, without a scroll (PRODUCT
            // principle 2). A quiet status line confirms the save; the
            // entry itself lands in the timeline at the foot. The
            // phase card (D148) is the Set-phase branch of the same
            // loop: it reuses the picker's pick/save signals, which
            // the quick-add dialog seeds.
            <Show when=move || entry.is_open()>
                <form
                    id="quick-add-form"
                    tabindex="-1"
                    class={format!("{} mt-4", ui::card())}
                    on:submit=save_action
                >
                    <ActionForm draft=entry.draft() kind=entry.chip() photo_files=entry.photo_files() plants />
                    <div class="flex flex-wrap gap-2 mt-4">
                        <button class="btn btn-primary btn-sm" type="submit">{t!(i18n, grow.quick_add_log)}</button>
                        <button class="btn btn-sm" type="button" on:click=move |_| entry.close()>{t!(i18n, grows.cancel)}</button>
                    </div>
                </form>
            </Show>
            <Show when=move || entry.phase_pick_open()>
                <form
                    id=PHASE_PICKER_ID
                    tabindex="-1"
                    class={format!("{} mt-4", ui::card())}
                    on:submit=save_pick
                >
                    <div class="flex flex-wrap gap-2 items-end">
                        <ui::Field label=Signal::derive(move || t_string!(i18n, grow.set_phase).into_owned())>
                            <select class="select" required
                                prop:value=move || entry
                                    .phase_pick()
                                    .get()
                                    .map_or(String::new(), |phase| phase.label().to_owned())
                                on:change=move |ev| {
                                    entry.phase_pick().set(Phase::from_label(&event_target_value(&ev)));
                                }
                            >
                                {picker_phases()
                                    .into_iter()
                                    .map(|(phase, _)| {
                                        let name = labels::phase_label(i18n.get_locale(), phase);
                                        view! { <option value=phase.label()>{name}</option> }
                                    })
                                    .collect::<Vec<_>>()}
                            </select>
                        </ui::Field>
                        <ui::Field label=Signal::derive(move || t_string!(i18n, grow.when).into_owned())>
                            <input class="input" type="date"
                                prop:value=move || entry.pick_date().get()
                                on:input=move |ev| entry.pick_date().set(event_target_value(&ev))
                            />
                        </ui::Field>
                        <button class="btn btn-sm btn-primary self-end" type="submit"
                            disabled=move || !entry.phase_pick_open()
                        >
                            {t!(i18n, grow.record_phase)}
                        </button>
                        <button class="btn btn-sm" type="button" on:click=move |_| entry.close_phase_pick()>{t!(i18n, grows.cancel)}</button>
                    </div>
                    <p class="m-0 mt-1 text-xs text-base-content/70">
                        {t!(i18n, grow.set_phase_hint)}
                    </p>
                </form>
            </Show>
            {move || {
                entry.just_logged().get().then(|| {
                    view! {
                        <p class="mt-2 mb-0 text-sm text-base-content/70" role="status">
                            {t!(i18n, grow.logged_note)}
                        </p>
                    }
                })
            }}

            <EnvironmentSection grow_id=grow_id.get() has_feed_log />

            <h3>{t!(i18n, grow.forecast)}</h3>
            <GanttTimeline grow_id=grow_id.get() />

            <FeedSection grow_id=grow_id.get() on_log_feed=Callback::new(move |recipe| entry.open_feed(recipe)) />

            <UndoBanner
                message=entry.undo_message().into()
                on_undo=move || entry.undo_delete(grow_id.get(), refresh)
                on_dismiss=move || entry.dismiss_undo()
            />
            <crate::story::Story
                grow_id
                plants
                selected_plants
                timezone
                revision=detail.revision()
                on_add=Callback::new(move |(date, kind): (String, ActionType)| {
                    let day = (!date.is_empty()).then_some(date);
                    entry.open(kind, day, last_used::load(kind));
                })
                on_delete=Callback::new(move |row| entry.delete_entry(row, refresh))
            />
            <button class="btn btn-sm mt-4" type="button" on:click=add_plant>{t!(i18n, grow.add_plant)}</button>

            <p><A href=route_href("/")>{t!(i18n, grow.all_grows)}</A></p>

            <QuickAddBar pick entry dock=true />
        </section>
    }
}

/// The create/edit form fields for one grow (spec §4.2): identity,
/// strain label, photoperiod, substrate, start date, status and
/// notes. Used by the grows page (create) and the grow edit page
/// (edit, grow-page rework ticket 01).
#[component]
#[allow(clippy::too_many_lines)] // declarative view code, not logic; see docs/DECISIONS.md
pub fn GrowForm(draft: RwSignal<GrowInput>) -> impl IntoView {
    let i18n = use_i18n();
    let library = Loader::new(i18n, move || {
        get::<Vec<ScheduleSummary>>(i18n, "api/schedules")
    });
    let error = library.error();
    let schedules = RwSignal::new(Vec::<ScheduleSummary>::new());
    Effect::new(move |_| library.load());
    Effect::new(move |_| {
        if let Some(list) = library.data().get() {
            schedules.set(list);
        }
    });
    view! {
        <crate::ErrorIf error />
        <div class="grid gap-2 grid-cols-[repeat(auto-fill,minmax(14rem,1fr))]">
            <ui::Field label=Signal::derive(move || t_string!(i18n, form.name).into_owned())>
                <input class="input" type="text" required placeholder=move || t_string!(i18n, form.name_placeholder)
                    prop:value=move || draft.get().name
                    on:input=move |ev| draft.update(|d| d.name = event_target_value(&ev))
                />
            </ui::Field>
            <ui::Field label=Signal::derive(move || t_string!(i18n, form.strain_label).into_owned())>
                <input class="input" type="text" placeholder="Northern Lights #5"
                    prop:value=move || draft.get().strain_label
                    on:input=move |ev| {
                        draft.update(|d| d.strain_label = event_target_value(&ev));
                    }
                />
            </ui::Field>
            <ui::Field label=Signal::derive(move || t_string!(i18n, form.photoperiod).into_owned())>
                <select class="select"
                    prop:value=move || draft.get().photoperiod.label().to_owned()
                    on:change=move |ev| {
                        let value = event_target_value(&ev);
                        draft.update(|d| {
                            d.photoperiod = PhotoperiodType::from_label(&value)
                                .unwrap_or_default();
                        });
                    }
                >
                    {photoperiod_options(i18n.get_locale())}
                </select>
            </ui::Field>
            <ui::Field label=Signal::derive(move || t_string!(i18n, form.substrate).into_owned())>
                <select class="select"
                    prop:value=move || draft.get().substrate
                    on:change=move |ev| draft.update(|d| d.substrate = event_target_value(&ev))
                >
                    {leaflog_core::grows::SUBSTRATES
                        .iter()
                        .map(|substrate| {
                            let locale = i18n.get_locale();
                            view! {
                                <option value=*substrate>{labels::substrate_label(locale, substrate)}</option>
                            }
                        })
                        .collect::<Vec<_>>()}
                </select>
            </ui::Field>
            <ui::Field label=Signal::derive(move || t_string!(i18n, schedules.assign_label).into_owned())>
                <select class="select"
                    prop:value=move || draft.get().feed_schedule_id.unwrap_or_default()
                    on:change=move |ev| {
                        let value = event_target_value(&ev);
                        draft.update(|d| {
                            d.feed_schedule_id = (!value.is_empty()).then_some(value);
                        });
                    }
                >
                    <option value="">{t_string!(i18n, schedules.assign_none)}</option>
                    {move || {
                        schedules.get()
                            .iter()
                            .map(|summary| {
                                let id = summary.schedule.id.clone();
                                let name = summary.schedule.name.clone();
                                view! { <option value=id>{name}</option> }
                            })
                            .collect::<Vec<_>>()
                    }}
                </select>
            </ui::Field>
            <ui::Field label=Signal::derive(move || t_string!(i18n, form.started_seed_clone).into_owned())>
                <input class="input" type="date" required
                    prop:value=move || draft.get().started_on
                    on:input=move |ev| draft.update(|d| d.started_on = event_target_value(&ev))
                />
            </ui::Field>
            {grow_num_field(
                Signal::derive(move || t_string!(i18n, form.veg_weeks).into_owned()),
                "1",
                draft,
                "1",
                "52",
                |d| d.planned_veg_weeks.map(f64::from),
                |d, value: Option<f64>| {
                    d.planned_veg_weeks = clamp_int(value.filter(|weeks| (1.0..=52.0).contains(weeks)));
                },
            )}
            <ui::Field label=Signal::derive(move || t_string!(i18n, form.status).into_owned())>
                <select class="select"
                    prop:value=move || draft.get().status.label().to_owned()
                    on:change=move |ev| {
                        let value = event_target_value(&ev);
                        draft.update(|d| {
                            d.status = if value == GrowStatus::Archived.label() {
                                GrowStatus::Archived
                            } else {
                                GrowStatus::Active
                            };
                        });
                    }
                >
                    <option value=GrowStatus::Active.label()>{labels::status_label(i18n.get_locale(), GrowStatus::Active)}</option>
                    <option value=GrowStatus::Archived.label()>{labels::status_label(i18n.get_locale(), GrowStatus::Archived)}</option>
                </select>
            </ui::Field>
            <ui::Field label=Signal::derive(move || t_string!(i18n, form.notes).into_owned()) class="col-span-full">
                <textarea class="textarea" rows="2"
                    prop:value=move || draft.get().notes.unwrap_or_default()
                    on:input=move |ev| draft.update(|d| d.notes = non_empty(event_target_value(&ev)))
                />
            </ui::Field>
            // The tuning knobs (D075) live collapsed under Advanced
            // settings so the daily flow stays simple; every default
            // is sensible, so expanding this is always optional.
            <details class="col-span-full">
                <summary class="cursor-pointer select-none text-sm font-medium">
                    {t!(i18n, form.advanced)}
                </summary>
                <div class="grid gap-3 mt-2 grid-cols-[repeat(auto-fill,minmax(14rem,1fr))]">
                    <ui::Field label=Signal::derive(move || t_string!(i18n, form.heat_tolerance).into_owned())>
                        <select class="select"
                            prop:value=move || draft.get().heat_tolerance.label().to_owned()
                            on:change=move |ev| {
                                let value = event_target_value(&ev);
                                draft.update(|d| {
                                    d.heat_tolerance = Tolerance::from_label(&value)
                                        .unwrap_or_default();
                                });
                            }
                        >
                            {tolerance_options(i18n.get_locale())}
                        </select>
                    </ui::Field>
                    <ui::Field label=Signal::derive(move || t_string!(i18n, form.cold_tolerance).into_owned())>
                        <select class="select"
                            prop:value=move || draft.get().cold_tolerance.label().to_owned()
                            on:change=move |ev| {
                                let value = event_target_value(&ev);
                                draft.update(|d| {
                                    d.cold_tolerance = Tolerance::from_label(&value)
                                        .unwrap_or_default();
                                });
                            }
                        >
                            {tolerance_options(i18n.get_locale())}
                        </select>
                    </ui::Field>
                    <ui::Field label=Signal::derive(move || t_string!(i18n, form.light_tolerance).into_owned())>
                        <select class="select"
                            prop:value=move || draft.get().light_tolerance.label().to_owned()
                            on:change=move |ev| {
                                let value = event_target_value(&ev);
                                draft.update(|d| {
                                    d.light_tolerance = Tolerance::from_label(&value)
                                        .unwrap_or_default();
                                });
                            }
                        >
                            {tolerance_options(i18n.get_locale())}
                        </select>
                    </ui::Field>
                    {grow_num_field(
                        Signal::derive(move || t_string!(i18n, form.real_watts).into_owned()),
                        "0.1",
                        draft,
                        "0",
                        "",
                        |d| d.real_watts,
                        |d, value: Option<f64>| {
                            d.real_watts = value.filter(|watts| *watts >= 0.0 && watts.is_finite());
                        },
                    )}
                    <label class="fieldset flex flex-row items-center gap-2 self-center">
                        <input class="checkbox" type="checkbox"
                            prop:checked=move || draft.get().dimmable
                            on:change=move |ev| {
                                draft.update(|d| d.dimmable = event_target_checked(&ev));
                            }
                        />
                        <span class="fieldset-label">{t!(i18n, form.dimmable)}</span>
                    </label>
                </div>
            </details>
        </div>
    }
}

/// The chip form: shared fields plus the ones relevant to the chosen
/// action type.
#[component]
#[allow(clippy::too_many_lines)] // declarative view code, not logic; see docs/DECISIONS.md
fn ActionForm(
    draft: RwSignal<ActionInput>,
    kind: RwSignal<Option<ActionType>>,
    photo_files: RwSignal<Vec<leptos::web_sys::File>>,
    plants: Signal<Vec<Plant>>,
) -> impl IntoView {
    let i18n = use_i18n();
    let units = crate::presentation_units();
    view! {
        <div class="grid gap-2 grid-cols-[repeat(auto-fill,minmax(14rem,1fr))]">
            <ui::Field label=Signal::derive(move || {
            if draft.get().action_type == ActionType::Photo {
                t_string!(i18n, story.captured_at).into_owned()
            } else {
                t_string!(i18n, story.recorded_at).into_owned()
            }
        })>
                <input class="input" type="datetime-local" required
                    prop:value=move || draft.get().occurred_at
                    on:input=move |ev| draft.update(|d| d.occurred_at = event_target_value(&ev))
                />
            </ui::Field>

            {move || {
                let d = draft;
                Some(
                    kind.get()?
                        .facts()
                        .iter()
                        .map(|spec| fact_field(i18n, units, *spec, d))
                        .collect::<Vec<_>>(),
                )
            }}

            <ui::Field label=Signal::derive(move || t_string!(i18n, form.notes).into_owned()) class="col-span-full">
                <textarea class="textarea" rows="2"
                    prop:value=move || draft.get().notes.unwrap_or_default()
                    on:input=move |ev| draft.update(|d| d.notes = non_empty(event_target_value(&ev)))
                />
            </ui::Field>

            {move || {
                let kind = kind.get()?;
                (kind == ActionType::Photo).then(|| {
                    view! {
                        <ui::Field
                            label=Signal::derive(move || {
                                t_string!(i18n, form.photo_files).into_owned()
                            })
                            class="col-span-full"
                        >
                            <input
                                id="quick-add-photo"
                                type="file"
                                class="file-input file-input-sm"
                                accept="image/jpeg,image/png,image/webp"
                                multiple
                                on:change=move |ev| {
                                    let input =
                                        event_target::<leptos::web_sys::HtmlInputElement>(&ev);
                                    let files = input
                                        .files()
                                        .map(|list| {
                                            (0..list.length())
                                                .filter_map(|index| list.get(index))
                                                .collect::<Vec<_>>()
                                        })
                                        .unwrap_or_default();
                                    photo_files.set(files);
                                }
                            />
                        </ui::Field>
                    }
                        .into_any()
                })
            }}
        </div>
        // Appearance is optional metadata; collapse it behind a
        // disclosure so the 14-trait wall stops dominating the form
        // and never hides the Log button below it.
        <details class="mt-3">
            <summary class="cursor-pointer text-sm font-medium">{t!(i18n, form.appearance)}</summary>
            <fieldset class="fieldset mt-2">
            {leaflog_core::appearance::Category::all()
                .into_iter()
                .map(|category| {
                    let locale = i18n.get_locale();
                    let traits = leaflog_core::appearance::TRAITS
                        .iter()
                        .filter(|entry| entry.category == category);
                    view! {
                        <div class="mt-2">
                            <p class="text-base-content/70 text-xs uppercase tracking-wide">
                                {labels::appearance_category_label(locale, category)}
                            </p>
                            <div class="flex flex-wrap gap-x-4 gap-y-1 mt-1">
                                {traits
                                    .into_iter()
                                    .map(|entry| {
                                        let entry = *entry;
                                        view! {
                                            <label
                                                class="flex items-center gap-2 cursor-pointer"
                                                title=entry.meaning
                                            >
                                                <input
                                                    type="checkbox"
                                                    class="checkbox checkbox-sm"
                                                    on:change=move |ev| {
                                                        let tag = entry.tag.to_owned();
                                                        let checked =
                                                            event_target_checked(&ev);
                                                        draft.update(|d| {
                                                            d.appearance_tags
                                                                .retain(|existing| {
                                                                    existing != &tag
                                                                });
                                                            if checked {
                                                                d.appearance_tags.push(tag);
                                                            }
                                                        });
                                                    }
                                                />
                                                <span class="text-sm">{
                                                    labels::appearance_label(locale, entry.tag)
                                                }</span>
                                            </label>
                                        }
                                    })
                                    .collect::<Vec<_>>()}
                            </div>
                        </div>
                    }
                })
                .collect::<Vec<_>>()}
            </fieldset>
        </details>
        {move || {
            (kind.get() != Some(ActionType::Photo)).then(|| view! {
                <fieldset class="mt-2 flex flex-wrap gap-3">
                    <legend class="text-sm">{t!(i18n, grow.plants)}</legend>
                    <label class="flex min-h-11 items-center gap-2 text-sm">
                        <input class="checkbox checkbox-sm" type="checkbox"
                            prop:checked=move || {
                                let total = plants.get().len();
                                total > 0 && draft.get().plant_ids.len() == total
                            }
                            prop:indeterminate=move || {
                                let total = plants.get().len();
                                let chosen = draft.get().plant_ids.len();
                                chosen > 0 && chosen < total
                            }
                            on:change=move |ev| {
                                let checked = event_target_checked(&ev);
                                draft.update(|input| {
                                    input.plant_ids = if checked {
                                        plants
                                            .get_untracked()
                                            .iter()
                                            .map(|plant| plant.id.clone())
                                            .collect()
                                    } else {
                                        Vec::new()
                                    };
                                });
                            } />
                        {t!(i18n, form.all_plants)}
                    </label>
                    {plants.get().into_iter().map(|plant| {
                        let id = plant.id.clone();
                        let input_id = format!("action-plant-{}", plant.id);
                        view! {
                            <label for=input_id class="flex min-h-11 items-center gap-2 text-sm">
                                <input id={format!("action-plant-{id}")} class="checkbox checkbox-sm" type="checkbox"
                                    prop:checked={
                                        let id = id.clone();
                                        move || draft.get().plant_ids.contains(&id)
                                    }
                                    on:change=move |_| draft.update(|input| {
                                        if let Some(index) = input.plant_ids.iter().position(|current| current == &id) {
                                            input.plant_ids.remove(index);
                                        } else {
                                            input.plant_ids.push(id.clone());
                                        }
                                    }) />
                                {plant.name}
                            </label>
                        }
                    }).collect::<Vec<_>>()}
                </fieldset>
            })
        }}
    }
}

/// Converts an optional form float into an integer field after
/// rounding.
// f64 -> i64 is the one unavoidable primitive cast; the saturating
// cast plus the checked try_from turn out-of-range values into None
// instead of a panic or a wrap.
#[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)] // see docs/DECISIONS.md
fn clamp_int<T: TryFrom<i64>>(value: Option<f64>) -> Option<T> {
    value.and_then(|value| T::try_from(value.round() as i64).ok())
}

/// One row of the type's fact table as a form field: a textarea for
/// text, a number input otherwise, both bound to the field through
/// the draft's details (D177).
fn fact_field(
    i18n: leptos_i18n::I18nContext<Locale>,
    units: Signal<leaflog_core::units::UnitSystem>,
    spec: FactSpec,
    draft: RwSignal<ActionInput>,
) -> impl IntoView {
    let field = spec.field;
    let label = Signal::derive(move || labels::fact_label(i18n.get_locale(), field, units.get()));
    let read = move |input: &ActionInput| input.details.get(field).and_then(|value| value.number());
    let write = move |input: &mut ActionInput, value: Option<f64>| {
        input.details.set(field, value.map(FactValue::Number));
    };
    match spec.unit {
        FactUnit::Text => view! {
            <ui::Field label=label>
                <textarea
                    class="textarea"
                    rows="3"
                    prop:value=move || {
                        draft.with(|input| {
                            input
                                .details
                                .get(field)
                                .and_then(FactValue::into_text)
                                .unwrap_or_default()
                        })
                    }
                    on:input=move |ev| {
                        let text = non_empty(event_target_value(&ev)).map(FactValue::Text);
                        draft.update(|input| input.details.set(field, text));
                    }
                />
            </ui::Field>
        }
        .into_any(),
        FactUnit::Measure(measure) => view! {
            <ui::NumberField
                label=label
                step=spec.step
                draft=draft
                read=read
                write=write
                minimum=spec.min.unwrap_or("")
                measure=measure
            />
        }
        .into_any(),
        _ => view! {
            <ui::NumberField
                label=label
                step=spec.step
                draft=draft
                read=read
                write=write
                minimum=spec.min.unwrap_or("")
            />
        }
        .into_any(),
    }
}

/// [`ui::NumberField`] for the [`GrowInput`] draft: type-annotated
/// closure parameters cannot appear inside `view!` attributes, so
/// the grow form's calls go through this shim (and the extra
/// `min`/`max`/`placeholder` attributes the two tuning fields need).
#[allow(clippy::too_many_arguments)] // one per attribute the wrapper forwards; see docs/DECISIONS.md
fn grow_num_field(
    label: Signal<String>,
    step: &'static str,
    draft: RwSignal<GrowInput>,
    minimum: &'static str,
    maximum: &'static str,
    read: impl Fn(&GrowInput) -> Option<f64> + Clone + Send + 'static,
    write: impl Fn(&mut GrowInput, Option<f64>) + Clone + Send + 'static,
) -> impl IntoView {
    view! {
        <ui::NumberField
            label=label
            step=step
            draft=draft
            read=read
            write=write
            minimum=minimum
            maximum=maximum
            placeholder="—"
        />
    }
}

/// A blank grow draft.
pub fn empty_grow() -> GrowInput {
    GrowInput {
        name: String::new(),
        feed_schedule_id: None,
        planned_veg_weeks: None,
        strain_label: String::new(),
        photoperiod: PhotoperiodType::default(),
        heat_tolerance: Tolerance::default(),
        cold_tolerance: Tolerance::default(),
        light_tolerance: Tolerance::default(),
        real_watts: None,
        dimmable: true,
        substrate: "soil".to_owned(),
        started_on: String::new(),
        status: GrowStatus::default(),
        notes: None,
    }
}

/// Strips the backend-filled fields (id, grow, phase, grow day,
/// timestamps) from a timeline entry, leaving exactly the
/// [`ActionInput`] a fresh create would carry. Every input field is
/// carried over verbatim, so an undo replay re-POSTs the same payload
/// and the backend re-derives phase and grow day from the same
/// `occurred_at` (docs/DECISIONS.md D126).
#[must_use]
pub fn entry_to_input(entry: &ActionEntry) -> ActionInput {
    ActionInput {
        plant_ids: entry.plant_ids.clone(),
        occurred_at: entry.occurred_at.clone(),
        action_type: entry.action_type,
        details: entry.details.clone(),
        notes: entry.notes.clone(),
        appearance_tags: entry.appearance_tags.clone(),
    }
}

/// A blank action draft: a `note` with no structured fields,
/// timestamped now in `timezone` in the shape a `datetime-local`
/// input accepts.
pub fn empty_action(timezone: &str) -> ActionInput {
    ActionInput {
        plant_ids: Vec::new(),
        occurred_at: leaflog_core::tz::local_datetime_minutes_now(timezone).unwrap_or_default(),
        action_type: ActionType::Note,
        details: ActionDetails::default(),
        notes: None,
        appearance_tags: Vec::new(),
    }
}

/// `iso` as a short local stamp in `timezone` and the app locale;
/// the plant page shares it (an empty zone means the browser's own).
///
/// The locale's rendering of an RFC 3339 timestamp (`Nov 15, 2026,
/// 7:20 PM` / `15. Nov., 19:20`): the timeline is a diary read by a
/// human in their own zone, so machine-formatted UTC would read like
/// an error, and the *browser's* locale would contradict the rest of
/// the UI after a locale switch. Explicit components (no seconds —
/// diary precision is minutes); falls back to the raw string when
/// the browser APIs refuse the value.
pub fn local_stamp(iso: &str, timezone: &str, locale: Locale) -> String {
    let date = js_sys::Date::new(&wasm_bindgen::JsValue::from_str(iso));
    if date.get_time().is_nan() {
        return iso.to_owned();
    }
    let Ok(fmt) = js_sys::Reflect::get(&date, &wasm_bindgen::JsValue::from_str("toLocaleString"))
        .and_then(wasm_bindgen::JsValue::dyn_into::<js_sys::Function>)
    else {
        return iso.to_owned();
    };
    let options = js_sys::Object::new();
    for (key, value) in [
        ("timeZone", timezone),
        ("year", "numeric"),
        ("month", "short"),
        ("day", "numeric"),
        ("hour", "numeric"),
        ("minute", "2-digit"),
    ] {
        let _ = js_sys::Reflect::set(
            &options,
            &wasm_bindgen::JsValue::from_str(key),
            &wasm_bindgen::JsValue::from_str(value),
        );
    }
    let tag = match locale {
        Locale::de => "de",
        Locale::en => "en",
    };
    fmt.call2(&date, &tag.into(), &options)
        .ok()
        .and_then(|value| value.as_string())
        .unwrap_or_else(|| iso.to_owned())
}

/// The spot-it-without-reading glyph shown beside a grow's medium in
/// the header cluster (grow-page spec): one emoji per known
/// substrate, in the house aria-hidden-span style. A user-defined
/// medium gets no glyph — an unknown value must never render a lie.
fn substrate_glyph(substrate: &str) -> Option<&'static str> {
    match substrate {
        "soil" => Some("🪴"),
        "coco" => Some("🥥"),
        "hydro" => Some("💧"),
        _ => None,
    }
}

/// The Photoperiod/Autoflower choices for a grow form select: stable
/// enum-label values, localised glossary terms as the visible text.
/// Shared by the grow form and the onboarding wizard's grow step.
pub fn photoperiod_options(locale: Locale) -> impl IntoView {
    [
        (
            PhotoperiodType::Photoperiod,
            td_string!(locale, form.photoperiodic),
        ),
        (PhotoperiodType::Auto, td_string!(locale, form.autoflower)),
    ]
    .into_iter()
    .map(|(kind, display)| {
        view! { <option value=kind.label()>{display}</option> }
    })
    .collect::<Vec<_>>()
}

/// The Sensitive/Average/Tolerant choices for a grow form select.
fn tolerance_options(locale: Locale) -> impl IntoView {
    [
        (
            Tolerance::Sensitive,
            td_string!(locale, form.tolerance_sensitive),
        ),
        (
            Tolerance::Average,
            td_string!(locale, form.tolerance_average),
        ),
        (
            Tolerance::Tolerant,
            td_string!(locale, form.tolerance_tolerant),
        ),
    ]
    .into_iter()
    .map(|(level, display)| {
        view! { <option value=level.label()>{display}</option> }
    })
    .collect::<Vec<_>>()
}

#[cfg(test)]
mod substrate_glyph_tests {
    use super::substrate_glyph;

    #[test]
    fn known_substrates_get_their_glyph() {
        assert_eq!(substrate_glyph("soil"), Some("🪴"));
        assert_eq!(substrate_glyph("coco"), Some("🥥"));
        assert_eq!(substrate_glyph("hydro"), Some("💧"));
    }

    // A user-defined medium must never render a glyph that claims
    // something the grower did not pick.
    #[test]
    fn unknown_or_empty_substrate_gets_no_glyph() {
        assert_eq!(substrate_glyph("perlite"), None);
        assert_eq!(substrate_glyph(""), None);
    }
}

#[cfg(test)]
mod entry_undo_tests {
    use super::entry_to_input;
    use leaflog_core::actions::{ActionDetails, ActionType};
    use leaflog_core::grows::{ActionEntry, ActionInput};

    fn sample_entry() -> ActionEntry {
        ActionEntry {
            id: "01JEXAMPLEULID000000000".to_owned(),
            grow_id: "01JGROWULID000000000000000".to_owned(),
            plant_ids: vec!["01JPLANTULID000000000000".to_owned()],
            occurred_at: "2026-05-04T08:30:00Z".to_owned(),
            action_type: ActionType::Water,
            phase: Some(leaflog_core::Phase::Vegetative),
            grow_day: 12,
            details: ActionDetails {
                volume_ml: Some(250.0),
                input_ph: Some(6.3),
                ..ActionDetails::default()
            },
            notes: Some("ran clear runoff".to_owned()),
            appearance_tags: vec!["healthy".to_owned()],
            created_at: "2026-05-04T08:30:01Z".to_owned(),
            updated_at: "2026-05-04T08:30:01Z".to_owned(),
        }
    }

    // The undo replay must carry exactly the create payload: the
    // backend-filled fields (id, grow, phase, grow day, timestamps)
    // are stripped; everything the create form owned is verbatim.
    #[test]
    fn the_undo_replay_carries_exactly_the_create_payload() {
        let input = entry_to_input(&sample_entry());
        assert_eq!(
            input,
            ActionInput {
                plant_ids: vec!["01JPLANTULID000000000000".to_owned()],
                occurred_at: "2026-05-04T08:30:00Z".to_owned(),
                action_type: ActionType::Water,
                details: ActionDetails {
                    volume_ml: Some(250.0),
                    input_ph: Some(6.3),
                    ..ActionDetails::default()
                },
                notes: Some("ran clear runoff".to_owned()),
                appearance_tags: vec!["healthy".to_owned()],
            }
        );
    }
}
