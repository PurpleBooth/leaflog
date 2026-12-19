use super::support::*;
use leptos::prelude::*;
use wasm_bindgen_test::*;

use leaflog_core::feed::FeedSchedule;

fn grow_json(id: &str, schedule: Option<&str>) -> String {
    let assignment = schedule.map_or_else(|| "null".to_string(), |s| format!("\"{s}\""));
    format!(
        r#"{{"id":"{id}","name":"Spring run","feed_schedule_id":{assignment},"planned_veg_weeks":null,"strain_label":"","photoperiod":"photoperiod","heat_tolerance":"average","cold_tolerance":"average","light_tolerance":"average","real_watts":null,"dimmable":true,"substrate":"soil","started_on":"2026-04-01","status":"active","notes":null,"created_at":"2026-04-01T00:00:00Z","updated_at":"2026-04-01T00:00:00Z"}}"#
    )
}

fn schedule_json() -> String {
    r#"{"id":"s1","name":"BioBizz","source":null,"flower_weeks":4,"products":[],"created_at":"2026-11-01T10:00:00Z","updated_at":"2026-11-01T10:00:00Z"}"#.to_string()
}

fn plan_json() -> String {
    r#"{"schedule_id":"s1","schedule_name":"BioBizz","flower_weeks":4,"fitted_at":"2026-11-01T10:00:00Z","days":[
        {"grow_day":5,"phase":"Veg","week":null,"doses":[{"name":"Bio Grow","unit":"ml_per_l","group":"","note":null,"dose":{"min":2000,"max":4000}}]},
        {"grow_day":19,"phase":"Flower","week":3,"doses":[{"name":"Bio Bloom","unit":"ml_per_l","group":"","note":null,"dose":{"min":2000,"max":4000}}]},
        {"grow_day":140,"phase":"Water","week":null,"doses":[]}]}"#.to_string()
}

fn plan_json_two_doses() -> String {
    r#"{"schedule_id":"s1","schedule_name":"BioBizz","flower_weeks":4,"fitted_at":"2026-11-01T10:00:00Z","days":[
        {"grow_day":5,"phase":"Veg","week":null,"doses":[{"name":"Bio Grow","unit":"ml_per_l","group":"","note":null,"dose":{"min":2000,"max":4000}}]},
        {"grow_day":19,"phase":"Flower","week":3,"doses":[{"name":"CalMag","unit":"ml_per_l","group":"","note":null,"dose":{"min":1000,"max":1000}},{"name":"Bio Bloom","unit":"ml_per_l","group":"","note":null,"dose":{"min":2000,"max":4000}}]},
        {"grow_day":140,"phase":"Water","week":null,"doses":[]}]}"#.to_string()
}

fn forecast_json(today: i64) -> String {
    format!(r#"{{"today_day":{today},"phase":"flower"}}"#)
}

fn section(grow_id: &str) -> Mounted<impl IntoView + 'static> {
    section_with(grow_id, Callback::new(|_| {}))
}

fn section_with(grow_id: &str, on_log_feed: Callback<String>) -> Mounted<impl IntoView + 'static> {
    let grow_id = grow_id.to_string();
    Mounted::new(move || {
        let on_log_feed = on_log_feed;
        with_i18n(move || {
            with_router(move || {
                let grow_id = grow_id;
                view! { <crate::feed::FeedSection grow_id on_log_feed /> }
            })
        })
    })
}

#[wasm_bindgen_test]
async fn feed_section_quiet_row_without_schedule() {
    fresh_environment();
    let _stub = FetchStub::new(|method, url, _body| {
        if method == "GET" && url.ends_with("/api/grows/g1/feed/plan") {
            return (200, "null".to_string());
        }
        if method == "GET" && url.ends_with("/api/grows/g1") {
            return (200, grow_json("g1", None));
        }
        if method == "GET" && url.ends_with("/api/grows/g1/forecast") {
            return (200, forecast_json(19));
        }
        (404, String::new())
    });
    let mount = section("g1");
    wait_text(&mount, "No feeding schedule.").await;
    let text = mount.text();
    assert!(
        text.contains("Add feeding schedule"),
        "quiet row CTA: {text:?}"
    );
    assert!(!mount.has("table"), "no fitted grid");
    assert!(!text.contains("This week"), "no this-week card");
}

