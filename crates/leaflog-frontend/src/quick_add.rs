//! Quick add (D167): the four everyday entries — water, feed, photo,
//! note — sit on the grow page as a bar, in the header on desktop and
//! as a sticky dock on phones. Each tap opens the inline form
//! pre-filled with the values logged last time (two taps to a logged
//! entry). "More…" opens the native modal dialog that groups all
//! seventeen actions by grow work (D122, D148) with Lucide SVG icons
//! (ticket 06, spec 95b2e66).

use crate::grows::empty_action;
use crate::i18n::{Locale, t, t_string, use_i18n};
use crate::labels;
use crate::last_used;
use leaflog_core::Phase;
use leaflog_core::actions::{ActionDetails, ActionType};
use leaflog_core::grows::ActionInput;
use leptos::callback::Callback;
use leptos::prelude::*;
use leptos_i18n::td_string;
use leptos_icons::Icon;
use wasm_bindgen::JsCast;

/// The dialog element's id: the bars' "More…" triggers point at it
/// with `aria-controls`.
pub const DIALOG_ID: &str = "quick-add-dialog";

/// The actions the bar offers directly (D167), in tap order: the
/// watering-can and phone-camera loop that covers most entries.
pub const DIRECT: [ActionType; 4] = [
    ActionType::Water,
    ActionType::Feed,
    ActionType::Photo,
    ActionType::Note,
];

/// One named section of the quick-add dialog. The taxonomy splits the
/// sixteen actions by grow work — watering/feeding, plant care,
/// environment, observations, milestones — so the tent-first grower
/// taps a labelled 44px target instead of scanning a flat menu (D122).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GroupKey {
    /// Watering and nutrient feeding.
    Watering,
    /// Hands-on plant work: trim, train, transplant, pest care.
    PlantCare,
    /// The grow environment: lights, climate, lamp settings.
    Environment,
    /// Look-and-record checks: measurement, photo, note, trichomes.
    Observations,
    /// Events that move the diary: flip, harvest, dry/cure check.
    Milestones,
}

impl GroupKey {
    /// The localized group heading.
    fn label(self, locale: Locale) -> String {
        match self {
            Self::Watering => td_string!(locale, quick_add.group_watering).to_owned(),
            Self::PlantCare => td_string!(locale, quick_add.group_plant_care).to_owned(),
            Self::Environment => td_string!(locale, quick_add.group_environment).to_owned(),
            Self::Observations => td_string!(locale, quick_add.group_observations).to_owned(),
            Self::Milestones => td_string!(locale, quick_add.group_milestones).to_owned(),
        }
    }
}

/// The dialog's action groups: every [`ActionType`], each kept in
/// the chip order the pre-picker row had (spec §4.2). `PhaseChange`
/// sits in Milestones as "Set phase" — the grow page's phase-picker
/// form moved here (D148).
fn action_groups() -> Vec<(GroupKey, Vec<ActionType>)> {
    vec![
        (
            GroupKey::Watering,
            vec![ActionType::Water, ActionType::Feed],
        ),
        (
            GroupKey::PlantCare,
            vec![
                ActionType::TrimDefoliate,
                ActionType::Train,
                ActionType::Transplant,
                ActionType::PestIpm,
            ],
        ),
        (
            GroupKey::Environment,
            vec![
                ActionType::Lights,
                ActionType::EnvChange,
                ActionType::LightChange,
            ],
        ),
        (
            GroupKey::Observations,
            vec![
                ActionType::Measurement,
                ActionType::Photo,
                ActionType::Note,
                ActionType::TrichomeCheck,
            ],
        ),
        (
            GroupKey::Milestones,
            vec![
                ActionType::Flip,
                ActionType::Harvest,
                ActionType::DryCureCheck,
                ActionType::PhaseChange,
            ],
        ),
    ]
}

