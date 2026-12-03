//! The grow overview's entry draft (D178): the open chip, its pre-filled
//! draft, the staged photos, the logged note and the undo stack as one
//! machine. The quick-add bar, the dialog, the feed section's
//! log-this-feed and the story's add buttons all open it; one save path
//! posts the draft (and each staged photo) to the API.

use gloo_timers::callback::Timeout;
use gloo_timers::future::TimeoutFuture;
use leaflog_core::Phase;
use leaflog_core::actions::{ActionDetails, ActionType};
use leaflog_core::grows::{ActionEntry, ActionInput};
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos::web_sys::FormData;

use crate::api;
use crate::grows::{empty_action, entry_to_input};
use crate::i18n::{Locale, td_string, use_i18n};
use crate::last_used;
use crate::ui::{self, PendingUndo, UNDO_WINDOW_MS, live_undo, now_ms};

const FORM_ID: &str = "quick-add-form";

/// One grow's entry form as a `Copy` handle over its signals: `open` is
/// every entry point, `save` the one posting path. The quick-add
/// dialog and the phase picker it opens are the form's two gates, so
/// their state lives here too (D194).
#[derive(Debug, Clone, Copy)]
pub struct EntryDraft {
    i18n: leptos_i18n::I18nContext<Locale>,
    timezone: RwSignal<String>,
    selected_plants: RwSignal<Vec<String>>,
    error: RwSignal<Option<String>>,
    chip: RwSignal<Option<ActionType>>,
    draft: RwSignal<ActionInput>,
    photo_files: RwSignal<Vec<leptos::web_sys::File>>,
    just_logged: RwSignal<bool>,
    undo_pending: RwSignal<Vec<PendingUndo<(String, ActionInput)>>>,
    undo_message: RwSignal<Option<String>>,
    dialog_open: RwSignal<bool>,
    pick_phase: RwSignal<Option<Phase>>,
    pick_date: RwSignal<String>,
}

impl EntryDraft {
    /// Builds the machine over the grow's page-level `error`; the logged
    /// note fades on the undo window's cadence and opening a chip drops
    /// the note and any staged photo.
    pub fn new(
        timezone: RwSignal<String>,
        selected_plants: RwSignal<Vec<String>>,
        error: RwSignal<Option<String>>,
    ) -> Self {
        let chip = RwSignal::<Option<ActionType>>::new(None);
        let draft = RwSignal::<ActionInput>::new(empty_action("UTC"));
        let photo_files = RwSignal::<Vec<leptos::web_sys::File>>::new(Vec::new());
        let just_logged = RwSignal::new(false);
        let undo_pending = RwSignal::<Vec<PendingUndo<(String, ActionInput)>>>::new(Vec::new());
        let undo_message = RwSignal::<Option<String>>::new(None);
        let dialog_open = RwSignal::new(false);
        let pick_phase = RwSignal::<Option<Phase>>::new(None);
        let pick_date = RwSignal::<String>::new(String::new());
        Effect::new(move |_| {
            if just_logged.get() {
                Timeout::new(u32::try_from(UNDO_WINDOW_MS).unwrap_or(0), move || {
                    just_logged.set(false);
                })
                .forget();
            }
        });
        Effect::new(move |_| {
            if chip.get().is_some() {
                just_logged.set(false);
            }
            photo_files.set(Vec::new());
        });
        Self {
            i18n: use_i18n(),
            timezone,
            selected_plants,
            error,
            chip,
            draft,
            photo_files,
            just_logged,
            undo_pending,
            undo_message,
            dialog_open,
            pick_phase,
            pick_date,
        }
    }

