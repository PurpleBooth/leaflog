//! Quick-add states (D139, D167): the bar offers the everyday four
//! plus "More…", the dialog behind it carries the full taxonomy, a
//! pick pre-fills the form with the values logged last time, and the
//! recents row resurfaces. Pure client state — no fetch traffic to
//! stub; localStorage is reset per test.

use super::support::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_test::wasm_bindgen_test;

use leptos::prelude::*;
use leptos::view;

/// The log entry being drafted.
type Draft = RwSignal<leaflog_core::grows::ActionInput>;
/// The phase picked from the "which phase" prompt.
type PhasePick = RwSignal<Option<leaflog_core::Phase>>;

/// The bar (header copy) plus the dialog, wired the way the grow page
/// mounts them, and fresh chip/draft/phase-pick signals.
fn picker() -> (
    Mounted<impl IntoView>,
    RwSignal<Option<leaflog_core::actions::ActionType>>,
    Draft,
    PhasePick,
) {
    let chip = RwSignal::new(None);
    let draft = RwSignal::new(crate::grows::empty_action("UTC"));
    let pick_phase = RwSignal::new(None);
    let pick_date = RwSignal::new(String::new());
    let selected_plants = RwSignal::new(Vec::new());
    let timezone = RwSignal::new("UTC".to_owned());
    let open = RwSignal::new(false);
    let (chip2, draft2, pick_phase2, pick_date2, plants2, timezone2, open2) = (
        chip,
        draft,
        pick_phase,
        pick_date,
        selected_plants,
        timezone,
        open,
    );
    let mount = Mounted::new(move || {
        with_i18n(move || {
            let (pick, pick_phase) = crate::quick_add::pickers(
                chip2,
                draft2,
                pick_phase2,
                pick_date2,
                plants2,
                timezone2.into(),
                open2,
            );
            view! {
                <crate::quick_add::QuickAddBar pick open=open2 dock=false />
                <crate::quick_add::QuickAddDialog pick pick_phase open=open2 />
            }
        })
    });
    (mount, chip, draft, pick_phase)
}

fn dialog(mount: &Mounted<impl IntoView + 'static>) -> web_sys::HtmlDialogElement {
    mount
        .q("#quick-add-dialog")
        .expect("dialog in the DOM")
        .unchecked_into::<web_sys::HtmlDialogElement>()
}

/// The button whose text ends with `label` exactly (icon buttons
/// carry their label in a trailing span).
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

/// The "More…" trigger (the only button with a dialog popup).
fn more(mount: &Mounted<impl IntoView + 'static>) -> web_sys::HtmlElement {
    mount
        .q("button[aria-haspopup='dialog']")
        .expect("more trigger")
        .unchecked_into::<web_sys::HtmlElement>()
}

#[wasm_bindgen_test(async)]
async fn quick_add_bar_offers_the_everyday_four_and_more() {
    fresh_environment();
    let (mount, _chip, _draft, _pick_phase) = picker();
    // The bar's group names the control; the four direct actions come
    // first in tap order, then the dialog trigger.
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
    let (mount, _chip, _draft, _pick_phase) = picker();
    let trigger = more(&mount);
    click(&trigger);
    // The dialog opens from an effect on the `open` signal, so the
    // modal state lands a tick later than the click.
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
    // Every pickable action renders (17 buttons with action labels
    // inside the dialog; D148 added Set phase).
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
    let (mount, chip, draft, _pick_phase) = picker();
    click(&more(&mount));
    assert!(try_wait_for(&mut || dialog(&mount).open()).await, "opened");
    let water = button_with_label(&mount, "Water");
    click(&water);
    assert_eq!(
        chip.get(),
        Some(leaflog_core::actions::ActionType::Water),
        "chip set by the pick"
    );
    assert_eq!(
        draft.get().action_type,
        leaflog_core::actions::ActionType::Water,
        "draft carries the picked kind"
    );
    assert!(!dialog(&mount).open(), "dialog closed after the pick");
}

#[wasm_bindgen_test(async)]
async fn quick_add_recents_resurface_and_cap_at_three() {
    fresh_environment();
    let (mount, _chip, _draft, _pick_phase) = picker();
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
    // Four picks, three remembered, most recent first.
    let stored = local_storage("leaflog.quick-add-recents");
    let keys: Vec<&str> = stored
        .trim_matches(['[', ']'])
        .split(',')
        .map(|k| k.trim_matches('"'))
        .collect();
    assert_eq!(keys.len(), 3, "recents cap at three");
    // Most recent first; the earliest pick (water) is evicted. The
    // stored keys are the actions' stable snake_case identifiers.
    assert_eq!(keys, ["note", "train", "feed"], "stored: {stored:?}");

    // Reopening resurfaces them under the Recent heading (the group
    // renders from the recents signal — wait out the microtask).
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

// The two-tap loop (D167): a bar tap opens the form with the values
// logged last time, so the second tap is "Log it". A bar tap never
// opens the dialog.
#[wasm_bindgen_test(async)]
async fn quick_add_bar_tap_prefills_the_form_without_the_dialog() {
    fresh_environment();
    // Last time: 250 ml, pH in 6.3, recipe "1. Bio Bloom 4 ml/L".
    eval(
        r#"localStorage.setItem("leaflog.quick-add-last", JSON.stringify({"feed": {"volume_ml": 250.0, "input_ph": 6.3, "recipe": "1. Bio Bloom 4 ml/L"}}))"#,
    );
    let (mount, chip, draft, _pick_phase) = picker();
    click(&button_with_label(&mount, "Feed"));
    assert!(
        !dialog(&mount).open(),
        "the dialog stays closed on a bar tap"
    );
    assert_eq!(
        chip.get(),
        Some(leaflog_core::actions::ActionType::Feed),
        "chip set by the bar tap"
    );
    let input = draft.get();
    let details = input.details;
    assert_eq!(details.volume_ml, Some(250.0), "volume remembered");
    assert_eq!(details.input_ph, Some(6.3), "pH in remembered");
    assert_eq!(
        details.recipe.as_deref(),
        Some("1. Bio Bloom 4 ml/L"),
        "recipe remembered"
    );
    // A blank history yields a blank form, not a stale one: Water
    // has nothing remembered, so its draft starts empty.
    click(&button_with_label(&mount, "Water"));
    assert_eq!(
        chip.get(),
        Some(leaflog_core::actions::ActionType::Water),
        "chip set by the second bar tap"
    );
    assert_eq!(
        draft.get().details.volume_ml,
        None,
        "water has no history yet"
    );
}
