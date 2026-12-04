//! JSON API routes for settings and the onboarding state (spec §4.12).
//! All routes are under `/api`; the browser is the only client.
//!
//! The grow's own routes live in `api_grows` and friends, merged below.
//! The strain catalogue (D075) and the equipment catalogue plus grow
//! spaces (D078) left with the feature strip: their routes are gone
//! and answer 404; see docs/DECISIONS.md for the decision records.

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde_json::{Value, json};

use crate::app::AppState;
use crate::catalog::{self, Message};
use crate::db::StoreError;
use crate::store::{self, StoreOrNotFound};

/// The API router; merged into the app router before `.with_state`.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/settings", get(get_settings).put(put_settings))
        .route("/api/onboarding", get(onboarding_state))
        .merge(crate::api_grows::router())
        .merge(crate::api_ha::router())
        .merge(crate::api_feeds::router())
        .merge(crate::api_env::router())
        .merge(crate::api_chart::router())
        .merge(crate::api_story::router())
        .merge(crate::api_history::router())
        .merge(crate::api_locale::router())
}

/// An API failure mapped to an HTTP status and a JSON error body.
#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    /// The addressed resource does not exist.
    #[error("not found")]
    NotFound,
    /// The request body or query is invalid.
    #[error("bad request: {0}")]
    BadRequest(String),
    /// The request conflicts with the resource's state — used for
    /// mutating a bundled (read-only) record.
    #[error("conflict: {0}")]
    Conflict(String),
    /// Something unexpected broke; the message is safe to show.
    #[error("internal error: {0}")]
    Internal(String),
    /// Home Assistant is unreachable or restarting behind the
    /// Supervisor: the request was fine, the answer has to wait. The
    /// page's GET policy gives this class one more attempt (D203).
    #[error("service unavailable: {0}")]
    ServiceUnavailable(String),
}

impl ApiError {
    /// The catalog message for this error: the wrapper phrase is
    /// keyed, the detail rides along in English (D112).
    fn message(&self) -> Message<'_> {
        match self {
            Self::NotFound => Message::NotFound,
            Self::BadRequest(detail) => Message::BadRequest { detail },
            Self::Conflict(detail) => Message::Conflict { detail },
            Self::Internal(detail) => Message::Internal { detail },
            Self::ServiceUnavailable(detail) => Message::ServiceUnavailable { detail },
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = match &self {
            Self::NotFound => StatusCode::NOT_FOUND,
            Self::BadRequest(_) => StatusCode::BAD_REQUEST,
            Self::Conflict(_) => StatusCode::CONFLICT,
            Self::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
            Self::ServiceUnavailable(_) => StatusCode::SERVICE_UNAVAILABLE,
        };
        // The wrapper phrase follows the HA language (D112); the
        // detail payload stays English.
        let error = catalog::render(self.message(), catalog::current_locale());
        (status, Json(json!({ "error": error }))).into_response()
    }
}

impl From<StoreOrNotFound> for ApiError {
    fn from(error: StoreOrNotFound) -> Self {
        match error {
            StoreOrNotFound::NotFound(_) => Self::NotFound,
            StoreOrNotFound::Store(store_error) => store_error.into(),
        }
    }
}

impl From<StoreError> for ApiError {
    // The store's text names SQL and tables (D170); the browser gets a
    // fixed phrase.
    fn from(error: StoreError) -> Self {
        tracing::error!("store failure answered with a 500: {error}");
        Self::Internal("storage failed".to_owned())
    }
}

async fn get_settings(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let settings = state.db.with(store::settings::list).await?;
    Ok(Json(settings))
}

/// The settings keys this app reads (see `docs/SPEC.md` §4 and the
/// audit D145 allow-list): every other key is rejected with a 400 so
/// junk values cannot accumulate or change behaviour later.
const KNOWN_SETTINGS: &[&str] = &[
    "auto_log_ha_events",
    "display_timezone",
    "env_alert_notifications",
    "language",
    "onboarding_dismissed",
    "photo_warn_bytes",
    "quiet_hours",
    "snapshot_retention_months",
    "soil_moisture_band",
];

