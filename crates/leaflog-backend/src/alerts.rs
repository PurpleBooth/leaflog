//! Environment-alert routing (spec §4.9) and the light auto-log.
//!
//! Under an explicit opt-in, out-of-band temperature and VPD readings
//! raise a Home Assistant notification — rate-limited to one per grow
//! and alert kind per hour, and never during quiet hours. The light
//! auto-log (spec §4.2) writes here too: every HA-sourced write and
//! notification comes from one module (D187).

use std::collections::HashMap;
use std::sync::Arc;

use leaflog_core::actions::{ActionDetails, ActionType};
use leaflog_core::grows::ActionInput;
use leaflog_core::tz::QuietHours;
use tokio::sync::broadcast::error::RecvError;
use tokio::time::Instant;
use tracing::warn;

use crate::catalog::{self, Locale, Message};
use crate::ha::{HaBridge, StateChange};
use crate::store::settings;
use crate::timeline::{TimelineError, TimelineMove};

/// Everything one evaluation pass needs from the database, gathered in
/// a single blocking visit.
struct Pass {
    /// Canonical timezone name.
    tz: String,
    /// Whether the opt-in setting is on.
    enabled: bool,
    /// The quiet-hours window, when configured.
    quiet: Option<QuietHours>,
    /// (grow id, grow name, verdicts) of every active grow.
    grows: Vec<(String, String, Verdict)>,
}

/// Whole minutes, in the only unit std's `Duration` constructors
/// speak.
const fn minutes(count: u64) -> std::time::Duration {
    std::time::Duration::from_secs(count * 60)
}

/// The opt-in setting (spec §4.2/§4.9): routing is off unless this is
/// `true`.
const OPT_IN_SETTING: &str = "env_alert_notifications";

/// Quiet hours, `HH:MM-HH:MM` local wall clock (unset: never quiet).
const QUIET_HOURS_SETTING: &str = "quiet_hours";

/// The light auto-log setting (spec §4.2): on unless this is `false`.
const AUTO_LOG_SETTING: &str = "auto_log_ha_events";

/// How long one (entity, state) pair stays logged after its last
/// entry (audit D145): a flickering automation must not flood the
/// timeline. Keyed per pair, so an on→off→on inside the window still
/// logs each distinct transition once.
const LIGHT_LOG_DEBOUNCE: std::time::Duration = std::time::Duration::from_secs(60);

/// One evaluation pass's verdicts for a grow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Verdict {
    /// Whether the temperature is out of band (`None` = no data).
    pub temp_out: Option<bool>,
    /// Whether the VPD is out of band (`None` = no data).
    pub vpd_out: Option<bool>,
}

impl Verdict {
    /// The alert kinds due: temperature and/or vpd.
    #[must_use]
    pub fn kinds(&self) -> Vec<&'static str> {
        let mut kinds = Vec::new();
        if self.temp_out == Some(false) {
            kinds.push("temperature");
        }
        if self.vpd_out == Some(false) {
            kinds.push("vpd");
        }
        kinds
    }
}

/// The send gate: rate limit (one per grow and kind per hour) and the
/// quiet-hours window on the grower's local wall clock. `None` wall
/// minutes (unknown zone) never blocks.
#[must_use]
pub fn should_send(
    last_sent: Option<Instant>,
    now: Instant,
    quiet: Option<QuietHours>,
    wall_minutes: Option<u32>,
) -> bool {
    if let Some(last) = last_sent
        && now.duration_since(last) < std::time::Duration::from_secs(3600)
    {
        return false;
    }
    !quiet.is_some_and(|quiet| wall_minutes.is_some_and(|minutes| quiet.contains(minutes)))
}

/// Parses the `HH:MM-HH:MM` quiet-hours setting.
#[must_use]
pub fn parse_quiet_hours(text: &str) -> Option<QuietHours> {
    let (start, end) = text.split_once('-')?;
    Some(QuietHours {
        start_minutes: leaflog_core::tz::parse_hhmm(start.trim())?,
        end_minutes: leaflog_core::tz::parse_hhmm(end.trim())?,
    })
}

