//! The grow timeline: the grow day and local calendar date of an
//! instant, and the phase a grow is in on a grow day (D171).
//!
//! Phase resolution is the forecast engine's (D073): the logged
//! actuals — a Flip or Harvest pins its boundary, the latest
//! Phase-change pin per boundary fills the rest — re-anchor the
//! engine's windows, and a day's phase is the phase of the window
//! containing it. The header chip, the Gantt, the Fitted schedule and
//! the cached `phase` column of every entry and photo all read these
//! windows.

use leaflog_core::Phase;
use leaflog_core::actions::ActionType;
use leaflog_core::forecast::{self, Actuals, PhaseWindow};
use leaflog_core::grows::Grow;
use rusqlite::{Connection, Transaction};

use crate::db::StoreError;
use crate::store;

/// The grow day of an instant in `tz` (local calendar days,
/// DST-safe), falling back to UTC date math when the zone does not
/// resolve. Invalid dates return `None` (the caller's 400).
#[must_use]
pub fn grow_day(started_on: &str, occurred_at: &str, tz: &str) -> Option<u16> {
    leaflog_core::tz::day_number_local(started_on, occurred_at, tz)
        .or_else(|| grow_day_utc(started_on, occurred_at))
}

/// The local calendar date (`YYYY-MM-DD`) of an instant in `tz`, the
/// Germination pick's new start-date anchor (ticket 04); same UTC
/// fallback as [`grow_day`]. Invalid timestamps return `None`.
#[must_use]
pub fn local_date(occurred_at: &str, tz: &str) -> Option<String> {
    leaflog_core::tz::local_date(occurred_at, tz).or_else(|| local_date_utc(occurred_at))
}

/// Parses an RFC 3339 timestamp — the shared first step of the UTC
/// fallbacks (log `occurred_at` payloads are RFC 3339 strings).
fn utc_instant_of(occurred_at: &str) -> Option<time::OffsetDateTime> {
    time::OffsetDateTime::parse(occurred_at, &time::format_description::well_known::Rfc3339).ok()
}

/// The UTC calendar date of an instant — the fallback anchor for
/// unknown zones.
fn local_date_utc(occurred_at: &str) -> Option<String> {
    let stamp = utc_instant_of(occurred_at)?;
    stamp
        .date()
        .format(&time::macros::format_description!("[year]-[month]-[day]"))
        .ok()
}

/// Plain UTC date math — the fallback for unknown zones. Day numbers
/// never go negative: an instant before the start date floors at 0.
pub(crate) fn grow_day_utc(started_on: &str, occurred_at: &str) -> Option<u16> {
    let start = time::Date::parse(
        started_on,
        &time::macros::format_description!("[year]-[month]-[day]"),
    )
    .ok()?;
    let occurred = utc_instant_of(occurred_at)?;
    u16::try_from((occurred.date() - start).whole_days().max(0)).ok()
}

/// The forecast actuals for a grow (D073). Canonical events win their
/// boundary: a logged flip or harvest always pins it. Phase-change
/// pins fill the remaining boundaries; the latest pin per boundary
/// wins (the store resolves that).
///
/// # Errors
///
/// Returns a [`StoreError`] on SQLite failures.
pub(crate) fn forecast_actuals(conn: &Connection, grow_id: &str) -> Result<Actuals, StoreError> {
    let flip = store::actions::first_event_day(conn, grow_id, ActionType::Flip, u16::MAX)?;
    let harvest = store::actions::first_event_day(conn, grow_id, ActionType::Harvest, u16::MAX)?;
    let trichome =
        store::actions::first_event_day(conn, grow_id, ActionType::TrichomeCheck, u16::MAX)?;
    let pin_day = |phase: Phase| -> Result<Option<i64>, StoreError> {
        Ok(store::actions::latest_phase_change_day(conn, grow_id, phase.label())?.map(i64::from))
    };
    let flip_day_i = flip.map(i64::from);
    let drying_pin = pin_day(Phase::Drying)?;

    Ok(Actuals {
        flip_day: flip_day_i,
        // A Harvest ends flower; a Phase-change into drying fills in
        // when no Harvest was logged.
        harvest_day: harvest.map(i64::from).or(drying_pin),
        trichome_check_day: trichome.map(i64::from),
        germinated: false,
        germination_start: pin_day(Phase::Germination)?,
        seedling_start: pin_day(Phase::Seedling)?,
        vegetative_start: pin_day(Phase::Vegetative)?,
        // The flower boundary: the latest Flowering pin, or the flip
        // when no pick exists (an auto grower may log the Flip chip).
        flower_start: pin_day(Phase::Flower)?.or(flip_day_i),
        curing_start: pin_day(Phase::Curing)?,
    })
}

