//! Minimal JSON API client. All paths are *relative* (`api/...`) so
//! they resolve through the runtime-injected `<base href>` under
//! ingress (see the M1 spike).
//!
//! Payloads the backend builds from `leaflog-core` types deserialize
//! from those same definitions (D174); only backend-only envelopes
//! are declared here.

// WASM is single-threaded; gloo-net response types are not `Send`, and
// `spawn_local` does not require it (docs/DECISIONS.md).
#![allow(clippy::future_not_send)]

use serde::Serialize;
use serde::de::DeserializeOwned;

use gloo_net::http::{Request, RequestBuilder, Response};
use leaflog_core::Phase;
use leaflog_core::forecast::PhaseWindow;
use leptos_i18n::td_string;
use tracing::warn;

use crate::i18n::Locale;

/// The HTTP status returned with an error body.
#[derive(Debug, Clone)]
pub struct ApiFailure {
    /// HTTP status code (or 0 when the request never completed).
    pub status: u16,
    /// The backend's error message (already localised, D113), or the
    /// transport/parse detail when the request never produced a
    /// decodable answer. Display routes through [`failure_text`];
    /// raw detail never renders (D121).
    pub message: Option<String>,
}

/// Which display bucket an [`ApiFailure`] falls into (D121): backend
/// answers carry localised catalog copy, the other buckets get
/// substituted frontend copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FailureKind {
    /// The backend answered with a status and its own (already
    /// localised, D113) message: passes through verbatim.
    BackendMessage,
    /// The backend answered with a status but no usable message.
    StatusOnly,
    /// The request never produced a decodable answer — a transport
    /// error or a body that failed to parse. Raw detail, never
    /// rendered.
    TransportOrParse,
}

/// Sorts an [`ApiFailure`] into its display [`FailureKind`] (D121).
///
/// Status 0 always means transport or parse noise; a status above 0
/// is a backend answer, and its message is trusted when non-empty.
#[must_use]
pub(crate) fn classify_failure(failure: &ApiFailure) -> FailureKind {
    if failure.status == 0 {
        return FailureKind::TransportOrParse;
    }
    let message_usable = failure
        .message
        .as_deref()
        .is_some_and(|message| !message.is_empty());
    if message_usable {
        FailureKind::BackendMessage
    } else {
        FailureKind::StatusOnly
    }
}

/// Tolerant parse of the `GET /api/health` payload (D124): healthy
/// only when the body decodes to an object whose `status` reads
/// `"ok"` — the backend's own contract (the `Health` struct in
/// `crates/leaflog-backend/src/app.rs`). Any other status, a missing
/// status, or a non-JSON body reads as unhealthy, so the footer's
/// status line errs on the side of unreachable. The version string,
/// when present, feeds the footer's version stamp.
#[must_use]
pub(crate) fn health_version(payload: &str) -> Option<String> {
    serde_json::from_str::<serde_json::Value>(payload)
        .ok()
        .and_then(|value| {
            value
                .get("version")
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned)
        })
        .filter(|version| !version.is_empty())
}

#[must_use]
pub(crate) fn health_ok(payload: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(payload).is_ok_and(|value| {
        value
            .get("status")
            .and_then(serde_json::Value::as_str)
            .is_some_and(|status| status == "ok")
    })
}

/// The banner text for an [`ApiFailure`], chosen by [`classify_failure`] (D121).
///
/// A backend catalog message passes through verbatim (already
/// localised, D113), a bare status renders the localised generic, and
/// transport/parse noise renders `errors.request_interrupted` while
/// the raw detail goes to the browser console only.
///
/// Call sites read the locale untracked — the string is built once
/// when the failure lands, matching the request-timeout precedent in
/// the grows list (which composes its message before the request).
#[must_use]
pub fn failure_text(failure: &ApiFailure, locale: Locale) -> String {
    match classify_failure(failure) {
        FailureKind::BackendMessage => failure.message.clone().unwrap_or_default(),
        FailureKind::StatusOnly => td_string!(
            locale,
            errors.request_failed,
            status = failure.status.to_string()
        ),
        FailureKind::TransportOrParse => {
            // Raw detail goes to the browser console so diagnosis
            // survives the substitution; it never enters the DOM (D121).
            #[cfg(target_arch = "wasm32")]
            web_sys::console::error_1(&wasm_bindgen::JsValue::from(format!(
                "request failed (status {}): {}",
                failure.status,
                failure.message.as_deref().unwrap_or("no detail"),
            )));
            td_string!(locale, errors.request_interrupted).to_string()
        }
    }
}

/// `GET` a JSON endpoint.
///
/// # Errors
///
/// Returns an [`ApiFailure`] on transport errors or non-success
/// statuses.
pub async fn get<T: DeserializeOwned>(path: &str) -> Result<T, ApiFailure> {
    let response = check(Request::get(path).send().await).await?;
    parse(response).await
}

