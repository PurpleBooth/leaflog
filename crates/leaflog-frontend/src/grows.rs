//! Grows UI (spec §4.2, §4.3): grow list/creation and the grow detail
//! page with the quick-add bar (D167), the timeline, plant management and
//! the photo gallery (uploads ride the quick-add Foto form, D144).

use crate::phase_pick::{self, phase_from_label, picker_phases};
use crate::quick_add::{QuickAddBar, QuickAddDialog, pickers, prefilled};
use futures::future::Either;
use gloo_timers::callback::Timeout;
use gloo_timers::future::TimeoutFuture;
use leaflog_core::Phase;
use leaflog_core::actions::{ActionDetails, ActionType};
use leaflog_core::grows::{
    ActionEntry, ActionInput, Grow, GrowInput, GrowStatus, PhotoperiodType, Plant, PlantInput,
    Tolerance,
};
use leaflog_core::units::Measure;
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos::web_sys::FormData;
use leptos_router::components::A;
use leptos_router::hooks::use_params_map;
use serde::de::DeserializeOwned;
use std::future::Future;
use wasm_bindgen::JsCast;

use crate::ErrorIf;
use crate::api::{self, ApiFailure};
use crate::env_section::EnvironmentSection;
use crate::feed::FeedSection;
use crate::gantt::GanttTimeline;
use crate::i18n::{Locale, t, t_string, td_string, use_i18n};
use crate::labels;
use crate::last_used;
use crate::non_empty;
use crate::onboarding::OnboardingWizard;
use crate::route_href;
use crate::schedules::ScheduleSummary;
use crate::ui;
use crate::ui::{
    CardTitle, Chip, EmptyState, Fact, FactGrid, PendingUndo, UNDO_WINDOW_MS, UndoBanner,
    live_undo, now_ms,
};