/// Whether a setting value has the shape its key accepts. `null`
/// resets any key; a value of the wrong type would otherwise sit in
/// the table until a reader unwraps it somewhere unexpected.
fn setting_shape_ok(key: &str, value: &Value) -> bool {
    if value.is_null() {
        return true;
    }
    match key {
        "auto_log_ha_events" | "env_alert_notifications" | "onboarding_dismissed" => {
            value.is_boolean()
        }
        "display_timezone" | "language" | "quiet_hours" => value.is_string(),
        "photo_warn_bytes" | "snapshot_retention_months" => value.as_u64().is_some(),
        // The band editor sends `{ "min": 25, "max": 45 }`; that is
        // also the only shape the chart reader parses (parse_soil_band).
        "soil_moisture_band" => {
            matches!(value.as_object(), Some(band) if band.len() == 2
                && band.get("min").is_some_and(Value::is_number)
                && band.get("max").is_some_and(Value::is_number))
        }
        // Unknown keys were rejected by the allow-list above.
        _ => true,
    }
}

#[allow(clippy::needless_pass_by_value)] // Axum handler extractor contract; see docs/DECISIONS.md
async fn put_settings(
    State(state): State<AppState>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, ApiError> {
    let Value::Object(map) = body else {
        return Err(ApiError::BadRequest(
            "settings body must be a JSON object".to_owned(),
        ));
    };
    if let Some(unknown) = map
        .keys()
        .find(|key| !KNOWN_SETTINGS.contains(&key.as_str()))
    {
        return Err(ApiError::BadRequest(format!(
            "unknown setting {unknown:?}; known keys: {}",
            KNOWN_SETTINGS.join(", ")
        )));
    }
    if let Some((key, value)) = map
        .iter()
        .find(|(key, value)| !setting_shape_ok(key, value))
    {
        return Err(ApiError::BadRequest(format!(
            "setting {key:?} does not accept the value {value}"
        )));
    }
    let settings = state
        .db
        .with_tx(move |tx| -> Result<Value, StoreError> {
            for (key, value) in &map {
                store::settings::put(tx, key, value)?;
            }
            store::settings::list(tx)
        })
        .await?;
    Ok(Json(settings))
}

/// `GET /api/onboarding` — the first-run wizard state (spec §4.12):
/// the wizard shows while there are no grows and no prior dismissal.
/// Dismissal and restart are the `onboarding_dismissed` settings flag
/// (`PUT /api/settings`).
async fn onboarding_state(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let report = state
        .db
        .with(|conn| -> Result<Value, StoreError> {
            let grows = store::grows::list(conn)?.len();
            let dismissed = matches!(
                store::settings::get(conn, "onboarding_dismissed"),
                Ok(Value::Bool(true))
            );
            Ok(json!({
                "show_wizard": grows == 0 && !dismissed,
                "dismissed": dismissed,
                "has_grows": grows > 0,
            }))
        })
        .await?;
    Ok(Json(report))
}

#[cfg(test)]
mod tests {
    use super::{ApiError, StoreOrNotFound};
    use crate::db::StoreError;
    use crate::store::NotFound;

    #[test]
    fn store_errors_answer_with_a_fixed_detail() {
        let raw = || StoreError::Unparsable("2026-13-45T00:00:00Z".to_owned());
        for error in [
            ApiError::from(StoreOrNotFound::Store(raw())),
            ApiError::from(raw()),
        ] {
            assert!(
                matches!(&error, ApiError::Internal(detail) if detail == "storage failed"),
                "a store error must not reach the browser, got {error:?}"
            );
        }
        assert!(matches!(
            ApiError::from(StoreOrNotFound::NotFound(NotFound)),
            ApiError::NotFound
        ));
    }
}
