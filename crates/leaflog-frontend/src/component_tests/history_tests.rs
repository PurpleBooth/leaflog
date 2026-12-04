// Component tests for the Grows page's history parts (D133, D202):
// the band, the accuracy facts and the yield aggregates with and
// without data, the start-next-run action, and the page's load cycle
// covering both requests — a failed report keeps the cards.
use super::support::*;
use leptos::prelude::*;
use wasm_bindgen_test::*;

const EMPTY_REPORT: &str =
    r#"{"accuracy":[],"yield_by_label":[],"yield_by_substrate":[],"yield_by_feed_schedule":[]}"#;

const NO_GROWS: &str = "[]";

fn report_json() -> String {
    r#"{"accuracy":[{"grow_id":"g1","boundaries":[{"boundary":"flip","predicted_day":42,"actual_day":45,"delta_days":3}]}],"yield_by_label":[{"label":"Northern Lights","total_dry_g":120,"total_wet_g":900,"total_trimmed_g":30,"grows":2}],"yield_by_substrate":[],"yield_by_feed_schedule":[]}"#.to_string()
}

/// One running grow whose row the report carries.
fn grows_json() -> String {
    r#"[{"id":"g1","name":"Spring run","strain_label":"Northern Lights","substrate":"soil","started_on":"2026-10-24","status":"active","notes":null,"created_at":"2026-10-24T00:00:00Z","updated_at":"2026-10-24T00:00:00Z"}]"#.to_string()
}

/// Answers the page's two requests; `history` may be a failure.
fn stub(grows: String, history: Result<String, u16>) -> FetchStub {
    FetchStub::new(move |method, url, _body| {
        if method == "GET" && url.ends_with("/api/grows") {
            return (200, grows.clone());
        }
        if method == "GET" && url.ends_with("/api/history") {
            return match &history {
                Ok(body) => (200, body.clone()),
                Err(status) => (*status, "down".to_owned()),
            };
        }
        (404, String::new())
    })
}

fn page() -> Mounted<impl IntoView + 'static> {
    Mounted::new(move || {
        with_i18n(move || {
            with_router(move || {
                view! { <crate::grows::GrowsPage /> }
            })
        })
    })
}

#[wasm_bindgen_test]
async fn grows_page_without_grows_hides_the_history() {
    fresh_environment();
    let _stub = stub(NO_GROWS.to_owned(), Ok(EMPTY_REPORT.to_owned()));
    let mount = page();
    wait_text(&mount, "No grows yet").await;
    // The band and the aggregates speak about grows; with none the
    // page is the wizard and the empty line, not zeros.
    assert!(
        mount.q("[data-testid='history-summary']").is_none(),
        "no band without grows: {}",
        mount.text()
    );
    assert!(
        !mount.text().contains("Nothing weighed yet"),
        "no aggregate fallbacks without grows: {}",
        mount.text()
    );
    assert!(
        !mount.text().contains("no flip or harvest logged yet"),
        "no accuracy fact without grows: {}",
        mount.text()
    );
}

#[wasm_bindgen_test]
async fn grows_page_report_with_data() {
    fresh_environment();
    let _stub = stub(grows_json(), Ok(report_json()));
    let mount = page();
    wait_text(&mount, "Spring run").await;
    let text = mount.text();
    assert!(text.contains("Northern Lights"), "strain badge: {text:?}");
    assert!(
        text.contains("day 45 (planned 42, +3)"),
        "boundary line: {text:?}"
    );
    let runs = mount
        .q("[data-testid='history-stat-runs'] dd")
        .expect("runs stat")
        .text_content();
    assert_eq!(runs.as_deref(), Some("1"), "run count");
    let deviation = mount
        .q("[data-testid='history-stat-deviation'] dd")
        .expect("deviation stat")
        .text_content();
    assert!(
        deviation.as_deref().is_some_and(|d| d.contains('3')),
        "mean deviation: {deviation:?}"
    );
    assert!(text.contains("120 g"), "dry yield: {text:?}");
    assert!(
        text.contains("Northern Lights") && mount.has("table"),
        "label aggregate table"
    );
    // The two empty aggregates still show their fallback.
    assert_eq!(
        mount.text().matches("Nothing weighed yet").count(),
        2,
        "substrate and schedule fallbacks"
    );
}

