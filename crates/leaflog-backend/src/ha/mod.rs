//! The Home Assistant Supervisor link (spec §3, M4): the typed
//! bridge the handlers use.
//!
//! One [`HaBridge`] owns the connection. REST calls go straight to
//! `http://supervisor/core/api/...` with the Bearer token. The bridge
//! also owns the socket adapter ([`socket`]), the only place that
//! speaks the Supervisor WebSocket dialect (D186): a background task
//! keeps a socket subscribed to the bound entities and republishes
//! state through a `tokio::sync::watch` channel that the SSE endpoint
//! and the auto-capture path read from. The bridge is
//! offline-tolerant: with the Supervisor unreachable everything else
//! keeps working and the socket reconnects with exponential backoff
//! and a ping heartbeat; the REST getters get one retry after a
//! pause when the Supervisor fails them transiently (D203). The bridge never writes to the database; it
//! reports state changes through [`HaBridge::state_changes`] and the
//! alerts module writes the auto-log entries (D187).
//!
//! Token hygiene: the token lives in a redacted-Debug newtype, is sent
//! only to the Supervisor, and is never included in any log line or
//! response (asserted by `tests/ha.rs`).

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use leaflog_core::units::UnitSystem;
use serde::Serialize;
use serde_json::Value;
use tokio::sync::{broadcast, mpsc, watch};

mod socket;

pub use self::socket::StateChange;
use self::socket::{ConfigRefresh, ConfigWatches, SocketAdapter, SocketEnd};
pub use leaflog_core::ha::{LiveData, LiveEntity, Reading};

/// The Bearer token for the Supervisor. Debug is redacted so a stray
/// log line can never leak it.
#[derive(Clone)]
pub struct SupervisorToken(Arc<str>);

impl SupervisorToken {
    /// Wraps a token string.
    #[must_use]
    pub fn new(token: &str) -> Self {
        Self(Arc::from(token))
    }
}

impl fmt::Debug for SupervisorToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SupervisorToken(***)")
    }
}

/// One recorded state of an entity, from the Supervisor's history.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct HistoryPoint {
    /// When HA recorded the state, RFC 3339 UTC.
    pub at: String,
    /// The recorded state, classified.
    pub reading: Reading,
    /// The entity's `unit_of_measurement` at that time, if any.
    pub unit: Option<String>,
}

/// Reads a `history/period` body: one array per entity, each the
/// entity's recorded states. With `minimal_response` only the first
/// object is full; the rest are `{s, lu}` and inherit its unit.
/// Objects without a usable timestamp are dropped; the points come in
/// chronological order.
fn history_points(history: &Value) -> Vec<HistoryPoint> {
    let mut points = Vec::new();
    for series in history.as_array().into_iter().flatten() {
        let mut unit = None;
        for state in series.as_array().into_iter().flatten() {
            if let Some(reported) = state
                .pointer("/attributes/unit_of_measurement")
                .and_then(Value::as_str)
            {
                unit = Some(reported.to_owned());
            }
            let reading = Reading::parse(
                state
                    .get("state")
                    .or_else(|| state.get("s"))
                    .and_then(Value::as_str)
                    .unwrap_or_default(),
            );
            let second = ["lu", "last_changed", "last_updated"]
                .into_iter()
                .find_map(|key| state.get(key).and_then(recorded_second));
            if let Some(second) = second {
                points.push((second, reading, unit.clone()));
            }
        }
    }
    points.sort_by_key(|(second, _, _)| *second);
    points
        .into_iter()
        .filter_map(|(second, reading, unit)| {
            let at = jiff::Timestamp::from_second(second).ok()?.to_string();
            Some(HistoryPoint { at, reading, unit })
        })
        .collect()
}