/// The grow's phase windows: its logged actuals re-anchor the
/// forecast engine's default chain.
///
/// # Errors
///
/// Returns a [`StoreError`] on SQLite failures.
pub fn windows(conn: &Connection, grow: &Grow) -> Result<Vec<PhaseWindow>, StoreError> {
    let actuals = forecast_actuals(conn, &grow.id)?;
    Ok(forecast::forecast(&forecast::input_for(
        grow.photoperiod,
        grow.planned_veg_weeks,
        actuals,
    )))
}

/// The phase whose window contains `day`: the last window starting at
/// or before it wins, Germination as the fallback.
#[must_use]
pub fn phase_at(windows: &[PhaseWindow], day: i64) -> Phase {
    windows
        .iter()
        .rev()
        .find(|window| window.likely_start <= day)
        .map_or(Phase::Germination, |window| window.phase)
}

/// The phase the grow is in on a grow day — the one rule behind every
/// stored `phase` column (D171).
///
/// # Errors
///
/// Returns a [`StoreError`] on SQLite failures.
pub fn phase_on_day(conn: &Connection, grow: &Grow, day: u16) -> Result<Phase, StoreError> {
    Ok(phase_at(&windows(conn, grow)?, i64::from(day)))
}

/// Whether a write of this action type moves the timeline (ADR 0004):
/// a flip, harvest or phase pin re-anchors the forecast windows, so
/// the Fitted schedule re-fits and every cached phase is re-derived.
#[must_use]
pub const fn moves_timeline(action_type: ActionType) -> bool {
    matches!(
        action_type,
        ActionType::Flip | ActionType::PhaseChange | ActionType::Harvest
    )
}

/// Re-derives the cached `phase` of every entry and photo of the grow
/// from the windows, in the caller's transaction. Returns the number
/// of rows rewritten.
///
/// # Errors
///
/// Returns a [`StoreError`] on SQLite failures.
pub fn rederive_phases(tx: &Transaction<'_>, grow: &Grow) -> Result<usize, StoreError> {
    let windows = windows(tx, grow)?;
    let phase_of = |day: u16| phase_at(&windows, i64::from(day));
    let entries = store::actions::rephase(tx, &grow.id, &phase_of)?;
    Ok(entries + store::photos::rephase(tx, &grow.id, &phase_of)?)
}

#[cfg(test)]
mod tests {
    use super::{grow_day_utc, local_date_utc, phase_at};
    use leaflog_core::Phase;
    use leaflog_core::forecast::{Actuals, ForecastInput, PhaseDefaults, forecast};
    use leaflog_core::grows::PhotoperiodType;

    #[test]
    fn the_utc_fallbacks_reject_invalid_input() {
        assert_eq!(local_date_utc("not-a-timestamp"), None);
        assert_eq!(grow_day_utc("2026-03-01", "also-bad"), None);
        assert_eq!(grow_day_utc("not-a-date", "2026-03-05T00:00:00Z"), None);
    }

    #[test]
    fn the_utc_fallbacks_compute_in_utc() {
        assert_eq!(
            local_date_utc("2026-03-05T23:30:00+00:00").as_deref(),
            Some("2026-03-05")
        );
        assert_eq!(
            grow_day_utc("2026-03-01", "2026-03-05T23:30:00+00:00"),
            Some(4)
        );
        // Day numbers never go negative: an occurred_at before the
        // start date floors at day 0.
        assert_eq!(
            grow_day_utc("2026-03-10", "2026-03-05T23:30:00+00:00"),
            Some(0)
        );
    }

    #[test]
    fn phase_at_walks_the_windows() {
        let input = ForecastInput {
            photoperiod: PhotoperiodType::Photoperiod,
            planned_veg_weeks: Some(4),
            auto_total_days: None,
            flower_days_override: None,
            defaults: PhaseDefaults::default(),
            actuals: Actuals::default(),
        };
        let windows = forecast(&input);
        // Germ 3–10 (likely 6): the boundary day belongs to the next
        // phase.
        assert_eq!(phase_at(&windows, 0), Phase::Germination);
        assert_eq!(phase_at(&windows, 5), Phase::Germination);
        assert_eq!(phase_at(&windows, 6), Phase::Seedling);
        assert_eq!(phase_at(&windows, 22), Phase::Seedling);
        assert_eq!(phase_at(&windows, 23), Phase::Vegetative);
        assert_eq!(phase_at(&windows, 51), Phase::Flower);
        assert_eq!(phase_at(&windows, 500), Phase::Curing);
    }
}