/// The Lucide icon for a quick-add action; every picker action has
/// one (D148 gave `PhaseChange` the signpost), so the caller renders
/// it unconditionally.
fn icon_for(kind: ActionType) -> icondata_core::Icon {
    match kind {
        ActionType::Lights => icondata_lu::LuLightbulb,
        ActionType::Water => icondata_lu::LuDroplets,
        ActionType::Feed => icondata_lu::LuFlaskConical,
        ActionType::TrimDefoliate => icondata_lu::LuScissors,
        ActionType::Train => icondata_lu::LuWaypoints,
        ActionType::Transplant => icondata_lu::LuReplace,
        ActionType::Flip => icondata_lu::LuSunMoon,
        ActionType::PestIpm => icondata_lu::LuBug,
        ActionType::EnvChange => icondata_lu::LuFan,
        ActionType::LightChange => icondata_lu::LuSlidersVertical,
        ActionType::Measurement => icondata_lu::LuRuler,
        ActionType::Photo => icondata_lu::LuCamera,
        ActionType::Note => icondata_lu::LuPencil,
        ActionType::TrichomeCheck => icondata_lu::LuZoomIn,
        ActionType::Harvest => icondata_lu::LuWheat,
        ActionType::DryCureCheck => icondata_lu::LuHourglass,
        ActionType::PhaseChange => icondata_lu::LuSignpost,
    }
}

/// localStorage key holding the most recent quick-add picks, most
/// recent first, as the actions' stable `snake_case` keys — the same
/// wire encoding the database and API use (D127).
const RECENTS_KEY: &str = "leaflog.quick-add-recents";

/// How many recent picks the dialog remembers (D127).
const RECENTS_MAX: usize = 3;

/// The updated recents list after picking `picked`: most recent
/// first, deduplicated (a re-pick moves the entry to the front),
/// capped at `max` entries.
#[must_use]
fn update_recents(existing: &[String], picked: &str, max: usize) -> Vec<String> {
    let mut updated = vec![picked.to_owned()];
    updated.extend(
        existing
            .iter()
            .filter(|key| key.as_str() != picked)
            .cloned(),
    );
    updated.truncate(max);
    updated
}

/// Parses a stored wire key back to the picker action it selects.
/// Unknown keys (older or tampered storage) and `PhaseChange` (never
/// offered by the picker) degrade to "not recent".
#[must_use]
fn parse_key(key: &str) -> Option<ActionType> {
    let kind = ActionType::all()
        .into_iter()
        .find(|kind| kind.label() == key)?;
    (kind != ActionType::PhaseChange).then_some(kind)
}

/// Reads the stored recent picks; a missing or locked-down storage
/// area (private mode) degrades to no recents.
fn load_recents() -> Vec<ActionType> {
    stored_keys()
        .iter()
        .filter_map(|key| parse_key(key))
        .collect()
}

/// The stored recents keys as written; an unreadable store reads
/// empty (the list starts over).
fn stored_keys() -> Vec<String> {
    web_sys::window()
        .and_then(|window| window.local_storage().ok().flatten())
        .and_then(|storage| storage.get_item(RECENTS_KEY).ok().flatten())
        .and_then(|raw| serde_json::from_str::<Vec<String>>(&raw).ok())
        .unwrap_or_default()
}

/// Persists the recent picks per browser; a locked-down storage area
/// is ignored (the session keeps its recents in memory).
fn save_recents(keys: &[String]) {
    if let Some(storage) =
        web_sys::window().and_then(|window| window.local_storage().ok().flatten())
        && let Ok(raw) = serde_json::to_string(keys)
    {
        let _ = storage.set_item(RECENTS_KEY, &raw);
    }
}

/// Remembers `kind` as the latest pick (D127), whatever path led to
/// it — a bar tap or a dialog chip.
fn record_recent(kind: ActionType) {
    let stored = stored_keys();
    save_recents(&update_recents(&stored, kind.label(), RECENTS_MAX));
}

/// The button label for a picker action: `PhaseChange` reads "Set
/// phase" here — the boundary pick's own verb (D148) — while the
/// timeline keeps the event's generic "Phase change" caption.
fn picker_label(locale: Locale, kind: ActionType) -> String {
    if kind == ActionType::PhaseChange {
        return td_string!(locale, grow.set_phase).to_owned();
    }
    labels::action_label(locale, kind)
}

