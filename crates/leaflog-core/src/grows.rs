//! Grow and plant domain types (spec §4.2, §4.5).
//!
//! A grow groups plants, log entries and photos under one strain
//! label and substrate, and carries the photoperiod and tolerance
//! facts the recommendation engines read (D075).

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::Phase;
use crate::actions::{ActionDetails, ActionType};

/// Photoperiod behaviour of a plant (D075): a grow attribute — the
/// recommendation engines read it from the grow, never from a strain
/// record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PhotoperiodType {
    /// Flowers on a 12/12 light schedule change.
    #[default]
    Photoperiod,
    /// Flowers by age, regardless of light schedule.
    Auto,
}

impl PhotoperiodType {
    /// The stable `snake_case` label (database and API representation).
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Photoperiod => "photoperiod",
            Self::Auto => "auto",
        }
    }

    /// Parses a stored label. Returns `None` for labels this build
    /// does not know.
    #[must_use]
    pub fn from_label(label: &str) -> Option<Self> {
        match label {
            "photoperiod" => Some(Self::Photoperiod),
            "auto" => Some(Self::Auto),
            _ => None,
        }
    }
}

/// A three-level environmental tolerance. These shift *alert
/// thresholds* (spec §4.4), never the species rules. A grow attribute
/// (D075): unset parses as [`Tolerance::Average`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tolerance {
    /// More sensitive than average to this stressor.
    Sensitive,
    /// No known deviation from average.
    #[default]
    Average,
    /// Handles this stressor better than average.
    Tolerant,
}

impl Tolerance {
    /// The stable `snake_case` label (database and API representation).
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Sensitive => "sensitive",
            Self::Average => "average",
            Self::Tolerant => "tolerant",
        }
    }

    /// Parses a stored label. Returns `None` for labels this build
    /// does not know.
    #[must_use]
    pub fn from_label(label: &str) -> Option<Self> {
        match label {
            "sensitive" => Some(Self::Sensitive),
            "average" => Some(Self::Average),
            "tolerant" => Some(Self::Tolerant),
            _ => None,
        }
    }
}

/// The known substrates (spec §4.8). Anything else is a user-defined
/// label; the UI offers these three plus a free-text field.
pub const SUBSTRATES: &[&str] = &["soil", "coco", "hydro"];

/// Serde default for `dimmable` (D075): a lamp is dimmable unless the
/// grower says otherwise.
const fn default_true() -> bool {
    true
}

/// Life-cycle status of a grow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GrowStatus {
    /// Currently running.
    #[default]
    Active,
    /// Finished and moved out of the default view.
    Archived,
}

impl GrowStatus {
    /// The stable `snake_case` label (database and API representation).
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Archived => "archived",
        }
    }
}

