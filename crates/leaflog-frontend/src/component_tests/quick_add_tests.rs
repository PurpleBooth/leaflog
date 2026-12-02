use super::support::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_test::wasm_bindgen_test;

use leptos::prelude::*;
use leptos::view;

type PhasePick = RwSignal<Option<leaflog_core::Phase>>;

/// The bar and dialog over a real entry draft; the draft is built
/// inside the mount because it needs the owner and the i18n context,
/// and handed back through a slot for the assertions.
fn picker() -> (
    Mounted<impl IntoView>,
    crate::entry_draft::EntryDraft,
    PhasePick,
) {
    let slot = RwSignal::new(None::<crate::entry_draft::EntryDraft>);
    let pick_phase = RwSignal::new(None);
    let pick_date = RwSignal::new(String::new());
    let open = RwSignal::new(false);
    let (slot2, pick_phase2, pick_date2, open2) = (slot, pick_phase, pick_date, open);
    let mount = Mounted::new(move || {
        with_i18n(move || {
            let selected_plants = RwSignal::new(Vec::new());
            let timezone = RwSignal::new("UTC".to_owned());
            let error = RwSignal::new(None);
            let entry = crate::entry_draft::EntryDraft::new(timezone, selected_plants, error);
            let (pick, pick_phase) =
                crate::quick_add::pickers(entry, pick_phase2, pick_date2, open2);
            slot2.set(Some(entry));
            view! {
                <crate::quick_add::QuickAddBar pick open=open2 dock=false />
                <crate::quick_add::QuickAddDialog pick pick_phase open=open2 />
            }
        })
    });
    let entry = slot.get_untracked().expect("the entry draft mounted");
    (mount, entry, pick_phase)
}

fn dialog(mount: &Mounted<impl IntoView + 'static>) -> web_sys::HtmlDialogElement {
    mount
        .q("#quick-add-dialog")
        .expect("dialog in the DOM")
        .unchecked_into::<web_sys::HtmlDialogElement>()
}

fn button_with_label(
    mount: &Mounted<impl IntoView + 'static>,
    label: &str,
) -> web_sys::HtmlElement {
    mount
        .q_all("button")
        .iter()
        .find(|b| b.text_content().is_some_and(|t| t.trim().ends_with(label)))
        .cloned()
        .unwrap_or_else(|| panic!("no {label} button"))
        .unchecked_into::<web_sys::HtmlElement>()
}

fn more(mount: &Mounted<impl IntoView + 'static>) -> web_sys::HtmlElement {
    mount
        .q("button[aria-haspopup='dialog']")
        .expect("more trigger")
        .unchecked_into::<web_sys::HtmlElement>()
}

#[wasm_bindgen_test(async)]
async fn quick_add_bar_offers_the_everyday_four_and_more() {
    fresh_environment();
    let (mount, _entry, _pick_phase) = picker();
    let group = mount.q("[role='group']").expect("bar group");
    let buttons = group.query_selector_all("button").expect("buttons");
    let labels = (0..buttons.length())
        .filter_map(|i| buttons.item(i))
        .map(|b| b.text_content().unwrap_or_default().trim().to_owned())
        .collect::<Vec<_>>();
    assert_eq!(
        labels,
        ["Water", "Feed", "Photo", "Note", "More…"],
        "bar: {labels:?}"
    );
    let trigger = more(&mount);
    assert_eq!(
        trigger.get_attribute("aria-expanded").as_deref(),
        Some("false"),
        "closed by default"
    );
    assert!(!dialog(&mount).open(), "dialog not open without a click");
}