/// The draft a pick opens (D167): the picked type on a fresh draft,
/// the grow page's selected plants, and the structured values logged
/// last time for that type. The stamp stays "now" and notes never
/// carry over.
#[must_use]
pub fn prefilled(
    kind: ActionType,
    timezone: &str,
    plants: &[String],
    remembered: ActionDetails,
) -> ActionInput {
    let mut draft = empty_action(timezone);
    draft.action_type = kind;
    draft.plant_ids = plants.to_vec();
    draft.details = remembered;
    draft
}

/// Closes the dialog natively when it is open. Closing a closed
/// dialog is a no-op, so a bar tap shares the call.
fn close_dialog() {
    if let Some(el) = document().get_element_by_id(DIALOG_ID)
        && let Ok(dialog) = el.dyn_into::<web_sys::HtmlDialogElement>()
    {
        dialog.close();
    }
}

/// Hands focus to the card that just opened, on the next frame, so
/// the click that started the flow continues in the form.
fn focus_soon(id: &'static str) {
    request_animation_frame(move || {
        if let Some(card) = document().get_element_by_id(id)
            && let Some(el) = card.dyn_ref::<web_sys::HtmlElement>()
        {
            let _ = el.focus();
            el.scroll_into_view();
        }
    });
}

/// The pick handlers the bar and the dialog share. Picking sets the
/// entry's type on a pre-filled draft (D167) and opens the form card;
/// the Set-phase branch (D148) opens the grow page's phase form
/// instead. Both lower `open` — the dialog's own signal — and close
/// it natively, which is a no-op for a bar tap.
pub fn pickers(
    chip: RwSignal<Option<ActionType>>,
    draft: RwSignal<ActionInput>,
    pick_phase: RwSignal<Option<Phase>>,
    pick_date: RwSignal<String>,
    selected_plants: RwSignal<Vec<String>>,
    timezone: Signal<String>,
    open: RwSignal<bool>,
) -> (Callback<ActionType>, Callback<Phase>) {
    let pick = Callback::new(move |kind: ActionType| {
        let remembered = last_used::load(kind);
        draft.set(prefilled(
            kind,
            &timezone.get_untracked(),
            &selected_plants.get_untracked(),
            remembered,
        ));
        chip.set(Some(kind));
        record_recent(kind);
        open.set(false);
        close_dialog();
        focus_soon("quick-add-form");
    });
    // The Set-phase branch (D148): seed the phase form (flower is
    // the common boundary; the select changes it), clear the
    // backdate field and open the same inline card loop.
    let pick_phase_action = Callback::new(move |phase: Phase| {
        pick_phase.set(Some(phase));
        pick_date.set(String::new());
        chip.set(None);
        open.set(false);
        close_dialog();
        focus_soon("phase-picker");
    });
    (pick, pick_phase_action)
}

/// One labelled group of dialog buttons: the recents row (D127) and
/// the taxonomy groups share this rendering, so a recent behaves and
/// looks exactly like its taxonomy chip. The Set-phase entry (D148)
/// rides along as a `pick_phase` click instead of a draft pick.
fn action_group(
    locale: Locale,
    heading: String,
    actions: Vec<ActionType>,
    pick: Callback<ActionType>,
    pick_phase: Callback<Phase>,
) -> impl IntoView {
    view! {
        <section class="mt-3">
            <h3 class="m-0 mb-2 text-xs font-semibold uppercase tracking-wider text-base-content/70">
                {heading}
            </h3>
            <div class="grid grid-cols-[repeat(auto-fill,minmax(7rem,1fr))] gap-2">
                {actions
                    .into_iter()
                    .map(|kind| {
                        // Set phase (D148): the boundary pick opens the
                        // inline phase form, not the generic action
                        // draft — the semantic event_for_pick composes
                        // at save time from the grow's photoperiod.
                        let on_click: Box<dyn Fn(leptos::ev::MouseEvent) + 'static> =
                            if kind == ActionType::PhaseChange {
                                Box::new(move |_| pick_phase.run(Phase::Flower))
                            } else {
                                Box::new(move |_| pick.run(kind))
                            };
                        view! {
                            <button
                                type="button"
                                class="btn min-h-11"
                                on:click=on_click
                            >
                                {view! { <Icon icon=icon_for(kind) /> }}
                                {picker_label(locale, kind)}
                            </button>
                        }
                    })
                    .collect::<Vec<_>>()}
            </div>
        </section>
    }
}

