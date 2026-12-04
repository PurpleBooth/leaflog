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

#[wasm_bindgen_test]
async fn history_grow_card_carries_no_run_chart() {
    fresh_environment();
    let _stub = stub(grows_json(), Ok(report_json()));
    let mount = page();
    assert!(
        try_wait_for(&mut || mount.contains("Spring run")).await,
        "grow card text: {}",
        mount.text()
    );
    // The card's charts are the day sparklines alone (D204): the
    // whole-run chart and its role chips are gone, and the card never
    // asks for the run window.
    wait_for(|| {
        fetch_calls()
            .iter()
            .any(|call| call.url.contains("window=day"))
    })
    .await;
    assert!(
        mount.q_all("div[role='group'] button").is_empty(),
        "{}",
        mount.text()
    );
    let run_requests: Vec<String> = fetch_calls()
        .iter()
        .filter(|call| call.url.contains("window=run"))
        .map(|call| call.url.clone())
        .collect();
    assert!(run_requests.is_empty(), "{run_requests:?}");
}