#[wasm_bindgen_test]
async fn feed_section_pending_card_when_unforecast() {
    fresh_environment();
    let _stub = FetchStub::new(|method, url, _body| {
        if method == "GET" && url.ends_with("/api/grows/g1/feed/plan") {
            return (200, "null".to_string());
        }
        if method == "GET" && url.ends_with("/api/grows/g1") {
            return (200, grow_json("g1", Some("s1")));
        }
        if method == "GET" && url.ends_with("/api/schedules/s1") {
            return (200, schedule_json());
        }
        if method == "GET" && url.ends_with("/api/grows/g1/forecast") {
            return (200, forecast_json(19));
        }
        (404, String::new())
    });
    let mount = section("g1");
    wait_text(&mount, "The plan appears once").await;
    let text = mount.text();
    assert!(text.contains("BioBizz"), "schedule name: {text:?}");
    assert!(text.contains("Open schedule"), "pending card CTA: {text:?}");
}

#[wasm_bindgen_test]
async fn feed_section_fitted_grid_with_data() {
    fresh_environment();
    let _stub = FetchStub::new(|method, url, _body| {
        if method == "GET" && url.ends_with("/api/grows/g1/feed/plan") {
            return (200, plan_json());
        }
        if method == "GET" && url.ends_with("/api/grows/g1/forecast") {
            return (200, forecast_json(19));
        }
        (404, String::new())
    });
    let mount = section("g1");
    wait_text(&mount, "This week").await;
    let text = mount.text();
    assert!(text.contains("Flower · week 3 of 3"), "week chip: {text:?}");
    assert!(text.contains("Bio Bloom"), "today's dose: {text:?}");
    assert!(text.contains("Fitted: 2026-11-01"), "attribution: {text:?}");
    assert!(mount.has("table"), "fitted grid table");
    let table = mount
        .q("table[aria-label='Fitted feeding schedule chart']")
        .expect("grid table");
    let table_text = table.text_content().unwrap_or_default();
    assert!(table_text.contains("Bio Grow"), "veg row: {table_text:?}");
    assert!(table_text.contains("WK 3"), "week columns: {table_text:?}");
    let marked = mount.q_all("th.bg-primary\\/10").len();
    assert_eq!(marked, 1, "exactly one marked column");
}

#[wasm_bindgen_test]
async fn feed_section_layout_containment_and_this_week_metrics() {
    fresh_environment();
    let _stub = FetchStub::new(|method, url, _body| {
        if method == "GET" && url.ends_with("/api/grows/g1/feed/plan") {
            return (200, plan_json());
        }
        if method == "GET" && url.ends_with("/api/grows/g1/forecast") {
            return (200, forecast_json(19));
        }
        (404, String::new())
    });
    let mount = section("g1");
    wait_text(&mount, "This week").await;
    let section_grid = mount
        .q("div.grid.grid-cols-\\[minmax\\(0\\,1fr\\)\\]")
        .expect("section grid with capped track");
    assert!(
        classes(&section_grid).contains("minmax(0,1fr)"),
        "track classes: {:?}",
        classes(&section_grid)
    );
    let cards = mount.q_all("div.card.min-w-0");
    assert_eq!(cards.len(), 2, "both feed cards shrinkable");
    let wrapper = mount
        .q("div.min-w-0.overflow-x-auto")
        .expect("scroll wrapper");
    assert!(classes(&wrapper).contains("min-w-0"), "wrapper classes");
    let sticky = mount.q_all("th.sticky.left-0");
    assert!(
        sticky.len() >= 2,
        "header and body product columns sticky: {}",
        sticky.len()
    );
    let list = mount
        .q("ol.grid.gap-x-6")
        .expect("this-week list with prototype gap");
    assert!(
        classes(&list).contains("gap-y-1.5"),
        "list classes: {:?}",
        classes(&list)
    );
    let rows = mount.q_all("li.border-b.border-dashed");
    assert!(!rows.is_empty(), "dashed rules on dose rows");
    let row = &rows[0];
    let row_classes = classes(row);
    assert!(
        row_classes.contains("pb-1"),
        "rule spacing: {row_classes:?}"
    );
    assert!(
        row_classes.contains("text-sm"),
        "prototype size: {row_classes:?}"
    );
    let amount = row
        .query_selector("span.whitespace-nowrap")
        .ok()
        .flatten()
        .expect("dose kept on one line");
    assert!(
        classes(&amount).contains("tabular-nums"),
        "dose classes: {:?}",
        classes(&amount)
    );
}

