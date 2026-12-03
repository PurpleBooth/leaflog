//! The Supervisor WebSocket adapter (D186): the only place that
//! speaks the socket dialect and the reconnect loop around it.
//!
//! The dialect is the `auth` handshake, `subscribe_entities` and its
//! event shapes. The adapter publishes the typed [`LiveData`] the
//! bridge hands out and reports every state change it applies as a
//! [`StateChange`].

use std::collections::BTreeMap;
use std::time::Duration;

use futures_util::{SinkExt as _, StreamExt as _};
use leaflog_core::ha::{LiveData, LiveEntity};
use leaflog_core::units::UnitSystem;
use serde_json::{Value, json};
use tokio::sync::{broadcast, mpsc, watch};
use tokio_tungstenite::tungstenite::Message;

use super::{HaBridge, HaError, SupervisorToken, Update};

/// One entity state change the adapter applied: the entity and its
/// new raw state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateChange {
    /// The entity whose state changed.
    pub entity_id: String,
    /// The new raw state string ("on", "unavailable", ...).
    pub state: String,
}

/// The socket adapter: the connection loop and what it feeds.
pub(super) struct SocketAdapter {
    /// The end that speaks the dialect.
    pub(super) end: SocketEnd,
    /// The config refresh riding every reconnect.
    pub(super) config: ConfigRefresh,
}

/// Everything one connection lifecycle needs.
#[derive(Debug)]
pub(super) struct SocketEnd {
    /// `ws://supervisor`-style base; the socket is
    /// `{ws_base}/core/websocket`.
    pub(super) ws_base: String,
    /// The Supervisor token for the `auth` handshake.
    pub(super) token: SupervisorToken,
    /// The ping interval; a socket silent for 2.5 intervals is
    /// dropped, because a half-open TCP connection never delivers an
    /// error on its own.
    pub(super) heartbeat: Duration,
    /// Publishes the typed live map.
    pub(super) live: watch::Sender<LiveData>,
    /// The bound-entity set changes from the bridge.
    pub(super) updates: mpsc::UnboundedReceiver<Update>,
    /// Reports every state change the adapter applies.
    pub(super) changes: broadcast::Sender<StateChange>,
}

/// The refresh of the zone, language and units from
/// `GET /core/api/config`, run on every reconnect and every minute
/// (HA can change settings without dropping the socket).
#[derive(Debug)]
pub(super) struct ConfigRefresh {
    /// `http://supervisor`-style base for the call.
    pub(super) rest_base: String,
    /// The Supervisor token for the call.
    pub(super) token: SupervisorToken,
    /// The bridge's shared HTTP client (connection reuse, D145).
    pub(super) http: reqwest::Client,
    /// Where the refreshed fields are published.
    pub(super) watches: ConfigWatches,
}

/// The watch publishers for the refreshed config fields, bundled so
/// the bridge and the adapter stay within their argument budgets.
#[derive(Debug)]
pub(super) struct ConfigWatches {
    /// Canonical IANA timezone of the HA instance (spec §2).
    pub(super) timezone: watch::Sender<Option<String>>,
    /// BCP-47 user language of the HA instance (D112).
    pub(super) language: watch::Sender<Option<String>>,
    /// Unit system configured in HA.
    pub(super) units: watch::Sender<UnitSystem>,
}

/// Why a socket run ended: retry with backoff, or resubscribe now.
enum SocketOutcome {
    /// The connection failed (dial, auth, subscribe, stream error):
    /// reconnect with failure backoff, tracking this entity set.
    Retry(Vec<String>),
    /// The bound-entity set changed on a live connection:
    /// resubscribe immediately — HA is healthy, so no backoff, and a
    /// connection that got this far resets the failure backoff.
    Resubscribe(Vec<String>),
}