/// One grow: a run of one or more plants under one strain label in a
/// substrate.
///
/// `Eq` is not derived: `real_watts` is a `f64` (measured wall draw),
/// and floats carry no `Eq`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Grow {
    /// ULID.
    pub id: String,
    /// User-chosen name, for example `NL closet run`.
    pub name: String,
    /// The feed template fitted to this grow (spec §4.6/§4.15); copied
    /// by reference. Absent JSON parses as `None`.
    #[serde(default)]
    pub feed_schedule_id: Option<String>,
    /// Planned vegetative weeks for photoperiods (spec §4.5): the
    /// plan projects the flip until one is logged. Absent JSON parses
    /// as `None`.
    #[serde(default)]
    pub planned_veg_weeks: Option<u8>,
    /// Free-text strain label (D075): what this grow was grown from.
    /// Labels the diary and groups yield history; never a
    /// recommendation input. Absent JSON parses as empty.
    #[serde(default)]
    pub strain_label: String,
    /// Photoperiod behaviour (D075): flowers when light hours drop,
    /// or by age regardless of light. Absent JSON parses as
    /// [`PhotoperiodType::Photoperiod`].
    #[serde(default)]
    pub photoperiod: PhotoperiodType,
    /// Heat tolerance level (D075); shifts the heat alert threshold.
    /// Absent JSON parses as [`Tolerance::Average`].
    #[serde(default)]
    pub heat_tolerance: Tolerance,
    /// Cold tolerance level (D075); shifts the cold alert threshold.
    /// Absent JSON parses as [`Tolerance::Average`].
    #[serde(default)]
    pub cold_tolerance: Tolerance,
    /// Light tolerance level (D075); shifts the light advice.
    /// Absent JSON parses as [`Tolerance::Average`].
    #[serde(default)]
    pub light_tolerance: Tolerance,
    /// The lamp's measured wall watts (D075); `None` = unknown, and the lamp
    /// advisor falls back to its default fixture. Absent JSON parses
    /// as `None`.
    #[serde(default)]
    pub real_watts: Option<f64>,
    /// Whether the lamp's output is dimmable (D075). Absent JSON
    /// parses as `true`.
    #[serde(default = "default_true")]
    pub dimmable: bool,
    /// The grow's Light Cycle override (spec §4.9): lights-on time and
    /// hours-on per lit phase. `None` — or any `None` part inside —
    /// falls back to the cited preset defaults
    /// ([`crate::light_cycle::default_hours_on`]). Absent JSON parses
    /// as `None`.
    #[serde(default)]
    pub light_cycle: Option<crate::light_cycle::LightCycle>,
    /// The grow's dead-light stance (spec §4.1, D159): when `true`,
    /// the bound Light entity's dead HA states (`unavailable` /
    /// `unknown`) read as lights-off at every interpretation site
    /// (observed cycle, charts, corridors, coach) — for hardware
    /// whose radio dies with the light off. The bindings view still
    /// reports the entity's real health. Absent JSON parses as
    /// `false` (today's read: a dead state is no reading).
    #[serde(default)]
    pub light_unavailable_as_off: bool,
    /// Substrate label: one of [`SUBSTRATES`] or a user-defined name.
    pub substrate: String,
    /// Seed/clone start date, `YYYY-MM-DD`. Day numbers count from here.
    pub started_on: String,
    /// Life-cycle status.
    pub status: GrowStatus,
    /// Free-form notes.
    pub notes: Option<String>,
    /// Creation instant, RFC 3339 UTC.
    pub created_at: String,
    /// Last modification instant, RFC 3339 UTC.
    pub updated_at: String,
}

/// Payload to create or replace a grow (`Eq` is not derived, same
/// reason as [`Grow`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GrowInput {
    /// User-chosen name.
    pub name: String,
    /// The fitted feed template, copied by reference (spec §4.6).
    #[serde(default)]
    pub feed_schedule_id: Option<String>,
    /// Planned vegetative weeks for photoperiods (spec §4.5).
    #[serde(default)]
    pub planned_veg_weeks: Option<u8>,
    /// Free-text strain label (D075); empty when unlabelled.
    #[serde(default)]
    pub strain_label: String,
    /// Photoperiod behaviour (D075); defaults to photoperiod.
    #[serde(default)]
    pub photoperiod: PhotoperiodType,
    /// Heat tolerance level (D075); defaults to average.
    #[serde(default)]
    pub heat_tolerance: Tolerance,
    /// Cold tolerance level (D075); defaults to average.
    #[serde(default)]
    pub cold_tolerance: Tolerance,
    /// Light tolerance level (D075); defaults to average.
    #[serde(default)]
    pub light_tolerance: Tolerance,
    /// The lamp's measured wall watts (D075); `None` = unknown.
    #[serde(default)]
    pub real_watts: Option<f64>,
    /// Whether the lamp is dimmable (D075); defaults to `true`.
    #[serde(default = "default_true")]
    pub dimmable: bool,
    /// Substrate label.
    pub substrate: String,
    /// Seed/clone start date, `YYYY-MM-DD`.
    pub started_on: String,
    /// Life-cycle status.
    pub status: GrowStatus,
    /// Free-form notes.
    pub notes: Option<String>,
}

