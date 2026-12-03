// Component tests for the environment tile's sparkline (D199): a tile
// whose day history carries a mean mounts one chart through the shared
// path, labelled by the role; a tile whose history is empty or fails
// renders no chart and no message.
use super::support::*;
use js_sys::{Array, Reflect};
use leaflog_core::role::Role;
use leptos::prelude::*;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_test::*;

const DAY_HISTORY: &str = r#"{"role":"temperature","window":"day","series":{"from":"2026-04-01T00:00:00Z","to":"2026-04-02T00:00:00Z","points":[{"at":"2026-04-01T00:10:00Z","value":21.5,"source":"ha"},{"at":"2026-04-01T00:50:00Z","value":24.5,"source":"ha"}]},"mean":{"from":"2026-04-01T00:00:00Z","to":"2026-04-02T00:00:00Z","points":[{"at":"2026-04-01T00:10:00Z","value":21.7,"source":"derived"},{"at":"2026-04-01T00:50:00Z","value":24.1,"source":"derived"}]},"compare":null,"bands":[],"markers":[],"light":[{"start":"2026-04-01T00:00:00Z","end":"2026-04-01T06:00:00Z","on":false},{"start":"2026-04-01T06:00:00Z","end":"2026-04-02T00:00:00Z","on":true}],"degraded":false,"bound":true}"#;

const EMPTY_HISTORY: &str = r#"{"role":"temperature","window":"day","series":{"from":"2026-04-01T00:00:00Z","to":"2026-04-02T00:00:00Z","points":[]},"mean":{"from":"2026-04-01T00:00:00Z","to":"2026-04-02T00:00:00Z","points":[]},"compare":null,"bands":[],"markers":[],"light":[],"degraded":false,"bound":true}"#;

fn tile(role: Role) -> Mounted<impl IntoView + 'static> {
    Mounted::new(move || {
        with_i18n(move || {
            view! {
                <crate::dashboard::EnvTile
                    class=String::from("tile")
                    label=String::from("Temp")
                    value=String::from("21.5 °C")
                    dead_entity=None
                    edit_href=String::from("/grows/g1/edit")
                    grow_id=String::from("g1")
                    role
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
async fn a_tile_with_day_history_mounts_one_sparkline() {
    fresh_environment();
    mock_echarts();
    let _stub = FetchStub::new(move |method, url, _body| {
        if method == "GET" && url.ends_with(&history_url(Role::Temperature)) {
            return (200, DAY_HISTORY.to_owned());
        }
        (404, String::new())
    });
    let mount = tile(Role::Temperature);
    wait_for(|| mount.has("svg[aria-label=\"temperature sparkline\"]")).await;
    assert_eq!(mount.q_all("svg").len(), 1, "one chart per tile");
    assert_eq!(mount.text(), "Temp21.5 °C", "the tile keeps its value");
    let options = echarts_options(&mount);
    assert_eq!(options.len(), 1, "one option per mount");
    assert_eq!(series_ids(&options[0]), ["Readings", "Strip"]);
}

#[wasm_bindgen_test]
async fn a_tile_without_day_history_renders_no_chart() {
    fresh_environment();
    mock_echarts();
    let _stub = FetchStub::new(move |method, url, _body| {
        if method == "GET" && url.ends_with(&history_url(Role::Temperature)) {
            return (200, EMPTY_HISTORY.to_owned());
        }
        (404, String::new())
    });
    let mount = tile(Role::Temperature);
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
    assert_eq!(mount.text(), "Temp21.5 °C", "no placeholder");
}

#[wasm_bindgen_test]
async fn a_failed_day_history_leaves_the_tile_quiet() {
    fresh_environment();
    mock_echarts();
    let _stub = FetchStub::new(|method, url, _body| {
        if method == "GET" && url.ends_with(&history_url(Role::Temperature)) {
            return (500, String::new());
        }
        (404, String::new())
    });
    let mount = tile(Role::Temperature);
    wait_for(|| {
        fetch_calls()
            .iter()
            .any(|call| call.url.ends_with(&history_url(Role::Temperature)))
    })
    .await;
    gloo_timers::future::TimeoutFuture::new(300).await;
    assert!(mount.q_all("svg").is_empty(), "no chart after a failure");
    assert_eq!(mount.text(), "Temp21.5 °C", "no error banner");
}
