//! Integration tests for the JSON API: settings, onboarding, the
//! removed catalogue routes, grows, harvest weights and history.

use std::net::SocketAddr;

use axum::ServiceExt as _;
use std::path::Path;

use leaflog_backend::{AppState, Assets, Db, Mode};
use serde_json::{Value, json};

mod common;

use common::started_today;

/// Spawns the API on an ephemeral port with an empty in-memory database.
async fn spawn_api() -> String {
    spawn_with(Db::open_in_memory().unwrap()).await
}

/// Spawns the API on an ephemeral port with the given database (used to
/// test seeding).
async fn spawn_with(db: Db) -> String {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/dist");
    let state = AppState::new(
        Assets::Disk(fixture),
        Mode::Dev,
        None,
        db,
        leaflog_backend::photos::PhotoStore::new(std::env::temp_dir()),
        offline_bridge(),
    );
    let app =
        leaflog_backend::app::service(state).into_make_service_with_connect_info::<SocketAddr>();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    format!("http://{addr}")
}

/// The strain catalogue routes are gone (D075 feature strip, step 05):
/// list, create, read, update, delete, clone-as-phenotype and the
/// grow's yield write-back all answer 404, so a stale bookmark or an
/// old client gets a clean "not found", never a half-working endpoint.
#[tokio::test]
async fn strain_routes_are_gone() {
    let base = spawn_api().await;
    let client = reqwest::Client::new();
    let routes = [
        (reqwest::Method::GET, "/api/strains"),
        (reqwest::Method::POST, "/api/strains"),
        (reqwest::Method::GET, "/api/strains/nope"),
        (reqwest::Method::PUT, "/api/strains/nope"),
        (reqwest::Method::DELETE, "/api/strains/nope"),
        (reqwest::Method::POST, "/api/strains/nope/clone"),
        (reqwest::Method::POST, "/api/grows/nope/writeback"),
    ];
    for (method, path) in routes {
        let response = client
            .request(method, format!("{base}{path}"))
            .json(&json!({}))
            .send()
            .await
            .unwrap();
        assert_eq!(
            response.status(),
            reqwest::StatusCode::NOT_FOUND,
            "{path} must be gone"
        );
    }
}

/// The spaces and equipment routes are gone too (feature-strip D078,
/// ticket 04): list, create, read, update, delete, membership and
/// clone all answer 404.
#[tokio::test]
async fn space_and_equipment_routes_are_gone() {
    let base = spawn_api().await;
    let client = reqwest::Client::new();
    let space: Value = json!({ "name": "tent" });
    let equipment: Value = json!({ "name": "lamp", "category": "light" });
    let body_by_path = [
        ("/api/spaces", &space),
        ("/api/spaces/nope", &space),
        ("/api/spaces/nope/equipment/nope", &Value::Null),
        ("/api/equipment", &equipment),
        ("/api/equipment/nope", &equipment),
        ("/api/equipment/nope/clone", &Value::Null),
    ];
    let routes = [
        (reqwest::Method::GET, "/api/spaces"),
        (reqwest::Method::POST, "/api/spaces"),
        (reqwest::Method::GET, "/api/spaces/nope"),
        (reqwest::Method::PUT, "/api/spaces/nope"),
        (reqwest::Method::DELETE, "/api/spaces/nope"),
        (reqwest::Method::POST, "/api/spaces/nope/equipment/nope"),
        (reqwest::Method::DELETE, "/api/spaces/nope/equipment/nope"),
        (reqwest::Method::GET, "/api/equipment"),
        (reqwest::Method::POST, "/api/equipment"),
        (reqwest::Method::GET, "/api/equipment/nope"),
        (reqwest::Method::PUT, "/api/equipment/nope"),
        (reqwest::Method::DELETE, "/api/equipment/nope"),
        (reqwest::Method::POST, "/api/equipment/nope/clone"),
    ];
    for (method, path) in routes {
        let body = body_by_path
            .iter()
            .find(|(candidate, _)| candidate == &path)
            .map_or(json!({}), |(_, body)| (*body).clone());
        let response = client
            .request(method, format!("{base}{path}"))
            .json(&body)
            .send()
            .await
            .unwrap();
        assert_eq!(
            response.status(),
            reqwest::StatusCode::NOT_FOUND,
            "{path} must be gone"
        );
    }
}

