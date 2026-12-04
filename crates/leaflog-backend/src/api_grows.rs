//! JSON API routes for grows, plants, the action log and photos
//! (spec §4.2, §4.3).

use axum::extract::{Multipart, Path, Query, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use leaflog_core::actions::ActionType;
use leaflog_core::grows::{ActionInput, GrowInput, InputError, Plant, PlantInput};
use serde::Deserialize;
use serde_json::Value;
use time::format_description::well_known::Rfc3339;
use time::macros::format_description;
use tracing::warn;

use crate::api::ApiError;
use crate::app::AppState;
use crate::app::canonical_timezone;
use crate::db::now_rfc3339;
use crate::photos::{PhotoError, PhotoStore};
use crate::store::{self, StoreOrNotFound};
use crate::timeline::{
    self, Outcome, TimelineError, TimelineMove, grow_day, phase_at, phase_on_day,
};

/// Maximum accepted upload size per photo (the body limit is 32 MiB).
const MAX_PHOTO_BYTES: usize = 25 * 1024 * 1024;

/// Default storage warning threshold (2 GiB), overridable via the
/// `photo_warn_bytes` setting.
const DEFAULT_PHOTO_WARN_BYTES: u64 = 2 * 1024 * 1024 * 1024;

impl From<TimelineError> for ApiError {
    fn from(error: TimelineError) -> Self {
        match error {
            TimelineError::InvalidTimestamp => Self::BadRequest(error.to_string()),
            TimelineError::Input(inner) => inner.into(),
            TimelineError::Store(inner) => inner.into(),
        }
    }
}

impl From<InputError> for ApiError {
    fn from(error: InputError) -> Self {
        Self::BadRequest(error.to_string())
    }
}

/// The grow-related routes; merged into the API router.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/grows", get(list_grows).post(create_grow))
        .route(
            "/api/grows/{id}",
            get(get_grow).put(update_grow).delete(delete_grow),
        )
        .route(
            "/api/grows/{id}/plants",
            get(list_plants).post(create_plant),
        )
        .route(
            "/api/plants/{id}",
            axum::routing::put(update_plant).delete(delete_plant),
        )
        .route(
            "/api/grows/{id}/actions",
            get(list_actions).post(create_action),
        )
        .route(
            "/api/actions/{id}",
            get(get_action).put(update_action).delete(delete_action),
        )
        .route(
            "/api/grows/{id}/photos",
            get(list_photos).post(upload_photo),
        )
        .route("/api/grows/{id}/forecast", get(get_forecast))
        .route(
            "/api/grows/{id}/light-cycle",
            get(get_light_cycle)
                .put(put_light_cycle)
                .delete(reset_light_cycle),
        )
        .route("/api/grows/{id}/yield", get(get_yield))
        .route("/api/photos/{id}", axum::routing::delete(delete_photo))
        .route("/api/photos/{id}/original", get(photo_original))
        .route("/api/photos/{id}/thumbnail", get(photo_thumbnail))
        .route("/api/photos/usage", get(photo_usage))
}

async fn list_grows(
    State(state): State<AppState>,
) -> Result<Json<Vec<leaflog_core::grows::Grow>>, ApiError> {
    Ok(Json(state.db.with(store::grows::list).await?))
}

#[allow(clippy::needless_pass_by_value)] // Axum handler extractor contract; see docs/DECISIONS.md
async fn create_grow(
    State(state): State<AppState>,
    Json(input): Json<GrowInput>,
) -> Result<(StatusCode, Json<leaflog_core::grows::Grow>), ApiError> {
    input.validate()?;
    if let Some(feed_schedule_id) = &input.feed_schedule_id {
        let lookup = state
            .db
            .with({
                let feed_schedule_id = feed_schedule_id.clone();
                move |conn| store::feeds::try_get_schedule(conn, &feed_schedule_id)
            })
            .await?;
        if lookup.is_none() {
            return Err(ApiError::NotFound);
        }
    }
    // An assigned schedule fits immediately: the plan exists from the
    // grow's first day (ADR 0004).
    let tz = canonical_timezone(&state).await;
    let Outcome::Grow(grow) = state
        .db
        .with_tx(move |tx| {
            timeline::apply(
                tx,
                &TimelineMove::Grow {
                    id: None,
                    input: &input,
                },
                &tz,
            )
        })
        .await?
    else {
        return Err(ApiError::Internal("a grow move yielded no grow".to_owned()));
    };
    Ok((StatusCode::CREATED, Json(grow)))
}

