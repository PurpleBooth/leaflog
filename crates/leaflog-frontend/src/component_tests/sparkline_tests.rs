// Component tests for the day sparkline (D199, on the Grows page's
// running-grow cards since D202): a sparkline whose day history carries
// a mean mounts one chart through the shared path, labelled by the
// role and captioned; a sparkline whose history is empty or fails
// renders nothing at all — caption included — and no message.
use super::support::*;
use js_sys::{Array, Reflect};
use leaflog_core::role::Role;
use leptos::prelude::*;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_test::*;

const DAY_HISTORY: &str = r#"{"role":"temperature","window":"day","series":{"from":"2026-04-01T00:00:00Z","to":"2026-04-02T00:00:00Z","points":[{"at":"2026-04-01T00:10:00Z","value":21.5,"source":"ha"},{"at":"2026-04-01T00:50:00Z","value":24.5,"source":"ha"}]},"mean":{"from":"2026-04-01T00:00:00Z","to":"2026-04-02T00:00:00Z","points":[{"at":"2026-04-01T00:10:00Z","value":21.7,"source":"derived"},{"at":"2026-04-01T00:50:00Z","value":24.1,"source":"derived"}]},"compare":null,"bands":[],"markers":[],"light":[{"start":"2026-04-01T00:00:00Z","end":"2026-04-01T06:00:00Z","on":false},{"start":"2026-04-01T06:00:00Z","end":"2026-04-02T00:00:00Z","on":true}],"degraded":false,"bound":true}"#;

const EMPTY_HISTORY: &str = r#"{"role":"temperature","window":"day","series":{"from":"2026-04-01T00:00:00Z","to":"2026-04-02T00:00:00Z","points":[]},"mean":{"from":"2026-04-01T00:00:00Z","to":"2026-04-02T00:00:00Z","points":[]},"compare":null,"bands":[],"markers":[],"light":[],"degraded":false,"bound":true}"#;

fn sparkline(role: Role) -> Mounted<impl IntoView + 'static> {
    Mounted::new(move || {
        with_i18n(move || {
            view! {
                <crate::chart::Sparkline
                    grow_id=String::from("g1")
                    role
                    caption=String::from("Temp")
                />
            }
        })
    })
}

fn history_url(role: Role) -> String {
    format!("/api/grows/g1/history?role={}&window=day", role.label())
}

/// Series ids of an option the mock chart was handed, in order.
fn series_ids(option: &JsValue) -> Vec<String> {
    Reflect::get(option, &JsValue::from_str("series"))
        .expect("series present")
        .dyn_into::<Array>()
        .expect("series is a plain array, not a Map")
        .iter()
        .map(|series| {
            Reflect::get(&series, &JsValue::from_str("id"))
                .expect("series id present")
                .as_string()
                .unwrap_or_default()
        })
        .collect()
}

#[wasm_bindgen_test]
async fn a_sparkline_with_day_history_mounts_one_captioned_chart() {
    fresh_environment();
    mock_echarts();
    let _stub = FetchStub::new(move |method, url, _body| {
        if method == "GET" && url.ends_with(&history_url(Role::Temperature)) {
            return (200, DAY_HISTORY.to_owned());
        }
        (404, String::new())
    });
    let mount = sparkline(Role::Temperature);
    wait_for(|| mount.has("svg[aria-label=\"temperature sparkline\"]")).await;
    assert_eq!(mount.q_all("svg").len(), 1, "one chart per sparkline");
    assert_eq!(mount.text(), "Temp", "the caption names the role");
    let options = echarts_options(&mount);
    assert_eq!(options.len(), 1, "one option per mount");
    assert_eq!(series_ids(&options[0]), ["Readings", "Strip"]);
}

#[wasm_bindgen_test]
async fn a_sparkline_without_day_history_renders_nothing() {
    fresh_environment();
    mock_echarts();
    let _stub = FetchStub::new(move |method, url, _body| {
        if method == "GET" && url.ends_with(&history_url(Role::Temperature)) {
            return (200, EMPTY_HISTORY.to_owned());
        }
        (404, String::new())
    });
    let mount = sparkline(Role::Temperature);
    wait_for(|| {
        fetch_calls()
            .iter()
            .any(|call| call.url.ends_with(&history_url(Role::Temperature)))
    })
    .await;
    gloo_timers::future::TimeoutFuture::new(300).await;
    assert!(mount.q_all("svg").is_empty(), "no chart without a mean");
    assert!(
        echarts_options(&mount).is_empty(),
        "nothing reached setOption"
    );
    assert_eq!(mount.text(), "", "no caption and no placeholder");
}

#[wasm_bindgen_test]
async fn a_sparkline_holds_its_tile_while_its_history_is_in_flight() {
    fresh_environment();
    mock_echarts();
    let _stub = FetchStub::new(|method, url, _body| {
        if method == "GET" && url.ends_with(&history_url(Role::Temperature)) {
            return (200, EMPTY_HISTORY.to_owned());
        }
        (404, String::new())
    });
    let mount = sparkline(Role::Temperature);
    // The stub answers in a later task: until then the tile is a
    // blank box of the mounted height (a 1rem caption line over the
    // 2.5rem picture), so a row of sparklines keeps its place on the
    // card.
    let in_flight = mount.q_all("div");
    assert_eq!(in_flight.len(), 1, "a blank tile while in flight");
    assert_eq!(
        in_flight[0].get_attribute("class").as_deref(),
        Some("h-[3.5rem]"),
        "the tile is exactly the mounted height"
    );
    wait_for(|| {
        fetch_calls()
            .iter()
            .any(|call| call.url.ends_with(&history_url(Role::Temperature)))
    })
    .await;
    gloo_timers::future::TimeoutFuture::new(300).await;
    assert!(
        mount.q_all("div").is_empty(),
        "the tile left with the empty answer"
    );
}

#[wasm_bindgen_test]
async fn a_failed_day_history_leaves_nothing_behind() {
    fresh_environment();
    mock_echarts();
    let _stub = FetchStub::new(|method, url, _body| {
        if method == "GET" && url.ends_with(&history_url(Role::Temperature)) {
            return (500, String::new());
        }
        (404, String::new())
    });
    let mount = sparkline(Role::Temperature);
    wait_for(|| {
        fetch_calls()
            .iter()
            .any(|call| call.url.ends_with(&history_url(Role::Temperature)))
    })
    .await;
    gloo_timers::future::TimeoutFuture::new(300).await;
    assert!(mount.q_all("svg").is_empty(), "no chart after a failure");
    assert_eq!(mount.text(), "", "no caption and no error banner");
}