#[wasm_bindgen_test]
async fn grows_page_next_run_posts() {
    fresh_environment();
    let report = report_json();
    let grows = grows_json();
    let _stub = FetchStub::new(move |method, url, _body| {
        if method == "GET" && url.ends_with("/api/grows") {
            return (200, grows.clone());
        }
        if method == "GET" && url.ends_with("/api/history") {
            return (200, report.clone());
        }
        if method == "POST" && url.ends_with("/api/grows/g1/next-run") {
            return (200, "{}".to_string());
        }
        (404, String::new())
    });
    let mount = page();
    wait_text(&mount, "Spring run").await;
    let button = mount
        .q_all("button")
        .into_iter()
        .find(|b| b.text_content().as_deref() == Some("Start next run"))
        .expect("next-run button");
    let before = fetch_calls().len();
    click(&button);
    let posted = try_wait_for(&mut || {
        fetch_calls()
            .iter()
            .any(|call| call.method == "POST" && call.url.ends_with("/api/grows/g1/next-run"))
    })
    .await;
    assert!(posted, "next-run POST recorded");
    // The refresh re-issues both GETs of the page's load cycle.
    let _ = try_wait_for(&mut || fetch_calls().len() > before + 2).await;
}

#[wasm_bindgen_test]
async fn grows_page_history_error_keeps_the_cards_and_retry_heals() {
    fresh_environment();
    // The list answers; the report fails once. The cards are the
    // list's, so they render beside the banner while the band and the
    // aggregates wait (D202); the in-place Retry re-issues the pair
    // under one new revision (D193).
    let report_down = std::rc::Rc::new(std::cell::Cell::new(true));
    let flag = std::rc::Rc::clone(&report_down);
    let grows = grows_json();
    let _stub = FetchStub::new(move |method, url, _body| {
        if method == "GET" && url.ends_with("/api/grows") {
            return (200, grows.clone());
        }
        if method == "GET" && url.ends_with("/api/history") {
            return if flag.get() {
                (503, "down".to_owned())
            } else {
                (200, report_json())
            };
        }
        (404, String::new())
    });
    let mount = page();
    wait_text(&mount, "Spring run").await;
    wait_text(&mount, "status 503").await;
    assert!(
        mount.q("[data-testid='history-summary']").is_none(),
        "no band from a report that never arrived"
    );
    let retry = mount
        .q_all("button")
        .into_iter()
        .find(|button| {
            button.text_content().as_deref() == Some("Retry")
                && button.get_attribute("aria-label").is_none()
        })
        .expect("the page's own retry button");
    report_down.set(false);
    let before = fetch_calls().len();
    click(&retry);
    wait_for(&mut || fetch_calls().len() >= before + 2).await;
    wait_text(&mount, "day 45 (planned 42, +3)").await;
    assert!(
        mount.q("[data-testid='history-summary']").is_some(),
        "the band arrived with the report"
    );
    assert!(
        !mount.text().contains("status 503"),
        "the banner fell with the retry: {}",
        mount.text()
    );
}

