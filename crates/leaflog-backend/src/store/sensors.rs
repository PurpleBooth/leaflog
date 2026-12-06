//! Sensor binding and snapshot persistence (spec §4.2, M4).

use std::collections::BTreeMap;

use leaflog_core::role::Role;
use rusqlite::{Connection, Transaction, params};

use crate::db::{StoreError, new_id, now_rfc3339};

/// A grow's bindings: role → entity id.
pub type Bindings = BTreeMap<String, String>;

/// Which of a role's two bindings a row belongs to: the in-tent
/// sensor or its Reference reading (D196).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    /// The in-tent sensor a role charts as its main series.
    Tent,
    /// The same quantity outside the tent, charted beside it.
    Reference,
}

impl Scope {
    /// The stored column value.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Tent => "tent",
            Self::Reference => "reference",
        }
    }

    /// The scope a stored column value names; anything else reads as
    /// the tent scope every pre-V24 row carries.
    #[must_use]
    pub fn from_label(label: &str) -> Self {
        match label {
            "reference" => Self::Reference,
            _ => Self::Tent,
        }
    }
}

/// Payload to replace a grow's bindings.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct BindingsInput {
    /// Role → Home Assistant entity id; roles not present are unbound.
    pub bindings: Bindings,
    /// The grow's dead-light stance (spec §4.1, D159), when the
    /// request carries it. `None` (or an absent field) leaves the
    /// stored stance untouched, so a picker-only save never clobbers
    /// a toggle's write.
    #[serde(default)]
    pub light_unavailable_as_off: Option<bool>,
    /// Role → reference entity id; roles not present have no Reference
    /// reading. Absent on older clients, which clears nothing.
    #[serde(default)]
    pub references: Bindings,
}

/// Replaces a grow's bindings and reference bindings wholesale in the
/// caller's transaction.
///
/// # Errors
///
/// Returns a [`StoreError`] on SQLite failures or unknown roles.
pub fn replace(
    tx: &Transaction<'_>,
    grow_id: &str,
    input: &BindingsInput,
) -> Result<(), StoreError> {
    for role in input.bindings.keys() {
        if Role::from_label(role).is_none_or(|role| !Role::BINDABLE.contains(&role)) {
            return Err(StoreError::Sqlite(rusqlite::Error::InvalidParameterName(
                format!("unknown binding role {role}"),
            )));
        }
    }
    tx.execute(
        "DELETE FROM sensor_binding WHERE grow_id = ?1",
        params![grow_id],
    )?;
    for (scope, bindings) in [
        (Scope::Tent, &input.bindings),
        (Scope::Reference, &input.references),
    ] {
        for (role, entity_id) in bindings {
            tx.execute(
                "INSERT INTO sensor_binding (grow_id, scope, role, entity_id, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![grow_id, scope.label(), role, entity_id, now_rfc3339()],
            )?;
        }
    }
    Ok(())
}

/// Reads a grow's in-tent bindings.
///
/// # Errors
///
/// Returns a [`StoreError`] on SQLite failures.
pub fn list(conn: &Connection, grow_id: &str) -> Result<Bindings, StoreError> {
    list_scope(conn, grow_id, Scope::Tent)
}

/// Reads a grow's reference bindings.
///
/// # Errors
///
/// Returns a [`StoreError`] on SQLite failures.
pub fn list_references(conn: &Connection, grow_id: &str) -> Result<Bindings, StoreError> {
    list_scope(conn, grow_id, Scope::Reference)
}