/// `POST` a JSON body and parse the JSON response.
///
/// # Errors
///
/// Returns an [`ApiFailure`] on transport errors or non-success
/// statuses.
pub async fn post<T: Serialize, R: DeserializeOwned>(
    path: &str,
    body: &T,
) -> Result<R, ApiFailure> {
    let response = check(json_body(Request::post(path), body).send().await).await?;
    parse(response).await
}

/// `POST` with no body and parse the JSON response (used for clone).
///
/// # Errors
///
/// Returns an [`ApiFailure`] on transport errors or non-success
/// statuses.
pub async fn post_empty<R: DeserializeOwned>(path: &str) -> Result<R, ApiFailure> {
    let response = check(Request::post(path).send().await).await?;
    parse(response).await
}

/// `PUT` a JSON body and parse the JSON response.
///
/// # Errors
///
/// Returns an [`ApiFailure`] on transport errors or non-success
/// statuses.
pub async fn put<T: Serialize, R: DeserializeOwned>(path: &str, body: &T) -> Result<R, ApiFailure> {
    let response = check(json_body(Request::put(path), body).send().await).await?;
    parse(response).await
}

/// `POST` a `FormData` (photo uploads) and expect an empty response.
///
/// # Errors
///
/// Returns an [`ApiFailure`] on transport errors or non-success
/// statuses.
///
/// # Panics
///
/// Cannot panic: a `FormData` is always accepted as a body.
pub async fn post_form(path: &str, form: &leptos::web_sys::FormData) -> Result<(), ApiFailure> {
    let request = Request::post(path)
        .body(form.clone())
        .expect("form body is always valid");
    check(request.send().await).await?;
    Ok(())
}

/// `DELETE` a resource (expects 204).
///
/// # Errors
///
/// Returns an [`ApiFailure`] on transport errors or non-success
/// statuses.
pub async fn delete(path: &str) -> Result<(), ApiFailure> {
    check(Request::delete(path).send().await).await?;
    Ok(())
}

/// Adds the JSON content type and body to a request builder.
fn json_body<T: Serialize>(builder: RequestBuilder, body: &T) -> Request {
    builder
        .header("Content-Type", "application/json")
        .body(serde_json::to_string(body).expect("request serializes"))
        .expect("string body is always valid")
}

/// Turns a transport result into a response or an [`ApiFailure`],
/// decoding the JSON `error` field when the status is not a success.
async fn check(result: Result<Response, gloo_net::Error>) -> Result<Response, ApiFailure> {
    let response = result.map_err(|error| {
        // Transport failures are invisible in the UI's error buckets;
        // mirror them to the devtools console (D158).
        warn!("api request failed: {error}");
        ApiFailure {
            status: 0,
            message: Some(error.to_string()),
        }
    })?;
    if response.ok() {
        return Ok(response);
    }
    let status = response.status();
    let message = response
        .json::<serde_json::Value>()
        .await
        .ok()
        .and_then(|body| {
            body.get("error")
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned)
        });
    Err(ApiFailure { status, message })
}

/// Parses a response body as JSON.
async fn parse<T: DeserializeOwned>(response: Response) -> Result<T, ApiFailure> {
    response.json::<T>().await.map_err(|error| {
        warn!("api response failed to parse: {error}");
        ApiFailure {
            status: 0,
            message: Some(error.to_string()),
        }
    })
}

/// The live-data snapshot shape.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct LiveData {
    /// Whether the Supervisor WebSocket is connected.
    pub connected: bool,
    /// Entity states.
    pub entities: std::collections::BTreeMap<String, LiveEntity>,
}

/// One live entity.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct LiveEntity {
    /// Entity id.
    pub entity_id: String,
    /// Raw state.
    pub state: String,
    /// Notable attributes.
    pub attributes: std::collections::BTreeMap<String, serde_json::Value>,
}

/// The forecast response (grow day timeline).
#[derive(Debug, Clone, serde::Deserialize)]
pub struct Forecast {
    /// Days since the grow start (today marker).
    pub today_day: i64,
    /// The phase whose window holds today.
    pub phase: Phase,
    /// Days elapsed in the current phase, anchored at its
    /// transition event (GLOSSARY.md).
    pub phase_day: i64,
    /// Phase windows in chronological order.
    pub windows: Vec<PhaseWindow>,
}

/// The soil-moisture band override (settings key
/// `soil_moisture_band`), volumetric percent.
#[derive(Debug, Clone, Copy, serde::Deserialize, serde::Serialize)]
pub struct SoilBand {
    /// Lower edge, percent.
    pub min: f64,
    /// Upper edge, percent.
    pub max: f64,
}

/// The history chart payload (`GET /api/grows/{id}/history`): the
/// core chart pipeline's wire type.
pub use leaflog_core::chart_pipeline::GrowHistory;

/// The locale report (`GET api/locale`, D112): the Home Assistant user
/// language observed on the backend's latest config fetch.
///
/// `None` when Home Assistant is unreachable or reports none; the
/// locale chain (HA → browser → English) reads it once at app start.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct LocaleReport {
    /// BCP-47 tag of the HA user language (e.g. `en`, `de`).
    pub language: Option<String>,
    /// HA presentation units; older servers default to metric.
    #[serde(default)]
    pub unit_system: leaflog_core::units::UnitSystem,
}

