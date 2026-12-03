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
//!
//! Every write that can move these windows goes through [`apply`],
//! which owns the order of the row write, the re-dating, the
//! re-derivation and the schedule re-fit (D184).

use leaflog_core::Phase;
use leaflog_core::actions::ActionType;
use leaflog_core::forecast::{self, Actuals, PhaseWindow};
use leaflog_core::grows::{ActionEntry, ActionInput, Grow, GrowInput};
use rusqlite::{Connection, Transaction};

use crate::db::StoreError;
use crate::store::StoreOrNotFound;
use crate::store::dated_rows::{ACTIONS, PHOTOS};
use crate::store::{self, feeds, grows};

pub use leaflog_core::forecast::phase_at;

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
    Ok(windows_from(grow, &actuals))
}

/// The grow's phase windows from actuals already read: the forecast
/// engine's chain re-anchored on them. The forecast endpoint shares
/// its actuals with the Phase day (D104), so it builds from here too.
#[must_use]
pub fn windows_from(grow: &Grow, actuals: &Actuals) -> Vec<PhaseWindow> {
    forecast::forecast(&forecast::input_for(
        grow.photoperiod,
        grow.planned_veg_weeks,
        *actuals,
    ))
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
    let entries = ACTIONS.rephase(tx, &grow.id, &phase_of)?;
    Ok(entries + PHOTOS.rephase(tx, &grow.id, &phase_of)?)
}

/// One write that can move the timeline, addressed by what it changes.
#[derive(Debug)]
pub enum TimelineMove<'a> {
    /// A new entry of the grow.
    Action {
        /// The grow the entry is logged on.
        grow_id: &'a str,
        /// The entry to store.
        input: &'a ActionInput,
    },
    /// An entry replaced in place.
    EditAction {
        /// The stored entry.
        id: &'a str,
        /// Its new content.
        input: &'a ActionInput,
    },
    /// An entry removed.
    DeleteAction {
        /// The stored entry.
        id: &'a str,
    },
    /// A grow created (`None`) or edited (`Some`).
    Grow {
        /// The stored grow, when editing.
        id: Option<&'a str>,
        /// The grow's new content.
        input: &'a GrowInput,
    },
}

/// What a move left behind.
#[derive(Debug)]
pub enum Outcome {
    /// The created or edited entry, its cached phase final.
    Action(ActionEntry),
    /// The entry is gone.
    Deleted,
    /// The created or edited grow.
    Grow(Grow),
}

