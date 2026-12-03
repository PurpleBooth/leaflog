//! Component tests for the phase coach card
//! ([`crate::dashboard::CoachCard`], D195): every tip renders from the
//! catalogue by its code, the interpolated values come from the wire
//! parameters, and a response without parameters (older backends, the
//! e2e mocks) falls back to the phase table the frontend knows itself.

use super::support::*;
use leptos::prelude::*;
use wasm_bindgen_test::*;

use crate::dashboard::{CoachCard, CoachResponse};

fn coach_json(phase: &str, light_on: bool, tips: &str) -> String {
    format!(
        r#"{{ "phase": "{phase}", "light_on": {light_on}, "equipment_suggestions": [], "tips": [{tips}] }}"#
    )
}

fn mount_coach(json: &str) -> Mounted<impl IntoView + 'static> {
    let coach: CoachResponse = serde_json::from_str(json).expect("coach response parses");
    fresh_environment();
    Mounted::new(move || with_i18n(move || view! { <CoachCard coach=coach /> }))
}

fn tip_part<V: IntoView + 'static>(
    mount: &Mounted<V>,
    index: usize,
    selector: &str,
) -> Option<String> {
    mount
        .q_all("li")
        .get(index)?
        .query_selector(selector)
        .ok()
        .flatten()
        .map(|part| part.text_content().unwrap_or_default())
}

fn tip_title<V: IntoView + 'static>(mount: &Mounted<V>, index: usize) -> String {
    tip_part(mount, index, "span").expect("every tip carries a title span")
}

const FLOWER_TIPS: &str = r#"
        { "code": "vpd_band", "params": { "vpd_min_kpa": 0.9, "vpd_max_kpa": 1.1 } },
        { "code": "soil_wet_dry", "params": { "length_min_in": 1.0, "length_max_in": 2.0 } },
        { "code": "flower_late_rh" },
        { "code": "flower_stretch", "params": { "length_min_in": 2.0, "length_max_in": 4.0 } }
    "#;

#[wasm_bindgen_test(async)]
async fn coach_card_renders_every_tip_from_the_catalogue_by_its_code() {
    let json = coach_json("flower", true, FLOWER_TIPS);
    let mount = mount_coach(&json);

    assert_eq!(
        mount.q("h4").expect("heading").text_content(),
        Some("Phase coach (Flowering)".to_owned()),
        "the heading names the response phase"
    );
    assert_eq!(mount.q_all("li").len(), 4, "one list item per tip");

    assert_eq!(
        tip_title(&mount, 0),
        "Keep VPD 0.9–1.1 kPa (lights on)",
        "the VPD band comes from the wire parameters, not the phase table"
    );
    assert_eq!(
        tip_part(&mount, 0, "p"),
        None,
        "the VPD tip has no why sentence (D137)"
    );
    assert_eq!(
        tip_title(&mount, 1),
        "Water when the top 3–5 cm of soil is dry",
        "the dry depth comes from the wire parameters in metric units"
    );
    assert_eq!(
        tip_part(&mount, 1, "p"),
        None,
        "the soil tip has no why sentence (D137)"
    );
    assert_eq!(
        tip_title(&mount, 2),
        "Lower RH in late flower to protect from mould"
    );
    assert_eq!(
        tip_part(&mount, 2, "p"),
        Some("Late flower RH above ~62% at week 7+ is a mould risk.".to_owned())
    );
    assert_eq!(
        tip_title(&mount, 3),
        "Raise the lamp 5–10 cm during stretch"
    );
    assert_eq!(
        tip_part(&mount, 3, "p"),
        Some("Plants can double in height during the first 1–3 weeks of flower.".to_owned())
    );
}

#[wasm_bindgen_test(async)]
async fn coach_card_falls_back_to_the_phase_table_without_parameters() {
    let legacy_tips = r#"
        { "code": "vpd_band", "title": "", "why": "" },
        { "code": "soil_wet_dry", "title": "", "why": "" },
        { "code": "coco_fertigate", "title": "", "why": "" }
    "#;
    let json = coach_json("vegetative", true, legacy_tips);
    let mount = mount_coach(&json);

    assert_eq!(mount.q_all("li").len(), 3);
    assert_eq!(
        tip_title(&mount, 0),
        "Keep VPD 0.8–1.2 kPa (lights on)",
        "the band falls back to the phase table"
    );
    assert_eq!(
        tip_title(&mount, 1),
        "Water when the top 3–5 cm of soil is dry"
    );
    assert_eq!(
        tip_title(&mount, 2),
        "Fertigate at least once daily with 10–20% runoff"
    );
    assert_eq!(
        tip_part(&mount, 2, "p"),
        Some("In coco, keep the media wet and run 10–20% runoff to stop salt build-up.".to_owned())
    );
}

#[wasm_bindgen_test(async)]
async fn coach_card_takes_the_night_wording_from_the_light_state() {
    let json = coach_json("germination", false, r#"{ "code": "vpd_band" }"#);
    let mount = mount_coach(&json);

    assert_eq!(
        tip_title(&mount, 0),
        "Keep VPD 0.4–0.8 kPa (lights off: keep close to daytime; watch the RH spike)"
    );
    assert!(!mount.contains("run higher"), "no night caveat");
}

#[wasm_bindgen_test(async)]
async fn coach_card_renders_lengths_and_temperatures_in_the_unit_system() {
    let imperial_tips = r#"
        { "code": "drying_conditions", "params": { "temp_min_c": 15.6, "temp_max_c": 20.0 } },
        { "code": "flower_stretch", "params": { "length_min_in": 2.0, "length_max_in": 4.0 } }
    "#;
    let coach: CoachResponse = serde_json::from_str(&coach_json("drying", true, imperial_tips))
        .expect("coach response parses");
    fresh_environment();
    let mount = Mounted::new(move || {
        with_i18n(move || {
            provide_context(RwSignal::new(leaflog_core::units::UnitSystem::Imperial));
            view! { <CoachCard coach=coach /> }
        })
    });

    assert_eq!(
        tip_title(&mount, 0),
        "Dry at 60–68 °F, RH 50% then ~55% until stems snap",
        "the drying range converts the wire Celsius into the presentation unit"
    );
    assert_eq!(
        tip_title(&mount, 1),
        "Raise the lamp 2–4 in during stretch",
        "the wire inches render as inches"
    );
}