/// Why an input was rejected; the message is the detail the API
/// returns with status 400 (D191).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputError {
    /// `name` is blank.
    NameEmpty,
    /// `started_on` is not a `YYYY-MM-DD` calendar date.
    StartedOn,
    /// `substrate` is blank.
    SubstrateEmpty,
    /// `real_watts` is negative.
    NegativeWatts,
    /// A harvest weight is negative.
    NegativeWeight,
    /// A phase change names no target phase.
    TargetPhase,
    /// `input_ph` is outside 0..=14.
    InputPhRange,
    /// `runoff_ph` is outside 0..=14.
    RunoffPhRange,
    /// A plant the entry applies to is not a plant of the grow.
    ForeignPlant,
}

impl fmt::Display for InputError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::NameEmpty => "name must not be empty",
            Self::StartedOn => "started_on must be YYYY-MM-DD",
            Self::SubstrateEmpty => "substrate must not be empty",
            Self::NegativeWatts => "real_watts must not be negative",
            Self::NegativeWeight => "harvest weights must not be negative",
            Self::TargetPhase => "phase_change requires a target phase",
            Self::InputPhRange => "input_ph out of range",
            Self::RunoffPhRange => "runoff_ph out of range",
            Self::ForeignPlant => "plant does not belong to grow",
        })
    }
}

impl std::error::Error for InputError {}

/// Parses a `YYYY-MM-DD` calendar date (leap-day aware) in that exact
/// shape; a leading sign on the year is taken as the reader it
/// replaces did (D191).
fn parse_calendar_date(text: &str) -> Option<jiff::civil::Date> {
    let (sign, digits) = match text.as_bytes().first()? {
        b'-' => (-1, &text[1..]),
        b'+' => (1, &text[1..]),
        _ => (1, text),
    };
    let bytes = digits.as_bytes();
    let digits_only = |index: usize, byte: u8| index == 4 || index == 7 || byte.is_ascii_digit();
    if bytes.len() != 10
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || !bytes
            .iter()
            .enumerate()
            .all(|(index, byte)| digits_only(index, *byte))
    {
        return None;
    }
    jiff::civil::Date::new(
        sign * digits[0..4].parse::<i16>().ok()?,
        digits[5..7].parse::<i8>().ok()?,
        digits[8..10].parse::<i8>().ok()?,
    )
    .ok()
}

impl GrowInput {
    /// Extracts the create/replace payload from a stored grow.
    ///
    /// Used by the edit path; id and timestamps are intentionally
    /// dropped.
    #[must_use]
    pub fn from_grow(grow: &Grow) -> Self {
        Self {
            name: grow.name.clone(),
            feed_schedule_id: grow.feed_schedule_id.clone(),
            planned_veg_weeks: grow.planned_veg_weeks,
            strain_label: grow.strain_label.clone(),
            photoperiod: grow.photoperiod,
            heat_tolerance: grow.heat_tolerance,
            cold_tolerance: grow.cold_tolerance,
            light_tolerance: grow.light_tolerance,
            real_watts: grow.real_watts,
            dimmable: grow.dimmable,
            substrate: grow.substrate.clone(),
            started_on: grow.started_on.clone(),
            status: grow.status,
            notes: grow.notes.clone(),
        }
    }

    /// Checks the payload the way the API does, reporting the first
    /// broken rule: a blank name, a `started_on` that is not a
    /// `YYYY-MM-DD` calendar date, a blank substrate, a negative
    /// `real_watts`.
    ///
    /// # Errors
    ///
    /// [`InputError`] for the first broken rule.
    pub fn validate(&self) -> Result<(), InputError> {
        if self.name.trim().is_empty() {
            return Err(InputError::NameEmpty);
        }
        if parse_calendar_date(&self.started_on).is_none() {
            return Err(InputError::StartedOn);
        }
        if self.substrate.trim().is_empty() {
            return Err(InputError::SubstrateEmpty);
        }
        if self.real_watts.is_some_and(|watts| watts < 0.0) {
            return Err(InputError::NegativeWatts);
        }
        Ok(())
    }
}