/// Spawns the light auto-log writer and the evaluator.
///
/// Every minute the evaluator checks each active grow's environment
/// and routes out-of-band verdicts to Home Assistant under the opt-in.
/// Rate-limit state is in memory (a restart resets it, which still
/// honours "at most one per hour").
pub fn spawn(db: crate::db::Db, bridge: Arc<HaBridge>) {
    spawn_light_auto_log(db.clone(), Arc::clone(&bridge));
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(minutes(1));
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        let mut last_sent: HashMap<String, Instant> = HashMap::new();
        loop {
            ticker.tick().await;
            if let Err(error) = evaluate(&db, &bridge, &mut last_sent).await {
                warn!("env-alert pass skipped: {error}");
            }
        }
    });
}

/// One evaluation pass; separated from [`spawn`] so tests can drive it
/// with their own rate-limit map.
///
/// # Errors
///
/// Returns a [`crate::db::StoreError`] when the database read fails;
/// notification failures are logged and never abort the pass.
pub async fn evaluate<S: std::hash::BuildHasher>(
    db: &crate::db::Db,
    bridge: &Arc<HaBridge>,
    last_sent: &mut std::collections::HashMap<String, Instant, S>,
) -> Result<(), crate::db::StoreError> {
    let now = Instant::now();
    let bridge_handle = Arc::clone(bridge);
    let pass = db
        .with(move |conn| -> Result<Pass, crate::db::StoreError> {
            let enabled = settings::get(conn, OPT_IN_SETTING)
                .ok()
                .and_then(|value| value.as_bool())
                .unwrap_or(false);
            let tz = settings::get(conn, "display_timezone")
                .ok()
                .and_then(|value| value.as_str().map(str::to_owned))
                .unwrap_or_else(|| {
                    bridge_handle
                        .cached_timezone()
                        .unwrap_or_else(|| leaflog_core::tz::UTC.to_owned())
                });
            let quiet = settings::get(conn, QUIET_HOURS_SETTING)
                .ok()
                .and_then(|value| value.as_str().map(str::to_owned))
                .and_then(|text| parse_quiet_hours(&text));
            let live = bridge_handle.live_now();
            let mut grows = Vec::new();
            for grow in crate::store::grows::list(conn)? {
                if grow.status != leaflog_core::grows::GrowStatus::Active {
                    continue;
                }
                let Ok(snapshot) = crate::api_env::snapshot(conn, &grow.id, &live, &tz) else {
                    continue;
                };
                grows.push((
                    grow.id,
                    grow.name,
                    Verdict {
                        temp_out: snapshot.temp_ok,
                        vpd_out: snapshot.vpd_ok,
                    },
                ));
            }
            Ok(Pass {
                tz,
                enabled,
                quiet,
                grows,
            })
        })
        .await?;
    if !pass.enabled {
        return Ok(());
    }
    // The notification language follows the HA config language
    // (D112); kinds and grow names stay English inside the template.
    let locale = Locale::from_language(bridge.cached_language().as_deref());
    let title = catalog::render(Message::EnvAlertTitle, locale);
    let wall_minutes = leaflog_core::tz::local_wall_minutes_now(&pass.tz);
    for (grow_id, grow_name, verdict) in pass.grows {
        for kind in verdict.kinds() {
            let key = format!("{grow_id}:{kind}");
            if !should_send(last_sent.get(&key).copied(), now, pass.quiet, wall_minutes) {
                continue;
            }
            let message = catalog::render(
                Message::EnvAlertBody {
                    kind,
                    grow_name: &grow_name,
                },
                locale,
            );
            match bridge.notify(&title, &message).await {
                Ok(()) => {
                    last_sent.insert(key, now);
                }
                Err(error) => warn!("env-alert notification skipped: {error}"),
            }
        }
    }
    Ok(())
}