/// The epoch second of a history object's `lu` (short for
/// `last_updated`), `last_changed` or `last_updated`: an RFC 3339
/// string or a float Unix timestamp.
fn recorded_second(value: &Value) -> Option<i64> {
    value
        .as_str()
        .and_then(leaflog_core::chart::parse_epoch)
        .or_else(|| value.as_f64().and_then(leaflog_core::chart::parse_ha_epoch))
}

/// A failure talking to the Supervisor.
#[derive(Debug, thiserror::Error)]
pub enum HaError {
    /// Transport failure (Supervisor unreachable).
    #[error("supervisor unreachable: {0}")]
    Unreachable(String),
    /// The Supervisor answered with an error status.
    #[error("supervisor error ({status}): {message}")]
    Status {
        /// HTTP status code.
        status: u16,
        /// Best-effort message from the body.
        message: String,
    },
}

impl HaError {
    /// Whether a second attempt can mend this failure (D203): the
    /// Supervisor was unreachable, or its proxy answered gateway-class
    /// (502/503/504) while Home Assistant restarts behind it. Any other
    /// status is Home Assistant's own answer, and repeats.
    #[must_use]
    pub const fn is_transient(&self) -> bool {
        match self {
            Self::Unreachable(_) => true,
            Self::Status { status, .. } => matches!(status, 502..=504),
        }
    }
}

/// Handle to the running bridge: cheap to clone, safe to share.
#[derive(Clone, Debug)]
pub struct HaBridge {
    inner: Arc<BridgeInner>,
    updates_tx: mpsc::UnboundedSender<Update>,
}

#[derive(Debug)]
struct BridgeInner {
    base_url: String,
    token: SupervisorToken,
    live_rx: watch::Receiver<LiveData>,
    timezone_rx: watch::Receiver<Option<String>>,
    language_rx: watch::Receiver<Option<String>>,
    units_rx: watch::Receiver<UnitSystem>,
    changes: broadcast::Sender<StateChange>,
    /// Shared REST client (audit D145): one connection pool for all
    /// Supervisor calls instead of a fresh client per call.
    http: reqwest::Client,
}

/// Commands from the API layer to the socket adapter.
enum Update {
    /// The union of bound entity ids changed; resubscribe.
    Entities(Vec<String>),
}

/// How often the socket pings the Supervisor. Every inbound frame
/// counts as a sign of life; a socket silent for 2.5 intervals is
/// dropped, because a half-open TCP connection never delivers an
/// error on its own.
const HEARTBEAT: Duration = Duration::from_secs(30);

/// How many state changes may wait for a slow subscriber. The socket
/// never blocks on one: a subscriber that falls further behind skips
/// the overflow and carries on.
const STATE_CHANGE_BUFFER: usize = 256;

/// The attempts one idempotent REST GET gets when the first fails
/// transiently, and the pause before the next (D203). One more try
/// after a second absorbs a Supervisor proxy blip — a dropped
/// connection, or a 502/503/504 while Core restarts behind the proxy —
/// without making every caller wait out a restart: the socket's own
/// backoff and the page's Retry own that. POSTs (`notify`) never
/// retry: a second delivery would duplicate the notification.
const REST_ATTEMPTS: u32 = 2;
const REST_RETRY_DELAY: Duration = Duration::from_secs(1);

impl HaBridge {
    /// Spawns the bridge (socket adapter) for `base_url` (for example
    /// `http://supervisor` or the mock in dev).
    #[must_use]
    pub fn spawn(base_url: String, token: SupervisorToken) -> Self {
        Self::spawn_with_heartbeat(base_url, token, HEARTBEAT)
    }