    /// Whether a chip's form is showing.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.chip.with(Option::is_some)
    }

    /// The chip whose form is showing.
    #[must_use]
    pub const fn chip(&self) -> RwSignal<Option<ActionType>> {
        self.chip
    }

    /// The draft behind the form.
    #[must_use]
    pub const fn draft(&self) -> RwSignal<ActionInput> {
        self.draft
    }

    /// Photos staged by the Foto form, uploaded on save.
    #[must_use]
    pub const fn photo_files(&self) -> RwSignal<Vec<leptos::web_sys::File>> {
        self.photo_files
    }

    /// Set by a save, until the next chip opens or the undo window lapses.
    #[must_use]
    pub const fn just_logged(&self) -> RwSignal<bool> {
        self.just_logged
    }

    /// The undo banner's caption; `None` hides the banner.
    #[must_use]
    pub const fn undo_message(&self) -> RwSignal<Option<String>> {
        self.undo_message
    }

    /// Opens the form on `kind` with the remembered values; a `date` pins
    /// the entry to that day's noon instead of now.
    pub fn open(&self, kind: ActionType, date: Option<String>, remembered: ActionDetails) {
        let mut input = prefilled(
            kind,
            &self.timezone.get_untracked(),
            &self.selected_plants.get_untracked(),
            remembered,
        );
        if let Some(date) = date {
            input.occurred_at = format!("{date}T12:00");
        }
        self.draft.set(input);
        self.chip.set(Some(kind));
        ui::focus_soon(FORM_ID);
    }

    /// Opens a Feed draft carrying the schedule's numbered `recipe`.
    pub fn open_feed(&self, recipe: String) {
        let mut remembered = last_used::load(ActionType::Feed);
        remembered.recipe = Some(recipe);
        self.open(ActionType::Feed, None, remembered);
    }

    /// Closes the form without saving.
    pub fn close(&self) {
        self.chip.set(None);
    }

    /// Whether the quick-add dialog is showing.
    #[must_use]
    pub fn dialog_is_open(&self) -> bool {
        self.dialog_open.get()
    }

    /// Shows the quick-add dialog.
    pub fn open_dialog(&self) {
        self.dialog_open.set(true);
    }

    /// Closes the quick-add dialog from a pick; its own Close button,
    /// a backdrop tap or Escape reports back through [`Self::dialog_closed`].
    pub fn close_dialog(&self) {
        self.dialog_open.set(false);
        crate::quick_add::close_dialog();
    }

    /// Records the dialog having closed on its own.
    pub fn dialog_closed(&self) {
        self.dialog_open.set(false);
    }

    /// Whether the phase-picker form is showing.
    #[must_use]
    pub fn phase_pick_open(&self) -> bool {
        self.pick_phase.with(Option::is_some)
    }

    /// The phase the picker form is set to; `None` while it is closed.
    #[must_use]
    pub const fn phase_pick(&self) -> RwSignal<Option<Phase>> {
        self.pick_phase
    }

    /// The picker form's optional day (empty: today).
    #[must_use]
    pub const fn pick_date(&self) -> RwSignal<String> {
        self.pick_date
    }

    /// Swaps the entry form for the phase-picker form on `phase`
    /// (D073, D148): the pick pins to today until a day is chosen, and
    /// the picker takes focus.
    pub fn open_phase_pick(&self, phase: Phase) {
        self.close();
        self.close_dialog();
        self.pick_date.set(String::new());
        self.pick_phase.set(Some(phase));
        ui::focus_soon(crate::grows::PHASE_PICKER_ID);
    }

    /// Closes the phase-picker form (Cancel, or a recorded pick).
    pub fn close_phase_pick(&self) {
        self.pick_phase.set(None);
        self.pick_date.set(String::new());
    }

    /// Posts the draft under `grow_id`, remembers its values (D167) and
    /// calls `on_saved` once the timeline should reload.
    pub fn save(&self, grow_id: String, on_saved: impl Fn() + Send + 'static) {
        let entry = *self;
        let input = self.draft.get_untracked();
        spawn_local(async move {
            if input.action_type == ActionType::Photo {
                let files = entry.photo_files.get_untracked();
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
                        api::post_form(&format!("api/grows/{grow_id}/photos"), &form).await
                    {
                        entry.error.set(Some(api::failure_text(
                            &failure,
                            entry.i18n.get_locale_untracked(),
                        )));
                        failed = true;
                    }
                }
                // A failed upload leaves the entry with its error surfaced:
                // the photo can be re-uploaded from the gallery, not
                // silently lost with the entry.
                if !failed {
                    entry.chip.set(None);
                    entry.photo_files.set(Vec::new());
                    entry.error.set(None);
                    entry.just_logged.set(true);
                }
                on_saved();
                return;
            }
            match api::post::<ActionInput, ActionEntry>(
                &format!("api/grows/{grow_id}/actions?local_time=true"),
                &input,
            )
            .await
            {
                Ok(logged) => {
                    entry.chip.set(None);
                    entry.photo_files.set(Vec::new());
                    entry.error.set(None);
                    entry.just_logged.set(true);
                    last_used::store(input.action_type, &input.details);
                    flash_new_entry(&logged.id);
                    on_saved();
                }
                Err(failure) => entry.error.set(Some(api::failure_text(
                    &failure,
                    entry.i18n.get_locale_untracked(),
                ))),
            }
        });
    }

    /// Deletes one timeline entry without a confirmation and records it
    /// for Undo (D126); the banner names the latest delete.
    pub fn delete_entry(&self, entry: ActionEntry, on_saved: impl Fn() + Send + 'static) {
        self.undo_pending.update(|records| {
            records.push(PendingUndo {
                recorded_at_ms: now_ms(),
                payload: (entry.id.clone(), entry_to_input(&entry)),
            });
        });
        self.undo_message.set(Some(self.deleted_caption()));
        let machine = *self;
        let entry_id = entry.id;
        spawn_local(async move {
            // The delete endpoint is global (api/actions/{id}); the
            // grow-scoped route only lists and creates.
            match api::delete(&format!("api/actions/{entry_id}")).await {
                Ok(()) => {
                    machine.error.set(None);
                    on_saved();
                }
                Err(failure) => {
                    // The entry is still on the timeline: drop exactly this
                    // delete's record, keyed by the entry id so a collision
                    // between two rapid deletes cannot take the wrong one —
                    // Undo must not re-create a duplicate.
                    machine
                        .undo_pending
                        .update(|records| records.retain(|record| record.payload.0 != entry_id));
                    let caption = machine.undo_pending.with(|records| {
                        live_undo(records, now_ms(), UNDO_WINDOW_MS)
                            .map(|_| machine.deleted_caption())
                    });
                    machine.undo_message.set(caption);
                    machine.error.set(Some(api::failure_text(
                        &failure,
                        machine.i18n.get_locale_untracked(),
                    )));
                }
            }
        });
    }

    /// Re-POSTs the live delete's captured payload; a lapsed window is the
    /// same as dismissing.
    pub fn undo_delete(&self, grow_id: String, on_saved: impl Fn() + Send + 'static) {
        let records = self.undo_pending.get();
        let Some(record) = live_undo(&records, now_ms(), UNDO_WINDOW_MS).cloned() else {
            self.dismiss_undo();
            return;
        };
        self.dismiss_undo();
        let machine = *self;
        spawn_local(async move {
            let (_, input) = record.payload;
            // Undo re-POSTs the captured payload; the backend mints a new id
            // and re-derives phase and grow day from the same occurred_at
            // (D126 — ids are internal).
            match api::post::<ActionInput, ActionEntry>(
                &format!("api/grows/{grow_id}/actions"),
                &input,
            )
            .await
            {
                Ok(_) => {
                    machine.error.set(None);
                    on_saved();
                }
                Err(failure) => machine.error.set(Some(api::failure_text(
                    &failure,
                    machine.i18n.get_locale_untracked(),
                ))),
            }
        });
    }

    /// Clears the undo stack and its banner.
    pub fn dismiss_undo(&self) {
        self.undo_pending.set(Vec::new());
        self.undo_message.set(None);
    }

    fn deleted_caption(&self) -> String {
        td_string!(self.i18n.get_locale_untracked(), entries.deleted).into_owned()
    }
}

/// The draft for `kind`: now, the selected plants and the values logged
/// last for that type (D167); notes never carry over.
#[must_use]
fn prefilled(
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

/// Scrolls a freshly logged entry into view and flashes it once the
/// re-rendered timeline carries its anchor: the form sits at the top
/// of the grow page while the entry lands at the bottom, so feedback
/// has to travel (impeccable critique).
fn flash_new_entry(id: &str) {
    let anchor = format!("entry-{id}");
    spawn_local(async move {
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

#[cfg(test)]
mod tests {
    use super::*;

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
