use super::support::*;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use wasm_bindgen_test::wasm_bindgen_test;

use leaflog_core::actions::{ActionDetails, ActionType};
use leaflog_core::grows::ActionEntry;
use leptos::prelude::*;

/// The entry machine over a grow that selected one plant; the draft is
/// built inside the mount because it needs the owner and the i18n
/// context, and handed back through a slot for the assertions.
fn machine() -> (
    Mounted<impl IntoView>,
    crate::entry_draft::EntryDraft,
    RwSignal<Option<String>>,
) {
    let slot = RwSignal::new(None::<crate::entry_draft::EntryDraft>);
    let error = RwSignal::new(None);
    let (slot2, error2) = (slot, error);
    let mount = Mounted::new(move || {
        with_i18n(move || {
            let selected_plants = RwSignal::new(vec!["p-1".to_owned()]);
            let timezone = RwSignal::new("UTC".to_owned());
            let entry = crate::entry_draft::EntryDraft::new(timezone, selected_plants, error2);
            slot2.set(Some(entry));
        })
    });
    let entry = slot.get_untracked().expect("the entry draft mounted");
    (mount, entry, error)
}

fn sample_entry() -> ActionEntry {
    serde_json::from_value(serde_json::json!({
        "id": "a1",
        "grow_id": "g1",
        "plant_ids": ["p-1"],
        "occurred_at": "2026-05-04T08:30:00Z",
        "action_type": "water",
        "phase": "vegetative",
        "grow_day": 12,
        "details": {"volume_ml": 250.0, "input_ph": 6.3},
        "notes": "ran clear runoff",
        "appearance_tags": [],
        "created_at": "2026-05-04T08:30:00Z",
        "updated_at": "2026-05-04T08:30:00Z"
    }))
    .expect("a sample entry")
}

#[wasm_bindgen_test(async)]
async fn an_opened_draft_pins_the_day_and_carries_the_remembered_values() {
    fresh_environment();
    let (_mount, entry, _error) = machine();
    entry.open(
        ActionType::Water,
        Some("2026-05-04".to_owned()),
        ActionDetails {
            volume_ml: Some(250.0),
            ..ActionDetails::default()
        },
    );
    assert!(entry.is_open());
    assert_eq!(entry.chip().get(), Some(ActionType::Water));
    let draft = entry.draft().get();
    assert_eq!(
        draft.occurred_at, "2026-05-04T12:00",
        "a story day pins noon"
    );
    assert_eq!(draft.details.volume_ml, Some(250.0));
    assert_eq!(
        draft.plant_ids,
        ["p-1"],
        "the selected plants seed the draft"
    );
    entry.open(ActionType::Water, None, ActionDetails::default());
    assert_ne!(
        entry.draft().get().occurred_at,
        "2026-05-04T12:00",
        "without a day the stamp is now"
    );
    assert_eq!(
        entry.draft().get().details.volume_ml,
        None,
        "only the remembered values pre-fill"
    );
    entry.close();
    assert!(!entry.is_open());
}

#[wasm_bindgen_test(async)]
async fn open_feed_carries_the_numbered_recipe() {
    fresh_environment();
    let (_mount, entry, _error) = machine();
    entry.open_feed("1. Bio Bloom 4 ml/L".to_owned());
    assert_eq!(entry.chip().get(), Some(ActionType::Feed));
    assert_eq!(
        entry.draft().get().details.recipe.as_deref(),
        Some("1. Bio Bloom 4 ml/L")
    );
}

#[wasm_bindgen_test(async)]
async fn opening_a_chip_drops_the_logged_note_and_the_staged_photos() {
    fresh_environment();
    let (_mount, entry, _error) = machine();
    entry.just_logged().set(true);
    let file = web_sys::File::new_with_str_sequence(&js_sys::Array::new().into(), "a.jpg")
        .expect("a staged photo");
    entry.photo_files().set(vec![file]);
    entry.open(ActionType::Water, None, ActionDetails::default());
    assert!(
        try_wait_for(&mut || {
            !entry.just_logged().get() && entry.photo_files().get().is_empty()
        })
        .await,
        "a chip change clears the note and the staged files"
    );
}

#[wasm_bindgen_test(async)]
async fn a_failed_delete_withdraws_the_undo_banner() {
    fresh_environment();
    let _stub = FetchStub::new(|method, url, _body| {
        if method == "DELETE" && url.contains("/api/actions/a1") {
            return (500, String::new());
        }
        (404, String::new())
    });
    let (_mount, entry, error) = machine();
    entry.delete_entry(sample_entry(), || {});
    assert!(
        try_wait_for(&mut || error.get().is_some()).await,
        "the failed delete surfaces"
    );
    assert_eq!(
        entry.undo_message().get(),
        None,
        "no undo for an entry still on the timeline"
    );
}

#[wasm_bindgen_test(async)]
async fn undo_replays_the_captured_payload_and_refreshes() {
    fresh_environment();
    let _stub = FetchStub::new(|method, url, _body| {
        if method == "DELETE" {
            return (200, String::new());
        }
        if method == "POST" && url.contains("/api/grows/g1/actions") {
            return (
                200,
                serde_json::to_string(&sample_entry()).expect("serializes"),
            );
        }
        (404, String::new())
    });
    let (_mount, entry, _error) = machine();
    entry.delete_entry(sample_entry(), || {});
    assert!(
        try_wait_for(&mut || entry.undo_message().get().is_some()).await,
        "the delete offers undo"
    );
    let refreshed = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&refreshed);
    entry.undo_delete("g1".to_owned(), move || {
        counter.fetch_add(1, Ordering::SeqCst);
    });
    assert_eq!(
        entry.undo_message().get(),
        None,
        "undo dismisses the banner"
    );
    assert!(
        try_wait_for(&mut || refreshed.load(Ordering::SeqCst) == 1).await,
        "a replayed entry refreshes the timeline"
    );
    let replays: Vec<super::support::Call> = fetch_calls()
        .into_iter()
        .filter(|call| {
            call.method == "POST"
                && call.url.contains("/api/grows/g1/actions")
                && call.body.contains("ran clear runoff")
        })
        .collect();
    assert_eq!(replays.len(), 1, "one replay");
    assert!(
        replays[0].body.contains("\"volume_ml\":250.0"),
        "the captured payload replays: {}",
        replays[0].body
    );
}