/// The grows overview page.
#[component]
#[allow(clippy::too_many_lines)] // declarative view code, not logic; see docs/DECISIONS.md
pub fn GrowsPage() -> impl IntoView {
    let i18n = use_i18n();
    let grows = RwSignal::<Vec<Grow>>::new(Vec::new());
    let error = RwSignal::<Option<String>>::new(None);
    let loading = RwSignal::<bool>::new(true);
    let form_open = RwSignal::<bool>::new(false);
    let draft = RwSignal::<GrowInput>::new(empty_grow());

    // One fetch: the grows list is the page's only resource, so the
    // error banner tri-states exactly that request.
    let refresh = move || {
        loading.set(true);
        spawn_local(async move {
            let path = "api/grows";
            let timeout_message = td_string!(
                i18n.get_locale_untracked(),
                errors.request_timeout,
                path = path
            );
            match fetch_list::<Vec<Grow>>(path, timeout_message).await {
                Ok(list) => {
                    grows.set(list);
                    error.set(None);
                }
                Err(failure) => error.set(Some(api::failure_text(
                    &failure,
                    i18n.get_locale_untracked(),
                ))),
            }
            loading.set(false);
        });
    };
    Effect::new(move |_| {
        refresh();
    });

    // prevent_default first — see docs/DECISIONS.md D061.
    let save = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        spawn_local(async move {
            match api::post::<GrowInput, Grow>("api/grows", &draft.get()).await {
                Ok(_) => {
                    form_open.set(false);
                    error.set(None);
                    refresh();
                }
                Err(failure) => error.set(Some(api::failure_text(
                    &failure,
                    i18n.get_locale_untracked(),
                ))),
            }
        });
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
                // run, so the button stays visible through the stall.
                // Gate the action on both states: a second click
                // mid-stall would run an overlapping refresh whose
                // stale task re-raises the banner a healed run just
                // cleared.
                <button class="btn btn-sm mt-2" on:click=move |_| {
                    if error.get().is_some() && !loading.get() {
                        refresh();
                    }
                }>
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

            <ul class="mt-4 grid gap-4 lg:grid-cols-2">
                {move || {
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
                                </li>
                            }
                        })
                        .collect::<Vec<_>>()
                }}
            </ul>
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
                // covers the dismissed case. The trailing home link
                // is gone: the bench bar owns navigation now.
                <OnboardingWizard />
                <EmptyState>{t!(i18n, grows.empty)}</EmptyState>
            </Show>
        </section>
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
            {has_facts(&facts).then(move || {
                view! {
                    <FactGrid>
                        {facts.volume_ml.map(|volume| view! {
                            <Fact label=Signal::derive(move || td_string!(locale, grow.volume).into_owned())>
                                {move || Measure::Volume.format(volume, units.get(), crate::decimal_style(locale))}
                            </Fact>
                        })}
                        {facts.input_ph.map(|ph| view! {
                            <Fact label=Signal::derive(move || td_string!(locale, grow.ph_in).into_owned())>
                                {crate::chart::format_ph(ph, crate::decimal_style(locale))}
                            </Fact>
                        })}
                        {facts.runoff_ph.map(|ph| view! {
                            <Fact label=Signal::derive(move || td_string!(locale, grow.ph_out).into_owned())>
                                {crate::chart::format_ph(ph, crate::decimal_style(locale))}
                            </Fact>
                        })}
                        {facts.input_ec_us.map(|ec| view! {
                            <Fact label=Signal::derive(move || td_string!(locale, grow.ec_in).into_owned())>
                                {format!("{ec} µS/cm")}
                            </Fact>
                        })}
                        {facts.runoff_ec_us.map(|ec| view! {
                            <Fact label=Signal::derive(move || td_string!(locale, grow.ec_out).into_owned())>
                                {format!("{ec} µS/cm")}
                            </Fact>
                        })}
                        {facts.plant_height_cm.map(|height| view! {
                            <Fact label=Signal::derive(move || td_string!(locale, grow.height).into_owned())>
                                {move || Measure::Length.format(height, units.get(), crate::decimal_style(locale))}
                            </Fact>
                        })}
                        {facts.recipe.clone().filter(|recipe| !recipe.trim().is_empty()).map(|recipe| view! {
                            <Fact label=Signal::derive(move || td_string!(locale, grow.recipe).into_owned()) class="col-span-full whitespace-pre-line">
                                {recipe}
                            </Fact>
                        })}
                    </FactGrid>
                }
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

/// The app landing page (D073 follow-up): the most recently updated
/// active grow's overview, falling back to the most recent grow
/// overall, and to the Grows page (which carries the onboarding
/// wizard, nav rework 2026-11-22) with no grows at all.
#[component]
pub fn Landing() -> impl IntoView {
    let picked = RwSignal::<Option<String>>::new(None);
    Effect::new(move |_| {
        spawn_local(async move {
            match api::get::<Vec<Grow>>("api/grows").await {
                Ok(grows) => picked.set(Some(pick_landing_grow(&grows))),
                // A failed fetch is the Grows page's problem to show.
                Err(_) => picked.set(None),
            }
        });
    });
    view! {
        <Show
            when=move || {
                picked.get().as_deref().is_some_and(|id| !id.is_empty())
            }
            fallback=|| view! { <GrowsPage /> }
        >
            {move || {
                let id = picked.get().unwrap_or_default();
                view! { <GrowDetail grow_id=Signal::derive(move || id.clone()) /> }
            }}
        </Show>
    }
}

/// Picks the grow the app lands on: the most recently updated grow
/// whose status is still active; with none active, the most recently
/// updated grow overall. Empty when there are no grows (the landing
/// then shows the Grows page with the onboarding wizard).
#[must_use]
fn pick_landing_grow(grows: &[Grow]) -> String {
    let newest = |grow: &Grow| grow.updated_at.clone();
    let active = grows
        .iter()
        .filter(|grow| grow.status == GrowStatus::Active)
        .max_by(|a, b| newest(a).cmp(&newest(b)));
    let overall = grows.iter().max_by(|a, b| newest(a).cmp(&newest(b)));
    active
        .or(overall)
        .map_or_else(String::new, |grow| grow.id.clone())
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
    let grow = RwSignal::<Option<Grow>>::new(None);
    let plants = RwSignal::<Vec<Plant>>::new(Vec::new());
    let actions = RwSignal::<Vec<ActionEntry>>::new(Vec::new());
    // Evidence for the environment section's lazy reservation: the
    // pH/EC charts read the action log, so any log entry carrying a
    // pH/EC reading means a Root zone chart can render even with no
    // sensor bound (see EnvironmentSection).
    let has_feed_log = Signal::derive(move || {
        actions.with(|all| {
            all.iter().any(|entry| {
                let details = &entry.details;
                details.input_ph.is_some()
                    || details.runoff_ph.is_some()
                    || details.input_ec_us.is_some()
                    || details.runoff_ec_us.is_some()
            })
        })
    });
    let story_revision = RwSignal::new(0);
    let selected_plants = RwSignal::<Vec<String>>::new(Vec::new());
    let timezone = RwSignal::new(String::new());
    let forecast = RwSignal::<Option<api::Forecast>>::new(None);
    let error = RwSignal::<Option<String>>::new(None);

    let chip = RwSignal::<Option<ActionType>>::new(None);
    let draft = RwSignal::<ActionInput>::new(empty_action("UTC"));
    // Photo files staged by the quick-add Foto form; cleared after
    // every save, so a later non-photo entry uploads nothing.
    let photo_files = RwSignal::<Vec<leptos::web_sys::File>>::new(Vec::new());
    // Set once a quick-add entry saves; cleared the moment the next
    // entry is picked, so the note always names the latest save.
    let just_logged = RwSignal::new(false);
    // The confirmation is a flash, not a landing page: clear it on
    // the same cadence as the undo window so it never reads stale
    // after undoing the entry it announced.
    Effect::new(move |_| {
        if just_logged.get() {
            Timeout::new(
                u32::try_from(crate::ui::UNDO_WINDOW_MS).unwrap_or(0),
                move || {
                    just_logged.set(false);
                },
            )
            .forget();
        }
    });
    Effect::new(move |_| {
        if chip.get().is_some() {
            just_logged.set(false);
        }
        // Staged files belong to the Foto form; picking another chip
        // (or closing the picker) drops them, so a later Water entry
        // can never upload a stale selection.
        photo_files.set(Vec::new());
    });

    // The phase picker (D073): the grow's photoperiod toggle decides
    // the Flowering mapping — a photoperiod grow records the flip, an
    // autoflower the generic Phase-change. Unset defaults to
    // photoperiod semantics.
    let pick_phase = RwSignal::<Option<Phase>>::new(None);
    let pick_date = RwSignal::<String>::new(String::new());
    let grow_photoperiod = Signal::derive(move || {
        grow.get()
            .as_ref()
            .map(|current| current.photoperiod)
            .unwrap_or_default()
    });

    // The quick-add bar and the dialog behind "More…" share one pair
    // of pick handlers (D167): both open the form pre-filled with the
    // values logged last time, the dialog also closes itself.
    let dialog_open = RwSignal::new(false);
    let (pick, pick_phase_action) = pickers(
        chip,
        draft,
        pick_phase,
        pick_date,
        selected_plants,
        timezone.into(),
        dialog_open,
    );

    // "Log this feed" (D167) opens the Feed form with the week's mix
    // order (D168) as the recipe.
    let log_feed = move |recipe: String| {
        let remembered = last_used::load(ActionType::Feed);
        let mut input = prefilled(
            ActionType::Feed,
            &timezone.get_untracked(),
            &selected_plants.get_untracked(),
            remembered,
        );
        input.details.recipe = Some(recipe);
        draft.set(input);
        chip.set(Some(ActionType::Feed));
        focus_card("quick-add-form");
    };

    // Every successful grow mutation refreshes the story too. The
    // resource skips an unchanged revision to avoid repeated history calls.
    let refresh = move || {
        story_revision.update(|revision| *revision += 1);
        let id = grow_id.get();
        spawn_local(async move {
            let base = format!("api/grows/{id}");
            match api::get::<Grow>(&base).await {
                Ok(value) => grow.set(Some(value)),
                Err(failure) => error.set(Some(api::failure_text(
                    &failure,
                    i18n.get_locale_untracked(),
                ))),
            }
            match api::get::<Vec<Plant>>(&format!("{base}/plants")).await {
                Ok(value) => plants.set(value),
                Err(failure) => error.set(Some(api::failure_text(
                    &failure,
                    i18n.get_locale_untracked(),
                ))),
            }
            match api::get::<Vec<ActionEntry>>(&format!("{base}/actions?limit=200")).await {
                Ok(value) => actions.set(value),
                Err(failure) => error.set(Some(api::failure_text(
                    &failure,
                    i18n.get_locale_untracked(),
                ))),
            }
            // The phase-day badge rides the same refresh, so a new
            // phase pick re-anchors it without a reload.
            match api::get::<api::Forecast>(&format!("{base}/forecast")).await {
                Ok(value) => forecast.set(Some(value)),
                Err(failure) => error.set(Some(api::failure_text(
                    &failure,
                    i18n.get_locale_untracked(),
                ))),
            }
        });
    };
    Effect::new(move |_| {
        grow_id.track();
        refresh();
    });

    // Undoable entry deletes (D126): deleting a single timeline entry
    // needs no confirmation — the capture below lets one Undo replay
    // it. One banner, last delete wins: dismissing, undoing or letting
    // the window lapse clears the whole stack, so an earlier delete can
    // never resurface after a newer one. The whole-grow delete on the
    // edit page keeps its confirmation dialog (its cascade removes
    // photos, which no undo can bring back).
    let undo_pending = RwSignal::<Vec<PendingUndo<(String, ActionInput)>>>::new(Vec::new());
    let undo_message = RwSignal::<Option<String>>::new(None);
    let dismiss_undo = move || {
        undo_pending.set(Vec::new());
        undo_message.set(None);
    };
    let undo_delete = move || {
        let records = undo_pending.get();
        let Some(record) = live_undo(&records, now_ms(), UNDO_WINDOW_MS).cloned() else {
            // The window lapsed between the timer firing and the
            // click — the same as dismissing.
            dismiss_undo();
            return;
        };
        dismiss_undo();
        let id = grow_id.get();
        spawn_local(async move {
            let (_, input) = record.payload;
            // Undo re-POSTs the captured payload; the backend mints a
            // new id and re-derives phase and grow day from the same
            // occurred_at (D126 — ids are internal).
            match api::post::<ActionInput, ActionEntry>(&format!("api/grows/{id}/actions"), &input)
                .await
            {
                Ok(_) => {
                    error.set(None);
                    refresh();
                }
                Err(failure) => error.set(Some(api::failure_text(
                    &failure,
                    i18n.get_locale_untracked(),
                ))),
            }
        });
    };
    let delete_entry = move |entry: ActionEntry| {
        undo_pending.update(|records| {
            records.push(PendingUndo {
                recorded_at_ms: now_ms(),
                payload: (entry.id.clone(), entry_to_input(&entry)),
            });
        });
        undo_message.set(Some(
            td_string!(i18n.get_locale_untracked(), entries.deleted).into_owned(),
        ));
        let entry_id = entry.id;
        spawn_local(async move {
            // The delete endpoint is global (api/actions/{id}); the
            // grow-scoped route only lists and creates.
            match api::delete(&format!("api/actions/{entry_id}")).await {
                Ok(()) => {
                    error.set(None);
                    refresh();
                }
                Err(failure) => {
                    // The entry is still on the timeline: drop exactly
                    // this delete's record (keyed by the entry id, so
                    // a millisecond collision between two rapid
                    // deletes cannot take the wrong one) — Undo must
                    // not re-create a duplicate.
                    undo_pending
                        .update(|records| records.retain(|record| record.payload.0 != entry_id));
                    let caption = undo_pending.with(|records| {
                        live_undo(records, now_ms(), UNDO_WINDOW_MS).map(|_| {
                            td_string!(i18n.get_locale_untracked(), entries.deleted).into_owned()
                        })
                    });
                    undo_message.set(caption);
                    error.set(Some(api::failure_text(
                        &failure,
                        i18n.get_locale_untracked(),
                    )));
                }
            }
        });
    };

    // prevent_default first — see docs/DECISIONS.md D061.
    //
    // A Foto entry with staged files posts the entry first and the
    // files second: the entry's id arrives in the response and rides
    // the multipart as `action_log_id`, so the gallery photo links
    // back to the timeline entry that logged it. The upload runs
    // after the entry saved. A failed upload leaves the entry (with
    // its error surfaced) — the photo can be re-uploaded from the
    // gallery, not silently lost with the entry.
    let story_add = move |(date, kind): (String, ActionType)| {
        let remembered = last_used::load(kind);
        let mut input = prefilled(
            kind,
            &timezone.get_untracked(),
            &selected_plants.get_untracked(),
            remembered,
        );
        if !date.is_empty() {
            input.occurred_at = format!("{date}T12:00");
        }
        draft.set(input);
        chip.set(Some(kind));
        focus_card("quick-add-form");
    };

    let save_action = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let id = grow_id.get();
        spawn_local(async move {
            let input = draft.get();
            if input.action_type == ActionType::Photo {
                let files = photo_files.get_untracked();
                let mut failed = false;
                for file in &files {
                    let form = FormData::new().expect("FormData constructs");
                    form.append_with_blob("file", file)
                        .expect("appending a blob cannot fail");
                    form.append_with_str("captured_at", &input.occurred_at)
                        .expect("appending a string cannot fail");
                    for plant_id in &input.plant_ids {
                        form.append_with_str("plant_id", plant_id)
                            .expect("appending a string cannot fail");
                    }
                    if let Err(failure) =
                        api::post_form(&format!("api/grows/{id}/photos"), &form).await
                    {
                        error.set(Some(api::failure_text(
                            &failure,
                            i18n.get_locale_untracked(),
                        )));
                        failed = true;
                    }
                }
                if !failed {
                    chip.set(None);
                    photo_files.set(Vec::new());
                    error.set(None);
                    just_logged.set(true);
                }
                story_revision.update(|revision| *revision += 1);
                refresh();
                return;
            }
            match api::post::<ActionInput, ActionEntry>(
                &format!("api/grows/{id}/actions?local_time=true"),
                &input,
            )
            .await
            {
                Ok(entry) => {
                    chip.set(None);
                    photo_files.set(Vec::new());
                    error.set(None);
                    just_logged.set(true);
                    last_used::store(input.action_type, &input.details);
                    flash_new_entry(&entry.id);
                    story_revision.update(|revision| *revision += 1);
                    refresh();
                }
                Err(failure) => error.set(Some(api::failure_text(
                    &failure,
                    i18n.get_locale_untracked(),
                ))),
            }
        });
    };

    // Recording a phase pick writes the transition event (D073); the
    // forecast, bands, coach, lamp advice and day-count target follow
    // on the next refresh.
    let save_pick = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let Some(phase) = pick_phase.get() else {
            return;
        };
        let id = grow_id.get();
        let photoperiod = grow_photoperiod.get();
        let when = pick_date.get();
        let day = if when.is_empty() {
            leaflog_core::tz::local_datetime_minutes_now(&timezone.get_untracked())
                .unwrap_or_default()
        } else {
            when
        };
        let date = day.get(..10).unwrap_or_default().to_owned();
        let input = phase_pick::pick_input(phase, photoperiod, format!("{date}T12:00:00"));
        spawn_local(async move {
            match api::post::<ActionInput, ActionEntry>(&format!("api/grows/{id}/actions"), &input)
                .await
            {
                Ok(_) => {
                    pick_phase.set(None);
                    pick_date.set(String::new());
                    error.set(None);
                    refresh();
                }
                Err(failure) => error.set(Some(api::failure_text(
                    &failure,
                    i18n.get_locale_untracked(),
                ))),
            }
        });
    };

    let add_plant = move |_ev: leptos::ev::MouseEvent| {
        let id = grow_id.get();
        spawn_local(async move {
            let name = t_string!(
                i18n,
                grow.plant_default_name,
                count = plants.get().len() + 1
            );
            match api::post::<PlantInput, Plant>(
                &format!("api/grows/{id}/plants"),
                &PlantInput {
                    name,
                    wet_g: None,
                    dry_g: None,
                    trimmed_g: None,
                },
            )
            .await
            {
                Ok(_) => refresh(),
                Err(failure) => error.set(Some(api::failure_text(
                    &failure,
                    i18n.get_locale_untracked(),
                ))),
            }
        });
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
                                            forecast.get().and_then(|data| {
                                                phase_from_label(&data.phase).map(|phase| view! {
                                                    <Chip id="phase-day">
                                                        {labels::phase_label(i18n.get_locale(), phase)}
                                                        {" · "}
                                                        {td_string!(i18n.get_locale(), grow.day, day = data.phase_day.to_string())}
                                                    </Chip>
                                                })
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
                                    // The quick-add bar lives in the header
                                    // (the loop's first tap); the chosen
                                    // form opens right below it. Set phase
                                    // rides the dialog behind "More…" (D148).
                                    <div class="flex items-center gap-2 ml-auto">
                                        <QuickAddBar pick open=dialog_open dock=false />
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

            <QuickAddDialog pick pick_phase=pick_phase_action open=dialog_open />

            // The chosen entry form opens directly under the header —
            // the loop is pick, fill, log, without a scroll (PRODUCT
            // principle 2). A quiet status line confirms the save; the
            // entry itself lands in the timeline at the foot. The
            // phase card (D148) is the Set-phase branch of the same
            // loop: it reuses the picker's pick/save signals, which
            // the quick-add dialog seeds.
            <Show when=move || chip.get().is_some()>
                <form
                    id="quick-add-form"
                    tabindex="-1"
                    class={format!("{} mt-4", ui::card())}
                    on:submit=save_action
                >
                    <ActionForm draft kind=chip photo_files plants />
                    <div class="flex flex-wrap gap-2 mt-4">
                        <button class="btn btn-primary btn-sm" type="submit">{t!(i18n, grow.quick_add_log)}</button>
                        <button class="btn btn-sm" type="button" on:click=move |_| chip.set(None)>{t!(i18n, grows.cancel)}</button>
                    </div>
                </form>
            </Show>
            <Show when=move || pick_phase.get().is_some()>
                <form
                    id="phase-picker"
                    tabindex="-1"
                    class={format!("{} mt-4", ui::card())}
                    on:submit=save_pick
                >
                    <div class="flex flex-wrap gap-2 items-end">
                        <ui::Field label=Signal::derive(move || t_string!(i18n, grow.set_phase).into_owned())>
                            <select class="select" required
                                prop:value=move || pick_phase
                                    .get()
                                    .map_or(String::new(), |phase| phase.label().to_owned())
                                on:change=move |ev| {
                                    let value = event_target_value(&ev);
                                    pick_phase.set(phase_from_label(&value));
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
                                prop:value=move || pick_date.get()
                                on:input=move |ev| pick_date.set(event_target_value(&ev))
                            />
                        </ui::Field>
                        <button class="btn btn-sm btn-primary self-end" type="submit"
                            disabled=move || pick_phase.get().is_none()
                        >
                            {t!(i18n, grow.record_phase)}
                        </button>
                        <button class="btn btn-sm" type="button" on:click=move |_| pick_phase.set(None)>{t!(i18n, grows.cancel)}</button>
                    </div>
                    <p class="m-0 mt-1 text-xs text-base-content/70">
                        {t!(i18n, grow.set_phase_hint)}
                    </p>
                </form>
            </Show>
            {move || {
                just_logged.get().then(|| {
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

            <FeedSection grow_id=grow_id.get() on_log_feed=Callback::new(log_feed) />

            <UndoBanner message=undo_message.into() on_undo=undo_delete on_dismiss=dismiss_undo />
            <crate::story::Story grow_id plants=plants.into() selected_plants timezone revision=story_revision.into() on_add=Callback::new(story_add) on_delete=Callback::new(delete_entry) />
            <button class="btn btn-sm mt-4" type="button" on:click=add_plant>{t!(i18n, grow.add_plant)}</button>

            <p><A href=route_href("/grows")>{t!(i18n, grow.all_grows)}</A></p>

            // The phone dock (D167): the same bar pinned to the bottom
            // edge, so the first tap is in thumb reach anywhere on the page.
            <QuickAddBar pick open=dialog_open dock=true />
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
    let schedules = RwSignal::new(Vec::<ScheduleSummary>::new());
    Effect::new(move |_| {
        spawn_local(async move {
            if let Ok(list) = api::get::<Vec<ScheduleSummary>>("api/schedules").await {
                schedules.set(list);
            }
        });
    });
    view! {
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
    plants: RwSignal<Vec<Plant>>,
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
                let kind = kind.get()?;
                Some(match kind {
                    ActionType::Water => view! {
                        {can_fields(i18n, units, d)}
                    }
                        .into_any(),
                    ActionType::Feed => view! {
                        {can_fields(i18n, units, d)}
                        {text_field(
                            Signal::derive(move || t_string!(i18n, form.recipe).into_owned()),
                            Signal::derive(move || t_string!(i18n, form.recipe_placeholder).into_owned()),
                            d,
                            |a| a.details.recipe.clone().unwrap_or_default(),
                            |a, v| a.details.recipe = non_empty(v),
                        )}
                    }
                        .into_any(),
                    ActionType::Measurement => view! {
                        {measure_field(Signal::derive(move || td_string!(i18n.get_locale(), form.height_cm, unit = Measure::Length.symbol(units.get())).into_owned()), Measure::Length, d, |a| a.details.plant_height_cm, |a, v| a.details.plant_height_cm = v)}
                    }
                        .into_any(),
                    ActionType::LightChange => view! {
                        {measure_field(Signal::derive(move || td_string!(i18n.get_locale(), form.canopy_cm, unit = Measure::Length.symbol(units.get())).into_owned()), Measure::Length, d, |a| a.details.height_cm, |a, v| a.details.height_cm = v)}
                        {num_field(Signal::derive(move || td_string!(i18n.get_locale(), form.dim_pct).into_owned()), "5", d, |a| a.details.dim_pct.map(f64::from), |a, v| a.details.dim_pct = clamp_int(v))}
                    }
                        .into_any(),
                    ActionType::TrichomeCheck => view! {
                        {num_field(Signal::derive(move || td_string!(i18n.get_locale(), form.cloudy_pct).into_owned()), "5", d, |a| a.details.cloudy_pct.map(f64::from), |a, v| a.details.cloudy_pct = clamp_int(v))}
                        {num_field(Signal::derive(move || td_string!(i18n.get_locale(), form.amber_pct).into_owned()), "5", d, |a| a.details.amber_pct.map(f64::from), |a, v| a.details.amber_pct = clamp_int(v))}
                    }
                        .into_any(),
                    ActionType::Harvest => view! {
                        {measure_field(Signal::derive(move || td_string!(i18n.get_locale(), form.wet_weight_g, unit = Measure::Weight.symbol(units.get())).into_owned()), Measure::Weight, d, |a| a.details.weight_g, |a, v| a.details.weight_g = v)}
                    }
                        .into_any(),
                    _ => ().into_any(),
                })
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

/// Scrolls a freshly logged entry into view and flashes it once the
/// re-rendered timeline carries its anchor: the form sits at the top
/// of the grow page while the entry lands at the bottom, so feedback
/// has to travel (impeccable critique).
fn flash_new_entry(id: &str) {
    let anchor = format!("entry-{id}");
    spawn_local(async move {
        // The story refresh re-renders on the next ticks; poll briefly
        // for the anchor instead of guessing a fixed delay.
        for _ in 0..20 {
            if let Some(element) = leptos::web_sys::window()
                .and_then(|window| window.document())
                .and_then(|document| document.get_element_by_id(&anchor))
            {
                element.scroll_into_view();
                let _ = element.class_list().add_1("entry-flash");
                return;
            }
            TimeoutFuture::new(100).await;
        }
    });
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

/// One labelled numeric input bound to a spot in the draft's details.
/// Hands focus to the card that just opened on the next frame, so
/// the tap that started the flow continues in the form.
fn focus_card(id: &'static str) {
    request_animation_frame(move || {
        if let Some(card) = web_sys::window()
            .and_then(|window| window.document())
            .and_then(|document| document.get_element_by_id(id))
            && let Some(element) = card.dyn_ref::<web_sys::HtmlElement>()
        {
            let _ = element.focus();
            element.scroll_into_view();
        }
    });
}

/// The watering-can fields Water and Feed share (spec §4.2): volume,
/// then pH and EC in and out.
fn can_fields(
    i18n: leptos_i18n::I18nContext<Locale>,
    units: Signal<leaflog_core::units::UnitSystem>,
    draft: RwSignal<ActionInput>,
) -> impl IntoView {
    let d = draft;
    view! {
        {measure_field(Signal::derive(move || td_string!(i18n.get_locale(), form.volume_ml, unit = Measure::Volume.symbol(units.get())).into_owned()), Measure::Volume, d, |a| a.details.volume_ml, |a, v| a.details.volume_ml = v)}
        {num_field(Signal::derive(move || td_string!(i18n.get_locale(), grow.ph_in).into_owned()), "0.1", d, |a| a.details.input_ph, |a, v| a.details.input_ph = v)}
        {num_field(Signal::derive(move || td_string!(i18n.get_locale(), grow.ph_out).into_owned()), "0.1", d, |a| a.details.runoff_ph, |a, v| a.details.runoff_ph = v)}
        {num_field(Signal::derive(move || td_string!(i18n.get_locale(), form.ec_in_us).into_owned()), "10", d, |a| a.details.input_ec_us.map(f64::from), |a, v| a.details.input_ec_us = clamp_int(v))}
        {num_field(Signal::derive(move || td_string!(i18n.get_locale(), form.ec_out_us).into_owned()), "10", d, |a| a.details.runoff_ec_us.map(f64::from), |a, v| a.details.runoff_ec_us = clamp_int(v))}
    }
}

/// A free-text field bound to a `String` slot of the action draft.
fn text_field(
    label: Signal<String>,
    placeholder: Signal<String>,
    draft: RwSignal<ActionInput>,
    read: impl Fn(&ActionInput) -> String + Clone + Send + 'static,
    write: impl Fn(&mut ActionInput, String) + Clone + Send + 'static,
) -> impl IntoView {
    view! {
        <ui::Field label=label>
            // A textarea, not a text input: the recipe is one line
            // per product (the numbered mix order, D168) and a text
            // input would strip the line breaks.
            <textarea
                class="textarea"
                rows="3"
                placeholder=move || placeholder.get()
                prop:value=move || read(&draft.get())
                on:input=move |ev| {
                    let value = event_target_value(&ev);
                    draft.update(|d| write(d, value));
                }
            />
        </ui::Field>
    }
}

fn num_field(
    label: Signal<String>,
    step: &'static str,
    draft: RwSignal<ActionInput>,
    read: impl Fn(&ActionInput) -> Option<f64> + Clone + Send + 'static,
    write: impl Fn(&mut ActionInput, Option<f64>) + Clone + Send + 'static,
) -> impl IntoView {
    view! { <ui::NumberField label=label step=step draft=draft read=read write=write /> }
}

fn measure_field(
    label: Signal<String>,
    measure: Measure,
    draft: RwSignal<ActionInput>,
    read: impl Fn(&ActionInput) -> Option<f64> + Clone + Send + 'static,
    write: impl Fn(&mut ActionInput, Option<f64>) + Clone + Send + 'static,
) -> impl IntoView {
    view! { <ui::NumberField label=label step="any" draft=draft read=read write=write minimum="0" measure=measure /> }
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

/// How long one grows-page list request may run before it is
/// abandoned and tried again (a stalled request must never pin the
/// page).
const REQUEST_TIMEOUT_MS: u32 = 10_000;

/// Fetches a JSON list for the grows page. A stalled request is
/// retried once by itself, so the page heals without a hard refresh;
/// a request that keeps timing out gives up. The timeout semantics
/// live in [`retry_once_after_timeout`], which is generic and
/// unit-tested natively — gloo's timer and request types are
/// wasm-only, so this wrapper only wires them up.
// WASM is single-threaded; the gloo timer/request types are not `Send`
// and `spawn_local` does not require it (same allowance as api.rs).
#[allow(clippy::future_not_send)]
async fn fetch_list<T: DeserializeOwned>(
    path: &str,
    timeout_message: String,
) -> Result<T, ApiFailure> {
    retry_once_after_timeout(
        || api::get::<T>(path),
        || TimeoutFuture::new(REQUEST_TIMEOUT_MS),
        || ApiFailure {
            status: 0,
            message: Some(timeout_message.clone()),
        },
    )
    .await
}

/// The grows-page list recovery (ticket 02) as pure control flow: at
/// most two attempts, each raced against a fresh deadline. A stalled
/// attempt — [`race_timeout`] yielding `None` — is retried once by
/// itself; any other outcome is final, and a second stall gives up
/// with `give_up()`. Generic over the attempt and deadline factories
/// so the timeout/retry semantics are unit-testable natively (gloo-net
/// and gloo-timers themselves are not).
// WASM is single-threaded; the gloo timer/request types are not `Send`
// and `spawn_local` does not require it (same allowance as api.rs).
#[allow(clippy::future_not_send)]
async fn retry_once_after_timeout<T, E, Attempt, Deadline>(
    mut attempt: impl FnMut() -> Attempt,
    mut deadline: impl FnMut() -> Deadline,
    give_up: impl FnOnce() -> E,
) -> Result<T, E>
where
    Attempt: Future<Output = Result<T, E>>,
    Deadline: Future<Output = ()>,
{
    for _ in 0..2 {
        match race_timeout(attempt(), deadline()).await {
            Some(Ok(value)) => return Ok(value),
            Some(Err(failure)) => return Err(failure),
            // The deadline lapsed with the request still in flight:
            // fall through to the retry — or, on the second attempt,
            // to the give-up error.
            None => {}
        }
    }
    Err(give_up())
}

/// Races one task against one deadline: `Some(outcome)` when the task
/// lands first, `None` once the deadline lapses (the losing task
/// future is dropped with the race, so a stalled request never
/// lingers).
// WASM is single-threaded; the gloo timer/request types are not `Send`
// and `spawn_local` does not require it (same allowance as api.rs).
#[allow(clippy::future_not_send)]
async fn race_timeout<T, D>(task: impl Future<Output = T>, deadline: D) -> Option<T>
where
    D: Future<Output = ()>,
{
    futures::pin_mut!(task);
    futures::pin_mut!(deadline);
    match futures::future::select(task, deadline).await {
        Either::Left((outcome, _timer)) => Some(outcome),
        Either::Right(((), _task)) => None,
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

/// Whether any structured fact is set — an empty `<dl class="facts">`
/// renders as dead margins, so it is omitted entirely. The recipe
/// counts once it holds more than whitespace (D168).
fn has_facts(details: &ActionDetails) -> bool {
    details.volume_ml.is_some()
        || details.input_ph.is_some()
        || details.runoff_ph.is_some()
        || details.input_ec_us.is_some()
        || details.runoff_ec_us.is_some()
        || details.plant_height_cm.is_some()
        || details
            .recipe
            .as_deref()
            .is_some_and(|recipe| !recipe.trim().is_empty())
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
mod landing_pick_tests {
    use super::pick_landing_grow;
    use leaflog_core::grows::{Grow, GrowStatus, PhotoperiodType, Tolerance};

    fn grow(id: &str, status: GrowStatus, updated_at: &str) -> Grow {
        Grow {
            id: id.to_owned(),
            name: id.to_owned(),
            feed_schedule_id: None,
            planned_veg_weeks: None,
            strain_label: String::new(),
            photoperiod: PhotoperiodType::default(),
            heat_tolerance: Tolerance::default(),
            cold_tolerance: Tolerance::default(),
            light_tolerance: Tolerance::default(),
            real_watts: None,
            dimmable: true,
            light_cycle: None,
            light_unavailable_as_off: false,
            substrate: "soil".to_owned(),
            started_on: "2026-01-01".to_owned(),
            status,
            notes: None,
            created_at: "2026-01-01T00:00:00Z".to_owned(),
            updated_at: updated_at.to_owned(),
        }
    }

    #[test]
    fn prefers_the_newest_active_grow() {
        let grows = [
            grow("old-active", GrowStatus::Active, "2026-01-02T00:00:00Z"),
            grow(
                "newest-archived",
                GrowStatus::Archived,
                "2026-03-01T00:00:00Z",
            ),
            grow("newest-active", GrowStatus::Active, "2026-02-01T00:00:00Z"),
        ];
        assert_eq!(pick_landing_grow(&grows), "newest-active");
    }

    #[test]
    fn falls_back_to_the_newest_grow_when_none_is_active() {
        let grows = [
            grow(
                "older-archived",
                GrowStatus::Archived,
                "2026-01-01T00:00:00Z",
            ),
            grow(
                "newest-archived",
                GrowStatus::Archived,
                "2026-03-01T00:00:00Z",
            ),
        ];
        assert_eq!(pick_landing_grow(&grows), "newest-archived");
    }

    #[test]
    fn empty_when_there_are_no_grows() {
        assert_eq!(pick_landing_grow(&[]), "");
    }
}

#[cfg(test)]
mod timeline_helpers {
    use super::{ActionDetails, has_facts};

    /// The facts grid is omitted unless at least one fact is set.
    #[test]
    fn facts_detected_only_when_a_field_is_set() {
        assert!(!has_facts(&ActionDetails::default()));
        let watered = ActionDetails {
            volume_ml: Some(250.0),
            ..ActionDetails::default()
        };
        assert!(has_facts(&watered));
        let fed = ActionDetails {
            recipe: Some("1. Bio Bloom 4 ml/L".into()),
            ..ActionDetails::default()
        };
        assert!(has_facts(&fed));
        let blank_recipe = ActionDetails {
            recipe: Some("  ".into()),
            ..ActionDetails::default()
        };
        assert!(!has_facts(&blank_recipe));
    }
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
mod timeout_retry_tests {
    use super::retry_once_after_timeout;
    use std::cell::Cell;
    use std::future::{Future, pending, ready};
    use std::pin::Pin;
    use std::time::Duration;

    /// A native deadline that lapses after `ms` milliseconds (std
    /// thread + oneshot). gloo's timer is wasm-only, so the tests
    /// drive the retry loop with plain futures instead.
    fn native_deadline(ms: u64) -> Pin<Box<dyn Future<Output = ()>>> {
        let (sender, receiver) = futures::channel::oneshot::channel();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(ms));
            let _ = sender.send(());
        });
        Box::pin(async move {
            let _ = receiver.await;
        })
    }

    // The ticket-02 recovery: a stalled request is retried by itself,
    // and the page takes the retry's answer — a fresh attempt, not
    // the future that never answered.
    #[test]
    fn stalled_first_attempt_is_retried_and_the_retry_lands() {
        let attempts = Cell::new(0_u32);
        let outcome = futures::executor::block_on(retry_once_after_timeout(
            || -> Pin<Box<dyn Future<Output = Result<&'static str, &'static str>>>> {
                let stalled = attempts.get() == 0;
                attempts.set(attempts.get() + 1);
                if stalled {
                    Box::pin(pending()) // the stalled request never answers
                } else {
                    Box::pin(ready(Ok("landed"))) // the retry answers
                }
            },
            || native_deadline(1),
            || "gave up",
        ));
        assert_eq!(outcome, Ok("landed"));
        assert_eq!(attempts.get(), 2);
    }

    // A request that keeps timing out gives up: two attempts total,
    // then the give-up error — never a page pinned forever.
    #[test]
    fn kept_stalling_gives_up_after_one_retry() {
        let attempts = Cell::new(0_u32);
        let outcome = futures::executor::block_on(retry_once_after_timeout(
            || -> Pin<Box<dyn Future<Output = Result<&'static str, &'static str>>>> {
                attempts.set(attempts.get() + 1);
                Box::pin(pending()) // every attempt stalls
            },
            || native_deadline(1),
            || "gave up",
        ));
        assert_eq!(outcome, Err("gave up"));
        assert_eq!(attempts.get(), 2);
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