impl SocketAdapter {
    /// Connect, auth, subscribe, stream; reconnect forever.
    pub(super) async fn run(mut self) {
        let url = format!("{}/core/websocket", self.end.ws_base);
        let mut tracked: Vec<String> = Vec::new();
        let mut attempt = 0_u32;
        loop {
            // Pick up binding changes while disconnected.
            while let Ok(Update::Entities(entities)) = self.end.updates.try_recv() {
                tracked = entities;
            }
            // Refresh the zone, language and units on every reconnect.
            // If HA is unreachable, keep the last known values.
            self.config.refresh().await;
            let outcome = tokio::select! {
                outcome = self.end.run(&url, &tracked) => outcome,
                () = self.config.refresh_periodically() => unreachable!("config loop never ends"),
            };
            match outcome {
                SocketOutcome::Retry(next_tracked) => {
                    tracked = next_tracked;
                    attempt = attempt.saturating_add(1);
                    tokio::time::sleep(backoff_for(attempt)).await;
                }
                SocketOutcome::Resubscribe(next_tracked) => {
                    tracked = next_tracked;
                    // The connection authenticated and streamed — HA is
                    // reachable, so the failure backoff starts over.
                    attempt = 0;
                }
            }
        }
    }
}

impl SocketEnd {
    /// One connection lifecycle: WS handshake → `auth` →
    /// `subscribe_entities` → stream events until error, silence past
    /// 2.5 heartbeats, or a binding change. Marks the live data
    /// offline on exit.
    async fn run(&mut self, url: &str, tracked: &[String]) -> SocketOutcome {
        let mut tracked = tracked.to_vec();
        let stream = tokio_tungstenite::connect_async(url).await;
        let Ok((mut socket, _response)) = stream else {
            return SocketOutcome::Retry(tracked);
        };

        // A socket that goes quiet anywhere before or during the stream
        // loop is dropped after the same idle limit.
        let idle_after = self.heartbeat.saturating_mul(5) / 2;

        // Expect auth_required, send the token, expect auth_ok.
        if !auth_handshake(&mut socket, &self.token, idle_after).await {
            return SocketOutcome::Retry(tracked);
        }
        let mut next_id = 1_u64;
        if !subscribe(&mut socket, &tracked, &mut next_id, idle_after).await {
            return SocketOutcome::Retry(tracked);
        }

        // Connected. HA's `subscribe_entities` initial batch (an
        // `event.a` payload) seeds the live map the moment it arrives,
        // so there is nothing to fetch from REST here.
        self.live.send_modify(|data| data.connected = true);

        // A binding-set change on this live connection exits the stream
        // loop with a resubscribe (no failure backoff); every other break
        // is a connection failure and retries with backoff.
        let mut outcome = SocketOutcome::Retry(tracked.clone());

        let mut heartbeat = tokio::time::interval(self.heartbeat);
        heartbeat.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        heartbeat.tick().await; // first tick is immediate
        let mut last_seen = tokio::time::Instant::now();

        loop {
            tokio::select! {
                _ = heartbeat.tick() => {
                    // The pong is the sign of life we wait for. Checking
                    // the clock instead of matching pong ids tolerates
                    // any frame order and needs no extra state.
                    if last_seen.elapsed() >= idle_after {
                        break;
                    }
                    let ping = json!({ "id": next_id, "type": "ping" });
                    next_id += 1;
                    if socket
                        .send(Message::text(ping.to_string()))
                        .await
                        .is_err()
                    {
                        break;
                    }
                }
                update = self.updates.recv() => {
                    if let Some(Update::Entities(entities)) = update {
                        let changed = entities != tracked;
                        tracked = entities;
                        if changed {
                            // Cleanest resubscribe: a fresh connection.
                            // HA is healthy — this is not a failure, so
                            // the reconnect skips the backoff and the
                            // failure counter resets.
                            outcome = SocketOutcome::Resubscribe(tracked.clone());
                            break;
                        }
                    }
                }
                message = socket.next() => {
                    let Some(Ok(message)) = message else {
                        break;
                    };
                    last_seen = tokio::time::Instant::now();
                    match message {
                        Message::Text(text) => {
                            for change in apply_event(text.as_str(), &self.live) {
                                let _ = self.changes.send(change);
                            }
                        }
                        Message::Ping(payload) => {
                            let _ = socket.send(Message::Pong(payload)).await;
                        }
                        Message::Close(_) => break,
                        _ => {}
                    }
                }
            }
        }

        self.live.send_modify(|data| {
            data.connected = false;
            data.entities.clear();
        });
        outcome
    }
}