/// One plant inside a grow. Strain and timeline come from the grow.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Plant {
    /// ULID.
    pub id: String,
    /// Owning grow ULID.
    pub grow_id: String,
    /// User-chosen name, for example `NL #1`.
    pub name: String,
    /// Harvest wet weight in grams (spec §4.14); `None` = not weighed.
    #[serde(default)]
    pub wet_g: Option<f64>,
    /// Harvest dry weight in grams; `None` = not weighed.
    #[serde(default)]
    pub dry_g: Option<f64>,
    /// Harvest trimmed weight in grams; `None` = not weighed.
    #[serde(default)]
    pub trimmed_g: Option<f64>,
    /// Creation instant, RFC 3339 UTC.
    pub created_at: String,
    /// Last modification instant, RFC 3339 UTC.
    pub updated_at: String,
}

/// Payload to create a plant.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlantInput {
    /// User-chosen name.
    pub name: String,
    /// Harvest weights in grams (spec §4.14); `None` on plain plants.
    #[serde(default)]
    pub wet_g: Option<f64>,
    /// Harvest dry weight in grams.
    #[serde(default)]
    pub dry_g: Option<f64>,
    /// Harvest trimmed weight in grams.
    #[serde(default)]
    pub trimmed_g: Option<f64>,
}

impl PlantInput {
    /// Extracts the editable payload from a stored plant.
    #[must_use]
    pub fn from_plant(plant: &Plant) -> Self {
        Self {
            name: plant.name.clone(),
            wet_g: plant.wet_g,
            dry_g: plant.dry_g,
            trimmed_g: plant.trimmed_g,
        }
    }

    /// Checks the payload the way the API does: a blank name, then a
    /// negative harvest weight.
    ///
    /// # Errors
    ///
    /// [`InputError`] for the first broken rule.
    pub fn validate(&self) -> Result<(), InputError> {
        if self.name.trim().is_empty() {
            return Err(InputError::NameEmpty);
        }
        if [self.wet_g, self.dry_g, self.trimmed_g]
            .into_iter()
            .flatten()
            .any(|grams| grams < 0.0)
        {
            return Err(InputError::NegativeWeight);
        }
        Ok(())
    }
}

/// A grow's yield summary (spec §4.14): totals, per-plant breakdown
/// and the wet→dry ratio. All grams; a total is `None` when no plant
/// carries that weight.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct YieldSummary {
    /// The grow the summary belongs to.
    pub grow_id: String,
    /// Every plant of the grow with its weights (unset weights are
    /// `None`, not zero).
    pub plants: Vec<Plant>,
    /// Sum of the plants' wet weights; `None` when nothing was weighed.
    pub total_wet_g: Option<f64>,
    /// Sum of the plants' dry weights; `None` when nothing was weighed.
    pub total_dry_g: Option<f64>,
    /// Sum of the plants' trimmed weights; `None` when not weighed.
    pub total_trimmed_g: Option<f64>,
    /// `total_wet / total_dry` when both exist and the dry weight is
    /// positive.
    pub wet_to_dry_ratio: Option<f64>,
}

impl YieldSummary {
    /// Aggregates a grow's plants into their yield summary.
    #[must_use]
    pub fn of(grow_id: &str, plants: Vec<Plant>) -> Self {
        let total = |weight: fn(&Plant) -> Option<f64>| -> Option<f64> {
            let values: Vec<f64> = plants.iter().filter_map(weight).collect();
            (!values.is_empty()).then(|| values.iter().sum())
        };
        let total_wet_g = total(|plant| plant.wet_g);
        let total_dry_g = total(|plant| plant.dry_g);
        let total_trimmed_g = total(|plant| plant.trimmed_g);
        let wet_to_dry_ratio = match (total_wet_g, total_dry_g) {
            (Some(wet), Some(dry)) if dry > 0.0 => Some(wet / dry),
            _ => None,
        };
        Self {
            grow_id: grow_id.to_owned(),
            plants,
            total_wet_g,
            total_dry_g,
            total_trimmed_g,
            wet_to_dry_ratio,
        }
    }
}