#[tokio::test]
async fn settings_round_trip() {
    let base = spawn_api().await;
    let client = reqwest::Client::new();

    let empty: Value = client
        .get(format!("{base}/api/settings"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(empty, json!({}));

    let saved: Value = client
        .put(format!("{base}/api/settings"))
        .json(&json!({ "soil_moisture_band": { "min": 21, "max": 46 }, "photo_warn_bytes": 1000 }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(saved["soil_moisture_band"], json!({ "min": 21, "max": 46 }));

    // Upsert one key, keep the other.
    let saved: Value = client
        .put(format!("{base}/api/settings"))
        .json(&json!({ "soil_moisture_band": null }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(saved["soil_moisture_band"], serde_json::Value::Null);
    assert_eq!(saved["photo_warn_bytes"], 1000);

    let non_object = client
        .put(format!("{base}/api/settings"))
        .json(&json!([1, 2]))
        .send()
        .await
        .unwrap();
    assert_eq!(non_object.status(), reqwest::StatusCode::BAD_REQUEST);

    // The allow-list (audit D145): unknown keys are rejected outright
    // and nothing from the rejected write is stored.
    let unknown = client
        .put(format!("{base}/api/settings"))
        .json(&json!({ "onboarding_dismissed": true, "tds_scale": "0.5" }))
        .send()
        .await
        .unwrap();
    assert_eq!(unknown.status(), reqwest::StatusCode::BAD_REQUEST);
    let after: Value = client
        .get(format!("{base}/api/settings"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(after.get("onboarding_dismissed"), None);
    assert_eq!(after.get("tds_scale"), None);
}

#[tokio::test]
async fn settings_reject_wrong_value_types_and_store_nothing() {
    let base = spawn_api().await;
    let client = reqwest::Client::new();

    for (key, value) in [
        ("onboarding_dismissed", json!("yes")),
        ("auto_log_ha_events", json!(1)),
        ("env_alert_notifications", json!("off")),
        ("photo_warn_bytes", json!("big")),
        ("snapshot_retention_months", json!(-1)),
        ("quiet_hours", json!(22)),
        ("display_timezone", json!(12)),
        ("language", json!(["de"])),
        ("soil_moisture_band", json!(21)),
        // An array was the shape the first validator guessed; the chart
        // reader only ever parsed the min/max object.
        ("soil_moisture_band", json!([21, 46])),
        ("soil_moisture_band", json!({ "min": 21 })),
        ("soil_moisture_band", json!({ "min": "low", "max": 46 })),
    ] {
        // One valid key rides along: a rejected body must not leave it
        // behind, so the whole write is one transaction.
        let response = client
            .put(format!("{base}/api/settings"))
            .json(&json!({ "onboarding_dismissed": true, key: value }))
            .send()
            .await
            .unwrap();
        assert_eq!(
            response.status(),
            reqwest::StatusCode::BAD_REQUEST,
            "{key}: {value} must be rejected"
        );
        let stored: Value = client
            .get(format!("{base}/api/settings"))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(
            stored,
            json!({}),
            "{key}: nothing from a rejected body is stored"
        );
    }

    // `null` resets any key; the typed values themselves pass.
    let saved: Value = client
        .put(format!("{base}/api/settings"))
        .json(&json!({
            "onboarding_dismissed": true,
            "photo_warn_bytes": 2_500_000_u64,
            "quiet_hours": "22:00 - 07:00",
            "soil_moisture_band": { "min": 21, "max": 46 },
            "language": null,
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(saved["photo_warn_bytes"], 2_500_000_u64);
    assert_eq!(saved["language"], serde_json::Value::Null);
}

#[tokio::test]
async fn story_history_reads_only_the_rows_it_needs() {
    let db = Db::open_in_memory().unwrap();
    let base = spawn_with(db.clone()).await;
    let grow: String = reqwest::Client::new()
        .post(format!("{base}/api/grows"))
        .json(&json!({
            "name": "Windowed", "substrate": "soil", "started_on": "2026-10-01",
            "status": "active", "notes": null,
        }))
        .send()
        .await
        .unwrap()
        .json::<Value>()
        .await
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    // Two log entries ten days apart, one light snapshot each. The
    // story page must find the oldest timestamp without loading every
    // row, and read snapshots inside its window only.
    db.with({
        let grow = grow.clone();
        move |conn| -> Result<(), leaflog_backend::db::StoreError> {
            for (id, occurred_at) in [
                ("a1", "2026-11-01T10:00:00Z"),
                ("a2", "2026-11-10T10:00:00Z"),
            ] {
                conn.execute(
                    "INSERT INTO action_log (id, grow_id, plant_ids, occurred_at, action_type,
                         grow_day, details, notes, appearance_tags, created_at, updated_at)
                     VALUES (?1, ?2, '[]', ?3, 'note', 1, '{}', '', '[]', ?3, ?3)",
                    rusqlite::params![id, grow, occurred_at],
                )?;
                leaflog_backend::store::sensors::snapshot_with_unit_at(
                    conn,
                    id,
                    "light",
                    "light.grow_led",
                    "on",
                    occurred_at,
                    None,
                )?;
            }
            Ok(())
        }
    })
    .await
    .unwrap();

    let earliest = db
        .with({
            let grow = grow.clone();
            move |conn| -> Result<(Option<String>, Option<String>), leaflog_backend::db::StoreError> {
                Ok((
                    leaflog_backend::store::actions::earliest_timestamp(conn, &grow)?,
                    leaflog_backend::store::photos::earliest_timestamp(conn, &grow)?,
                ))
            }
        })
        .await
        .unwrap();
    assert_eq!(earliest.0.as_deref(), Some("2026-11-01T10:00:00Z"));
    assert_eq!(earliest.1, None, "no photos, no timestamp");

    let snapshots = db
        .with({
            let grow = grow.clone();
            move |conn| {
                leaflog_backend::store::sensors::snapshots_for_role_between(
                    conn,
                    &grow,
                    "light",
                    "2026-11-08T00:00:00Z",
                    "2026-11-12T00:00:00Z",
                )
            }
        })
        .await
        .unwrap();
    assert_eq!(
        snapshots.len(),
        1,
        "only the 10 November snapshot is in the window"
    );
    assert_eq!(snapshots[0].captured_at, "2026-11-10T10:00:00Z");
}

#[tokio::test]
async fn sensors_replace_is_atomic_when_an_insert_fails() {
    use std::collections::BTreeMap;

    use leaflog_backend::db::StoreError;
    use leaflog_backend::store::grows;
    use leaflog_backend::store::sensors::{BindingsInput, list, replace};
    use leaflog_core::grows::{GrowInput, GrowStatus, PhotoperiodType, Tolerance};

    let db = Db::open_in_memory().unwrap();

    // A grow with two live bindings.
    let (grow_id, seeded) = db
        .with(
            |conn| -> Result<(String, BTreeMap<String, String>), StoreError> {
                let grow = grows::create(
                    conn,
                    &GrowInput {
                        name: "Closet run".to_owned(),
                        feed_schedule_id: None,
                        planned_veg_weeks: None,
                        strain_label: String::new(),
                        photoperiod: PhotoperiodType::default(),
                        heat_tolerance: Tolerance::default(),
                        cold_tolerance: Tolerance::default(),
                        light_tolerance: Tolerance::default(),
                        real_watts: None,
                        dimmable: true,
                        substrate: "soil".to_owned(),
                        started_on: "2026-10-01".to_owned(),
                        status: GrowStatus::Active,
                        notes: None,
                    },
                )?;
                let input = BindingsInput {
                    bindings: BTreeMap::from([
                        ("temperature".to_owned(), "sensor.grow_temp".to_owned()),
                        ("humidity".to_owned(), "sensor.grow_hum".to_owned()),
                    ]),
                    light_unavailable_as_off: None,
                    references: Default::default(),
                };
                Ok((grow.id, input.bindings))
            },
        )
        .await
        .unwrap();
    let bindings = seeded.clone();
    let seeded_grow_id = grow_id.clone();
    db.with_tx(move |tx| {
        replace(
            tx,
            &seeded_grow_id,
            &BindingsInput {
                bindings,
                light_unavailable_as_off: None,
                references: Default::default(),
            },
        )
    })
    .await
    .unwrap();

    // Make every INSERT into sensor_binding abort mid-replacement, then
    // remove the trigger again so later reads are unaffected.
    let trigger_grow_id = grow_id.clone();
    db.with(move |conn| -> Result<(), StoreError> {
        conn.execute_batch(
            "CREATE TRIGGER abort_binding BEFORE INSERT ON sensor_binding
             BEGIN SELECT RAISE(ABORT, 'boom'); END",
        )?;
        Ok(())
    })
    .await
    .unwrap();
    let replace_failed = db
        .with_tx(move |tx| {
            replace(
                tx,
                &trigger_grow_id,
                &BindingsInput {
                    bindings: BTreeMap::from([("co2".to_owned(), "sensor.grow_co2".to_owned())]),
                    light_unavailable_as_off: None,
                    references: Default::default(),
                },
            )
        })
        .await
        .is_err();
    db.with(move |conn| -> Result<(), StoreError> {
        conn.execute_batch("DROP TRIGGER abort_binding")?;
        Ok(())
    })
    .await
    .unwrap();
    assert!(replace_failed, "replace must fail while INSERTs abort");

    // The failed replacement must not have destroyed the previous
    // bindings: the DELETE inside `replace` has to roll back with the
    // aborted INSERT.
    let survivors = db.with(move |conn| list(conn, &grow_id)).await.unwrap();
    assert_eq!(survivors, seeded);
}

/// A bridge pointed at an unroutable address: REST/WS fail fast and the
/// app must still work (spec: works with HA unreachable).
fn offline_bridge() -> std::sync::Arc<leaflog_backend::ha::HaBridge> {
    std::sync::Arc::new(leaflog_backend::ha::HaBridge::spawn(
        "http://127.0.0.1:1".to_owned(),
        leaflog_backend::ha::SupervisorToken::new("test-token"),
    ))
}

async fn lamp_min_for_grow(client: &reqwest::Client, base: &str, body: Value) -> f64 {
    let started_on = started_today();
    let mut body = body;
    body["started_on"] = json!(started_on);
    let grow: Value = client
        .post(format!("{base}/api/grows"))
        .json(&body)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let advice: Value = client
        .get(format!(
            "{base}/api/grows/{}/lamp",
            grow["id"].as_str().unwrap()
        ))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    advice["height"]["min_in"].as_f64().unwrap()
}

/// A UTC date `days` before today, `YYYY-MM-DD`, for backdated
/// fixtures that must stay current as real time advances.
fn utc_date_days_ago(days: i64) -> String {
    let date = time::OffsetDateTime::now_utc().date() - time::Duration::days(days);
    format!(
        "{:04}-{:02}-{:02}",
        date.year(),
        u8::from(date.month()),
        date.day()
    )
}

#[tokio::test]
async fn lamp_advisor_reads_the_grow_watts_with_the_default_fallback() {
    let base = spawn_api().await;
    let client = reqwest::Client::new();

    // Seedling ranges: 28–30 in for the D044 330 W default fixture,
    // 32–36 in for a 420 W lamp — read from the grow's own watts.
    let plain = json!({
        "name": "Default run",
        "substrate": "soil",
        "status": "active",
        "notes": null,
    });
    assert_eq!(
        lamp_min_for_grow(&client, &base, plain).await,
        28.0,
        "no watts → 330 W class"
    );

    let mut lit = json!({
        "name": "Lit run",
        "substrate": "soil",
        "status": "active",
        "notes": null,
    });
    lit["real_watts"] = json!(420.0);
    assert_eq!(
        lamp_min_for_grow(&client, &base, lit).await,
        32.0,
        "grow watts → 420 W class"
    );

    let mut fractional = json!({
        "name": "Rounded run",
        "substrate": "soil",
        "status": "active",
        "notes": null,
    });
    fractional["real_watts"] = json!(419.6);
    assert_eq!(
        lamp_min_for_grow(&client, &base, fractional).await,
        32.0,
        "fractional grow watts round to the nearest whole watt"
    );
}

#[tokio::test]
async fn env_thresholds_shift_by_grow_tolerances() {
    let base = spawn_api().await;
    let client = reqwest::Client::new();

    let thresholds_for = |name: String, heat: Value, cold: Value| {
        let client = &client;
        let base = &base;
        async move {
            let mut body = json!({
                "name": name,
                "substrate": "soil",
                "started_on": started_today(),
                "status": "active",
                "notes": null,
            });
            // Null means leave the field out: the serde default (Average)
            // applies to absent fields only.
            if !heat.is_null() {
                body["heat_tolerance"] = heat;
            }
            if !cold.is_null() {
                body["cold_tolerance"] = cold;
            }
            let grow: Value = client
                .post(format!("{base}/api/grows"))
                .json(&body)
                .send()
                .await
                .unwrap()
                .json()
                .await
                .unwrap();
            let env: Value = client
                .get(format!(
                    "{base}/api/grows/{}/env",
                    grow["id"].as_str().unwrap()
                ))
                .send()
                .await
                .unwrap()
                .json()
                .await
                .unwrap();
            env["thresholds"].clone()
        }
    };

    let default = thresholds_for("Plain run".to_owned(), Value::Null, Value::Null).await;
    assert!(
        (default["ceiling_c"].as_f64().unwrap() - 26.7).abs() < 0.1,
        "unset tolerances keep the unshifted ceiling"
    );
    assert!(
        (default["floor_c"].as_f64().unwrap() - 15.6).abs() < 0.1,
        "unset tolerances keep the unshifted floor"
    );

    let shifted = thresholds_for(
        "Tuned run".to_owned(),
        json!("sensitive"),
        json!("tolerant"),
    )
    .await;
    assert!(
        shifted["ceiling_c"].as_f64().unwrap() < default["ceiling_c"].as_f64().unwrap() - 1.0,
        "heat-sensitive grow lowers the ceiling"
    );
    assert!(
        shifted["floor_c"].as_f64().unwrap() < default["floor_c"].as_f64().unwrap() - 1.0,
        "cold-tolerant grow lowers the floor"
    );
}

#[tokio::test]
async fn autoflower_grow_forecasts_and_fits_without_a_strain() {
    // The grow attaches no strain record — there is no catalogue left
    // (D075): the forecast and feed-fit must run on the grow's
    // photoperiod alone.
    let db = Db::open_in_memory().unwrap();
    leaflog_backend::seed::seed_feed_presets(&db).await.unwrap();
    let base = spawn_with(db).await;
    let client = reqwest::Client::new();

    // The schedule lives in the library first: created here, assigned
    // to the grow at create time, refitted on demand.
    let schedule: Value = client
        .post(format!("{base}/api/schedules"))
        .json(&json!({
            "name": "All-purpose bloom",
            "source": null,
            "flower_weeks": 9,
            "products": [{
                "id": "",
                "name": "Bloom",
                "unit": "ml_per_l",
                "group": "Feeds",
                "note": null,
                "doses": {
                    "propagation": null,
                    "veg": { "min": 1000, "max": 2000 },
                    "flower": [{ "min": 2000, "max": 4000 }, null, null, null, null, null, null, null, null],
                    "water": null,
                }
            }],
            "created_at": "",
            "updated_at": "",
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    // The library list names the dose unit by its wire label, not the
    // quoted JSON the product row stores.
    let summaries: Vec<Value> = client
        .get(format!("{base}/api/schedules"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let summary = summaries
        .iter()
        .find(|row| row["schedule"]["id"] == schedule["id"])
        .expect("the new schedule is listed");
    assert_eq!(summary["units"], json!(["ml_per_l"]));
    let grow: Value = client
        .post(format!("{base}/api/grows"))
        .json(&json!({
            "name": "Auto run",
            "photoperiod": "auto",
            "feed_schedule_id": schedule["id"],
            "substrate": "soil",
            "started_on": started_today(),
            "status": "active",
            "notes": null,
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let grow_id = grow["id"].as_str().unwrap().to_owned();

    // The forecast projects the full auto chain on the default total
    // window: age flip at day 28, harvest 63–77 days from seed.
    let forecast: Value = client
        .get(format!("{base}/api/grows/{grow_id}/forecast"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let flower = forecast["windows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|window| window["phase"] == "flower")
        .expect("auto grow projects a flower window");
    assert_eq!(flower["actual_start"], true, "autos flip by age");
    assert_eq!(flower["earliest_end"], 63);
    assert_eq!(flower["likely_end"], 70);
    assert_eq!(flower["latest_end"], 77);

    // The refit consumes the same windows: the auto grow fits on the
    // photoperiod alone, no record consulted.
    let plan: Value = client
        .post(format!("{base}/api/grows/{grow_id}/feed/refit"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(
        !plan["days"].as_array().unwrap().is_empty(),
        "the fitted plan has days"
    );
    assert_eq!(plan["flower_weeks"], 9);
    assert_eq!(plan["schedule_name"], "All-purpose bloom");
    // The edit page's refit loop walks the grows that use the chart.
    let used_by: Vec<Value> = client
        .get(format!(
            "{base}/api/schedules/{}/grows",
            schedule["id"].as_str().unwrap()
        ))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(used_by, [json!(grow_id)]);
    // The edit page's refit loop walks the grows that use the chart.
    let used_by: Vec<Value> = client
        .get(format!(
            "{base}/api/schedules/{}/grows",
            schedule["id"].as_str().unwrap()
        ))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(used_by, [json!(grow_id)]);
    assert_eq!(plan["schedule_id"], schedule["id"]);

    // Contrast: an unset photoperiod grow without a plan is
    // open-ended — no flower window, and the fit refuses.
    let plain: Value = client
        .post(format!("{base}/api/grows"))
        .json(&json!({
            "name": "Photo run",
            "substrate": "soil",
            "started_on": started_today(),
            "status": "active",
            "notes": null,
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let photo_id = plain["id"].as_str().unwrap();
    let forecast: Value = client
        .get(format!("{base}/api/grows/{photo_id}/forecast"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let windows = forecast["windows"].as_array().unwrap();
    assert_eq!(windows.len(), 3, "open-ended photoperiod veg");
    assert_eq!(windows.last().unwrap()["phase"], "vegetative");
    // No schedule assigned, no flower window: the refit refuses.
    let status = client
        .post(format!("{base}/api/grows/{photo_id}/feed/refit"))
        .send()
        .await
        .unwrap()
        .status();
    assert_eq!(status, reqwest::StatusCode::BAD_REQUEST);
}

/// Every schedule crossing the API is stored at full width: a short
/// flower array is padded with blank weeks and a long one trimmed, on
/// create and on update alike, and every read returns that stored
/// form (D173).
#[tokio::test]
async fn schedules_round_trip_at_the_flower_week_count() {
    let base = spawn_api().await;
    let client = reqwest::Client::new();
    let url = format!("{base}/api/schedules");
    let flower = |schedule: &Value| -> Vec<Value> {
        schedule["products"][0]["doses"]["flower"]
            .as_array()
            .unwrap()
            .clone()
    };

    let mut payload = json!({
        "name": "Full width",
        "source": null,
        "flower_weeks": 6,
        "products": [{
            "id": "",
            "name": "Bloom",
            "unit": "ml_per_l",
            "group": "Feeds",
            "note": null,
            "doses": {
                "propagation": null,
                "veg": null,
                "flower": [{ "min": 2000, "max": 4000 }, null],
                "water": null
            }
        }],
        "created_at": "",
        "updated_at": ""
    });
    let created: Value = client
        .post(&url)
        .json(&payload)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(
        flower(&created),
        vec![
            json!({ "min": 2000, "max": 4000 }),
            Value::Null,
            Value::Null,
            Value::Null,
            Value::Null,
            Value::Null,
        ]
    );
    let id = created["id"].as_str().unwrap().to_owned();

    let steps = |range: std::ops::RangeInclusive<u32>| -> Vec<Value> {
        range
            .map(|step| json!({ "min": step, "max": step }))
            .collect()
    };
    payload["products"][0]["doses"]["flower"] = json!(steps(1..=10));
    let response = client
        .put(format!("{url}/{id}"))
        .json(&payload)
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), reqwest::StatusCode::OK);
    let updated: Value = response.json().await.unwrap();
    assert_eq!(flower(&updated), steps(1..=6));

    let fetched: Value = client
        .get(format!("{url}/{id}"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(flower(&fetched), steps(1..=6));
}

#[tokio::test]
async fn forecast_exposes_phase_day_anchored_at_the_transition_event() {
    // Ticket 05 (grow page rework): the forecast response carries the
    // current phase and its Phase day, anchored at the recorded
    // transition event. The offline bridge pins the timezone to UTC,
    // so day math is deterministic.
    let db = Db::open_in_memory().unwrap();
    leaflog_backend::seed::seed_feed_presets(&db).await.unwrap();
    let base = spawn_with(db).await;
    let client = reqwest::Client::new();

    // Photoperiod grow started ten days ago; the flip below is
    // dated three days ago, which lands on grow day 7.
    let grow: Value = client
        .post(format!("{base}/api/grows"))
        .json(&json!({
            "name": "Backdated flip",
            "substrate": "soil",
            "started_on": utc_date_days_ago(10),
            "status": "active",
            "notes": null,
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let grow_id = grow["id"].as_str().unwrap().to_owned();

    let fetch = || async {
        client
            .get(format!("{base}/api/grows/{grow_id}/forecast"))
            .send()
            .await
            .unwrap()
            .json::<Value>()
            .await
            .unwrap()
    };

    // Pre-event: no phase events exist yet, so Phase day equals the
    // Day count. Day 10 sits inside the projected seedling window
    // (6..23) of the open-ended photoperiod forecast.
    let forecast = fetch().await;
    let today_day = forecast["today_day"].as_u64().unwrap();
    assert_eq!(forecast["phase"], "seedling");
    assert_eq!(forecast["phase_day"].as_u64().unwrap(), today_day);

    // A flip recorded now but dated three days ago anchors the
    // flower phase on grow day 7: Phase day counts from there, not
    // from the clamp that keeps the projected windows contiguous.
    client
        .post(format!("{base}/api/grows/{grow_id}/actions"))
        .json(&json!({
            "plant_ids": [],
            "occurred_at": format!("{}T12:00:00Z", utc_date_days_ago(3)),
            "action_type": "flip",
            "details": {},
            "notes": null,
            "appearance_tags": [],
        }))
        .send()
        .await
        .unwrap();

    let forecast = fetch().await;
    let today_day = forecast["today_day"].as_u64().unwrap();
    assert_eq!(forecast["phase"], "flower");
    assert_eq!(forecast["phase_day"].as_u64().unwrap(), today_day - 7);
}

/// Logs one note entry carrying `tags` and returns the lamp advice's
/// dim recommendation.
async fn lamp_dim_pct_with_tags(
    client: &reqwest::Client,
    base: &str,
    name: &str,
    started_on: &str,
    tags: &[&str],
) -> Option<u64> {
    let grow: Value = client
        .post(format!("{base}/api/grows"))
        .json(&json!({
            "name": name,
            "substrate": "soil",
            "started_on": started_on,
            "status": "active",
            "notes": null,
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let grow_id = grow["id"].as_str().unwrap();
    client
        .post(format!("{base}/api/grows/{grow_id}/actions"))
        .json(&json!({
            "plant_ids": [],
            "occurred_at": format!("{started_on}T12:00:00Z"),
            "action_type": "note",
            "details": {},
            "notes": null,
            "appearance_tags": tags,
        }))
        .send()
        .await
        .unwrap();
    let advice: Value = client
        .get(format!("{base}/api/grows/{grow_id}/lamp"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    advice["dim_pct"].as_u64()
}

#[tokio::test]
async fn lamp_advisor_reacts_to_merged_and_old_stress_tags() {
    let base = spawn_api().await;
    let client = reqwest::Client::new();
    let today = time::OffsetDateTime::now_utc().date();
    let started_on = format!(
        "{:04}-{:02}-{:02}",
        today.year(),
        u8::from(today.month()),
        today.day()
    );
    let dim = |name: &'static str, tags: &'static [&'static str]| {
        lamp_dim_pct_with_tags(&client, &base, name, &started_on, tags)
    };

    // The default fixture (330 W, dimmable) has no dim advice without
    // a light-stress tag; stretch alone changes height, not dimming.
    assert_eq!(dim("No tags", &[]).await, None, "no tag → no dim advice");
    assert_eq!(
        dim("Stretch only", &["stretchy"]).await,
        None,
        "stretch raises, does not dim"
    );

    // The merged vocabulary must advise exactly like the old spellings
    // that stored entries may still carry.
    assert_eq!(
        dim("Canoeing grow", &["canoeing"]).await,
        Some(70),
        "merged canoeing tag dims to 70%"
    );
    assert_eq!(
        dim("Taco grow", &["taco"]).await,
        Some(70),
        "old taco tag still dims to 70%"
    );
    assert_eq!(
        dim("Canoe grow", &["canoe"]).await,
        Some(70),
        "old canoe tag still dims to 70%"
    );
    assert_eq!(
        dim("Bleaching grow", &["bleaching"]).await,
        Some(70),
        "bleaching keeps dimming to 70%"
    );
}

/// Feature-strip (ticket fb99a14): the seed bank is gone end to end —
/// batch and germination routes answer 404, so a stale bookmark or an
/// old client gets a clean "not found", never a half-working endpoint.
#[tokio::test]
async fn seed_bank_routes_are_gone() {
    let base = spawn_api().await;
    let client = reqwest::Client::new();
    let routes = [
        (reqwest::Method::GET, "/api/seed-batches"),
        (reqwest::Method::POST, "/api/seed-batches"),
        (reqwest::Method::GET, "/api/seed-batches/nope"),
        (reqwest::Method::PUT, "/api/seed-batches/nope"),
        (reqwest::Method::DELETE, "/api/seed-batches/nope"),
        (
            reqwest::Method::GET,
            "/api/seed-batches/nope/germination-tests",
        ),
        (
            reqwest::Method::POST,
            "/api/seed-batches/nope/germination-tests",
        ),
    ];
    for (method, path) in routes {
        let response = client
            .request(method, format!("{base}{path}"))
            .json(&json!({}))
            .send()
            .await
            .unwrap();
        assert_eq!(
            response.status(),
            reqwest::StatusCode::NOT_FOUND,
            "{path} must be gone"
        );
    }
}

#[tokio::test]
async fn onboarding_wizard_appears_runs_and_stays_dismissable() {
    // Fresh install: no grows, no dismissal — the wizard shows (spec
    // §4.12). The feed presets a fresh boot seeds are the only bundled
    // data left (D079).
    let db = Db::open_in_memory().unwrap();
    leaflog_backend::seed::seed_feed_presets(&db).await.unwrap();
    let base = spawn_with(db).await;
    let client = reqwest::Client::new();
    let fresh: Value = client
        .get(format!("{base}/api/onboarding"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(fresh["show_wizard"], true);
    // The removed catalogues no longer report into the wizard state.
    assert!(
        fresh.get("has_spaces").is_none() && fresh.get("has_equipment").is_none(),
        "the wizard state must not report removed features: {fresh}"
    );

    // Dismissal hides it (the settings flag is the dismissal), and the
    // empty-state restart clears the flag again.
    client
        .put(format!("{base}/api/settings"))
        .json(&json!({ "onboarding_dismissed": true }))
        .send()
        .await
        .unwrap();
    let dismissed: Value = client
        .get(format!("{base}/api/onboarding"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(dismissed["show_wizard"], false);
    assert_eq!(dismissed["dismissed"], true);
    client
        .put(format!("{base}/api/settings"))
        .json(&json!({ "onboarding_dismissed": false }))
        .send()
        .await
        .unwrap();
    let restarted: Value = client
        .get(format!("{base}/api/onboarding"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(restarted["show_wizard"], true, "the restart card works");

    // The wizard's own call sequence, exactly as the frontend drives
    // the final two-step shape: ① bind the grow's sensors, ② create
    // the grow (strain label and photoperiod inline, D075) with its
    // plants.
    let grow: Value = client
        .post(format!("{base}/api/grows"))
        .json(&json!({
            "name": "First run",
            "strain_label": "Northern Lights #5",
            "photoperiod": "photoperiod",
            "substrate": "soil",
            "started_on": "2026-11-10",
            "status": "active",
            "notes": null,
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let grow_id = grow["id"].as_str().unwrap().to_owned();
    let bindings: Value = client
        .put(format!("{base}/api/grows/{grow_id}/bindings"))
        .json(&json!({
            "bindings": { "temperature": "sensor.grow_temperature" }
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(
        bindings["bindings"]["temperature"],
        "sensor.grow_temperature"
    );
    assert_eq!(bindings["light_unavailable_as_off"], false);
    for name in ["Plant 1", "Plant 2"] {
        client
            .post(format!("{base}/api/grows/{grow_id}/plants"))
            .json(&json!({ "name": name }))
            .send()
            .await
            .unwrap();
    }

    // A grow exists: the wizard never shows again, dismissal or not.
    let done: Value = client
        .get(format!("{base}/api/onboarding"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(done["show_wizard"], false);
    assert_eq!(done["has_grows"], true);
}

#[tokio::test]
async fn harvest_weights_round_trip_and_summarise() {
    let base = spawn_api().await;
    let client = reqwest::Client::new();

    // A grow with two plants (the yield write-back left with the
    // catalogue, D075 — the per-plant weights are the record).
    let grow: Value = client
        .post(format!("{base}/api/grows"))
        .json(&json!({
            "name": "Harvest run",
            "strain_label": "My own cross",
            "feed_schedule_id": null,
            "substrate": "soil",
            "started_on": "2026-08-01",
            "status": "active",
            "notes": null,
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let grow_id = grow["id"].as_str().unwrap().to_owned();
    let mut plants = Vec::new();
    for name in ["NL #1", "NL #2"] {
        let plant: Value = client
            .post(format!("{base}/api/grows/{grow_id}/plants"))
            .json(&json!({ "name": name }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        plants.push(plant["id"].as_str().unwrap().to_owned());
    }

    // Weights are grams end to end (spec §4.14) and round-trip per
    // plant; unset weights stay null, never zero.
    let updated: Value = client
        .put(format!("{base}/api/plants/{}", plants[0]))
        .json(&json!({
            "name": "NL #1",
            "wet_g": 120.5,
            "dry_g": 30.0,
            "trimmed_g": 28.0,
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(updated["wet_g"], 120.5);
    assert_eq!(updated["trimmed_g"], 28.0);
    client
        .put(format!("{base}/api/plants/{}", plants[1]))
        .json(&json!({
            "name": "NL #2",
            "wet_g": 99.5,
            "dry_g": null,
            "trimmed_g": 25.0,
        }))
        .send()
        .await
        .unwrap();

    let summary: Value = client
        .get(format!("{base}/api/grows/{grow_id}/yield"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(summary["total_wet_g"], 220.0);
    assert_eq!(summary["total_dry_g"], 30.0, "only the weighed plant sums");
    assert_eq!(summary["total_trimmed_g"], 53.0);
    let ratio = summary["wet_to_dry_ratio"].as_f64().unwrap();
    assert!(
        (ratio - 220.0 / 30.0).abs() < 1e-9,
        "wet→dry ratio: {ratio}"
    );
    assert_eq!(summary["plants"].as_array().unwrap().len(), 2);

    // Validation: negative weights and blank names are rejected; an
    // unknown plant is a 404.
    let response = client
        .put(format!("{base}/api/plants/{}", plants[0]))
        .json(&json!({ "name": "x", "wet_g": -1.0, "dry_g": null, "trimmed_g": null }))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), reqwest::StatusCode::BAD_REQUEST);
    let response = client
        .put(format!("{base}/api/plants/{}", plants[0]))
        .json(&json!({ "name": "  ", "wet_g": null, "dry_g": null, "trimmed_g": null }))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), reqwest::StatusCode::BAD_REQUEST);
    let response = client
        .put(format!("{base}/api/plants/nope"))
        .json(&json!({ "name": "x", "wet_g": null, "dry_g": null, "trimmed_g": null }))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), reqwest::StatusCode::NOT_FOUND);
}

/// D191: the input types validate themselves; every 400 still reads
/// as it did when the handlers held the rules, catalog wrapper
/// included, and the first broken rule is the one reported.
#[tokio::test]
async fn rejected_inputs_carry_the_rule_text_in_rule_order() {
    let base = spawn_api().await;
    let client = reqwest::Client::new();
    let grow = timeline_grow(&base, &client, "photoperiod").await;
    let plant: Value = client
        .post(format!("{base}/api/grows/{grow}/plants"))
        .json(&json!({ "name": "NL #1" }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let plant_id = plant["id"].as_str().unwrap();
    let other = timeline_grow(&base, &client, "photoperiod").await;

    async fn error_text(request: reqwest::RequestBuilder) -> String {
        let response = request.send().await.unwrap();
        assert_eq!(response.status(), reqwest::StatusCode::BAD_REQUEST);
        let body: Value = response.json().await.unwrap();
        body["error"].as_str().unwrap().to_owned()
    }
    let grow_with = |fields: Value| {
        let mut payload = json!({
            "name": "Valid", "substrate": "soil", "started_on": "2026-10-01",
            "status": "active", "notes": null,
        });
        for (key, value) in fields.as_object().unwrap() {
            payload[key] = value.clone();
        }
        payload
    };
    let action = |details: Value| {
        json!({
            "plant_ids": [], "occurred_at": "2026-10-20T09:30:00Z", "action_type": "water",
            "details": details, "notes": null, "appearance_tags": [],
        })
    };

    for (fields, text) in [
        (json!({ "name": " \t " }), "name must not be empty"),
        (
            json!({ "started_on": "2026-10-1" }),
            "started_on must be YYYY-MM-DD",
        ),
        (
            json!({ "started_on": "20261001" }),
            "started_on must be YYYY-MM-DD",
        ),
        (json!({ "substrate": " " }), "substrate must not be empty"),
        (
            json!({ "real_watts": -1.0 }),
            "real_watts must not be negative",
        ),
        (
            json!({ "name": " ", "started_on": "yesterday", "real_watts": -1.0 }),
            "name must not be empty",
        ),
    ] {
        let payload = grow_with(fields);
        let created = client
            .post(format!("{base}/api/grows"))
            .json(&payload)
            .send()
            .await
            .unwrap();
        assert_eq!(created.status(), reqwest::StatusCode::BAD_REQUEST, "{text}");
        assert_eq!(
            created.json::<Value>().await.unwrap()["error"],
            format!("bad request: {text}")
        );
        let edited = client
            .put(format!("{base}/api/grows/{grow}"))
            .json(&payload)
            .send()
            .await
            .unwrap();
        assert_eq!(edited.status(), reqwest::StatusCode::BAD_REQUEST, "{text}");
        assert_eq!(
            edited.json::<Value>().await.unwrap()["error"],
            format!("bad request: {text}")
        );
    }

    for (payload, text) in [
        (json!({ "name": " " }), "name must not be empty"),
        (
            json!({ "name": "NL #1", "trimmed_g": -0.5 }),
            "harvest weights must not be negative",
        ),
    ] {
        let created = client
            .post(format!("{base}/api/grows/{grow}/plants"))
            .json(&payload)
            .send()
            .await
            .unwrap();
        assert_eq!(created.status(), reqwest::StatusCode::BAD_REQUEST, "{text}");
        assert_eq!(
            created.json::<Value>().await.unwrap()["error"],
            format!("bad request: {text}")
        );
        let edited = client
            .put(format!("{base}/api/plants/{plant_id}"))
            .json(&payload)
            .send()
            .await
            .unwrap();
        assert_eq!(edited.status(), reqwest::StatusCode::BAD_REQUEST, "{text}");
        assert_eq!(
            edited.json::<Value>().await.unwrap()["error"],
            format!("bad request: {text}")
        );
    }

    let mut foreign = action(json!({}));
    foreign["plant_ids"] = json!([plant_id]);
    let mut unsavable = action(json!({ "input_ph": 15.0, "runoff_ph": -1.0 }));
    unsavable["action_type"] = json!("phase_change");
    let mut targetless = action(json!({}));
    targetless["action_type"] = json!("phase_change");
    for (payload, text) in [
        (
            targetless,
            "bad request: phase_change requires a target phase",
        ),
        (
            action(json!({ "input_ph": 15.0, "runoff_ph": -1.0 })),
            "bad request: input_ph out of range",
        ),
        (
            action(json!({ "runoff_ph": 14.1 })),
            "bad request: runoff_ph out of range",
        ),
        (foreign, "bad request: plant does not belong to grow"),
    ] {
        let created = client
            .post(format!("{base}/api/grows/{other}/actions"))
            .json(&payload)
            .send()
            .await
            .unwrap();
        assert_eq!(created.status(), reqwest::StatusCode::BAD_REQUEST, "{text}");
        assert_eq!(created.json::<Value>().await.unwrap()["error"], text);
        let entry = log_entry(
            &base,
            &client,
            &other,
            "water",
            "2026-10-20T09:30:00Z",
            json!({}),
        )
        .await;
        let edited = client
            .put(format!("{base}/api/actions/{entry}"))
            .json(&payload)
            .send()
            .await
            .unwrap();
        assert_eq!(edited.status(), reqwest::StatusCode::BAD_REQUEST, "{text}");
        assert_eq!(edited.json::<Value>().await.unwrap()["error"], text);
    }
    // The unsavable entry reports its first rule, not the phase target.
    let text = error_text(
        client
            .post(format!("{base}/api/grows/{other}/actions"))
            .json(&unsavable),
    )
    .await;
    assert_eq!(text, "bad request: phase_change requires a target phase");
    // The wire reader keeps its own texts before the type's rules run.
    let mut unreadable = action(json!({ "input_ph": 15.0 }));
    unreadable["occurred_at"] = json!("yesterday");
    let text = error_text(
        client
            .post(format!("{base}/api/grows/{other}/actions"))
            .json(&unreadable),
    )
    .await;
    assert_eq!(text, "bad request: occurred_at must be RFC 3339");
}

#[tokio::test]
async fn history_accuracy_on_a_golden_grow_and_next_run_by_reference() {
    let db = Db::open_in_memory().unwrap();
    leaflog_backend::seed::seed_feed_presets(&db).await.unwrap();
    let base = spawn_with(db).await;
    let client = reqwest::Client::new();

    // A labelled grow (free-text strain label, D075) with a feeding
    // schedule assigned — its yield groups under the schedule name.
    let schedule: Value = client
        .post(format!("{base}/api/schedules"))
        .json(&json!({
            "name": "Bloom chart",
            "source": null,
            "flower_weeks": 8,
            "products": [{
                "id": "",
                "name": "Bloom",
                "unit": "ml_per_l",
                "group": "Feeds",
                "note": null,
                "doses": {
                    "propagation": null,
                    "veg": null,
                    "flower": [{ "min": 2000, "max": 2000 }, null, null, null, null, null, null, null, null],
                    "water": null,
                }
            }],
            "created_at": "",
            "updated_at": "",
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();

    let grow: Value = client
        .post(format!("{base}/api/grows"))
        .json(&json!({
            "name": "NL golden run",
            "strain_label": "Northern Lights",
            "photoperiod": "photoperiod",
            "feed_schedule_id": schedule["id"],
            "planned_veg_weeks": 4,
            "substrate": "soil",
            "started_on": "2026-08-01",
            "status": "archived",
            "notes": null,
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let grow_id = grow["id"].as_str().unwrap().to_owned();

    // A second grow with no label: its yield groups under the shared
    // unlabelled key instead of a strain.
    let unlabelled: Value = client
        .post(format!("{base}/api/grows"))
        .json(&json!({
            "name": "Unlabelled run",
            "substrate": "hydro",
            "started_on": "2026-08-02",
            "status": "archived",
            "notes": null,
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let unlabelled_id = unlabelled["id"].as_str().unwrap().to_owned();

    // Flip on grow day 42 (2026-09-12), harvest on day 100
    // (2026-11-09).
    for (action, when) in [
        ("flip", "2026-09-12T12:00:00Z"),
        ("harvest", "2026-11-09T12:00:00Z"),
    ] {
        client
            .post(format!("{base}/api/grows/{grow_id}/actions"))
            .json(&json!({
                "plant_ids": [],
                "occurred_at": when,
                "action_type": action,
                "details": {},
                "notes": null,
                "appearance_tags": [],
            }))
            .send()
            .await
            .unwrap();
    }

    // One plant with a dry weight feeds the yield aggregates; the
    // unlabelled grow carries a second weighed plant.
    let plant: Value = client
        .post(format!("{base}/api/grows/{grow_id}/plants"))
        .json(&json!({ "name": "NL #1", "wet_g": null, "dry_g": null, "trimmed_g": null }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    client
        .put(format!(
            "{base}/api/plants/{}",
            plant["id"].as_str().unwrap()
        ))
        .json(&json!({ "name": "NL #1", "wet_g": 100.0, "dry_g": 25.0, "trimmed_g": 23.0 }))
        .send()
        .await
        .unwrap();
    let loose_plant: Value = client
        .post(format!("{base}/api/grows/{unlabelled_id}/plants"))
        .json(&json!({ "name": "Loose #1", "wet_g": null, "dry_g": null, "trimmed_g": null }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    client
        .put(format!(
            "{base}/api/plants/{}",
            loose_plant["id"].as_str().unwrap()
        ))
        .json(&json!({ "name": "Loose #1", "wet_g": 40.0, "dry_g": 8.0, "trimmed_g": 2.0 }))
        .send()
        .await
        .unwrap();

    // The golden comparison: the plan (no actuals) against the logged
    // days. The predicted numbers come from the M5-golden-verified
    // engine; here the deltas must be exactly actual − predicted.
    let report: Value = client
        .get(format!("{base}/api/history"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let row = report["accuracy"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["grow_id"] == grow_id.as_str())
        .expect("the golden grow is in the history");
    assert!(
        row.get("name").is_none() && row.get("strain").is_none(),
        "the row carries the id alone; the list has the display fields (D202): {row}"
    );
    let boundaries = row["boundaries"].as_array().unwrap();
    assert_eq!(boundaries.len(), 2, "flip and harvest are both logged");

    let predicted_flip = boundaries[0]["predicted_day"].as_i64().unwrap();
    assert_eq!(boundaries[0]["actual_day"], 42);
    assert_eq!(boundaries[0]["delta_days"], 42 - predicted_flip);
    let predicted_harvest = boundaries[1]["predicted_day"].as_i64().unwrap();
    assert_eq!(boundaries[1]["actual_day"], 100);
    assert_eq!(boundaries[1]["delta_days"], 100 - predicted_harvest);
    // The plan's flip sits after germination + seedling + default veg;
    // the harvest lands inside the default photoperiod flower window.
    assert!(predicted_flip > 0 && predicted_harvest > predicted_flip);

    // Yields group by the grow's strain label; the unlabelled grow
    // groups under the shared key, never under a strain name.
    let nl_yield = report["yield_by_label"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["label"] == "Northern Lights")
        .expect("yield grouped by strain label");
    assert_eq!(nl_yield["total_dry_g"], 25.0);
    assert_eq!(nl_yield["grows"], 1);
    let unlabelled_yield = report["yield_by_label"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["label"] == "unlabelled")
        .expect("unlabelled grows group together");
    assert_eq!(unlabelled_yield["total_dry_g"], 8.0);
    let soil_yield = report["yield_by_substrate"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["label"] == "soil")
        .expect("yield grouped by substrate");
    assert_eq!(soil_yield["total_wet_g"], 100.0);
    let schedule_yield = report["yield_by_feed_schedule"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["label"] == schedule["name"].as_str().unwrap())
        .expect("yield grouped by feeding schedule");
    assert_eq!(schedule_yield["total_trimmed_g"], 23.0);
    let ungrouped = report["yield_by_feed_schedule"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["label"] == "none")
        .expect("schedule-less grows group under none");
    assert_eq!(ungrouped["total_trimmed_g"], 2.0);

    // The per-plant view ties the plant to its weights.
    let view: Value = client
        .get(format!(
            "{base}/api/plants/{}/view",
            plant["id"].as_str().unwrap()
        ))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(view["plant"]["name"], "NL #1");
    assert_eq!(view["yield_g"]["total_dry_g"], 25.0);

    // One-tap next run: the label and photoperiod travel verbatim (the
    // label is free text now — there is no catalogue entry to
    // reference), and the space is reused by reference, not copied.
    let next: Value = client
        .post(format!("{base}/api/grows/{grow_id}/next-run"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(next["name"], "NL golden run (next run)");
    assert_eq!(next["strain_label"], "Northern Lights");
    assert_eq!(next["photoperiod"], "photoperiod");
    assert_eq!(next["feed_schedule_id"], schedule["id"]);
    assert_eq!(next["substrate"], "soil");
    assert_eq!(next["status"], "active");
}

#[tokio::test]
async fn unavailable_bound_entities_render_no_data_and_can_rebind() {
    // The bridge is offline: nothing is tracked, so every bound entity
    // is unavailable. The snapshot must say so per binding and degrade
    // to no-data — never "in range" (spec §4.1/§4.9).
    let base = spawn_api().await;
    let client = reqwest::Client::new();

    let grow: Value = client
        .post(format!("{base}/api/grows"))
        .json(&json!({
            "name": "Drift run",
            "feed_schedule_id": null,
            "substrate": "soil",
            "started_on": "2026-10-01",
            "status": "active",
            "notes": null,
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let grow_id = grow["id"].as_str().unwrap().to_owned();
    client
        .put(format!("{base}/api/grows/{grow_id}/bindings"))
        .json(&json!({
            "bindings": {
                "temperature": "sensor.gone_temp",
                "humidity": "sensor.gone_hum",
            }
        }))
        .send()
        .await
        .unwrap();

    let env: Value = client
        .get(format!("{base}/api/grows/{grow_id}/env"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let bindings = env["bindings"].as_array().unwrap();
    assert_eq!(
        bindings.len(),
        2,
        "each binding reports its drift: {bindings:?}"
    );
    assert!(
        bindings
            .iter()
            .all(|binding| binding["available"] == json!(false))
    );
    assert_eq!(env["temperature_c"], Value::Null, "no data, not zero");
    assert_eq!(env["temp_ok"], Value::Null, "never 'in range' without data");
    assert_eq!(env["vpd_ok"], Value::Null);

    // Rebinding is the fix: point the roles at different entities and
    // the snapshot follows (still no data offline, but the binding
    // moved — the affordance works end to end).
    client
        .put(format!("{base}/api/grows/{grow_id}/bindings"))
        .json(&json!({
            "bindings": { "temperature": "sensor.new_temp" }
        }))
        .send()
        .await
        .unwrap();
    let env: Value = client
        .get(format!("{base}/api/grows/{grow_id}/env"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let bindings = env["bindings"].as_array().unwrap();
    assert_eq!(bindings.len(), 1, "the humidity role was released");
    assert_eq!(bindings[0]["entity_id"], "sensor.new_temp");
    assert_eq!(bindings[0]["available"], false, "still offline");
}

#[tokio::test]
async fn bindings_round_trip_the_unavailable_counts_as_off_flag() {
    // The grow's dead-light stance (spec §4.1, D159): the flag rides
    // the bindings endpoint — read together with the map, written
    // only when the request carries it, so a picker-only save never
    // clobbers the stance a toggle set.
    let base = spawn_api().await;
    let client = reqwest::Client::new();

    let grow: Value = client
        .post(format!("{base}/api/grows"))
        .json(&json!({
            "name": "Drift run",
            "feed_schedule_id": null,
            "substrate": "soil",
            "started_on": "2026-10-01",
            "status": "active",
            "notes": null,
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let grow_id = grow["id"].as_str().unwrap().to_owned();

    let first: Value = client
        .get(format!("{base}/api/grows/{grow_id}/bindings"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(first["bindings"], json!({}));
    assert_eq!(
        first["light_unavailable_as_off"],
        json!(false),
        "the stance defaults to off (today's read of a dead light)"
    );

    // The toggle's save: bind the flaky light and take the stance in
    // one write (the flag lives on the grow record, spec §4.1).
    client
        .put(format!("{base}/api/grows/{grow_id}/bindings"))
        .json(&json!({
            "bindings": { "light": "light.flaky_led" },
            "light_unavailable_as_off": true
        }))
        .send()
        .await
        .unwrap();
    let second: Value = client
        .get(format!("{base}/api/grows/{grow_id}/bindings"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(second["bindings"]["light"], "light.flaky_led");
    assert_eq!(second["light_unavailable_as_off"], json!(true));

    // A picker-only save (the map without the flag) moves the
    // binding and must leave the stance alone.
    client
        .put(format!("{base}/api/grows/{grow_id}/bindings"))
        .json(&json!({ "bindings": { "light": "light.spare_led" } }))
        .send()
        .await
        .unwrap();
    let third: Value = client
        .get(format!("{base}/api/grows/{grow_id}/bindings"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(third["bindings"]["light"], "light.spare_led");
    assert_eq!(third["light_unavailable_as_off"], json!(true));

    // Flipping the stance back off is the same single-field write.
    client
        .put(format!("{base}/api/grows/{grow_id}/bindings"))
        .json(&json!({
            "bindings": { "light": "light.spare_led" },
            "light_unavailable_as_off": false
        }))
        .send()
        .await
        .unwrap();
    let fourth: Value = client
        .get(format!("{base}/api/grows/{grow_id}/bindings"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(fourth["light_unavailable_as_off"], json!(false));
}

/// A Reference reading (D196) is a role's second binding: saved and
/// read beside the tent's map through the same request, and refused
/// when it points at the tent's own entity — the reference would
/// repeat the tent series under another name.
#[tokio::test]
async fn reference_bindings_round_trip_and_reject_the_tent_entity() {
    let base = spawn_api().await;
    let client = reqwest::Client::new();
    let grow: Value = client
        .post(format!("{base}/api/grows"))
        .json(&json!({
            "name": "Reference run",
            "feed_schedule_id": null,
            "substrate": "soil",
            "started_on": "2026-10-01",
            "status": "active",
            "notes": null,
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let grow_id = grow["id"].as_str().unwrap().to_owned();
    let url = format!("{base}/api/grows/{grow_id}/bindings");
    let get = || async {
        client
            .get(&url)
            .send()
            .await
            .unwrap()
            .json::<Value>()
            .await
            .unwrap()
    };

    // A save without references reads back as none: the reference map
    // is optional, not a required slot.
    client
        .put(&url)
        .json(&json!({ "bindings": { "temperature": "sensor.grow_temperature" } }))
        .send()
        .await
        .unwrap();
    assert_eq!(get().await["references"], json!({}));

    let saved = client
        .put(&url)
        .json(&json!({
            "bindings": { "temperature": "sensor.grow_temperature" },
            "references": { "temperature": "sensor.room_temperature" },
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(saved.status(), 200);
    let view = saved.json::<Value>().await.unwrap();
    assert_eq!(view["references"]["temperature"], "sensor.room_temperature");
    assert_eq!(view["bindings"]["temperature"], "sensor.grow_temperature");
    assert_eq!(
        get().await["references"]["temperature"],
        "sensor.room_temperature"
    );

    // The tent's own entity cannot be its reference; the stored
    // reference survives the refusal.
    let refused = client
        .put(&url)
        .json(&json!({
            "bindings": { "temperature": "sensor.grow_temperature" },
            "references": { "temperature": "sensor.grow_temperature" },
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(refused.status(), reqwest::StatusCode::BAD_REQUEST);
    let body: Value = refused.json().await.unwrap();
    assert!(
        body["error"]
            .as_str()
            .unwrap()
            .contains("a reference reading must be a different entity"),
        "{body}"
    );
    assert_eq!(
        get().await["references"]["temperature"],
        "sensor.room_temperature"
    );

    // Light has no chart to compare against, so it takes no reference;
    // the stored reference survives the refusal.
    let refused = client
        .put(&url)
        .json(&json!({
            "bindings": { "temperature": "sensor.grow_temperature" },
            "references": { "temperature": "sensor.room_temperature", "light": "sensor.sun" },
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(refused.status(), reqwest::StatusCode::BAD_REQUEST);
    let body: Value = refused.json().await.unwrap();
    assert!(
        body["error"]
            .as_str()
            .unwrap()
            .contains("takes no reference reading"),
        "{body}"
    );
    assert_eq!(
        get().await["references"]["temperature"],
        "sensor.room_temperature"
    );

    // Clearing goes through the same save: an absent role is unbound.
    client
        .put(&url)
        .json(&json!({ "bindings": { "temperature": "sensor.grow_temperature" } }))
        .send()
        .await
        .unwrap();
    let cleared = get().await;
    assert_eq!(cleared["references"], json!({}));
    assert_eq!(
        cleared["bindings"]["temperature"],
        "sensor.grow_temperature"
    );
}

/// A photoperiod or autoflower grow started 2026-10-01, for the
/// cached-phase tests (D171).
async fn timeline_grow(base: &str, client: &reqwest::Client, photoperiod: &str) -> String {
    let grow: Value = client
        .post(format!("{base}/api/grows"))
        .json(&json!({
            "name": "Phase cache run",
            "photoperiod": photoperiod,
            "substrate": "soil",
            "started_on": "2026-10-01",
            "status": "active",
            "notes": null,
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    grow["id"].as_str().unwrap().to_owned()
}

/// The stored `phase` of the grow's entry at `occurred_at`, read back
/// through the list so the test sees the cache, not the write's
/// response.
async fn stored_phase(base: &str, client: &reqwest::Client, id: &str, occurred_at: &str) -> Value {
    let entries: Vec<Value> = client
        .get(format!("{base}/api/grows/{id}/actions"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    entries
        .iter()
        .find(|entry| entry["occurred_at"] == occurred_at)
        .unwrap_or_else(|| panic!("no entry at {occurred_at}"))["phase"]
        .clone()
}

/// Logs one entry of `kind` at `occurred_at` and returns its id.
async fn log_entry(
    base: &str,
    client: &reqwest::Client,
    id: &str,
    kind: &str,
    occurred_at: &str,
    details: Value,
) -> String {
    let entry: Value = client
        .post(format!("{base}/api/grows/{id}/actions"))
        .json(&json!({
            "plant_ids": [],
            "occurred_at": occurred_at,
            "action_type": kind,
            "details": details,
            "notes": null,
            "appearance_tags": [],
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    entry["id"].as_str().unwrap().to_owned()
}

/// D171: the stored phase is a cache of the timeline's rule. A flip
/// logged after the fact re-dates the entries around it, moving it
/// past a watering reverts that watering, and deleting it reverts
/// everything — none of which the write-time snapshot did.
#[tokio::test]
async fn a_late_flip_redates_the_cached_phases_and_its_edits_revert_them() {
    let base = spawn_api().await;
    let client = reqwest::Client::new();
    let id = timeline_grow(&base, &client, "photoperiod").await;
    let watered = "2026-11-05T10:00:00Z";

    // Day 35 with no flip in the log.
    log_entry(&base, &client, &id, "water", watered, json!({})).await;
    assert_eq!(
        stored_phase(&base, &client, &id, watered).await,
        "vegetative"
    );

    // The flip that happened on day 32 is logged a few days later.
    let flip = log_entry(
        &base,
        &client,
        &id,
        "flip",
        "2026-11-02T12:00:00Z",
        json!({}),
    )
    .await;
    assert_eq!(stored_phase(&base, &client, &id, watered).await, "flower");

    // Edited onto day 40 (after the watering), the flip lets the
    // watering fall back to vegetative.
    let response = client
        .put(format!("{base}/api/actions/{flip}"))
        .json(&json!({
            "plant_ids": [],
            "occurred_at": "2026-11-10T12:00:00Z",
            "action_type": "flip",
            "details": {},
            "notes": null,
            "appearance_tags": [],
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), reqwest::StatusCode::OK);
    assert_eq!(
        stored_phase(&base, &client, &id, watered).await,
        "vegetative"
    );

    // Back onto day 32, then deleted: the watering follows each time.
    client
        .put(format!("{base}/api/actions/{flip}"))
        .json(&json!({
            "plant_ids": [],
            "occurred_at": "2026-11-02T12:00:00Z",
            "action_type": "flip",
            "details": {},
            "notes": null,
            "appearance_tags": [],
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(stored_phase(&base, &client, &id, watered).await, "flower");
    let response = client
        .delete(format!("{base}/api/actions/{flip}"))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), reqwest::StatusCode::NO_CONTENT);
    assert_eq!(
        stored_phase(&base, &client, &id, watered).await,
        "vegetative"
    );
}

/// D184: deleting a flip is a timeline move like any other — the
/// chips of the entries around it are re-derived from the windows
/// that remain, in the same transaction as the delete.
#[tokio::test]
async fn deleting_a_flip_rederives_the_chips() {
    let base = spawn_api().await;
    let client = reqwest::Client::new();
    let id = timeline_grow(&base, &client, "photoperiod").await;
    let watered = "2026-11-05T10:00:00Z";
    log_entry(&base, &client, &id, "water", watered, json!({})).await;
    let flip = log_entry(
        &base,
        &client,
        &id,
        "flip",
        "2026-11-02T12:00:00Z",
        json!({}),
    )
    .await;
    assert_eq!(
        stored_phase(&base, &client, &id, watered).await,
        "flower",
        "the watering falls after the flip"
    );

    let response = client
        .delete(format!("{base}/api/actions/{flip}"))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), reqwest::StatusCode::NO_CONTENT);
    assert_eq!(
        stored_phase(&base, &client, &id, watered).await,
        "vegetative",
        "without the flip the watering is back in vegetation"
    );
    let entries: Vec<Value> = client
        .get(format!("{base}/api/grows/{id}/actions"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(entries.len(), 1, "the flip row is gone");
}

/// D189: the timeline windows are the one Phase lookup, so a flip
/// edit moves the chart bands, the entry chips and the forecast's
/// Gantt windows together.
#[tokio::test]
async fn a_flip_edit_moves_the_bands_chips_and_gantt_windows_together() {
    // Day 40 today, so the week window spans days 33..40. The
    // offline bridge pins the timezone to UTC: a grow day's midnight
    // is 00:00Z.
    let base = spawn_api().await;
    let client = reqwest::Client::new();
    let grow: Value = client
        .post(format!("{base}/api/grows"))
        .json(&json!({
            "name": "One grow clock",
            "photoperiod": "photoperiod",
            "substrate": "soil",
            "started_on": utc_date_days_ago(40),
            "status": "active",
            "notes": null,
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let id = grow["id"].as_str().unwrap().to_owned();
    let watered = format!("{}T10:00:00Z", utc_date_days_ago(3));
    log_entry(&base, &client, &id, "water", &watered, json!({})).await;

    let week_bands = || async {
        let body: Value = client
            .get(format!(
                "{base}/api/grows/{id}/history?role=temperature&window=week"
            ))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        body["bands"].as_array().unwrap().clone()
    };
    let flower_window = || async {
        let forecast: Value = client
            .get(format!("{base}/api/grows/{id}/forecast"))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        forecast["windows"]
            .as_array()
            .unwrap()
            .iter()
            .find(|window| window["phase"] == "flower")
            .cloned()
            .unwrap_or(Value::Null)
    };

    // No flip: the vegetative window is open-ended, so the week is
    // one vegetative band and the Gantt has no Flower window.
    let bands = week_bands().await;
    assert_eq!(bands.len(), 1);
    assert_eq!(bands[0]["phase"], "vegetative");
    assert_eq!(flower_window().await, Value::Null);

    // A flip on day 38 starts Flower at that day's midnight.
    let flip = log_entry(
        &base,
        &client,
        &id,
        "flip",
        &format!("{}T12:00:00Z", utc_date_days_ago(2)),
        json!({}),
    )
    .await;
    let flower_starts = format!("{}T00:00:00Z", utc_date_days_ago(2));
    let bands = week_bands().await;
    assert_eq!(bands.len(), 2);
    assert_eq!(bands[0]["phase"], "vegetative");
    assert_eq!(bands[0]["end"], flower_starts);
    assert_eq!(bands[1]["phase"], "flower");
    assert_eq!(bands[1]["start"], flower_starts);
    assert_eq!(
        stored_phase(&base, &client, &id, &watered).await,
        "vegetative",
        "day 37 precedes the day-38 flip"
    );
    let window = flower_window().await;
    assert_eq!(window["actual_start"], true);
    assert_eq!(window["likely_start"], 38);

    // Edited onto day 36, the flip carries every reader with it.
    let response = client
        .put(format!("{base}/api/actions/{flip}"))
        .json(&json!({
            "plant_ids": [],
            "occurred_at": format!("{}T12:00:00Z", utc_date_days_ago(4)),
            "action_type": "flip",
            "details": {},
            "notes": null,
            "appearance_tags": [],
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), reqwest::StatusCode::OK);
    let flower_starts = format!("{}T00:00:00Z", utc_date_days_ago(4));
    let bands = week_bands().await;
    assert_eq!(bands.len(), 2);
    assert_eq!(bands[0]["phase"], "vegetative");
    assert_eq!(bands[0]["end"], flower_starts);
    assert_eq!(bands[1]["phase"], "flower");
    assert_eq!(bands[1]["start"], flower_starts);
    assert_eq!(
        stored_phase(&base, &client, &id, &watered).await,
        "flower",
        "day 37 now follows the day-36 flip"
    );
    let window = flower_window().await;
    assert_eq!(window["actual_start"], true);
    assert_eq!(window["likely_start"], 36);
}

/// D171: an autoflower's entries follow the forecast like the header
/// does — Flower from the age anchor with no flip logged, and from a
/// Flowering pin once the grower sets one.
#[tokio::test]
async fn history_window_run_spans_the_grow_from_its_start_date() {
    let base = spawn_api().await;
    let client = reqwest::Client::new();
    let started_on = utc_date_days_ago(40);
    let grow: Value = client
        .post(format!("{base}/api/grows"))
        .json(&json!({
            "name": "Whole run",
            "photoperiod": "photoperiod",
            "substrate": "soil",
            "started_on": started_on,
            "status": "active",
            "notes": null,
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let id = grow["id"].as_str().unwrap().to_owned();

    let run: Value = client
        .get(format!(
            "{base}/api/grows/{id}/history?role=temperature&window=run"
        ))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(run["window"], "run");
    let from = run["series"]["from"].as_str().unwrap();
    let from_ts: jiff::Timestamp = from.parse().expect("RFC 3339 from");
    let start = jiff::civil::Date::strptime("%Y-%m-%d", &started_on)
        .unwrap()
        .to_zoned_datetime(jiff::tz::TimeZone::UTC)
        .unwrap()
        .timestamp();
    assert!(
        from_ts <= start && start.as_second() - from_ts.as_second() < 3600,
        "run starts at {from} for a grow started {started_on}"
    );

    let day: Value = client
        .get(format!(
            "{base}/api/grows/{id}/history?role=temperature&window=day"
        ))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(day["window"], "day");
    assert!(day["series"]["from"].as_str().unwrap() > from);

    let rejected = client
        .get(format!(
            "{base}/api/grows/{id}/history?role=temperature&window=fortnight"
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(rejected.status(), 400);
    let body: Value = rejected.json().await.unwrap();
    assert!(
        body["error"]
            .as_str()
            .unwrap()
            .contains("day, week, month or run"),
        "{body}"
    );
}

#[tokio::test]
async fn autoflower_entries_follow_the_age_anchor_and_a_flowering_pin() {
    let base = spawn_api().await;
    let client = reqwest::Client::new();
    let id = timeline_grow(&base, &client, "auto").await;
    let early = "2026-10-26T10:00:00Z";
    let late = "2026-11-10T10:00:00Z";

    // Days 25 and 30: before the age anchor (day 28) vegetative, after
    // it flower, with nothing but the photoperiod toggle logged.
    log_entry(&base, &client, &id, "water", early, json!({})).await;
    log_entry(&base, &client, &id, "water", late, json!({})).await;
    assert_eq!(stored_phase(&base, &client, &id, early).await, "vegetative");
    assert_eq!(stored_phase(&base, &client, &id, late).await, "flower");

    // A Phase change into Flowering on day 35 replaces the age anchor:
    // the day-30 watering is vegetative again, later entries flower.
    let pin = "2026-11-05T12:00:00Z";
    log_entry(
        &base,
        &client,
        &id,
        "phase_change",
        pin,
        json!({ "target_phase": "flower" }),
    )
    .await;
    assert_eq!(stored_phase(&base, &client, &id, pin).await, "flower");
    assert_eq!(stored_phase(&base, &client, &id, early).await, "vegetative");
    assert_eq!(stored_phase(&base, &client, &id, late).await, "flower");
    let before_pin = "2026-11-04T10:00:00Z";
    log_entry(&base, &client, &id, "water", before_pin, json!({})).await;
    assert_eq!(
        stored_phase(&base, &client, &id, before_pin).await,
        "vegetative"
    );

    // The forecast reads the same pin from the row's details, so it
    // survives the cache rewrite.
    let forecast: Value = client
        .get(format!("{base}/api/grows/{id}/forecast"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let flower = forecast["windows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|window| window["phase"] == "flower")
        .unwrap();
    assert_eq!(flower["likely_start"], 35);
    assert_eq!(flower["actual_start"], true);
}