#[cfg(test)]
mod tests {
    use super::{
        ApiFailure, FailureKind, classify_failure, failure_text, health_ok, health_version,
    };
    use crate::i18n::Locale;

    fn failure(status: u16, message: Option<&str>) -> ApiFailure {
        ApiFailure {
            status,
            message: message.map(str::to_owned),
        }
    }

    /// Status 0 is the "no decodable answer" bucket: transport
    /// errors and serde noise both land there, whatever the string
    /// says.
    #[test]
    fn transport_and_parse_noise_at_status_zero_classifies_as_transport_or_parse() {
        let parse_noise = failure(0, Some("missing field `role` at line 1 column 42"));
        assert!(matches!(
            classify_failure(&parse_noise),
            FailureKind::TransportOrParse
        ));
        let transport = failure(0, None);
        assert!(matches!(
            classify_failure(&transport),
            FailureKind::TransportOrParse
        ));
    }

    /// A status plus a message means the backend answered and
    /// localized its own catalog text (D113) — trusted as-is (D116).
    #[test]
    fn backend_status_with_message_classifies_as_backend_message() {
        let not_found = failure(404, Some("Anbau nicht gefunden."));
        let unavailable = failure(503, Some("Verbindung zum Supervisor nicht möglich."));
        assert!(matches!(
            classify_failure(&not_found),
            FailureKind::BackendMessage
        ));
        assert!(matches!(
            classify_failure(&unavailable),
            FailureKind::BackendMessage
        ));
    }

    /// A status without a usable message renders the localized
    /// generic instead of an empty banner; an empty string counts as
    /// unusable.
    #[test]
    fn status_without_usable_message_classifies_as_status_only() {
        let bare = failure(500, None);
        let empty = failure(500, Some(""));
        assert!(matches!(classify_failure(&bare), FailureKind::StatusOnly));
        assert!(matches!(classify_failure(&empty), FailureKind::StatusOnly));
    }

    /// Backend messages are already localized copy: they pass
    /// through byte for byte.
    #[test]
    fn backend_messages_pass_through_unchanged() {
        let german = failure(409, Some("Der Anbau ist bereits abgeschlossen."));
        assert_eq!(
            failure_text(&german, Locale::de),
            "Der Anbau ist bereits abgeschlossen."
        );
    }

    /// A bare status renders the localized generic with the status
    /// interpolated.
    #[test]
    fn status_only_renders_the_localized_generic() {
        assert_eq!(
            failure_text(&failure(500, None), Locale::en),
            "Request failed (status 500)."
        );
        assert_eq!(
            failure_text(&failure(500, None), Locale::de),
            "Anfrage fehlgeschlagen (Status 500)."
        );
    }

    /// The backend's actual `GET /api/health` body (the `Health`
    /// struct in `crates/leaflog-backend/src/app.rs`) reads as
    /// healthy; any other `status`, a missing status, or a non-JSON
    /// body reads as unreachable without panicking (D124).
    #[test]
    fn health_ok_tolerates_the_real_payload_and_garbage() {
        assert!(health_ok(
            r#"{"status":"ok","version":"0.12.0","mode":"production"}"#
        ));
        assert!(!health_ok(
            r#"{"status":"degraded","version":"0.12.0","mode":"production"}"#
        ));
        assert!(!health_ok(r#"{"version":"0.12.0"}"#));
        assert!(!health_ok("<html>502 Bad Gateway</html>"));
        assert!(!health_ok(""));
    }

    /// The version stamp parses from the same body; missing or empty
    /// versions read as None so the footer shows a bare dot-free
    /// stamp rather than a half sentence.
    #[test]
    fn health_version_tolerates_the_real_payload_and_garbage() {
        assert_eq!(
            health_version(r#"{"status":"ok","version":"0.12.0","mode":"production"}"#),
            Some("0.12.0".to_string())
        );
        assert_eq!(health_version(r#"{"status":"ok"}"#), None);
        assert_eq!(health_version(r#"{"version":""}"#), None);
        assert_eq!(health_version("<html>502 Bad Gateway</html>"), None);
        assert_eq!(health_version(""), None);
    }

    /// Transport/parse noise is replaced by the calm interrupted
    /// line; the raw detail must never reach the banner.
    #[test]
    fn transport_or_parse_noise_is_never_rendered() {
        let raw = failure(0, Some("missing field `role` at line 1 column 42"));
        let english = failure_text(&raw, Locale::en);
        let german = failure_text(&raw, Locale::de);
        assert_eq!(
            english,
            "The connection was interrupted before an answer arrived."
        );
        assert_eq!(
            german,
            "Die Verbindung wurde unterbrochen, bevor eine Antwort ankam."
        );
        assert!(!english.contains("missing field"));
        assert!(!german.contains("missing field"));
    }
}