impl ConfigRefresh {
    async fn refresh_periodically(&self) {
        loop {
            tokio::time::sleep(Duration::from_secs(60)).await;
            self.refresh().await;
        }
    }

    /// Publishes the timezone, language and unit system from
    /// `GET /core/api/config`. Failures keep the last known values.
    async fn refresh(&self) {
        let url = format!("{}/core/api/config", self.rest_base);
        let fetched = self
            .http
            .get(&url)
            .bearer_auth(self.token.0.as_ref())
            .send()
            .await
            .and_then(reqwest::Response::error_for_status);
        let fetched = match fetched {
            Ok(response) => HaBridge::json_response::<serde_json::Value>(response).await,
            Err(error) => Err(HaError::Unreachable(error.to_string())),
        };
        let Ok(config) = fetched else {
            return;
        };
        if let Some(zone) = config["timezone"].as_str() {
            let _ = self.watches.timezone.send(Some(zone.to_owned()));
        }
        // HA's metric and US customary systems advertise Celsius and Fahrenheit.
        let units = match config["unit_system"]["temperature"].as_str() {
            Some("°F") => Some(UnitSystem::Imperial),
            Some("°C") => Some(UnitSystem::Metric),
            _ => None,
        };
        if let Some(units) = units {
            let _ = self.watches.units.send(units);
        }
        if let Some(language) = config["language"].as_str() {
            let _ = self.watches.language.send(Some(language.to_owned()));
            // The API error wrappers read the language from the catalog's
            // process-global (D113) — published alongside the watch.
            crate::catalog::publish_language(Some(language));
        }
    }
}

/// The reconnect backoff schedule: 1, 2, 4, ... capped at 60 seconds,
/// reset after a connection that authenticated successfully.
fn backoff_for(attempt: u32) -> Duration {
    let seconds = 2_u64.saturating_pow(attempt.min(6)).max(1);
    Duration::from_secs(seconds.min(60))
}

/// The HA WebSocket auth handshake.
async fn auth_handshake<S>(socket: &mut S, token: &SupervisorToken, idle_after: Duration) -> bool
where
    S: futures_util::SinkExt<Message>
        + futures_util::StreamExt<Item = Result<Message, tokio_tungstenite::tungstenite::Error>>
        + Unpin,
{
    let required = match tokio::time::timeout(idle_after, socket.next()).await {
        Ok(Some(Ok(Message::Text(text)))) => text.contains("auth_required"),
        _ => false,
    };
    if !required {
        return false;
    }
    let auth = json!({ "type": "auth", "access_token": token.0.as_ref() });
    if socket.send(Message::text(auth.to_string())).await.is_err() {
        return false;
    }
    matches!(
        tokio::time::timeout(idle_after, socket.next()).await,
        Ok(Some(Ok(Message::Text(text)))) if text.contains("auth_ok")
    )
}