fn list_scope(conn: &Connection, grow_id: &str, scope: Scope) -> Result<Bindings, StoreError> {
    let mut stmt = conn
        .prepare("SELECT role, entity_id FROM sensor_binding WHERE grow_id = ?1 AND scope = ?2")?;
    let rows = stmt.query_map(params![grow_id, scope.label()], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;
    let mut map = Bindings::new();
    for row in rows {
        let (role, entity_id) = row?;
        map.insert(role, entity_id);
    }
    Ok(map)
}

/// The union of entity ids bound by any grow (the WS track set).
///
/// # Errors
///
/// Returns a [`StoreError`] on SQLite failures.
pub fn all_bound_entities(conn: &Connection) -> Result<Vec<String>, StoreError> {
    let mut stmt =
        conn.prepare("SELECT DISTINCT entity_id FROM sensor_binding ORDER BY entity_id")?;
    let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(StoreError::from)
}

/// Every grow whose in-tent binding is `entity_id` (for auto-log
/// fan-out; a reference reading never logs).
///
/// # Errors
///
/// Returns a [`StoreError`] on SQLite failures.
pub fn grow_ids_bound_to(conn: &Connection, entity_id: &str) -> Result<Vec<String>, StoreError> {
    let mut stmt =
        conn.prepare("SELECT grow_id FROM sensor_binding WHERE entity_id = ?1 AND scope = 'tent'")?;
    let rows = stmt.query_map(params![entity_id], |row| row.get::<_, String>(0))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(StoreError::from)
}

/// One captured sensor value attached to a log entry.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct SensorSnapshot {
    /// ULID.
    pub id: String,
    /// The captured role.
    pub role: String,
    /// The entity it came from.
    pub entity_id: String,
    /// The binding the reading came from: the tent sensor or its
    /// reference.
    pub scope: Scope,
    /// The state at capture time, normalized to Celsius for temperature.
    pub state: String,
    /// Unit of the stored value, absent for older snapshots.
    pub unit: Option<String>,
    /// Capture time, RFC 3339 UTC.
    pub captured_at: String,
}

/// Writes one snapshot row.
///
/// # Errors
///
/// Returns a [`StoreError`] on SQLite failures.
pub fn snapshot(
    conn: &Connection,
    action_log_id: &str,
    role: &str,
    entity_id: &str,
    state: &str,
) -> Result<(), StoreError> {
    snapshot_with_unit(conn, action_log_id, role, entity_id, state, None)
}

/// Writes a snapshot with the HA unit recorded at capture time.
///
/// # Errors
///
/// Returns a [`StoreError`] on SQLite failures.
pub fn snapshot_with_unit(
    conn: &Connection,
    action_log_id: &str,
    role: &str,
    entity_id: &str,
    state: &str,
    unit: Option<&str>,
) -> Result<(), StoreError> {
    snapshot_with_unit_at(
        conn,
        action_log_id,
        role,
        entity_id,
        state,
        &now_rfc3339(),
        unit,
    )
}

/// Writes a snapshot with a given capture time (seeds and tests; live
/// captures go through [`snapshot_with_unit`]).
///
/// # Errors
///
/// Returns a [`StoreError`] on SQLite failures.
pub fn snapshot_with_unit_at(
    conn: &Connection,
    action_log_id: &str,
    role: &str,
    entity_id: &str,
    state: &str,
    captured_at: &str,
    unit: Option<&str>,
) -> Result<(), StoreError> {
    insert_snapshot(
        conn,
        action_log_id,
        Scope::Tent,
        role,
        entity_id,
        state,
        captured_at,
        unit,
    )
}

/// Writes a reference reading's snapshot row (D196).
///
/// # Errors
///
/// Returns a [`StoreError`] on SQLite failures.
pub fn snapshot_reference_with_unit(
    conn: &Connection,
    action_log_id: &str,
    role: &str,
    entity_id: &str,
    state: &str,
    unit: Option<&str>,
) -> Result<(), StoreError> {
    insert_snapshot(
        conn,
        action_log_id,
        Scope::Reference,
        role,
        entity_id,
        state,
        &now_rfc3339(),
        unit,
    )
}

#[allow(clippy::too_many_arguments)]
// a flat 8-column INSERT mapping, not a discoverable parameter object
fn insert_snapshot(
    conn: &Connection,
    action_log_id: &str,
    scope: Scope,
    role: &str,
    entity_id: &str,
    state: &str,
    captured_at: &str,
    unit: Option<&str>,
) -> Result<(), StoreError> {
    conn.execute(
        "INSERT INTO sensor_snapshot
             (id, action_log_id, scope, role, entity_id, state, captured_at, unit)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            new_id(),
            action_log_id,
            scope.label(),
            role,
            entity_id,
            state,
            captured_at,
            unit
        ],
    )?;
    Ok(())
}

/// Reads a log entry's snapshots.
///
/// # Errors
///
/// Returns a [`StoreError`] on SQLite failures.
pub fn snapshots_for(
    conn: &Connection,
    action_log_id: &str,
) -> Result<Vec<SensorSnapshot>, StoreError> {
    let mut stmt = conn.prepare(
        "SELECT id, role, entity_id, scope, state, captured_at, unit
         FROM sensor_snapshot WHERE action_log_id = ?1 ORDER BY role",
    )?;
    let rows = stmt.query_map(params![action_log_id], map_snapshot_row)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(StoreError::from)
}