#[wasm_bindgen_test(async)]
async fn quick_add_more_opens_with_the_full_taxonomy() {
    fresh_environment();
    let (mount, _entry, _pick_phase) = picker();
    let trigger = more(&mount);
    click(&trigger);
    assert!(
        try_wait_for(&mut || dialog(&mount).open()).await,
        "dialog opened by the trigger"
    );
    assert!(
        try_wait_for(&mut || trigger.get_attribute("aria-expanded").as_deref() == Some("true"))
            .await,
        "aria-expanded tracks the dialog"
    );
    for heading in [
        "Watering & feeding",
        "Plant care",
        "Environment",
        "Observations",
        "Milestones",
    ] {
        assert!(mount.text().contains(heading), "group {heading} present");
    }
    let dialog_el = dialog(&mount);
    let labels = [
        "Water",
        "Feed",
        "Trim",
        "Train",
        "Transplant",
        "Pest/IPM",
        "Lights",
        "Env change",
        "Light change",
        "Measure",
        "Photo",
        "Note",
        "Trichomes",
        "Flip 12/12",
        "Harvest",
        "Dry/cure",
        "Set phase",
    ];
    let text = dialog_el.text_content().unwrap_or_default();
    for label in labels {
        assert!(text.contains(label), "action {label} present");
    }
    assert!(
        !text.contains("Phase change"),
        "raw PhaseChange label stays out"
    );
}

#[wasm_bindgen_test(async)]
async fn quick_add_dialog_pick_sets_chip_and_draft_then_closes() {
    fresh_environment();
    let (mount, entry, _pick_phase) = picker();
    click(&more(&mount));
    assert!(try_wait_for(&mut || dialog(&mount).open()).await, "opened");
    let water = button_with_label(&mount, "Water");
    click(&water);
    assert!(entry.is_open(), "the form is open after the pick");
    assert_eq!(
        entry.chip().get(),
        Some(leaflog_core::actions::ActionType::Water),
        "chip set by the pick"
    );
    assert_eq!(
        entry.draft().get().action_type,
        leaflog_core::actions::ActionType::Water,
        "draft carries the picked kind"
    );
    assert!(!dialog(&mount).open(), "dialog closed after the pick");
}

#[wasm_bindgen_test(async)]
async fn quick_add_recents_resurface_and_cap_at_three() {
    fresh_environment();
    let (mount, _entry, _pick_phase) = picker();
    let trigger = more(&mount);
    for label in ["Water", "Feed", "Train", "Note"] {
        click(&trigger);
        assert!(
            try_wait_for(&mut || dialog(&mount).open()).await,
            "opened for {label}"
        );
        let pick = button_with_label(&mount, label);
        click(&pick);
        assert!(
            try_wait_for(&mut || !dialog(&mount).open()).await,
            "closed after picking {label}"
        );
    }
    let stored = local_storage("leaflog.quick-add-recents");
    let keys: Vec<&str> = stored
        .trim_matches(['[', ']'])
        .split(',')
        .map(|k| k.trim_matches('"'))
        .collect();
    assert_eq!(keys.len(), 3, "recents cap at three");
    assert_eq!(keys, ["note", "train", "feed"], "stored: {stored:?}");

    click(&trigger);
    let shown = try_wait_for(&mut || {
        dialog(&mount).open()
            && dialog(&mount)
                .text_content()
                .unwrap_or_default()
                .contains("Recent")
    })
    .await;
    assert!(shown, "recents group leads the dialog");
}

#[wasm_bindgen_test(async)]
async fn quick_add_bar_tap_prefills_the_form_without_the_dialog() {
    fresh_environment();
    eval(
        r#"localStorage.setItem("leaflog.quick-add-last", JSON.stringify({"feed": {"volume_ml": 250.0, "input_ph": 6.3, "recipe": "1. Bio Bloom 4 ml/L"}}))"#,
    );
    let (mount, entry, _pick_phase) = picker();
    click(&button_with_label(&mount, "Feed"));
    assert!(
        !dialog(&mount).open(),
        "the dialog stays closed on a bar tap"
    );
    assert_eq!(
        entry.chip().get(),
        Some(leaflog_core::actions::ActionType::Feed),
        "chip set by the bar tap"
    );
    let input = entry.draft().get();
    let details = input.details;
    assert_eq!(details.volume_ml, Some(250.0), "volume remembered");
    assert_eq!(details.input_ph, Some(6.3), "pH in remembered");
    assert_eq!(
        details.recipe.as_deref(),
        Some("1. Bio Bloom 4 ml/L"),
        "recipe remembered"
    );
    click(&button_with_label(&mount, "Water"));
    assert_eq!(
        entry.chip().get(),
        Some(leaflog_core::actions::ActionType::Water),
        "chip set by the second bar tap"
    );
    assert_eq!(
        entry.draft().get().details.volume_ml,
        None,
        "water has no history yet"
    );
}