/// One action-log entry (spec §4.2). Phase and grow day are filled by
/// the backend from the grow start and the logged flip/harvest events.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActionEntry {
    /// ULID.
    pub id: String,
    /// Owning grow ULID.
    pub grow_id: String,
    /// Plants this entry applies to (empty = the whole grow).
    pub plant_ids: Vec<String>,
    /// When it happened, RFC 3339 UTC.
    pub occurred_at: String,
    /// What happened.
    pub action_type: ActionType,
    /// Auto-filled phase label at the time of the entry.
    pub phase: Option<Phase>,
    /// Days since the grow start (0-based).
    pub grow_day: u16,
    /// Structured, type-specific fields.
    pub details: ActionDetails,
    /// Free text.
    pub notes: Option<String>,
    /// Appearance tags (see [`crate::actions::APPEARANCE_TAGS`] and
    /// free-form values).
    pub appearance_tags: Vec<String>,
    /// Creation instant, RFC 3339 UTC.
    pub created_at: String,
    /// Last modification instant, RFC 3339 UTC.
    pub updated_at: String,
}

/// Payload to create or replace a log entry; the backend fills id,
/// phase, grow day and timestamps.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActionInput {
    /// Plants this entry applies to.
    pub plant_ids: Vec<String>,
    /// When it happened, RFC 3339 UTC.
    pub occurred_at: String,
    /// What happened.
    pub action_type: ActionType,
    /// Structured, type-specific fields.
    pub details: ActionDetails,
    /// Free text.
    pub notes: Option<String>,
    /// Appearance tags.
    pub appearance_tags: Vec<String>,
}

impl ActionInput {
    /// Checks the entry the way the API does, reporting the first
    /// broken rule: a phase change without a target phase, an input
    /// or runoff pH outside 0..=14. `occurred_at` is read by the API
    /// before this runs (D191).
    ///
    /// # Errors
    ///
    /// [`InputError`] for the first broken rule.
    pub fn validate(&self) -> Result<(), InputError> {
        if self.action_type == ActionType::PhaseChange && self.details.target_phase.is_none() {
            return Err(InputError::TargetPhase);
        }
        if self
            .details
            .input_ph
            .is_some_and(|ph| !(0.0..=14.0).contains(&ph))
        {
            return Err(InputError::InputPhRange);
        }
        if self
            .details
            .runoff_ph
            .is_some_and(|ph| !(0.0..=14.0).contains(&ph))
        {
            return Err(InputError::RunoffPhRange);
        }
        Ok(())
    }

    /// Checks that every plant this entry applies to is one of
    /// `plants`, the grow's plants.
    ///
    /// # Errors
    ///
    /// [`InputError::ForeignPlant`] for the first plant the grow does
    /// not have.
    pub fn validate_plants(&self, plants: &[Plant]) -> Result<(), InputError> {
        self.plant_ids.iter().try_for_each(|plant_id| {
            if plants.iter().any(|plant| &plant.id == plant_id) {
                Ok(())
            } else {
                Err(InputError::ForeignPlant)
            }
        })
    }
}

