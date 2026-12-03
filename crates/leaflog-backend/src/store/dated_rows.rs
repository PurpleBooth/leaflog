//! The dated rows of a grow — the action log and the photos — share
//! one shape: a grow, a timestamp, a cached grow day and phase. One
//! descriptor re-dates and re-derives both, so the timeline's rules
//! are written once (D185).

use leaflog_core::Phase;
use rusqlite::{Connection, Row, Transaction, params};

use crate::db::{StoreError, now_rfc3339};

/// A dated-row table: its name, its timestamp column and the columns
/// a full read selects.
#[derive(Debug, Clone, Copy)]
pub struct DatedRows {
    table: &'static str,
    stamp: &'static str,
    columns: &'static str,
}

/// The action log.
pub const ACTIONS: DatedRows = DatedRows {
    table: "action_log",
    stamp: "occurred_at",
    columns: "action_log.*",
};

/// The photo table, with its plant links grouped per row.
pub const PHOTOS: DatedRows = DatedRows {
    table: "photo",
    stamp: "captured_at",
    columns: "photo.*, (SELECT json_group_array(plant_id) FROM photo_plant
         WHERE photo_id = photo.id) AS plant_ids",
};

impl DatedRows {
    /// Re-dates every row of `grow_id` under `day_of`, which maps a
    /// stored timestamp to its grow day under a new anchor; an
    /// unmappable timestamp aborts before any row moves. Returns the
    /// number of rows moved.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError::Unparsable`] when a stored timestamp does
    /// not map, and SQLite failures as-is.
    pub fn redate(
        self,
        tx: &Transaction<'_>,
        grow_id: &str,
        day_of: &dyn Fn(&str) -> Option<u16>,
    ) -> Result<usize, StoreError> {
        let rows: Vec<(String, String)> = tx
            .prepare(&format!(
                "SELECT id, {stamp} FROM {table} WHERE grow_id = ?1",
                stamp = self.stamp,
                table = self.table
            ))?
            .query_map(params![grow_id], |row| {
                Ok((row.get::<_, String>("id")?, row.get::<_, String>(1)?))
            })?
            .collect::<Result<_, _>>()?;
        let redated = rows
            .into_iter()
            .map(|(row_id, occurred_at)| {
                day_of(&occurred_at)
                    .map(|day| (row_id, day))
                    .ok_or_else(|| StoreError::Unparsable(occurred_at))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let stamp = now_rfc3339();
        let mut moved = 0;
        for (row_id, day) in redated {
            tx.execute(
                &format!(
                    "UPDATE {table} SET grow_day = ?2, updated_at = ?3 WHERE id = ?1",
                    table = self.table
                ),
                params![row_id, i64::from(day), stamp],
            )?;
            moved += 1;
        }
        Ok(moved)
    }

    /// Rewrites the cached `phase` of every row of `grow_id` from the
    /// grow day the row carries, under `phase_of`. Returns the number
    /// of rows rewritten.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] on SQLite failures.
    pub fn rephase(
        self,
        tx: &Transaction<'_>,
        grow_id: &str,
        phase_of: &dyn Fn(u16) -> Phase,
    ) -> Result<usize, StoreError> {
        let rows: Vec<(String, u16)> = tx
            .prepare(&format!(
                "SELECT id, grow_day FROM {table} WHERE grow_id = ?1",
                table = self.table
            ))?
            .query_map(params![grow_id], |row| {
                Ok((row.get::<_, String>("id")?, row.get::<_, u16>("grow_day")?))
            })?
            .collect::<Result<_, _>>()?;
        let mut rewritten = 0;
        for (row_id, day) in rows {
            tx.execute(
                &format!(
                    "UPDATE {table} SET phase = ?2 WHERE id = ?1",
                    table = self.table
                ),
                params![row_id, phase_of(day).label()],
            )?;
            rewritten += 1;
        }
        Ok(rewritten)
    }

    /// The oldest timestamp of the grow (`MIN(stamp)`), or `None`
    /// when it has no rows.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] on SQLite failures.
    pub fn earliest_timestamp(
        self,
        conn: &Connection,
        grow_id: &str,
    ) -> Result<Option<String>, StoreError> {
        Ok(conn.query_row(
            &format!(
                "SELECT MIN({stamp}) FROM {table} WHERE grow_id = ?1",
                stamp = self.stamp,
                table = self.table
            ),
            params![grow_id],
            |row| row.get(0),
        )?)
    }

    /// Lists the grow's rows whose timestamp falls in the half-open
    /// UTC interval `[from, to)`, newest first, each mapped by `map`.
    /// `julianday` keeps microseconds at best, so the SQL window keeps
    /// a second of slack and the exact check stays in Rust; a stamp
    /// SQLite cannot parse is dropped by the window.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] on SQLite failures.
    pub fn list_in_interval<T>(
        self,
        conn: &Connection,
        grow_id: &str,
        from: jiff::Timestamp,
        to: jiff::Timestamp,
        map: fn(&Row<'_>) -> Result<T, rusqlite::Error>,
    ) -> Result<Vec<T>, StoreError> {
        let mut stmt = conn.prepare(&format!(
            "SELECT {columns} FROM {table}
             WHERE grow_id = ?1
               AND julianday({stamp}) >= julianday(?2)
               AND julianday({stamp}) < julianday(?3) + 1.0 / 86400.0
             ORDER BY {stamp} DESC, created_at DESC",
            columns = self.columns,
            table = self.table,
            stamp = self.stamp
        ))?;
        let rows = stmt.query_map(params![grow_id, from.to_string(), to.to_string()], |row| {
            let at: String = row.get(self.stamp)?;
            let in_window = at
                .parse::<jiff::Timestamp>()
                .is_ok_and(|at| (from..to).contains(&at));
            Ok(if in_window { Some(map(row)?) } else { None })
        })?;
        Ok(rows
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .flatten()
            .collect())
    }
}