/// Sends `subscribe_entities` for the tracked set (empty set: skip).
async fn subscribe<S>(
    socket: &mut S,
    tracked: &[String],
    next_id: &mut u64,
    idle_after: Duration,
) -> bool
where
    S: futures_util::SinkExt<Message>
        + futures_util::StreamExt<Item = Result<Message, tokio_tungstenite::tungstenite::Error>>
        + Unpin,
{
    if tracked.is_empty() {
        return true;
    }
    let command_id = *next_id;
    let command = json!({
        "id": command_id,
        "type": "subscribe_entities",
        "entity_ids": tracked,
    });
    *next_id += 1;
    if socket
        .send(Message::text(command.to_string()))
        .await
        .is_err()
    {
        return false;
    }
    // Only a `result` for our command id with `success == true` counts
    // as subscribed. An error result fails, ending this connection so
    // the reconnect path with backoff runs instead of idling on a dead
    // subscription. (HA accepts unknown entity ids silently — they
    // simply never appear in the initial batch — so an error here is
    // rare: a malformed command, or the user losing access.)
    match tokio::time::timeout(idle_after, socket.next()).await {
        Ok(Some(Ok(Message::Text(text)))) => {
            let Ok(value) = serde_json::from_str::<Value>(text.as_str()) else {
                return false;
            };
            value.get("id").and_then(Value::as_u64) == Some(command_id)
                && value.get("success").and_then(Value::as_bool) == Some(true)
        }
        _ => false,
    }
}

/// Applies one `subscribe_entities` event to the live map. HA's
/// compact dialect (websocket `messages.py::_state_diff_event`) has
/// three shapes:
///
/// - `event.a` seeds full compressed states `{entity: {s, a, ...}}` —
///   the initial batch after subscribing and entities added while
///   subscribed;
/// - `event.c` carries per-entity diffs: `+` additions (a new state
///   and/or attribute values), `-` the attribute keys removed;
/// - `event.r` lists entity ids dropped from the state machine.
///
/// Seeding lands entities in the map but is not a state change; only
/// `c`-diff state updates are returned as changes, so the light
/// auto-log records flips, not reconnects. Bare `s`/`a` keys at the
/// entity level (an older abridged shape) are still merged.
fn apply_event(text: &str, live_tx: &watch::Sender<LiveData>) -> Vec<StateChange> {
    let mut changed = Vec::new();
    let Ok(value) = serde_json::from_str::<Value>(text) else {
        return changed;
    };
    live_tx.send_modify(|data| {
        // Seed: the initial batch and mid-subscription additions are
        // full compressed states without a diff wrapper.
        let added = value.pointer("/event/a").and_then(Value::as_object);
        for (entity_id, compressed) in added.into_iter().flatten() {
            let Some(state) = compressed.get("s").and_then(Value::as_str) else {
                continue;
            };
            let entity = data
                .entities
                .entry(entity_id.clone())
                .or_insert_with(|| LiveEntity {
                    entity_id: entity_id.clone(),
                    state: String::new(),
                    attributes: BTreeMap::new(),
                });
            state.clone_into(&mut entity.state);
            entity.attributes.extend(attrs(compressed.get("a")));
        }

        // Diffs: `+` additions and `-` attribute-key removals (a `-`
        // here never removes the entity — that is `event.r`).
        let diffs = value.pointer("/event/c").and_then(Value::as_object);
        for (entity_id, diff) in diffs.into_iter().flatten() {
            if let Some(keys) = diff.pointer("/-/a").and_then(Value::as_array)
                && let Some(entity) = data.entities.get_mut(entity_id)
            {
                for key in keys.iter().filter_map(Value::as_str) {
                    entity.attributes.remove(key);
                }
            }
            // `+` additions, or tolerated bare `s`/`a` at the entity
            // level (an older abridged shape).
            let updates = diff.get("+").unwrap_or(diff);
            let Some(updates) = updates.as_object() else {
                continue;
            };
            let entity = data
                .entities
                .entry(entity_id.clone())
                .or_insert_with(|| LiveEntity {
                    entity_id: entity_id.clone(),
                    state: String::new(),
                    attributes: BTreeMap::new(),
                });
            if let Some(state) = updates.get("s").and_then(Value::as_str) {
                state.clone_into(&mut entity.state);
                changed.push(StateChange {
                    entity_id: entity_id.clone(),
                    state: state.to_owned(),
                });
            }
            if let Some(new_attrs) = updates.get("a") {
                merge_attrs(&mut entity.attributes, new_attrs);
            }
        }

        // Removals: entity ids dropped from the state machine.
        let removed = value.pointer("/event/r").and_then(Value::as_array);
        for entity_id in removed.into_iter().flatten() {
            if let Some(id) = entity_id.as_str() {
                data.entities.remove(id);
            }
        }
    });
    changed
}