/// Reads the bridge's state changes and logs each fresh transition of
/// a light entity. A reader that fell behind skips the overflow and
/// carries on with the newest changes.
fn spawn_light_auto_log(db: crate::db::Db, bridge: Arc<HaBridge>) {
    tokio::spawn(async move {
        let mut changes = bridge.state_changes();
        let mut last_logged: HashMap<(String, String), Instant> = HashMap::new();
        loop {
            let change = match changes.recv().await {
                Ok(change) => change,
                Err(RecvError::Lagged(_)) => continue,
                Err(RecvError::Closed) => break,
            };
            if !change.entity_id.starts_with("light.") {
                continue;
            }
            let key = (change.entity_id.clone(), change.state.clone());
            let now = Instant::now();
            let fresh = last_logged
                .get(&key)
                .is_none_or(|seen| now.duration_since(*seen) >= LIGHT_LOG_DEBOUNCE);
            if !fresh {
                continue;
            }
            last_logged.insert(key, now);
            let timezone = bridge.cached_timezone();
            let db = db.clone();
            tokio::spawn(async move {
                if let Err(error) = auto_log_light_change(&db, timezone.as_deref(), &change).await {
                    warn!("auto-log skipped: {error}");
                }
            });
        }
    });
}

/// Logs one `lights` entry per grow bound to the entity (spec §4.2),
/// through the one timeline write path (D184). The day counts in the
/// HA timezone, UTC when none is known (spec §2).
///
/// # Errors
///
/// Returns a [`TimelineError`] when the entry has no grow day or the
/// write fails.
async fn auto_log_light_change(
    db: &crate::db::Db,
    timezone: Option<&str>,
    change: &StateChange,
) -> Result<(), TimelineError> {
    let zone = timezone.unwrap_or(leaflog_core::tz::UTC).to_owned();
    let entity_id = change.entity_id.clone();
    let state = change.state.clone();
    db.with_tx(move |tx| {
        let opted_out = settings::get(tx, AUTO_LOG_SETTING)
            .ok()
            .and_then(|value| value.as_bool())
            .is_some_and(|enabled| !enabled);
        if opted_out {
            return Ok(());
        }
        for grow_id in crate::store::sensors::grow_ids_bound_to(tx, &entity_id)? {
            let input = ActionInput {
                plant_ids: Vec::new(),
                occurred_at: crate::db::now_rfc3339(),
                action_type: ActionType::Lights,
                details: ActionDetails::default(),
                notes: Some(format!("auto: light {state}")),
                appearance_tags: Vec::new(),
            };
            input.validate()?;
            crate::timeline::apply(
                tx,
                &TimelineMove::Action {
                    grow_id: &grow_id,
                    input: &input,
                },
                &zone,
            )?;
        }
        Ok(())
    })
    .await
}

#[cfg(test)]
mod tests {
    use leaflog_core::actions::ActionType;

    use super::{QuietHours, Verdict, parse_quiet_hours, should_send};
    use std::time::Duration;
    use tokio::time::Instant;

    fn minutes_ago(count: u64) -> Instant {
        Instant::now() - Duration::from_secs(count * 60)
    }

    #[test]
    fn rate_limit_allows_one_per_hour_per_kind() {
        let now = Instant::now();
        assert!(should_send(None, now, None, None));
        assert!(!should_send(Some(minutes_ago(30)), now, None, None));
        assert!(should_send(Some(minutes_ago(61)), now, None, None));
    }

    #[test]
    fn quiet_hours_block_only_inside_the_window() {
        let night = Some(QuietHours {
            start_minutes: 22 * 60,
            end_minutes: 7 * 60,
        });
        let now = Instant::now();
        assert!(!should_send(None, now, night, Some(23 * 60)));
        assert!(!should_send(None, now, night, Some(2 * 60)));
        assert!(should_send(None, now, night, Some(12 * 60)));
        // Unknown wall clock never blocks.
        assert!(should_send(None, now, night, None));
    }