    /// Like [`Self::spawn`], with a custom ping interval. The socket is
    /// dropped once it stays silent for 2.5 intervals. Tests use short
    /// intervals; production takes [`HEARTBEAT`].
    #[must_use]
    pub fn spawn_with_heartbeat(
        base_url: String,
        token: SupervisorToken,
        heartbeat: Duration,
    ) -> Self {
        let (live_tx, live_rx) = watch::channel(LiveData::offline());
        let (timezone_tx, timezone_rx) = watch::channel(None);
        let (language_tx, language_rx) = watch::channel(None);
        let (units_tx, units_rx) = watch::channel(UnitSystem::default());
        let (updates_tx, updates_rx) = mpsc::unbounded_channel();
        let (changes_tx, _) = broadcast::channel(STATE_CHANGE_BUFFER);
        let ws_base = base_url.trim_end_matches('/').replacen("http", "ws", 1);
        let rest_base = base_url.trim_end_matches('/').to_owned();
        let handle_token = token.clone();
        // One shared client for every REST call to the Supervisor:
        // connection reuse instead of a fresh dial per request
        // (D145 audit fix). Bounded waits: without deadlines a stalled
        // Supervisor would park the reconnect loop's config refresh
        // and every picker or history request forever.
        let http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(30))
            .build()
            .unwrap_or_default();
        tokio::spawn(
            SocketAdapter {
                end: SocketEnd {
                    ws_base,
                    token: token.clone(),
                    heartbeat,
                    live: live_tx,
                    updates: updates_rx,
                    changes: changes_tx.clone(),
                },
                config: ConfigRefresh {
                    rest_base,
                    token,
                    http: http.clone(),
                    watches: ConfigWatches {
                        timezone: timezone_tx,
                        language: language_tx,
                        units: units_tx,
                    },
                },
            }
            .run(),
        );
        Self {
            inner: Arc::new(BridgeInner {
                base_url,
                token: handle_token,
                live_rx,
                timezone_rx,
                language_rx,
                units_rx,
                changes: changes_tx,
                http,
            }),
            updates_tx,
        }
    }

    /// The Home Assistant timezone (IANA name) from the documented
    /// `GET /core/api/config`, refreshed with every reconnect; `None`
    /// until fetched or when HA is unreachable (callers fall back to
    /// the settings override, then UTC).
    #[must_use]
    pub fn cached_timezone(&self) -> Option<String> {
        self.inner.timezone_rx.borrow().clone()
    }

    /// The Home Assistant user language (BCP-47 tag) from the
    /// documented `GET /core/api/config`, refreshed with every
    /// reconnect; `None` until fetched or when HA is unreachable (the
    /// locale chain falls through to the browser locale, then
    /// English). Read-only plumbing — the backend never translates.
    #[must_use]
    pub fn cached_language(&self) -> Option<String> {
        self.inner.language_rx.borrow().clone()
    }

    /// The last known HA unit system, or metric before a config fetch.
    #[must_use]
    pub fn cached_units(&self) -> UnitSystem {
        *self.inner.units_rx.borrow()
    }

    /// A receiver of live-data snapshots (for the SSE endpoint).
    #[must_use]
    pub fn live(&self) -> watch::Receiver<LiveData> {
        self.inner.live_rx.clone()
    }

    /// The current snapshot without subscribing.
    #[must_use]
    pub fn live_now(&self) -> LiveData {
        self.inner.live_rx.borrow().clone()
    }

    /// A receiver of every state change the socket applies. A reader
    /// that falls behind gets `RecvError::Lagged` and then the newest
    /// changes; the socket never waits for it.
    #[must_use]
    pub fn state_changes(&self) -> broadcast::Receiver<StateChange> {
        self.inner.changes.subscribe()
    }

    /// Raises a persistent notification in Home Assistant (spec §4.9
    /// env-alert routing): the documented
    /// `POST /core/api/services/notify/persistent_notification`.
    ///
    /// # Errors
    ///
    /// Returns an [`HaError`] when the Supervisor is unreachable or
    /// refuses the call.
    pub async fn notify(&self, title: &str, message: &str) -> Result<(), HaError> {
        let url = format!(
            "{}/core/api/services/notify/persistent_notification",
            self.rest_base()
        );
        let response = self
            .inner
            .http
            .post(&url)
            .bearer_auth(self.inner.token.0.as_ref())
            .json(&serde_json::json!({ "title": title, "message": message }))
            .send()
            .await
            .map_err(|error| HaError::Unreachable(error.to_string()))?;
        Self::ensure_success(response).await.map(|_| ())
    }

    /// Tells the socket to track exactly this set of entities (the
    /// union of every grow's bindings).
    pub fn track_entities(&self, entity_ids: Vec<String>) {
        let _ = self.updates_tx.send(Update::Entities(entity_ids));
    }

    /// `GET /core/api/states` — the entity picker list, kept to the
    /// entities whose `device_class` is `device_class` when given.
    ///
    /// # Errors
    ///
    /// Returns an [`HaError`] when the Supervisor is unreachable or
    /// refuses the call.
    pub async fn list_entities(&self, device_class: Option<&str>) -> Result<Vec<Value>, HaError> {
        let url = format!("{}/core/api/states", self.rest_base());
        let response = self.get_with_retry(&url, &[]).await?;
        let entities: Vec<Value> = Self::json_response(response).await?;
        Ok(match device_class {
            Some(class) => entities
                .into_iter()
                .filter(|entity| entity["attributes"]["device_class"].as_str() == Some(class))
                .collect(),
            None => entities,
        })
    }

    /// History for charts: the documented
    /// `GET /core/api/history/period/<from>` with `filter_entity_id`
    /// and `minimal_response`.
    ///
    /// # Errors
    ///
    /// Returns an [`HaError`] when the Supervisor is unreachable or
    /// refuses the call.
    pub async fn history(&self, entity_id: &str, hours: u32) -> Result<Vec<HistoryPoint>, HaError> {
        use time::format_description::well_known::Rfc3339;
        let from = (time::OffsetDateTime::now_utc() - time::Duration::hours(i64::from(hours)))
            .format(&Rfc3339)
            .unwrap_or_default();
        // `entity_id` is user-controlled (a bound entity id): never
        // format! it into the query, where `&`/`#`/`%` would reshape or
        // extend the request sent with the admin Bearer token —
        // `.query()` percent-encodes instead.
        self.history_between(entity_id, &from, None).await
    }

    /// Fetches one entity's recorded history over a bounded interval.
    ///
    /// # Errors
    ///
    /// Returns an error when Home Assistant cannot serve the request.
    pub async fn history_between(
        &self,
        entity_id: &str,
        from: &str,
        to: Option<&str>,
    ) -> Result<Vec<HistoryPoint>, HaError> {
        let url = format!("{}/core/api/history/period/{from}", self.rest_base());
        let mut query = vec![("filter_entity_id", entity_id), ("minimal_response", "")];
        if let Some(to) = to {
            query.push(("end_time", to));
        }
        let response = self.get_with_retry(&url, &query).await?;
        let history: Value = Self::json_response(response).await?;
        Ok(history_points(&history))
    }

    /// Sends an idempotent GET: up to [`REST_ATTEMPTS`] attempts, a
    /// [`REST_RETRY_DELAY`] pause after one that fails transiently
    /// ([`HaError::is_transient`], D203). Any other answer is final on
    /// the spot, and so is the last attempt's.
    async fn get_with_retry(
        &self,
        url: &str,
        query: &[(&str, &str)],
    ) -> Result<reqwest::Response, HaError> {
        let mut attempt = 0;
        loop {
            attempt += 1;
            let sent = self
                .inner
                .http
                .get(url)
                .query(query)
                .bearer_auth(self.inner.token.0.as_ref())
                .send()
                .await
                .map_err(|error| HaError::Unreachable(error.to_string()));
            let outcome = match sent {
                Ok(response) => Self::ensure_success(response).await,
                Err(error) => Err(error),
            };
            match outcome {
                Ok(response) => return Ok(response),
                Err(error) if attempt < REST_ATTEMPTS && error.is_transient() => {}
                Err(error) => return Err(error),
            }
            tokio::time::sleep(REST_RETRY_DELAY).await;
        }
    }

    /// The REST base URL.
    fn rest_base(&self) -> &str {
        &self.inner.base_url
    }

    /// Maps a non-success status to [`HaError::Status`] with the first
    /// 300 characters of the body, and hands a success through.
    async fn ensure_success(response: reqwest::Response) -> Result<reqwest::Response, HaError> {
        if response.status().is_success() {
            return Ok(response);
        }
        let status = response.status().as_u16();
        let message = response
            .text()
            .await
            .unwrap_or_default()
            .chars()
            .take(300)
            .collect();
        Err(HaError::Status { status, message })
    }

    /// Turns a success response into JSON.
    async fn json_response<T: serde::de::DeserializeOwned>(
        response: reqwest::Response,
    ) -> Result<T, HaError> {
        let response = Self::ensure_success(response).await?;
        response
            .json::<T>()
            .await
            .map_err(|error| HaError::Unreachable(error.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{HistoryPoint, Reading, history_points};

    fn point(at: &str, reading: Reading, unit: Option<&str>) -> HistoryPoint {
        HistoryPoint {
            at: at.to_owned(),
            reading,
            unit: unit.map(str::to_owned),
        }
    }

    #[test]
    fn history_points_parse_full_and_minimal_objects() {
        let history = json!([
            [
                {
                    "entity_id": "sensor.grow_temperature",
                    "state": "24.3",
                    "attributes": {"unit_of_measurement": "°C"},
                    "last_changed": "2026-11-08T12:00:00.000000+00:00",
                    "last_updated": "2026-11-08T12:00:00.000000+00:00"
                },
                {"s": "24.2", "lu": 1_778_213_200},
                {"s": "24.1", "lu": "2026-11-08T10:00:00+00:00"},
                {"s": "unavailable", "lu": "2026-11-08T09:00:00+00:00"},
                {"s": "on", "lu": "garbage", "last_updated": "2026-11-08T08:00:00Z"},
                {"s": "24.0"}
            ],
            "not-an-array"
        ]);
        // Chronological whatever order the body listed, unit carried
        // from the full object, a dead state kept as a reading.
        let points = history_points(&history);
        assert_eq!(
            points,
            vec![
                point("2026-05-08T04:06:40Z", Reading::Number(24.2), Some("°C")),
                point("2026-11-08T08:00:00Z", Reading::Binary(true), Some("°C")),
                point("2026-11-08T09:00:00Z", Reading::Unavailable, Some("°C")),
                point("2026-11-08T10:00:00Z", Reading::Number(24.1), Some("°C")),
                point("2026-11-08T12:00:00Z", Reading::Number(24.3), Some("°C")),
            ]
        );
    }

    #[test]
    fn history_points_carry_the_unit_of_the_full_object() {
        let history = json!([[
            {"state": "77", "attributes": {"unit_of_measurement": "°F"}, "lu": 1},
            {"s": "86", "lu": 2},
            {"s": "300.15", "attributes": {"unit_of_measurement": "K"}, "lu": 3},
            {"s": "50", "attributes": {"unit_of_measurement": "%"}, "lu": 4}
        ]]);
        let units: Vec<String> = history_points(&history)
            .into_iter()
            .map(|point| point.unit.unwrap_or_default())
            .collect();
        assert_eq!(units, ["°F", "°F", "K", "%"]);
    }

    #[test]
    fn history_points_fail_closed_on_garbage() {
        assert_eq!(history_points(&json!("nope")), Vec::new());
        assert_eq!(history_points(&json!({})), Vec::new());
        assert_eq!(history_points(&json!([[]])), Vec::new());
        assert_eq!(
            history_points(&json!([[{"s": "24.0", "lu": "x"}]])),
            Vec::new()
        );
        assert_eq!(history_points(&json!([[{"s": "24.0"}]])), Vec::new());
    }
}
