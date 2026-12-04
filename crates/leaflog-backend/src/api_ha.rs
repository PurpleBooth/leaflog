//! HA-related API routes (M4): entity list, history passthrough, the
//! live SSE stream, per-grow sensor bindings, and auto-capture of
//! bound sensors into log entries.

use std::collections::BTreeMap;

use axum::extract::{Path, Query, State};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::routing::get;
use axum::{Json, Router};
use futures_util::Stream;
use leaflog_core::role::Role;
use serde::Deserialize;
use serde_json::{Value, json};
use tracing::warn;

use crate::api::ApiError;
use crate::app::AppState;
use crate::store;

/// The HA routes; merged into the API router.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/ha/entities", get(ha_entities))
        .route("/api/ha/history", get(ha_history))
        .route("/api/live", get(live_stream))
        .route(
            "/api/grows/{id}/bindings",
            get(get_bindings).put(put_bindings),
        )
}

/// Query of `GET /api/ha/entities`.
#[derive(Debug, Default, Deserialize)]
struct EntitiesQuery {
    /// Keep only entities whose `device_class` attribute matches (the
    /// sensor-item picker of spec §4.1 filters temperature/humidity).
    device_class: Option<String>,
}

#[allow(clippy::needless_pass_by_value)] // Axum handler extractor contract; see docs/DECISIONS.md
async fn ha_entities(
    State(state): State<AppState>,
    Query(query): Query<EntitiesQuery>,
) -> Result<Json<Value>, ApiError> {
    let class = query.device_class.as_deref();
    let source = if let Ok(entities) = state.ha.list_entities(class).await {
        json!({ "source": "supervisor", "entities": entities })
    } else {
        // Supervisor unreachable: fall back to the live map so pickers
        // still work offline.
        let live = state.ha.live_now();
        let filtered: Vec<_> = live
            .entities
            .values()
            .filter(|entity| class.is_none_or(|class| entity.device_class() == Some(class)))
            .collect();
        json!({ "source": "live", "entities": filtered })
    };
    Ok(Json(source))
}

/// Query of `GET /api/ha/history`.
#[derive(Debug, Default, Deserialize)]
struct HistoryQuery {
    /// Entity id to fetch.
    entity_id: Option<String>,
    /// Hours of history (default 24).
    hours: Option<u32>,
}

#[allow(clippy::needless_pass_by_value)] // Axum handler extractor contract; see docs/DECISIONS.md
async fn ha_history(
    State(state): State<AppState>,
    Query(query): Query<HistoryQuery>,
) -> Result<Json<Vec<crate::ha::HistoryPoint>>, ApiError> {
    let entity = query
        .entity_id
        .ok_or_else(|| ApiError::BadRequest("entity_id query parameter is required".to_owned()))?;
    let hours = query.hours.unwrap_or(24).clamp(1, 24 * 30);
    let history = state
        .ha
        .history(&entity, hours)
        .await
        .map_err(|error| match error {
            // 503, not 400: the request was fine, Home Assistant is
            // the one not answering (D203).
            crate::ha::HaError::Unreachable(message) => {
                ApiError::ServiceUnavailable(format!("supervisor unreachable: {message}"))
            }
            crate::ha::HaError::Status { status, message } if error.is_transient() => {
                ApiError::ServiceUnavailable(format!("supervisor error {status}: {message}"))
            }
            crate::ha::HaError::Status { status, message } => {
                ApiError::Internal(format!("supervisor error {status}: {message}"))
            }
        })?;
    Ok(Json(history))
}

async fn live_stream(
    State(state): State<AppState>,
) -> Sse<impl Stream<Item = Result<Event, std::convert::Infallible>>> {
    let rx = state.ha.live();
    // Emit the current snapshot, then one event per change (awaiting
    // `changed()` — without it the unfold polls hot and floods).
    let stream = futures_util::stream::unfold(rx, |mut rx| async move {
        let data = rx.borrow_and_update().clone();
        let payload = serde_json::to_string(&data).unwrap_or_else(|_| "{}".to_owned());
        let item = Ok(Event::default().data(payload));
        if rx.changed().await.is_err() {
            return None;
        }
        Some((item, rx))
    });
    Sse::new(stream).keep_alive(KeepAlive::default())
}

#[allow(clippy::needless_pass_by_value)] // Axum handler extractor contract; see docs/DECISIONS.md
/// The bindings endpoint's response: the role→entity map together
/// with the grow's dead-light stance (D159), so the binding row's
/// toggle renders one request after load.
#[derive(Debug, serde::Serialize)]
struct BindingsView {
    /// Role → Home Assistant entity id.
    bindings: BTreeMap<String, String>,
    /// Role → entity id of its Reference reading (D196).
    references: BTreeMap<String, String>,
    /// Whether the bound Light entity's dead states read as
    /// lights-off (spec §4.1, D159).
    light_unavailable_as_off: bool,
}