    #[test]
    fn verdicts_name_their_alert_kinds() {
        let hot_and_dry = Verdict {
            temp_out: Some(false),
            vpd_out: Some(false),
        };
        assert_eq!(hot_and_dry.kinds(), ["temperature", "vpd"]);
        let fine = Verdict {
            temp_out: Some(true),
            vpd_out: None,
        };
        assert!(fine.kinds().is_empty(), "in range or no data: no alert");
        assert_eq!(
            parse_quiet_hours("22:00 - 07:00"),
            Some(QuietHours {
                start_minutes: 1320,
                end_minutes: 420
            })
        );
        assert_eq!(parse_quiet_hours("whenever"), None);
    }

    async fn light_logs(
        db: &crate::db::Db,
        grow_id: &str,
    ) -> Vec<leaflog_core::grows::ActionEntry> {
        let grow_id = grow_id.to_owned();
        db.with(move |conn| -> Result<Vec<_>, crate::db::StoreError> {
            crate::store::actions::list(conn, &grow_id, Some(ActionType::Lights), 10)
        })
        .await
        .unwrap()
    }

    /// A light change logs one entry per grow bound to the light,
    /// and none once the `auto_log_ha_events` setting is off.
    #[tokio::test]
    async fn a_light_change_logs_each_bound_grow_unless_opted_out() {
        use leaflog_core::grows::{GrowInput, GrowStatus, PhotoperiodType, Tolerance};
        use leaflog_core::role::Role;

        use crate::db::Db;
        use crate::ha::StateChange;
        use crate::store::sensors::BindingsInput;

        let db = Db::open_in_memory().unwrap();
        let grow = db
            .with_tx(|tx| -> Result<_, crate::db::StoreError> {
                let grow = crate::store::grows::create(
                    tx,
                    &GrowInput {
                        name: "Kush".to_owned(),
                        feed_schedule_id: None,
                        planned_veg_weeks: None,
                        strain_label: String::new(),
                        photoperiod: PhotoperiodType::default(),
                        heat_tolerance: Tolerance::default(),
                        cold_tolerance: Tolerance::default(),
                        light_tolerance: Tolerance::default(),
                        real_watts: None,
                        dimmable: false,
                        substrate: String::new(),
                        started_on: "2026-11-01".to_owned(),
                        status: GrowStatus::Active,
                        notes: None,
                    },
                )?;
                crate::store::sensors::replace(
                    tx,
                    &grow.id,
                    &BindingsInput {
                        bindings: [(Role::Light.label().to_owned(), "light.grow_led".to_owned())]
                            .into(),
                        light_unavailable_as_off: None,
                        references: std::collections::BTreeMap::new(),
                    },
                )?;
                Ok(grow)
            })
            .await
            .unwrap();
        let change = StateChange {
            entity_id: "light.grow_led".to_owned(),
            state: "on".to_owned(),
        };

        super::auto_log_light_change(&db, Some("Europe/Berlin"), &change)
            .await
            .unwrap();
        let entries = light_logs(&db, &grow.id).await;
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].notes.as_deref(), Some("auto: light on"));

        let other = StateChange {
            entity_id: "light.other".to_owned(),
            state: "on".to_owned(),
        };
        super::auto_log_light_change(&db, None, &other)
            .await
            .unwrap();
        assert_eq!(
            light_logs(&db, &grow.id).await.len(),
            1,
            "unbound: no entry"
        );

        db.with_tx(|tx| -> Result<(), crate::db::StoreError> {
            crate::store::settings::put(tx, super::AUTO_LOG_SETTING, &serde_json::json!(false))
        })
        .await
        .unwrap();
        super::auto_log_light_change(&db, None, &change)
            .await
            .unwrap();
        assert_eq!(
            light_logs(&db, &grow.id).await.len(),
            1,
            "opted out: no entry"
        );
    }
}