/// The dock's icon size: a toolbar glyph reads a step larger than
/// the header row's inline one.
const DOCK_ICON: &str = "1.375rem";

/// One bar button: icon plus label in the header row, icon over label
/// in the phone dock.
fn bar_button(
    kind: ActionType,
    label: String,
    dock: bool,
    on_click: impl Fn(leptos::ev::MouseEvent) + 'static,
) -> impl IntoView {
    let class = if dock {
        "btn btn-ghost min-h-14 flex-1 flex-col gap-0.5 text-xs px-1"
    } else {
        "btn btn-outline btn-sm"
    };
    let icon_size = dock.then(|| DOCK_ICON.to_owned());
    view! {
        <button type="button" class=class on:click=on_click>
            {view! { <Icon icon=icon_for(kind) width=icon_size.clone() height=icon_size /> }}
            <span>{label}</span>
        </button>
    }
}

/// The quick-add bar (D167): Water · Feed · Photo · Note as direct
/// taps, then "More…" for the dialog. `dock` selects the phone
/// layout — a hairline-topped toolbar of icon-over-label segments
/// that sticks to the bottom edge while the page scrolls — while the
/// header layout is a row of outline buttons beside the grow actions.
/// The grow page renders both and shows one per breakpoint.
#[component]
pub(crate) fn QuickAddBar(
    /// Opens the pre-filled form for the tapped action.
    pick: Callback<ActionType>,
    /// The dialog's open signal; "More…" raises it.
    open: RwSignal<bool>,
    /// The phone dock layout instead of the header row.
    dock: bool,
) -> impl IntoView {
    let i18n = use_i18n();
    let locale = i18n.get_locale_untracked();
    let wrapper = if dock {
        "sticky bottom-0 z-20 -mx-5 mt-6 flex items-stretch border-t border-base-300 bg-base-100 px-2 pt-1 pb-[max(0.375rem,env(safe-area-inset-bottom))] lg:hidden"
    } else {
        "hidden flex-wrap items-center gap-1.5 lg:flex"
    };
    let more_class = if dock {
        "btn btn-ghost min-h-14 flex-1 flex-col gap-0.5 text-xs px-1"
    } else {
        "btn btn-ghost btn-sm"
    };
    let icon_size = dock.then(|| DOCK_ICON.to_owned());
    view! {
        <div role="group" aria-label=move || t_string!(i18n, quick_add.trigger).into_owned() class=wrapper>
            {DIRECT
                .iter()
                .map(|kind| {
                    bar_button(*kind, labels::action_label(locale, *kind), dock, move |_| pick.run(*kind))
                })
                .collect::<Vec<_>>()}
            <button
                type="button"
                class=more_class
                aria-haspopup="dialog"
                aria-controls=DIALOG_ID
                aria-expanded=move || if open.get() { "true" } else { "false" }
                on:click=move |_| open.set(true)
            >
                {view! { <Icon icon=icondata_lu::LuEllipsis width=icon_size.clone() height=icon_size /> }}
                <span>{t!(i18n, quick_add.more)}</span>
            </button>
        </div>
    }
}