#[wasm_bindgen_test]
async fn feed_section_this_week_follows_the_actual_phase_not_the_plan() {
    fresh_environment();
    let _stub = FetchStub::new(|method, url, _body| {
        if method == "GET" && url.ends_with("/api/grows/g1/feed/plan") {
            return (200, plan_json());
        }
        if method == "GET" && url.ends_with("/api/grows/g1/forecast") {
            // The plan puts day 19 in flower week 3, but the flip was
            // never logged: the card must serve the vegetative segment.
            return (200, r#"{"today_day":19,"phase":"vegetative"}"#.to_string());
        }
        (404, String::new())
    });
    let mount = section("g1");
    wait_text(&mount, "This week").await;
    // The this-week card precedes the fitted chart in the DOM, so the
    // first matches are its chip and dose list.
    let chip = mount.q("div.card.min-w-0 span.badge").expect("phase chip");
    assert_eq!(chip.text_content().as_deref(), Some("Veg"));
    let list = mount.q("div.card.min-w-0 ol").expect("dose list");
    let list_text = list.text_content().unwrap_or_default();
    assert!(
        list_text.contains("Bio Grow"),
        "veg dose on the card: {list_text:?}"
    );
    assert!(
        !list_text.contains("Bio Bloom"),
        "no bloom dose before the flip: {list_text:?}"
    );
    // The chart keeps marking the plan's column for today: it shows
    // where the plan expects the grow to be, the card shows where the
    // grow actually is.
    let marked = mount.q("th.bg-primary\\/10").expect("marked column");
    assert!(
        marked.text_content().unwrap_or_default().contains("WK 3"),
        "the plan's flower column stays marked"
    );
}

#[wasm_bindgen_test]
async fn feed_section_log_this_feed_hands_over_the_numbered_recipe() {
    fresh_environment();
    let _stub = FetchStub::new(|method, url, _body| {
        if method == "GET" && url.ends_with("/api/grows/g1/feed/plan") {
            return (200, plan_json_two_doses());
        }
        if method == "GET" && url.ends_with("/api/grows/g1/forecast") {
            return (200, forecast_json(19));
        }
        (404, String::new())
    });
    let logged = RwSignal::new(None::<String>);
    let sink = logged;
    let mount = section_with("g1", Callback::new(move |recipe| sink.set(Some(recipe))));
    wait_text(&mount, "This week").await;
    let list = mount.q("ol.grid.gap-x-6").expect("ordered this-week list");
    assert_eq!(
        list.tag_name(),
        "OL",
        "an ordered list carries the sequence"
    );
    let rows = mount.q_all("ol.grid.gap-x-6 > li");
    let numbers = mount.q_all("ol.grid.gap-x-6 > li > span[aria-hidden='true']");
    let shown = |els: &[web_sys::Element]| {
        els.iter()
            .map(|el| el.text_content().unwrap_or_default())
            .collect::<Vec<_>>()
    };
    assert_eq!(rows.len(), 2, "one row per product");
    assert_eq!(
        shown(&numbers),
        ["1", "2"],
        "row numbers: {:?}",
        shown(&numbers)
    );
    let first = rows[0].text_content().unwrap_or_default();
    assert!(
        first.starts_with('1') && first.contains("CalMag"),
        "CalMag first: {first:?}"
    );
    let button = mount
        .q_all("button")
        .into_iter()
        .find(|b| {
            b.text_content()
                .is_some_and(|t| t.contains("Log this feed"))
        })
        .expect("log-this-feed button");
    click(&button);
    let recipe = try_wait_for(&mut || logged.get().is_some()).await;
    assert!(recipe, "callback ran");
    assert_eq!(
        logged.get().as_deref(),
        Some("1. CalMag 1 ml/L\n2. Bio Bloom 2–4 ml/L"),
        "recipe numbered in mix order"
    );
}

#[wasm_bindgen_test]
async fn feed_section_error_banner_on_plan_failure() {
    fresh_environment();
    let _stub = FetchStub::new(|method, url, _body| {
        if method == "GET" && url.ends_with("/api/grows/g1/feed/plan") {
            return (500, "boom".to_string());
        }
        (404, String::new())
    });
    let mount = section("g1");
    wait_text(&mount, "status 500").await;
    assert!(
        mount.q("button[aria-label='Retry']").is_some(),
        "retry button rendered"
    );
}

#[wasm_bindgen_test]
async fn feed_schedule_deserializes_minimal() {
    fresh_environment();
    let schedule: FeedSchedule = serde_json::from_str(&schedule_json()).expect("schedule parses");
    assert_eq!(schedule.name, "BioBizz");
    assert_eq!(schedule.flower_weeks, 4);
    let grow: leaflog_core::grows::Grow =
        serde_json::from_str(&grow_json("g1", Some("s1"))).expect("grow parses");
    assert_eq!(grow.feed_schedule_id, Some("s1".to_string()));
}
