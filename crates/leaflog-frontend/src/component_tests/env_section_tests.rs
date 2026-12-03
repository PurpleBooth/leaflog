// Component tests for the Environment section (D192): the chart cards
// render in the core table's card order — the Air group with the
// section, the lazy Root zone grid once it scrolls into view.
use super::support::*;
use leptos::prelude::*;
use wasm_bindgen_test::*;

const BINDINGS: &str = r#"{"bindings":{"temperature":"sensor.t","humidity":"sensor.h","co2":"sensor.c","soil_moisture":"sensor.s"}}"#;

const CARD_ROLES: [&str; 7] = [
    "temperature",
    "humidity",
    "vpd",
    "co2",
    "soil_moisture",
    "ph",
    "ec",
];

/// One bound, dataless history response for `role`: the card shows
/// its title and the no-readings hint, no picture.
fn history_json(role: &str) -> String {
    format!(
        r#"{{"role":"{role}","window":"week","series":{{"from":"2026-04-01T00:00:00Z","to":"2026-04-08T00:00:00Z","points":[]}},"mean":{{"from":"2026-04-01T00:00:00Z","to":"2026-04-08T00:00:00Z","points":[]}},"compare":null,"bands":[],"markers":[],"light":[],"degraded":false,"bound":true}}"#
    )
}

fn section() -> Mounted<impl IntoView + 'static> {
    Mounted::new(move || {
        with_i18n(move || {
            with_router(move || {
                view! {
                    <crate::env_section::EnvironmentSection
                        grow_id=String::from("g1")
                        has_feed_log=Signal::derive(|| true)
                    />
                }
            })
        })
    })
}

/// Trimmed texts of every element matching `selector`, in document
/// order.
fn texts(mount: &Mounted<impl IntoView + 'static>, selector: &str) -> Vec<String> {
    mount
        .q_all(selector)
        .into_iter()
        .map(|element| element.text_content().unwrap_or_default().trim().to_owned())
        .collect()
}

#[wasm_bindgen_test]
async fn the_section_renders_its_cards_in_card_order() {
    fresh_environment();
    let _stub = FetchStub::new(|method, url, _body| {
        if method == "GET" && url.ends_with("/api/grows/g1/bindings") {
            return (200, BINDINGS.to_owned());
        }
        for role in CARD_ROLES {
            let history = format!("/api/grows/g1/history?role={role}&window=week");
            if method == "GET" && url.ends_with(&history) {
                return (200, history_json(role));
            }
        }
        (404, String::new())
    });
    let mount = section();
    // The Air cards mount with the section, once their fetches answer.
    wait_for(|| mount.q_all("#env-section h5").len() == 4).await;
    // The Root zone grid waits for its first scroll into view; the
    // section sits anywhere in the shared test page, so keep the
    // group's label in view until the lazy block mounts.
    let settled = try_wait_for(&mut || {
        let root_zone_label = mount.q_all("#env-section h4").into_iter().find(|heading| {
            heading
                .text_content()
                .is_some_and(|text| text.trim() == "Root zone")
        });
        if let Some(heading) = root_zone_label {
            heading.scroll_into_view_with_bool(false);
        }
        mount.q_all("#env-section h5").len() == 7
    })
    .await;
    let outline = texts(&mount, "#env-section h4, #env-section h5");
    assert!(settled, "the Root zone grid mounts: {outline:?}");
    let at = |needle: &str| outline.iter().position(|text| text == needle);
    let titles = texts(&mount, "#env-section h5");
    assert_eq!(
        titles,
        [
            "Temperature",
            "Humidity",
            "VPD",
            "CO₂",
            "Soil moisture",
            "pH",
            "EC"
        ]
    );
    // Each card sits under its group's label, Air before Root zone.
    assert!(
        at("Air") < at("Temperature"),
        "Air before its cards: {outline:?}"
    );
    assert!(
        at("CO₂") < at("Root zone"),
        "Air cards before the Root zone label: {outline:?}"
    );
    assert!(
        at("Root zone") < at("Soil moisture"),
        "Root zone before its cards: {outline:?}"
    );
}

#[wasm_bindgen_test(async)]
async fn a_failed_history_asks_the_bindings_fallback_once() {
    fresh_environment();
    let fallbacks = std::rc::Rc::new(std::cell::Cell::new(0usize));
    let counted = fallbacks.clone();
    let _stub = FetchStub::new(move |method, url, _body| {
        if method == "GET" && url.ends_with("/api/grows/g1/bindings") {
            counted.set(counted.get() + 1);
        }
        (500, String::new())
    });
    let _mount = section();
    wait_for(|| fallbacks.get() > 0).await;
    let first = fallbacks.get();
    gloo_timers::future::TimeoutFuture::new(300).await;
    assert_eq!(
        fallbacks.get(),
        first,
        "a failed fallback must not ask again"
    );
}