/// The quick-add dialog (ticket 06, D122, D148): a native modal
/// `<dialog>` — the browser owns the focus trap, the Escape cancel
/// and the focus restore to the trigger, while daisyUI's `modal`
/// chrome draws backdrop and box. Actions sit in labelled groups of
/// 44px buttons, one Lucide SVG each; the last three picks resurface
/// in a "Recent" group at the top (D127). Opening is signal-driven
/// (D167): the header bar and the phone dock both raise `open`, and
/// every close path lowers it.
#[component]
pub(crate) fn QuickAddDialog(
    /// Opens the pre-filled form for the picked action.
    pick: Callback<ActionType>,
    /// Opens the grow page's phase form (Set phase, D148).
    pick_phase: Callback<Phase>,
    /// Raised by any "More…" trigger; the dialog opens on it.
    open: RwSignal<bool>,
) -> impl IntoView {
    let i18n = use_i18n();
    let dialog = NodeRef::<leptos::html::Dialog>::new();
    let recents = RwSignal::new(Vec::<ActionType>::new());

    // showModal puts the dialog in the top layer: the browser then
    // traps Tab, closes on Escape and restores focus to the trigger
    // on its own — no manual key handling needed. The stored recents
    // are read once per open (D127), not reactively.
    Effect::new(move |_| {
        if !open.get() {
            return;
        }
        let Some(el) = dialog.get_untracked() else {
            return;
        };
        let el = el.unchecked_into::<web_sys::HtmlDialogElement>();
        if el.open() {
            return;
        }
        recents.set(load_recents());
        let _ = el.show_modal();
        // Focus the first action on the next frame, after the top
        // layer has rendered (focusing a hidden element is a no-op).
        request_animation_frame(move || {
            if let Some(first) = el.query_selector("button").ok().flatten()
                && let Some(btn) = first.dyn_ref::<web_sys::HtmlElement>()
            {
                let _ = btn.focus();
            }
        });
    });

    view! {
        <dialog
            node_ref=dialog
            id=DIALOG_ID
            class="modal"
            aria-modal="true"
            aria-labelledby="quick-add-dialog-title"
            // Escape (cancel), the backdrop form and a pick all close
            // natively; this event lowers the signal on every path.
            on:close=move |_| open.set(false)
        >
            <div class="modal-box">
                <h2 id="quick-add-dialog-title" class="m-0 text-lg font-semibold">
                    {t!(i18n, quick_add.dialog_title)}
                </h2>
                {move || {
                    let locale = i18n.get_locale();
                    let groups = action_groups()
                        .into_iter()
                        .map(|(key, actions)| action_group(locale, key.label(locale), actions, pick, pick_phase))
                        .collect::<Vec<_>>();
                    // The recents group leads only when there is
                    // something remembered (D127).
                    let recent = recents.get();
                    let recents_group = (!recent.is_empty()).then(|| {
                        action_group(
                            locale,
                            td_string!(locale, quick_add.recents_heading).to_owned(),
                            recent,
                            pick,
                            pick_phase,
                        )
                    });
                    view! {
                        <>
                            {recents_group}
                            {groups}
                        </>
                    }
                }}
            </div>
            // Clicking the backdrop submits this method=dialog form,
            // which closes the dialog natively (HTML spec behaviour).
            <form method="dialog" class="modal-backdrop">
                <button aria-label=move || t_string!(i18n, quick_add.close).into_owned()></button>
            </form>
        </dialog>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_recents_storage_key_is_namespaced_to_leaflog() {
        assert_eq!(RECENTS_KEY, "leaflog.quick-add-recents");
    }

    #[test]
    fn empty_history_gains_the_pick() {
        assert_eq!(update_recents(&[], "water", RECENTS_MAX), vec!["water"]);
    }

    #[test]
    fn re_picking_moves_the_entry_to_the_front() {
        let existing = vec!["water".to_owned(), "feed".to_owned(), "note".to_owned()];
        assert_eq!(
            update_recents(&existing, "feed", RECENTS_MAX),
            vec!["feed", "water", "note"]
        );
    }

    #[test]
    fn capping_evicts_the_oldest_entry() {
        let existing = vec!["water".to_owned(), "feed".to_owned(), "note".to_owned()];
        assert_eq!(
            update_recents(&existing, "trim_defoliate", 3),
            vec!["trim_defoliate", "water", "feed"]
        );
    }

    #[test]
    fn unrelated_entries_keep_their_order_after_the_pick() {
        let existing = vec!["water".to_owned(), "note".to_owned()];
        assert_eq!(
            update_recents(&existing, "photo", RECENTS_MAX),
            vec!["photo", "water", "note"]
        );
    }

    #[test]
    fn max_zero_remembers_nothing() {
        let existing = vec!["water".to_owned()];
        assert_eq!(update_recents(&existing, "feed", 0), Vec::<String>::new());
    }

    #[test]
    fn every_picker_action_has_a_distinct_icon() {
        let mut seen = Vec::new();
        let grouped = action_groups().into_iter().flat_map(|(_, actions)| actions);
        for kind in grouped {
            let icon = icon_for(kind);
            assert!(!seen.contains(&icon), "duplicate icon for {}", kind.label());
            seen.push(icon);
        }
        assert_eq!(seen.len(), 17);
    }

    #[test]
    fn action_groups_carry_every_action_exactly_once() {
        let grouped: Vec<ActionType> = action_groups()
            .into_iter()
            .flat_map(|(_, actions)| actions)
            .collect();
        for kind in ActionType::all() {
            let count = grouped.iter().filter(|g| **g == kind).count();
            assert_eq!(count, 1, "action {} appears {} times", kind.label(), count);
        }
    }

    #[test]
    fn phase_change_sits_last_in_milestones() {
        let milestones = action_groups()
            .into_iter()
            .find(|(key, _)| *key == GroupKey::Milestones)
            .map(|(_, actions)| actions)
            .unwrap_or_default();
        assert_eq!(milestones.last(), Some(&ActionType::PhaseChange));
    }

    #[test]
    fn groups_preserve_the_chip_order_within_each_group() {
        let chip_order: Vec<ActionType> = ActionType::all().into();
        for (key, actions) in action_groups() {
            let expected: Vec<ActionType> = chip_order
                .iter()
                .copied()
                .filter(|kind| actions.contains(kind))
                .collect();
            assert_eq!(actions, expected, "group {key:?} scrambles chip order");
        }
    }

    #[test]
    fn the_dialog_groups_seventeen_actions_in_total() {
        let total: usize = action_groups()
            .into_iter()
            .map(|(_, actions)| actions.len())
            .sum();
        assert_eq!(total, 17);
    }

    #[test]
    fn every_group_has_a_localized_label() {
        for (key, _) in action_groups() {
            assert!(!key.label(Locale::en).is_empty(), "no en label for {key:?}");
            assert!(!key.label(Locale::de).is_empty(), "no de label for {key:?}");
        }
    }

    #[test]
    fn the_bar_offers_the_everyday_four_in_tap_order() {
        assert_eq!(
            DIRECT,
            [
                ActionType::Water,
                ActionType::Feed,
                ActionType::Photo,
                ActionType::Note,
            ]
        );
        for kind in DIRECT {
            assert_ne!(kind, ActionType::PhaseChange, "set phase is not a bar tap");
        }
    }

    #[test]
    fn a_prefilled_draft_carries_type_plants_and_last_values() {
        let remembered = ActionDetails {
            volume_ml: Some(250.0),
            ..ActionDetails::default()
        };
        let plants = vec!["p-1".to_owned(), "p-2".to_owned()];
        let draft = prefilled(ActionType::Water, "UTC", &plants, remembered);
        assert_eq!(draft.action_type, ActionType::Water);
        assert_eq!(draft.plant_ids, plants);
        assert_eq!(draft.details.volume_ml, Some(250.0));
        assert_eq!(draft.details.target_phase, None);
        assert!(draft.notes.is_none(), "notes never carry over");
        assert!(!draft.occurred_at.is_empty(), "the stamp stays now");
    }

    #[test]
    fn a_prefilled_draft_copies_the_plant_list() {
        let plants = vec!["p-1".to_owned()];
        let draft = prefilled(ActionType::Note, "UTC", &plants, ActionDetails::default());
        assert_eq!(draft.plant_ids, vec!["p-1".to_owned()]);
    }
}