#[allow(clippy::needless_pass_by_value)] // Axum handler extractor contract; see docs/DECISIONS.md
async fn get_grow(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<leaflog_core::grows::Grow>, ApiError> {
    Ok(Json(
        state
            .db
            .with(move |conn| store::grows::get(conn, &id))
            .await?,
    ))
}

#[allow(clippy::needless_pass_by_value)] // Axum handler extractor contract; see docs/DECISIONS.md
async fn update_grow(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(input): Json<GrowInput>,
) -> Result<Json<leaflog_core::grows::Grow>, ApiError> {
    input.validate()?;
    if let Some(feed_schedule_id) = &input.feed_schedule_id {
        let lookup = state
            .db
            .with({
                let feed_schedule_id = feed_schedule_id.clone();
                move |conn| store::feeds::try_get_schedule(conn, &feed_schedule_id)
            })
            .await?;
        if lookup.is_none() {
            return Err(ApiError::NotFound);
        }
    }
    let tz = canonical_timezone(&state).await;
    let Outcome::Grow(grow) = state
        .db
        .with_tx(move |tx| {
            timeline::apply(
                tx,
                &TimelineMove::Grow {
                    id: Some(&id),
                    input: &input,
                },
                &tz,
            )
        })
        .await?
    else {
        return Err(ApiError::Internal("a grow move yielded no grow".to_owned()));
    };
    Ok(Json(grow))
}

#[allow(clippy::needless_pass_by_value)] // Axum handler extractor contract; see docs/DECISIONS.md
async fn delete_grow(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    let row_id = id.clone();
    state
        .db
        .with(move |conn| store::grows::delete(conn, &row_id))
        .await?;
    // (D169) The row goes first; a file-removal failure is only logged.
    if let Err(error) = state.photos.remove_grow(&id) {
        warn!(grow = %id, %error, "grow photo files not removed");
    }
    // The observed-reality cache entry dies with the grow.
    state.observed.invalidate(&id);
    Ok(StatusCode::NO_CONTENT)
}

#[allow(clippy::needless_pass_by_value)] // Axum handler extractor contract; see docs/DECISIONS.md
async fn list_plants(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Vec<leaflog_core::grows::Plant>>, ApiError> {
    Ok(Json(
        state
            .db
            .with(move |conn| store::grows::list_plants(conn, &id))
            .await?,
    ))
}

#[allow(clippy::needless_pass_by_value)] // Axum handler extractor contract; see docs/DECISIONS.md
async fn create_plant(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(input): Json<PlantInput>,
) -> Result<(StatusCode, Json<leaflog_core::grows::Plant>), ApiError> {
    input.validate()?;
    let plant = state
        .db
        .with(move |conn| -> Result<_, StoreOrNotFound> {
            store::grows::get(conn, &id)?;
            let plant = store::grows::create_plant(conn, &id, &input)?;
            Ok(plant)
        })
        .await?;
    Ok((StatusCode::CREATED, Json(plant)))
}

#[allow(clippy::needless_pass_by_value)] // Axum handler extractor contract; see docs/DECISIONS.md
async fn update_plant(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(input): Json<PlantInput>,
) -> Result<Json<Plant>, ApiError> {
    input.validate()?;
    let plant = state
        .db
        .with(move |conn| store::grows::update_plant(conn, &id, &input))
        .await?;
    Ok(Json(plant))
}

#[allow(clippy::needless_pass_by_value)] // Axum handler extractor contract; see docs/DECISIONS.md
async fn delete_plant(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    state
        .db
        .with(move |conn| store::grows::delete_plant(conn, &id))
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Query parameters of `GET /api/grows/{id}/actions`.
#[derive(Debug, Default, Deserialize)]
struct ActionQuery {
    /// Filter by action type label.
    kind: Option<String>,
    /// Maximum entries (default 200).
    limit: Option<u32>,
}

#[allow(clippy::needless_pass_by_value)] // Axum handler extractor contract; see docs/DECISIONS.md
async fn list_actions(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<ActionQuery>,
) -> Result<Json<Vec<leaflog_core::grows::ActionEntry>>, ApiError> {
    let kind = query
        .kind
        .map(|label| {
            ActionType::all()
                .into_iter()
                .find(|kind| kind.label() == label)
                .ok_or_else(|| ApiError::BadRequest(format!("unknown action type {label}")))
        })
        .transpose()?;
    let limit = query.limit.unwrap_or(200).clamp(1, 1000);
    Ok(Json(
        state
            .db
            .with(move |conn| store::actions::list(conn, &id, kind, limit))
            .await?,
    ))
}

#[allow(clippy::needless_pass_by_value)] // Axum handler extractor contract; see docs/DECISIONS.md
async fn create_action(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<LocalTimeQuery>,
    Json(mut input): Json<ActionInput>,
) -> Result<(StatusCode, Json<leaflog_core::grows::ActionEntry>), ApiError> {
    let tz = canonical_timezone(&state).await;
    read_occurred_at(&mut input, query.local_time, &tz)?;
    input.validate()?;
    let grow_id_for_capture = id.clone();
    let Outcome::Action(entry) = state
        .db
        .with_tx(move |tx| -> Result<_, ApiError> {
            check_plants(tx, &id, &input)?;
            Ok(timeline::apply(
                tx,
                &TimelineMove::Action {
                    grow_id: &id,
                    input: &input,
                },
                &tz,
            )?)
        })
        .await?
    else {
        return Err(ApiError::Internal(
            "an entry move yielded no entry".to_owned(),
        ));
    };
    // Auto-capture bound sensors (spec 4.2); never blocks the entry.
    crate::api_ha::capture_into(&state, &grow_id_for_capture, &entry.id).await;
    Ok((StatusCode::CREATED, Json(entry)))
}

#[allow(clippy::needless_pass_by_value)] // Axum handler extractor contract; see docs/DECISIONS.md
async fn get_action(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<leaflog_core::grows::ActionEntry>, ApiError> {
    Ok(Json(
        state
            .db
            .with(move |conn| store::actions::get(conn, &id))
            .await?,
    ))
}

#[allow(clippy::needless_pass_by_value)] // Axum handler extractor contract; see docs/DECISIONS.md
async fn update_action(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<LocalTimeQuery>,
    Json(mut input): Json<ActionInput>,
) -> Result<Json<leaflog_core::grows::ActionEntry>, ApiError> {
    let tz = canonical_timezone(&state).await;
    read_occurred_at(&mut input, query.local_time, &tz)?;
    input.validate()?;
    let Outcome::Action(entry) = state
        .db
        .with_tx(move |tx| -> Result<_, ApiError> {
            let grow_id = store::actions::get(tx, &id)?.grow_id;
            check_plants(tx, &grow_id, &input)?;
            Ok(timeline::apply(
                tx,
                &TimelineMove::EditAction {
                    id: &id,
                    input: &input,
                },
                &tz,
            )?)
        })
        .await?
    else {
        return Err(ApiError::Internal(
            "an entry move yielded no entry".to_owned(),
        ));
    };
    Ok(Json(entry))
}

#[allow(clippy::needless_pass_by_value)] // Axum handler extractor contract; see docs/DECISIONS.md
async fn delete_action(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    let tz = canonical_timezone(&state).await;
    let Outcome::Deleted = state
        .db
        .with_tx(move |tx| timeline::apply(tx, &TimelineMove::DeleteAction { id: &id }, &tz))
        .await?
    else {
        return Err(ApiError::Internal(
            "a delete move did not delete".to_owned(),
        ));
    };
    Ok(StatusCode::NO_CONTENT)
}

/// The forecast response: windows + the grow's day count.
#[derive(Debug, serde::Serialize)]
pub struct ForecastResponse {
    /// Days since the grow start (today marker for the UI).
    pub today_day: u16,
    /// Current phase label (the phase whose window holds today).
    pub phase: String,
    /// Days elapsed in the current phase, anchored at its
    /// transition event (GLOSSARY.md).
    pub phase_day: i64,
    /// Phase windows in chronological order.
    pub windows: Vec<leaflog_core::forecast::PhaseWindow>,
}

#[allow(clippy::needless_pass_by_value)] // Axum handler extractor contract; see docs/DECISIONS.md
async fn get_forecast(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<ForecastResponse>, ApiError> {
    let tz = canonical_timezone(&state).await;
    let response = state
        .db
        .with(move |conn| -> Result<ForecastResponse, ApiError> {
            let grow = store::grows::get(conn, &id)?;
            let actuals = crate::timeline::forecast_actuals(conn, &id)?;
            let windows = crate::timeline::windows_from(&grow, &actuals);
            let today_day = grow_day(&grow.started_on, &crate::db::now_rfc3339(), &tz)
                .ok_or_else(|| ApiError::BadRequest("invalid started_on date".to_owned()))?;
            let phase = phase_at(&windows, i64::from(today_day));
            let phase_day =
                leaflog_core::forecast::phase_day(&actuals, phase, i64::from(today_day));
            Ok(ForecastResponse {
                today_day,
                phase: phase.label().to_owned(),
                phase_day,
                windows,
            })
        })
        .await?;
    Ok(Json(response))
}

#[allow(clippy::needless_pass_by_value)] // Axum handler extractor contract; see docs/DECISIONS.md
async fn list_photos(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Vec<leaflog_core::grows::Photo>>, ApiError> {
    Ok(Json(
        state
            .db
            .with(move |conn| store::photos::list(conn, &id))
            .await?,
    ))
}

#[allow(clippy::needless_pass_by_value)] // Axum handler extractor contract; see docs/DECISIONS.md
async fn get_light_cycle(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<leaflog_core::light_cycle::LightCycleResponse>, ApiError> {
    let grow = state
        .db
        .with(move |conn| store::grows::get(conn, &id))
        .await?;
    // No stored override reads as the empty cycle: every part on its
    // cited preset default. The observed block adds what the bound
    // light entity actually does (D102), when there is one.
    let tz = crate::app::canonical_timezone(&state).await;
    let now = crate::db::now_rfc3339();
    let observed = crate::observed::observed_for(&state, &grow.id, &tz, &now).await;
    Ok(Json(leaflog_core::light_cycle::LightCycleResponse {
        cycle: grow.light_cycle.unwrap_or_default(),
        observed,
    }))
}

#[allow(clippy::needless_pass_by_value)] // Axum handler extractor contract; see docs/DECISIONS.md
async fn put_light_cycle(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> Result<Json<leaflog_core::light_cycle::LightCycle>, ApiError> {
    // Parse loosely (any JSON object), then validate in Rust so the
    // error messages name the accepted shapes (single source of
    // truth, V1__init.sql preamble).
    let input: leaflog_core::light_cycle::LightCycleInput = serde_json::from_value(body)
        .map_err(|error| ApiError::BadRequest(format!("light_cycle: {error}")))?;
    let cycle = input
        .validate()
        .map_err(|error| ApiError::BadRequest(error.to_string()))?;
    let stored = state
        .db
        .with(move |conn| -> Result<_, store::StoreOrNotFound> {
            store::grows::set_light_cycle(conn, &id, Some(&cycle))
        })
        .await?;
    Ok(Json(stored.light_cycle.unwrap_or_default()))
}

#[allow(clippy::needless_pass_by_value)] // Axum handler extractor contract; see docs/DECISIONS.md
async fn reset_light_cycle(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    // Reset-to-default: clear the stored override so the preset
    // defaults apply again (spec §5.15 user-editable-with-reset rule).
    state
        .db
        .with(move |conn| -> Result<_, store::StoreOrNotFound> {
            store::grows::set_light_cycle(conn, &id, None)
        })
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[allow(clippy::needless_pass_by_value)] // Axum handler extractor contract; see docs/DECISIONS.md
async fn get_yield(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<leaflog_core::grows::YieldSummary>, ApiError> {
    let summary = state
        .db
        .with(
            move |conn| -> Result<leaflog_core::grows::YieldSummary, StoreOrNotFound> {
                let grow = store::grows::get(conn, &id)?;
                let plants = store::grows::list_plants(conn, &grow.id)?;
                Ok(leaflog_core::grows::YieldSummary::of(&grow.id, plants))
            },
        )
        .await?;
    Ok(Json(summary))
}

#[allow(clippy::needless_pass_by_value)] // Axum handler extractor contract; see docs/DECISIONS.md
#[allow(clippy::too_many_lines)] // multipart field walk, not logic; see docs/DECISIONS.md
async fn upload_photo(
    State(state): State<AppState>,
    Path(id): Path<String>,
    mut multipart: Multipart,
) -> Result<(StatusCode, Json<leaflog_core::grows::Photo>), ApiError> {
    let tz = canonical_timezone(&state).await;
    let mut files: Vec<Vec<u8>> = Vec::new();
    let mut plant_ids: Vec<String> = Vec::new();
    let mut captured_at: Option<String> = None;
    let mut action_log_id: Option<String> = None;
    let mut tags: Vec<String> = Vec::new();
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|error| ApiError::BadRequest(error.to_string()))?
    {
        match field.name() {
            Some("file") => {
                let bytes = field
                    .bytes()
                    .await
                    .map_err(|error| ApiError::BadRequest(error.to_string()))?;
                if bytes.len() > MAX_PHOTO_BYTES {
                    return Err(ApiError::BadRequest(format!(
                        "photo exceeds {} MiB",
                        MAX_PHOTO_BYTES / (1024 * 1024)
                    )));
                }
                files.push(bytes.to_vec());
            }
            Some("plant_id" | "plant_ids") => {
                if let Some(value) = non_empty_field(field).await {
                    plant_ids.push(value);
                }
            }
            Some("captured_at") => {
                captured_at = non_empty_field(field).await;
            }
            Some("action_log_id") => {
                action_log_id = non_empty_field(field).await;
            }
            Some("tags") => {
                if let Ok(text) = field.text().await {
                    tags = text
                        .split(',')
                        .map(str::trim)
                        .filter(|tag| !tag.is_empty())
                        .map(str::to_owned)
                        .collect();
                }
            }
            _ => {}
        }
    }
    if files.is_empty() {
        return Err(ApiError::BadRequest(
            "multipart field 'file' is required".to_owned(),
        ));
    }

    let captured_at = captured_at
        .map(|value| normalize_photo_time(&value, &tz))
        .transpose()?;
    plant_ids.sort();
    plant_ids.dedup();
    // Ownership checks need the grow; the image work below does not.
    let grow = state
        .db
        .with({
            let (id, plant_ids, action_log_id) =
                (id.clone(), plant_ids.clone(), action_log_id.clone());
            move |conn| -> Result<_, ApiError> {
                let grow = store::grows::get(conn, &id)?;
                for plant_id in &plant_ids {
                    if store::grows::get_plant(conn, plant_id)?.grow_id != id {
                        return Err(ApiError::BadRequest(
                            "plant does not belong to grow".to_owned(),
                        ));
                    }
                }
                if let Some(action_id) = &action_log_id
                    && store::actions::get(conn, action_id)?.grow_id != id
                {
                    return Err(ApiError::BadRequest(
                        "action does not belong to grow".to_owned(),
                    ));
                }
                Ok(grow)
            }
        })
        .await?;

    // One row per uploaded part: the frontend appends every selected
    // photo under the same "file" field name, so each part gets its
    // own store() + row. The last created row is returned, matching
    // the previous single-file response.
    //
    // The whole request is all-or-nothing: the file pipeline runs for
    // every part *before* any row exists, all rows go in through one
    // transaction, and any failure removes the files of every part
    // written so far. A failed request therefore leaves nothing
    // behind — a client retry (there is no idempotency key) must never
    // duplicate photos.
    //
    // Decoding and re-encoding a phone photo takes seconds, so it runs
    // on the blocking pool without the single DB connection held
    // (every other request would wait on it).
    let photos = state.photos.clone();
    let store_for_files = photos.clone();
    let files_for_store = files.clone();
    let id_for_store = id.clone();
    let stored = tokio::task::spawn_blocking(move || {
        let mut stored = Vec::with_capacity(files_for_store.len());
        for bytes in &files_for_store {
            match store_for_files.store(&id_for_store, bytes) {
                Ok(part) => stored.push(part),
                Err(error) => {
                    for part in &stored {
                        store_for_files.remove(
                            &id_for_store,
                            &part.original_name,
                            Some(&part.thumbnail_name),
                        );
                    }
                    return Err(ApiError::BadRequest(error.to_string()));
                }
            }
        }
        Ok(stored)
    })
    .await
    .map_err(|error| ApiError::Internal(error.to_string()))??;

    // File names stay here for the cleanup below; the rows take the rest.
    let id_for_rows = id.clone();
    let stored_names: Vec<(String, String)> = stored
        .iter()
        .map(|part| (part.original_name.clone(), part.thumbnail_name.clone()))
        .collect();
    let photo = state
        .db
        .with_tx(move |tx| -> Result<_, ApiError> {
            let mut last = None;
            for part in &stored {
                let captured_at = captured_at
                    .clone()
                    .or_else(|| part.captured_at.clone())
                    .unwrap_or_else(now_rfc3339);
                let day = grow_day(&grow.started_on, &captured_at, &tz)
                    .ok_or_else(|| ApiError::BadRequest("invalid capture date".to_owned()))?;
                let phase = phase_on_day(tx, &grow, day).map_err(ApiError::from)?;
                let new = store::photos::NewPhoto {
                    grow_id: id_for_rows.clone(),
                    plant_ids: plant_ids.clone(),
                    action_log_id: action_log_id.clone(),
                    captured_at,
                    grow_day: day,
                    phase: Some(phase),
                    tags: tags.clone(),
                    original_name: part.original_name.clone(),
                    thumbnail_name: Some(part.thumbnail_name.clone()),
                    bytes_stored: part.bytes_stored,
                };
                last = Some(store::photos::create(tx, &new).map_err(ApiError::from)?);
            }
            Ok(last.expect("files is non-empty (checked above)"))
        })
        .await;
    // A failed row write (or a panic in that task) must not leave the
    // files behind either.
    let photo = match photo {
        Ok(photo) => photo,
        Err(error) => {
            for (original, thumbnail) in &stored_names {
                photos.remove(&id, original, Some(thumbnail));
            }
            return Err(error);
        }
    };
    Ok((StatusCode::CREATED, Json(photo)))
}

#[allow(clippy::needless_pass_by_value)] // Axum handler extractor contract; see docs/DECISIONS.md
async fn delete_photo(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    let photos = state.photos.clone();
    state
        .db
        .with(move |conn| -> Result<(), ApiError> {
            let photo = store::photos::get(conn, &id)?;
            store::photos::delete(conn, &id)?;
            photos.remove(
                &photo.grow_id,
                &photo.original_name,
                photo.thumbnail_name.as_deref(),
            );
            Ok(())
        })
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Serves a photo's file. Only the row lookup takes the DB lock; the
/// file read (and a lazy thumbnail regeneration, which decodes the
/// original) runs on the blocking pool, so a gallery load does not
/// queue every other request behind it.
async fn read_photo_file(
    state: &AppState,
    id: &str,
    which: fn(&leaflog_core::grows::Photo) -> Option<String>,
    read: fn(&PhotoStore, &str, &str) -> Result<Vec<u8>, PhotoError>,
) -> Result<Vec<u8>, ApiError> {
    let photo = state
        .db
        .with({
            let id = id.to_owned();
            move |conn| store::photos::get(conn, &id)
        })
        .await?;
    let Some(name) = which(&photo) else {
        return Err(ApiError::NotFound);
    };
    let photos = state.photos.clone();
    tokio::task::spawn_blocking(move || read(&photos, &photo.grow_id, &name))
        .await
        .map_err(|error| ApiError::Internal(error.to_string()))?
        .map_err(|error| ApiError::Internal(error.to_string()))
}

#[allow(clippy::needless_pass_by_value)] // Axum handler extractor contract; see docs/DECISIONS.md
async fn photo_original(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    let bytes = read_photo_file(
        &state,
        &id,
        |photo| Some(photo.original_name.clone()),
        PhotoStore::read_original,
    )
    .await?;
    Ok((
        [
            (header::CONTENT_TYPE, "image/jpeg"),
            // Grow photos are private (threat-model R2): never let a
            // shared browser keep the original on disk.
            (header::CACHE_CONTROL, "private, no-store"),
        ],
        bytes,
    )
        .into_response())
}

#[allow(clippy::needless_pass_by_value)] // Axum handler extractor contract; see docs/DECISIONS.md
async fn photo_thumbnail(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    let bytes = read_photo_file(
        &state,
        &id,
        |photo| photo.thumbnail_name.clone(),
        PhotoStore::read_thumbnail,
    )
    .await?;
    Ok((
        [
            (header::CONTENT_TYPE, "image/webp"),
            // Thumbnails are content-addressed by photo id; a day of
            // private caching keeps gallery loads cheap without
            // persisting them beyond it (threat-model R2).
            (header::CACHE_CONTROL, "private, max-age=86400"),
        ],
        bytes,
    )
        .into_response())
}

/// Usage summary for the storage-size warning (spec §4.3).
#[derive(Debug, Clone, Copy, serde::Serialize)]
pub struct PhotoUsage {
    /// Total stored original bytes.
    pub total_bytes: u64,
    /// Configured warning threshold in bytes.
    pub warn_bytes: u64,
}

async fn photo_usage(State(state): State<AppState>) -> Result<Json<PhotoUsage>, ApiError> {
    let usage = state
        .db
        .with(|conn| -> Result<PhotoUsage, StoreOrNotFound> {
            let total = store::photos::total_bytes(conn)?;
            let warn = store::settings::get(conn, "photo_warn_bytes")
                .ok()
                .and_then(|value| value.as_u64())
                .unwrap_or(DEFAULT_PHOTO_WARN_BYTES);
            Ok(PhotoUsage {
                total_bytes: total,
                warn_bytes: warn,
            })
        })
        .await?;
    Ok(Json(usage))
}

/// Reads an optional text field.
async fn non_empty_field(field: axum::extract::multipart::Field<'_>) -> Option<String> {
    let text = field.text().await.ok()?;
    let trimmed = text.trim().to_owned();
    (!trimmed.is_empty()).then_some(trimmed)
}

/// Converts a wall-clock photo time in the grow's canonical zone to UTC.
fn normalize_photo_time(value: &str, tz: &str) -> Result<String, ApiError> {
    if let Ok(timestamp) = value.parse::<jiff::Timestamp>() {
        return Ok(timestamp.to_string());
    }
    let civil: jiff::civil::DateTime = value
        .parse()
        .map_err(|_| ApiError::BadRequest("invalid capture date".to_owned()))?;
    let zone = jiff::tz::TimeZone::get(tz)
        .map_err(|_| ApiError::BadRequest("invalid timezone".to_owned()))?;
    let zoned = civil
        .to_zoned_datetime(zone)
        .map_err(|_| ApiError::BadRequest("invalid capture date".to_owned()))?;
    Ok(zoned.timestamp().to_string())
}

/// Existing clients send naive UTC times; the diary explicitly opts in to
/// interpreting its wall-clock values in Home Assistant's canonical zone.
#[derive(Debug, Default, Deserialize)]
struct LocalTimeQuery {
    local_time: Option<bool>,
}

/// Rewrites an offset-less `datetime-local` timestamp (what
/// `<input type="datetime-local">` yields: `YYYY-MM-DDTHH:MM[:SS]`,
/// no UTC offset) to RFC 3339 UTC; values already in RFC 3339 pass
/// through unchanged.
fn normalize_occurred_at(occurred_at: &str) -> Result<String, ApiError> {
    if time::OffsetDateTime::parse(occurred_at, &Rfc3339).is_ok() {
        return Ok(occurred_at.to_owned());
    }
    let with_seconds = format_description!("[year]-[month]-[day]T[hour]:[minute]:[second]");
    let without_seconds = format_description!("[year]-[month]-[day]T[hour]:[minute]");
    let moment = time::PrimitiveDateTime::parse(occurred_at, &with_seconds)
        .or_else(|_| time::PrimitiveDateTime::parse(occurred_at, &without_seconds))
        .map_err(|_| ApiError::BadRequest("occurred_at must be RFC 3339".to_owned()))?
        .assume_utc();
    Ok(moment
        .format(&Rfc3339)
        .expect("RFC 3339 formatting of a UTC instant cannot fail"))
}

/// Reads `occurred_at` for the wire: a wall-clock `datetime-local`
/// stamp in the grow's canonical zone when `local_time` is set, else
/// as [`normalize_occurred_at`] reads it.
fn read_occurred_at(
    input: &mut ActionInput,
    local_time: Option<bool>,
    tz: &str,
) -> Result<(), ApiError> {
    input.occurred_at = if local_time.unwrap_or(false) {
        normalize_photo_time(&input.occurred_at, tz)?
    } else {
        normalize_occurred_at(&input.occurred_at)?
    };
    Ok(())
}

/// Every plant id on the entry must exist (a 404) and be a plant of
/// the grow; the association rule is [`ActionInput::validate_plants`].
fn check_plants(
    conn: &rusqlite::Connection,
    grow_id: &str,
    input: &ActionInput,
) -> Result<(), ApiError> {
    for plant_id in &input.plant_ids {
        store::grows::get_plant(conn, plant_id)?;
    }
    input.validate_plants(&store::grows::list_plants(conn, grow_id)?)?;
    Ok(())
}