/// Why a timeline move failed.
#[derive(Debug, thiserror::Error)]
pub enum TimelineError {
    /// A timestamp or start date has no grow day in the zone.
    #[error("invalid occurred_at or started_on date")]
    InvalidTimestamp,
    /// The grow or entry input broke a rule of its type (D191).
    #[error(transparent)]
    Input(#[from] leaflog_core::grows::InputError),
    /// The grow, entry or schedule is missing, or storage failed.
    #[error(transparent)]
    Store(#[from] StoreOrNotFound),
}

impl From<StoreError> for TimelineError {
    fn from(error: StoreError) -> Self {
        Self::Store(error.into())
    }
}

/// Applies one move in the caller's transaction, owning its
/// order (D184).
///
/// The row is written, a changed start date re-dates every dated row,
/// the cached phases are re-derived from the windows that remain and
/// the Fitted schedule re-fits against them — all together or not at
/// all.
///
/// # Errors
///
/// Returns [`TimelineError::InvalidTimestamp`] when `occurred_at` has
/// no grow day, and [`TimelineError::Store`] when the grow, the entry
/// or the schedule is missing or storage fails.
pub fn apply(
    tx: &Transaction<'_>,
    movement: &TimelineMove<'_>,
    timezone: &str,
) -> Result<Outcome, TimelineError> {
    match movement {
        TimelineMove::Action { grow_id, input } => {
            Ok(Outcome::Action(log_entry(tx, grow_id, input, timezone)?))
        }
        TimelineMove::EditAction { id, input } => {
            Ok(Outcome::Action(replace_entry(tx, id, input, timezone)?))
        }
        TimelineMove::DeleteAction { id } => Ok(remove_entry(tx, id)?),
        TimelineMove::Grow { id, input } => Ok(Outcome::Grow(save_grow(tx, *id, input, timezone)?)),
    }
}

/// Logs an entry: a Germination pick first re-anchors the grow (D098),
/// the row takes the phase its day is in, and a moving type re-derives
/// the cache and re-fits the schedule, this row's own phase included.
fn log_entry(
    tx: &Transaction<'_>,
    grow_id: &str,
    input: &ActionInput,
    timezone: &str,
) -> Result<ActionEntry, TimelineError> {
    if input.action_type == ActionType::PhaseChange
        && input.details.target_phase == Some(Phase::Germination)
    {
        let started_on =
            local_date(&input.occurred_at, timezone).ok_or(TimelineError::InvalidTimestamp)?;
        grows::set_started_on(tx, grow_id, &started_on)?;
        ACTIONS.redate(tx, grow_id, &|occurred| {
            grow_day(&started_on, occurred, timezone)
        })?;
        PHOTOS.redate(tx, grow_id, &|captured| {
            grow_day(&started_on, captured, timezone)
        })?;
    }
    let grow = grows::get(tx, grow_id)?;
    let (day, provisional) = day_and_phase(tx, &grow, &input.occurred_at, timezone)?;
    let entry = store::actions::from_input(grow_id, input, provisional, day);
    store::actions::create(tx, &entry)?;
    if moves_timeline(input.action_type) {
        rederive_and_fit(tx, &grow)?;
        return Ok(store::actions::get(tx, &entry.id)?);
    }
    Ok(entry)
}

/// Replaces an entry. The row's old type counts as much as its new
/// one: moving a flip to another day, or retyping it away, re-anchors
/// the windows like typing one in.
fn replace_entry(
    tx: &Transaction<'_>,
    id: &str,
    input: &ActionInput,
    timezone: &str,
) -> Result<ActionEntry, TimelineError> {
    let existing = store::actions::get(tx, id)?;
    let grow = grows::get(tx, &existing.grow_id)?;
    let (day, provisional) = day_and_phase(tx, &grow, &input.occurred_at, timezone)?;
    let entry = store::actions::update(tx, id, input, provisional, day)?;
    if moves_timeline(input.action_type) || moves_timeline(existing.action_type) {
        rederive_and_fit(tx, &grow)?;
        return Ok(store::actions::get(tx, id)?);
    }
    Ok(entry)
}

/// Removes an entry; a moving type re-derives the cache and re-fits
/// the schedule, an open-ended forecast clearing a stale plan (D145).
fn remove_entry(tx: &Transaction<'_>, id: &str) -> Result<Outcome, TimelineError> {
    let entry = store::actions::get(tx, id)?;
    store::actions::delete(tx, id)?;
    if moves_timeline(entry.action_type) {
        let grow = grows::get(tx, &entry.grow_id)?;
        rederive_and_fit(tx, &grow)?;
    }
    Ok(Outcome::Deleted)
}

/// Creates or edits a grow: a changed start date re-dates every dated
/// row, and the windows a new photoperiod, veg plan or schedule
/// produce re-derive the cache and re-fit the plan.
fn save_grow(
    tx: &Transaction<'_>,
    id: Option<&str>,
    input: &GrowInput,
    timezone: &str,
) -> Result<Grow, TimelineError> {
    let before = id.map(|id| grows::get(tx, id)).transpose()?;
    let grow = match id {
        Some(id) => grows::update(tx, id, input)?,
        None => grows::create(tx, input)?,
    };
    if before.is_some_and(|before| before.started_on != grow.started_on) {
        ACTIONS.redate(tx, &grow.id, &|occurred| {
            grow_day(&grow.started_on, occurred, timezone)
        })?;
        PHOTOS.redate(tx, &grow.id, &|captured| {
            grow_day(&grow.started_on, captured, timezone)
        })?;
    }
    rederive_and_fit(tx, &grow)?;
    Ok(grow)
}

/// The grow day of `occurred_at` and the phase that day is in before
/// the row itself can move anything.
fn day_and_phase(
    tx: &Transaction<'_>,
    grow: &Grow,
    occurred_at: &str,
    timezone: &str,
) -> Result<(u16, Phase), TimelineError> {
    let day =
        grow_day(&grow.started_on, occurred_at, timezone).ok_or(TimelineError::InvalidTimestamp)?;
    Ok((day, phase_on_day(tx, grow, day)?))
}

/// A moved timeline: every cached phase follows the new windows and
/// the Fitted schedule re-fits against them (D171, D145).
fn rederive_and_fit(tx: &Transaction<'_>, grow: &Grow) -> Result<(), TimelineError> {
    rederive_phases(tx, grow)?;
    feeds::fit_or_clear(tx, &grow.id)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{grow_day_utc, local_date_utc};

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
}