#[wasm_bindgen_test]
async fn plant_page_names_the_plant_as_its_heading() {
    fresh_environment();
    let _stub = FetchStub::new(move |method, url, _body| {
        if method == "GET" && url.contains("/api/plants/") && url.ends_with("/view") {
            return (
                200,
                r#"{"plant":{"id":"p1","grow_id":"g1","name":"NL-1","created_at":"2026-11-01T00:00:00Z","updated_at":"2026-11-01T00:00:00Z"},"actions":[{"id":"a1","grow_id":"g1","plant_ids":["p1"],"occurred_at":"2026-11-09T10:00:00Z","action_type":"phase_change","phase":"flower","grow_day":31,"details":{"target_phase":"flower"},"notes":"","appearance_tags":[],"created_at":"2026-11-09T10:00:00Z","updated_at":"2026-11-09T10:00:00Z"}],"photos":[],"timezone":"Europe/Berlin"}"#
                    .to_string(),
            );
        }
        (404, String::new())
    });
    let mount = Mounted::new(move || {
        with_i18n(move || {
            with_router(move || {
                view! {
                    <crate::history::PlantView plant_id=Signal::derive(|| "p1".to_string()) />
                }
            })
        })
    });
    let shown = try_wait_for(&mut || mount.contains("NL-1")).await;
    assert!(shown, "plant page text: {}", mount.text());
    let heading = mount.q("h2").and_then(|el| el.text_content());
    assert_eq!(
        heading.as_deref(),
        Some("NL-1"),
        "the plant is the page's h2"
    );
    // Entries read as labelled rows, never as the stored key.
    assert!(!mount.text().contains("phase_change"), "{}", mount.text());
    assert!(mount.text().contains("Phase change"), "{}", mount.text());
}

const RUN_HISTORY: &str = r#"{"role":"temperature","window":"run","series":{"from":"2026-10-24T00:00:00Z","to":"2026-12-03T20:00:00Z","points":[{"at":"2026-11-01T00:10:00Z","value":21.5,"source":"ha"},{"at":"2026-11-02T00:50:00Z","value":24.5,"source":"ha"}]},"mean":{"from":"2026-10-24T00:00:00Z","to":"2026-12-03T20:00:00Z","points":[{"at":"2026-11-01T00:10:00Z","value":21.7,"source":"derived"},{"at":"2026-11-02T00:50:00Z","value":24.1,"source":"derived"}]},"compare":null,"bands":[],"markers":[],"light":[{"start":"2026-11-01T00:00:00Z","end":"2026-11-01T06:00:00Z","on":false},{"start":"2026-11-01T06:00:00Z","end":"2026-11-02T00:00:00Z","on":true}],"degraded":false,"bound":true}"#;

#[wasm_bindgen_test]
async fn history_grow_card_carries_the_run_chart_with_role_chips() {
    fresh_environment();
    mock_echarts();
    let grows = grows_json();
    let _stub = FetchStub::new(move |method, url, _body| {
        if method == "GET" && url.ends_with("/api/grows") {
            return (200, grows.clone());
        }
        if method == "GET" && url.ends_with("/api/history") {
            return (200, report_json());
        }
        if method == "GET" && url.contains("/api/grows/g1/history?role=temperature&window=run") {
            return (200, RUN_HISTORY.to_owned());
        }
        if method == "GET" && url.contains("/api/grows/g1/history?role=humidity&window=run") {
            return (200, RUN_HISTORY.replace("temperature", "humidity"));
        }
        (404, String::new())
    });
    let mount = page();
    wait_text(&mount, "Spring run").await;
    wait_for(|| {
        fetch_calls()
            .iter()
            .any(|call| call.url.contains("role=temperature&window=run"))
    })
    .await;
    wait_for(|| !echarts_options(&mount).is_empty()).await;
    let chips = mount.q_all("div[role='group'] button");
    let labels: Vec<String> = chips
        .iter()
        .filter_map(|chip| chip.text_content())
        .collect();
    assert_eq!(
        labels,
        ["Temperature", "Humidity", "VPD", "CO2", "Soil moisture"]
            .map(str::to_owned)
            .to_vec(),
        "the charted roles"
    );
    assert_eq!(
        chips[0].get_attribute("aria-pressed").as_deref(),
        Some("true"),
        "temperature starts selected"
    );
    assert!(
        chips[1].get_attribute("aria-pressed").as_deref() == Some("false"),
        "humidity waits"
    );
    click(&chips[1]);
    wait_for(|| {
        fetch_calls()
            .iter()
            .any(|call| call.url.contains("role=humidity&window=run"))
    })
    .await;
    wait_for(|| {
        mount
            .q_all("div[role='group'] button")
            .get(1)
            .is_some_and(|chip| chip.get_attribute("aria-pressed").as_deref() == Some("true"))
    })
    .await;
}