/// Reads a grow's snapshots for one role across all its log entries,
/// chronological by capture time.
///
/// Snapshot rows hang off log entries, not grows, so the read joins
/// through `action_log` (this is the Leaflog-native half of the
/// history chart).
///
/// # Errors
///
/// Returns a [`StoreError`] on SQLite failures.
pub fn snapshots_for_role(
    conn: &Connection,
    grow_id: &str,
    role: &str,
) -> Result<Vec<SensorSnapshot>, StoreError> {
    snapshots(conn, grow_id, role, Scope::Tent, None)
}

/// The role's reference snapshots across the grow's log entries — the
/// history chart's Reference reading (D196).
///
/// # Errors
///
/// Returns a [`StoreError`] on SQLite failures.
pub fn reference_snapshots_for_role(
    conn: &Connection,
    grow_id: &str,
    role: &str,
) -> Result<Vec<SensorSnapshot>, StoreError> {
    snapshots(conn, grow_id, role, Scope::Reference, None)
}

/// Lists a role's snapshots captured within a half-open `[from, to)`
/// interval of RFC 3339 timestamps — the page window of the story.
///
/// # Errors
///
/// Returns a [`StoreError`] on SQLite failures.
pub fn snapshots_for_role_between(
    conn: &Connection,
    grow_id: &str,
    role: &str,
    from: &str,
    to: &str,
) -> Result<Vec<SensorSnapshot>, StoreError> {
    snapshots(conn, grow_id, role, Scope::Tent, Some((from, to)))
}

/// The most recent snapshot of a role, if the grow logged any.
///
/// # Errors
///
/// Returns a [`StoreError`] on SQLite failures.
pub fn latest_snapshot_for_role(
    conn: &Connection,
    grow_id: &str,
    role: &str,
) -> Result<Option<SensorSnapshot>, StoreError> {
    let mut stmt = conn.prepare(
        "SELECT ss.id, ss.role, ss.entity_id, ss.scope, ss.state, ss.captured_at, ss.unit
         FROM sensor_snapshot AS ss
         JOIN action_log AS al ON al.id = ss.action_log_id
         WHERE al.grow_id = ?1 AND ss.role = ?2 AND ss.scope = ?3
         ORDER BY ss.captured_at DESC
         LIMIT 1",
    )?;
    let mut rows = stmt.query_map(
        params![grow_id, role, Scope::Tent.label()],
        map_snapshot_row,
    )?;
    rows.next().transpose().map_err(StoreError::from)
}

/// `window` narrows the capture time; `None` reads the whole grow.
fn snapshots(
    conn: &Connection,
    grow_id: &str,
    role: &str,
    scope: Scope,
    window: Option<(&str, &str)>,
) -> Result<Vec<SensorSnapshot>, StoreError> {
    let mut stmt = conn.prepare(
        "SELECT ss.id, ss.role, ss.entity_id, ss.scope, ss.state, ss.captured_at, ss.unit
         FROM sensor_snapshot AS ss
         JOIN action_log AS al ON al.id = ss.action_log_id
         WHERE al.grow_id = ?1 AND ss.role = ?2 AND ss.scope = ?5
           AND (?3 IS NULL OR (ss.captured_at >= ?3 AND ss.captured_at < ?4))
         ORDER BY ss.captured_at",
    )?;
    let rows = stmt.query_map(
        params![
            grow_id,
            role,
            window.map(|w| w.0),
            window.map(|w| w.1),
            scope.label()
        ],
        map_snapshot_row,
    )?;
    rows.collect::<Result<Vec<_>, rusqlite::Error>>()
        .map_err(StoreError::from)
}

/// Maps one `sensor_snapshot` row of the joined queries above.
fn map_snapshot_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<SensorSnapshot> {
    Ok(SensorSnapshot {
        id: row.get("id")?,
        role: row.get("role")?,
        entity_id: row.get("entity_id")?,
        scope: Scope::from_label(&row.get::<_, String>("scope")?),
        state: row.get("state")?,
        unit: row.get("unit")?,
        captured_at: row.get("captured_at")?,
    })
}