/// Flattens an attribute value into the display map.
fn attrs(value: Option<&Value>) -> BTreeMap<String, Value> {
    let mut map = BTreeMap::new();
    if let Some(attributes) = value.and_then(Value::as_object) {
        for (key, value) in attributes {
            if matches!(
                key.as_str(),
                "unit_of_measurement" | "friendly_name" | "device_class" | "brightness"
            ) {
                map.insert(key.clone(), value.clone());
            }
        }
    }
    map
}

/// Merges a partial attribute update.
fn merge_attrs(target: &mut BTreeMap<String, Value>, update: &Value) {
    if let Some(update) = update.as_object() {
        for (key, value) in update {
            target.insert(key.clone(), value.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use leaflog_core::ha::{LiveData, Reading};
    use serde_json::json;
    use tokio::sync::watch;

    use super::{StateChange, apply_event, backoff_for};

    /// Applies events to a fresh offline live map and returns the
    /// receiver plus the changes the last event reported.
    fn apply(events: &[serde_json::Value]) -> (watch::Receiver<LiveData>, Vec<StateChange>) {
        let (tx, rx) = watch::channel(LiveData::offline());
        let mut changed = Vec::new();
        for event in events {
            changed = apply_event(&event.to_string(), &tx);
        }
        (rx, changed)
    }

    fn change(entity_id: &str, state: &str) -> StateChange {
        StateChange {
            entity_id: entity_id.to_owned(),
            state: state.to_owned(),
        }
    }

    /// The adapter alone (no socket, no HTTP): a raw `c` diff with
    /// `unavailable` lands as the typed dead reading and is reported.
    #[test]
    fn a_state_changed_payload_with_unavailable_reads_as_the_typed_reading() {
        let seed = json!({ "event": { "a": { "sensor.grow_temperature": { "s": "24.3" } } } });
        let gone = json!({ "event": { "c": {
            "sensor.grow_temperature": { "+": { "s": "unavailable" } },
        } } });
        let (rx, changed) = apply(&[seed, gone]);
        assert_eq!(
            changed,
            vec![change("sensor.grow_temperature", "unavailable")]
        );
        let sensor = rx.borrow().entities["sensor.grow_temperature"].clone();
        assert_eq!(sensor.state, "unavailable");
        assert_eq!(sensor.reading(), Reading::Unavailable);
        assert!(sensor.reading().is_dead());
    }

    #[test]
    fn backoff_grows_and_caps() {
        assert_eq!(backoff_for(0), Duration::from_secs(1));
        assert_eq!(backoff_for(1), Duration::from_secs(2));
        assert_eq!(backoff_for(2), Duration::from_secs(4));
        assert_eq!(backoff_for(6), Duration::from_secs(60));
        assert_eq!(backoff_for(9), Duration::from_secs(60));
    }

    /// The bug behind the "Keine Daten" banner: real HA seeds
    /// subscribers with a full batch under `event.a` — a shape the
    /// old parser dropped, so steady entities never reached the map.
    #[test]
    fn the_subscribe_seed_populates_the_map_without_reporting_changes() {
        let seed = json!({ "event": { "a": {
            "light.grow_led": { "s": "on", "a": { "friendly_name": "Grow LED" } },
        } } });
        let (rx, changed) = apply(&[seed]);
        assert_eq!(changed, Vec::new(), "seeding is not a state change");
        let light = rx
            .borrow()
            .entities
            .get("light.grow_led")
            .cloned()
            .expect("the seed lands the light");
        assert_eq!(light.state, "on");
        assert_eq!(
            light.attributes.get("friendly_name"),
            Some(&json!("Grow LED"))
        );
    }

    #[test]
    fn a_plus_diff_updates_the_state_and_reports_the_change() {
        let seed = json!({ "event": { "a": { "light.grow_led": { "s": "off" } } } });
        let flip = json!({ "event": { "c": { "light.grow_led": { "+": { "s": "on" } } } } });
        let (rx, changed) = apply(&[seed, flip]);
        assert_eq!(changed, vec![change("light.grow_led", "on")]);
        assert_eq!(rx.borrow().entities["light.grow_led"].state, "on");
    }

    #[test]
    fn attribute_only_diffs_merge_without_reporting_a_change() {
        let seed = json!({ "event": { "a": {
            "sensor.grow_humidity": { "s": "44", "a": { "unit_of_measurement": "%" } },
        } } });
        let attrs = json!({ "event": { "c": {
            "sensor.grow_humidity": { "+": { "a": { "unit_of_measurement": " %" } } },
        } } });
        let (rx, changed) = apply(&[seed, attrs]);
        assert_eq!(changed, Vec::new());
        let sensor = rx.borrow().entities["sensor.grow_humidity"].clone();
        assert_eq!(sensor.state, "44", "the state survives an attrs-only diff");
        assert_eq!(
            sensor.attributes.get("unit_of_measurement"),
            Some(&json!(" %"))
        );
    }

    /// A `-` inside a diff removes attribute keys only; the entity
    /// itself is dropped by `event.r` (tested below).
    #[test]
    fn minus_in_a_diff_drops_attribute_keys_but_keeps_the_entity() {
        let seed = json!({ "event": { "a": {
            "light.grow_led": { "s": "on", "a": { "friendly_name": "Grow LED", "effect": "bloom" } },
        } } });
        let drop = json!({ "event": { "c": {
            "light.grow_led": { "-": { "a": ["effect"] } },
        } } });
        let (rx, changed) = apply(&[seed, drop]);
        assert_eq!(changed, Vec::new());
        let light = rx.borrow().entities["light.grow_led"].clone();
        assert_eq!(light.state, "on", "the entity survives the diff");
        assert!(!light.attributes.contains_key("effect"));
        assert_eq!(
            light.attributes.get("friendly_name"),
            Some(&json!("Grow LED"))
        );
    }

    #[test]
    fn removals_drop_the_entity_from_the_map() {
        let seed = json!({ "event": { "a": { "light.grow_led": { "s": "on" } } } });
        let removal = json!({ "event": { "r": ["light.grow_led"] } });
        let (rx, changed) = apply(&[seed, removal]);
        assert_eq!(changed, Vec::new());
        assert!(!rx.borrow().entities.contains_key("light.grow_led"));
    }

    /// HA also emits `c` diffs for entities created while subscribed
    /// (old state unknown) — the map grows instead of ignoring them.
    #[test]
    fn a_diff_on_an_unknown_entity_creates_it() {
        let diff = json!({ "event": { "c": { "light.new_lamp": { "+": { "s": "on" } } } } });
        let (rx, changed) = apply(&[diff]);
        assert_eq!(changed, vec![change("light.new_lamp", "on")]);
        assert_eq!(rx.borrow().entities["light.new_lamp"].state, "on");
    }

    /// Older abridged messages carried bare `s`/`a` at the entity
    /// level without a `+` wrapper; tolerate them alongside the
    /// documented shapes.
    #[test]
    fn bare_s_and_a_keys_are_still_merged() {
        let seed = json!({ "event": { "a": { "sensor.grow_co2": { "s": "850" } } } });
        let legacy = json!({ "event": { "c": {
            "sensor.grow_co2": { "s": "852", "a": { "unit_of_measurement": "ppm" } },
        } } });
        let (rx, changed) = apply(&[seed, legacy]);
        assert_eq!(changed, vec![change("sensor.grow_co2", "852")]);
        let sensor = rx.borrow().entities["sensor.grow_co2"].clone();
        assert_eq!(sensor.state, "852");
        assert_eq!(
            sensor.attributes.get("unit_of_measurement"),
            Some(&json!("ppm"))
        );
    }
}