/// One stored photo (spec §4.3). Original and thumbnail bytes live on
/// disk under the photo store; this row is the metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Photo {
    /// ULID.
    pub id: String,
    /// Owning grow ULID.
    pub grow_id: String,
    /// Legacy first plant ULID, when known.
    pub plant_id: Option<String>,
    /// Plants in the photo; empty means the whole grow.
    #[serde(default)]
    pub plant_ids: Vec<String>,
    /// Linked log entry, when the photo was attached to one.
    pub action_log_id: Option<String>,
    /// Capture time (EXIF `DateTimeOriginal` when present, else upload
    /// time), RFC 3339 UTC.
    pub captured_at: String,
    /// Days since the grow start at capture.
    pub grow_day: u16,
    /// Phase label at capture.
    pub phase: Option<Phase>,
    /// Free-form tags.
    pub tags: Vec<String>,
    /// File name under `photos/originals/<grow>/`.
    pub original_name: String,
    /// File name under `photos/thumbnails/<grow>/`.
    pub thumbnail_name: Option<String>,
    /// Size of the stored (stripped) original in bytes.
    pub bytes_stored: u64,
    /// Creation instant, RFC 3339 UTC.
    pub created_at: String,
    /// Last modification instant, RFC 3339 UTC.
    pub updated_at: String,
}

#[cfg(test)]
mod tests {
    use super::{
        ActionInput, GrowInput, GrowStatus, InputError, PhotoperiodType, Plant, PlantInput,
        Tolerance,
    };
    use crate::Phase;
    use crate::actions::{ActionDetails, ActionType};

    fn grow_input() -> GrowInput {
        GrowInput {
            name: "Kitchen".to_owned(),
            feed_schedule_id: None,
            planned_veg_weeks: None,
            strain_label: String::new(),
            photoperiod: PhotoperiodType::default(),
            heat_tolerance: Tolerance::default(),
            cold_tolerance: Tolerance::default(),
            light_tolerance: Tolerance::default(),
            real_watts: None,
            dimmable: true,
            substrate: "Soil".to_owned(),
            started_on: "2026-10-01".to_owned(),
            status: GrowStatus::default(),
            notes: None,
        }
    }

    fn action_input(action_type: ActionType, details: ActionDetails) -> ActionInput {
        ActionInput {
            plant_ids: Vec::new(),
            occurred_at: "2026-10-20T09:30:00Z".to_owned(),
            action_type,
            details,
            notes: None,
            appearance_tags: Vec::new(),
        }
    }

    fn plant(id: &str, grow_id: &str) -> Plant {
        Plant {
            id: id.to_owned(),
            grow_id: grow_id.to_owned(),
            name: "NL #1".to_owned(),
            wet_g: None,
            dry_g: None,
            trimmed_g: None,
            created_at: String::new(),
            updated_at: String::new(),
        }
    }

    #[test]
    fn input_error_displays_the_api_detail() {
        let texts = [
            (InputError::NameEmpty, "name must not be empty"),
            (InputError::StartedOn, "started_on must be YYYY-MM-DD"),
            (InputError::SubstrateEmpty, "substrate must not be empty"),
            (InputError::NegativeWatts, "real_watts must not be negative"),
            (
                InputError::NegativeWeight,
                "harvest weights must not be negative",
            ),
            (
                InputError::TargetPhase,
                "phase_change requires a target phase",
            ),
            (InputError::InputPhRange, "input_ph out of range"),
            (InputError::RunoffPhRange, "runoff_ph out of range"),
            (InputError::ForeignPlant, "plant does not belong to grow"),
        ];
        for (error, text) in texts {
            assert_eq!(error.to_string(), text);
        }
    }

    #[test]
    fn grow_input_reports_the_first_broken_rule_in_api_order() {
        let mut input = grow_input();
        assert_eq!(input.validate(), Ok(()));

        input.name = "  ".to_owned();
        input.started_on = "yesterday".to_owned();
        input.substrate = String::new();
        input.real_watts = Some(-1.0);
        assert_eq!(input.validate(), Err(InputError::NameEmpty));

        input.name = "Kitchen".to_owned();
        assert_eq!(input.validate(), Err(InputError::StartedOn));

        input.started_on = "2026-10-01".to_owned();
        assert_eq!(input.validate(), Err(InputError::SubstrateEmpty));

        input.substrate = "Soil".to_owned();
        assert_eq!(input.validate(), Err(InputError::NegativeWatts));

        input.real_watts = Some(0.0);
        assert_eq!(input.validate(), Ok(()));
    }