#[allow(clippy::needless_pass_by_value)] // Axum handler extractor contract; see docs/DECISIONS.md
async fn get_bindings(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<BindingsView>, ApiError> {
    let view = state
        .db
        .with(move |conn| {
            let bindings = store::sensors::list(conn, &id)?;
            let references = store::sensors::list_references(conn, &id)?;
            let stance = store::grows::get(conn, &id)?.light_unavailable_as_off;
            Ok::<_, ApiError>(BindingsView {
                bindings,
                references,
                light_unavailable_as_off: stance,
            })
        })
        .await?;
    Ok(Json(view))
}

#[allow(clippy::needless_pass_by_value)] // Axum handler extractor contract; see docs/DECISIONS.md
async fn put_bindings(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(input): Json<store::sensors::BindingsInput>,
) -> Result<Json<BindingsView>, ApiError> {
    // HA entity ids have a fixed grammar (`domain.object_id`, all
    // lowercase); rejecting anything else at the boundary (audit
    // D145) keeps malformed ids out of subscriptions and history
    // queries.
    if input
        .bindings
        .values()
        .chain(input.references.values())
        .any(|entity| {
            entity.trim().is_empty()
                || !entity.split_once('.').is_some_and(|(domain, object)| {
                    !domain.is_empty()
                        && !object.is_empty()
                        && domain.chars().all(|c| c.is_ascii_lowercase() || c == '_')
                        && object
                            .chars()
                            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
                })
        })
    {
        return Err(ApiError::BadRequest(
            "entity ids must be `domain.object_id` (lowercase)".to_owned(),
        ));
    }
    // A Reference reading is the same quantity somewhere else: the
    // tent's own sensor cannot stand in for it (D196).
    if input
        .references
        .iter()
        .any(|(role, entity)| input.bindings.get(role) == Some(entity))
    {
        return Err(ApiError::BadRequest(
            "a reference reading must be a different entity than the role's binding".to_owned(),
        ));
    }
    if let Some(role) = input
        .references
        .keys()
        .find(|role| Role::from_label(role).is_none_or(|role| !role.takes_reference()))
    {
        return Err(ApiError::BadRequest(format!(
            "role {role} takes no reference reading"
        )));
    }
    let bridge = state.ha.clone();
    let observed_id = id.clone();
    let stance = input.light_unavailable_as_off;
    let replace_id = id.clone();
    state
        .db
        .with_tx(move |tx| -> Result<(), ApiError> {
            store::grows::get(tx, &replace_id)?;
            store::sensors::replace(tx, &replace_id, &input)?;
            Ok(())
        })
        .await?;
    let view = state
        .db
        .with(move |conn| -> Result<_, ApiError> {
            if let Some(flag) = stance {
                store::grows::set_light_unavailable_as_off(conn, &id, flag)?;
            }
            let bindings = store::sensors::list(conn, &id)?;
            let references = store::sensors::list_references(conn, &id)?;
            let stance = store::grows::get(conn, &id)?.light_unavailable_as_off;
            // The union across all drives the WS subscription.
            let entities = store::sensors::all_bound_entities(conn)?;
            bridge.track_entities(entities);
            Ok(BindingsView {
                bindings,
                references,
                light_unavailable_as_off: stance,
            })
        })
        .await?;
    // Rebinding a grow's light changes what its observed reality
    // must say: drop any cached derivation now (D102). The stance
    // flip changes it just as much — the same dead history then
    // reads as dark hours.
    state.observed.invalidate(&observed_id);
    Ok(Json(view))
}

/// Captures the bound entities' live states into a log entry's
/// snapshots (auto-capture, spec §4.2). Called by the action create
/// path; failures never block the log entry.
pub async fn capture_into(state: &AppState, grow_id: &str, action_log_id: &str) {
    let live = state.ha.live_now();
    let db = state.db.clone();
    let grow = grow_id.to_owned();
    let action = action_log_id.to_owned();
    let result = db
        .with(move |conn| -> Result<(), crate::db::StoreError> {
            let bindings = store::sensors::list(conn, &grow)?;
            let references = store::sensors::list_references(conn, &grow)?;
            for (reference, bound) in [(false, &bindings), (true, &references)] {
                for (role, entity_id) in bound {
                    if let Some(entity) = live.entities.get(entity_id) {
                        let unit = entity.unit();
                        let (value, unit) = if role == "temperature" {
                            let Some(celsius) = entity.temperature_c() else {
                                continue;
                            };
                            (celsius.to_string(), Some("°C"))
                        } else {
                            (entity.state.clone(), unit)
                        };
                        let captured = if reference {
                            store::sensors::snapshot_reference_with_unit(
                                conn, &action, role, entity_id, &value, unit,
                            )
                        } else {
                            store::sensors::snapshot_with_unit(
                                conn, &action, role, entity_id, &value, unit,
                            )
                        };
                        captured?;
                    }
                }
            }
            Ok(())
        })
        .await;
    if let Err(error) = result {
        warn!("auto-capture skipped: {error}");
    }
}