    #[test]
    fn started_on_is_a_calendar_date_in_its_exact_shape() {
        for date in [
            "2026-10-01",
            "2024-02-29",
            "2000-02-29",
            "0000-01-01",
            "+2024-01-01",
            "-2024-01-01",
        ] {
            let mut input = grow_input();
            input.started_on = date.to_owned();
            assert!(input.validate().is_ok(), "{date} must be accepted");
        }
        for date in [
            "2026-1-1",
            "20261001",
            "24-01-01",
            "02024-01-01",
            "2023-02-29",
            "2100-02-29",
            "2026-13-01",
            "2026-01-00",
            "2026-04-31",
            "2026-10-01 ",
            " 2026-10-01",
            "2026-10-01T00:00:00",
            "yesterday",
            "",
        ] {
            let mut input = grow_input();
            input.started_on = date.to_owned();
            assert_eq!(
                input.validate(),
                Err(InputError::StartedOn),
                "{date:?} must be rejected"
            );
        }
    }

    #[test]
    fn plant_input_rejects_a_blank_name_and_negative_harvest_weights() {
        let mut input = PlantInput {
            name: "NL #1".to_owned(),
            wet_g: None,
            dry_g: Some(0.0),
            trimmed_g: None,
        };
        assert_eq!(input.validate(), Ok(()));

        input.name = "\t".to_owned();
        input.trimmed_g = Some(-0.5);
        assert_eq!(input.validate(), Err(InputError::NameEmpty));

        input.name = "NL #1".to_owned();
        for weights in [
            [Some(-1.0), None, None],
            [None, Some(-1.0), None],
            [None, None, Some(-1.0)],
        ] {
            input.wet_g = weights[0];
            input.dry_g = weights[1];
            input.trimmed_g = weights[2];
            assert_eq!(input.validate(), Err(InputError::NegativeWeight));
        }
    }

    #[test]
    fn action_input_reports_the_first_broken_rule_in_api_order() {
        let mut details = ActionDetails {
            target_phase: None,
            input_ph: Some(15.0),
            runoff_ph: Some(-0.1),
            ..ActionDetails::default()
        };
        let mut input = action_input(ActionType::PhaseChange, details.clone());
        assert_eq!(input.validate(), Err(InputError::TargetPhase));

        details.target_phase = Some(Phase::Flower);
        input.details = details.clone();
        assert_eq!(input.validate(), Err(InputError::InputPhRange));

        details.input_ph = Some(14.0);
        input.details = details.clone();
        assert_eq!(input.validate(), Err(InputError::RunoffPhRange));

        details.runoff_ph = Some(0.0);
        input.details = details;
        assert_eq!(input.validate(), Ok(()));

        // A flip target on any other type is not a rule.
        let details = ActionDetails {
            target_phase: Some(Phase::Flower),
            input_ph: Some(7.0),
            ..ActionDetails::default()
        };
        assert_eq!(action_input(ActionType::Lights, details).validate(), Ok(()));
    }

    #[test]
    fn action_input_plants_must_be_the_grows_plants() {
        let mut input = action_input(ActionType::Note, ActionDetails::default());
        assert_eq!(input.validate_plants(&[]), Ok(()));

        let plants = [plant("a", "grow"), plant("b", "grow")];
        input.plant_ids = vec!["a".to_owned(), "b".to_owned()];
        assert_eq!(input.validate_plants(&plants), Ok(()));

        input.plant_ids = vec!["a".to_owned(), "elsewhere".to_owned()];
        assert_eq!(
            input.validate_plants(&plants),
            Err(InputError::ForeignPlant)
        );
    }
}
