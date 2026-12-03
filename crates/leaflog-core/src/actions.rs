//! Action log domain types (spec §4.2): the quick-add chips and
//! their structured fields.
//!
//! A phase on a grow day is the forecast engine's answer (M5), never
//! a rule of this module. The appearance vocabulary lives in
//! [`crate::appearance`].

use serde::{Deserialize, Serialize};

use crate::Phase;
use crate::format::DecimalStyle;
use crate::units::{Measure, ReadingUnit, UnitSystem};

/// One quick-add chip in the action log. Labels are the stable
/// `snake_case` identifiers stored in the database and used by the API.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionType {
    /// Lights on/off or a schedule change.
    Lights,
    /// Plain watering.
    Water,
    /// Nutrient feeding.
    Feed,
    /// Trim or defoliation.
    TrimDefoliate,
    /// Training (LST, topping, ...).
    Train,
    /// Transplant to a bigger pot.
    Transplant,
    /// Flip to 12/12 (photoperiods) — moves the forecast.
    Flip,
    /// A phase transition with no canonical action (into seedling,
    /// vegetative, curing or back to germination; a Flowering pick on
    /// an autoflower). The target phase rides in
    /// [`ActionDetails::target_phase`] (D073).
    PhaseChange,
    /// Pest treatment / IPM.
    PestIpm,
    /// Environment change (fan, humidity, temperature, ...).
    EnvChange,
    /// Light height or dimmer change.
    LightChange,
    /// A plant measurement (height, node count, ...).
    Measurement,
    /// Photo-worthy moment (photos attach separately).
    Photo,
    /// Free-form note.
    Note,
    /// Trichome check — nudges the harvest window.
    TrichomeCheck,
    /// Harvest — ends flower.
    Harvest,
    /// Dry or cure check.
    DryCureCheck,
}

impl ActionType {
    /// All action types in chip order (spec §4.2).
    #[must_use]
    pub const fn all() -> [Self; 17] {
        [
            Self::Lights,
            Self::Water,
            Self::Feed,
            Self::TrimDefoliate,
            Self::Train,
            Self::Transplant,
            Self::Flip,
            Self::PestIpm,
            Self::EnvChange,
            Self::LightChange,
            Self::Measurement,
            Self::Photo,
            Self::Note,
            Self::TrichomeCheck,
            Self::Harvest,
            Self::DryCureCheck,
            Self::PhaseChange,
        ]
    }

    /// The stable `snake_case` label (database and API representation).
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Lights => "lights",
            Self::Water => "water",
            Self::Feed => "feed",
            Self::TrimDefoliate => "trim_defoliate",
            Self::Train => "train",
            Self::Transplant => "transplant",
            Self::Flip => "flip",
            Self::PhaseChange => "phase_change",
            Self::PestIpm => "pest_ipm",
            Self::EnvChange => "env_change",
            Self::LightChange => "light_change",
            Self::Measurement => "measurement",
            Self::Photo => "photo",
            Self::Note => "note",
            Self::TrichomeCheck => "trichome_check",
            Self::Harvest => "harvest",
            Self::DryCureCheck => "dry_cure_check",
        }
    }

    /// The short chip caption for the UI.
    #[must_use]
    pub const fn display(self) -> &'static str {
        match self {
            Self::Lights => "Lights",
            Self::Water => "Water",
            Self::Feed => "Feed",
            Self::TrimDefoliate => "Trim",
            Self::Train => "Train",
            Self::Transplant => "Transplant",
            Self::Flip => "Flip 12/12",
            Self::PhaseChange => "Phase change",
            Self::PestIpm => "Pest/IPM",
            Self::EnvChange => "Env change",
            Self::LightChange => "Light change",
            Self::Measurement => "Measure",
            Self::Photo => "Photo",
            Self::Note => "Note",
            Self::TrichomeCheck => "Trichomes",
            Self::Harvest => "Harvest",
            Self::DryCureCheck => "Dry/cure",
        }
    }

    /// The fact table for this type (D177): the fields its form
    /// offers, in entry order, and the only facts a logged entry of
    /// this type carries. Types without structured fields have none.
    #[must_use]
    pub const fn facts(self) -> &'static [FactSpec] {
        match self {
            Self::Water => &CAN_FACTS,
            Self::Feed => &FEED_FACTS,
            Self::LightChange => &LIGHT_FACTS,
            Self::Measurement => &[PLANT_HEIGHT],
            Self::TrichomeCheck => &TRICHOME_FACTS,
            Self::Harvest => &[WET_WEIGHT],
            _ => &[],
        }
    }

    /// The quick-add dialog group the action sits in.
    #[must_use]
    pub const fn group(self) -> ActionGroup {
        match self {
            Self::Water | Self::Feed => ActionGroup::Watering,
            Self::TrimDefoliate | Self::Train | Self::Transplant | Self::PestIpm => {
                ActionGroup::PlantCare
            }
            Self::Lights | Self::EnvChange | Self::LightChange => ActionGroup::Environment,
            Self::Measurement | Self::Photo | Self::Note | Self::TrichomeCheck => {
                ActionGroup::Observations
            }
            Self::Flip | Self::Harvest | Self::DryCureCheck | Self::PhaseChange => {
                ActionGroup::Milestones
            }
        }
    }
}

/// One named section of the quick-add dialog: the taxonomy splits the
/// actions by grow work so a grower taps a labelled group instead of
/// scanning a flat menu (D122, D192).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionGroup {
    /// Watering and nutrient feeding.
    Watering,
    /// Hands-on plant work: trim, train, transplant, pest care.
    PlantCare,
    /// The grow environment: lights, climate, lamp settings.
    Environment,
    /// Look-and-record checks: measurement, photo, note, trichomes.
    Observations,
    /// Events that move the diary: flip, harvest, dry/cure check, set
    /// phase.
    Milestones,
}

impl ActionGroup {
    /// The five groups in dialog order.
    pub const ALL: [Self; 5] = [
        Self::Watering,
        Self::PlantCare,
        Self::Environment,
        Self::Observations,
        Self::Milestones,
    ];

    /// The group's `snake_case` label: the suffix of the catalogue's
    /// `quick_add.group_*` heading keys.
    #[must_use]
    pub const fn label_key(self) -> &'static str {
        match self {
            Self::Watering => "watering",
            Self::PlantCare => "plant_care",
            Self::Environment => "environment",
            Self::Observations => "observations",
            Self::Milestones => "milestones",
        }
    }
}

/// The structured fields of an action entry.
///
/// One flat shape keeps the API and schema simple: fields that are
/// irrelevant for the chosen [`ActionType`] stay `null`. EC is
/// canonical in **µS/cm** (spec §5.3); TDS readouts are converted by
/// the client using the meter scale before submission (unit-aware
/// display lands with the units work).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct ActionDetails {
    /// Water or feed volume, millilitres.
    pub volume_ml: Option<f64>,
    /// Input (irrigation) pH.
    pub input_ph: Option<f64>,
    /// Runoff pH.
    pub runoff_ph: Option<f64>,
    /// Input EC, µS/cm.
    pub input_ec_us: Option<u32>,
    /// Runoff EC, µS/cm.
    pub runoff_ec_us: Option<u32>,
    /// The recipe that went into the can (feed).
    pub recipe: Option<String>,
    /// Light height above canopy, centimetres (also used for
    /// transplant depth notes).
    pub height_cm: Option<f64>,
    /// Plant height at measurement, centimetres.
    pub plant_height_cm: Option<f64>,
    /// Dimmer percentage.
    pub dim_pct: Option<u8>,
    /// Harvested wet weight, grams.
    pub weight_g: Option<f64>,
    /// Cloudy trichome percentage.
    pub cloudy_pct: Option<u8>,
    /// Amber trichome percentage.
    pub amber_pct: Option<u8>,
    /// The phase a [`ActionType::PhaseChange`] moved the grow to.
    pub target_phase: Option<Phase>,
}

/// One structured field of an [`ActionDetails`] — the key into the
/// fact table (D177).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FactField {
    /// Water or feed volume, millilitres.
    VolumeMl,
    /// Input (irrigation) pH.
    InputPh,
    /// Runoff pH.
    RunoffPh,
    /// Input EC, µS/cm.
    InputEcUs,
    /// Runoff EC, µS/cm.
    RunoffEcUs,
    /// The recipe that went into the can (feed).
    Recipe,
    /// Light height above canopy, centimetres.
    CanopyHeightCm,
    /// Plant height at measurement, centimetres.
    PlantHeightCm,
    /// Dimmer percentage.
    DimPct,
    /// Harvested wet weight, grams.
    WetWeightG,
    /// Cloudy trichome percentage.
    CloudyPct,
    /// Amber trichome percentage.
    AmberPct,
}

impl FactField {
    /// Every field, in [`ActionDetails`] order.
    #[must_use]
    pub const fn all() -> [Self; 12] {
        [
            Self::VolumeMl,
            Self::InputPh,
            Self::RunoffPh,
            Self::InputEcUs,
            Self::RunoffEcUs,
            Self::Recipe,
            Self::CanopyHeightCm,
            Self::PlantHeightCm,
            Self::DimPct,
            Self::WetWeightG,
            Self::CloudyPct,
            Self::AmberPct,
        ]
    }

    /// The field's table row.
    #[must_use]
    pub const fn spec(self) -> FactSpec {
        match self {
            Self::VolumeMl => VOLUME,
            Self::InputPh => INPUT_PH,
            Self::RunoffPh => RUNOFF_PH,
            Self::InputEcUs => INPUT_EC,
            Self::RunoffEcUs => RUNOFF_EC,
            Self::Recipe => RECIPE,
            Self::CanopyHeightCm => CANOPY_HEIGHT,
            Self::PlantHeightCm => PLANT_HEIGHT,
            Self::DimPct => DIM,
            Self::WetWeightG => WET_WEIGHT,
            Self::CloudyPct => CLOUDY,
            Self::AmberPct => AMBER,
        }
    }
}

/// How a fact's number is entered and shown.
#[derive(Debug, Clone, Copy)]
pub enum FactUnit {
    /// A measure the unit system converts (ml ↔ fl oz, cm ↔ in, g ↔ oz).
    Measure(Measure),
    /// A 0–100 share with a `%` suffix.
    Percent,
    /// Electrical conductivity in µS/cm.
    MicroSiemens,
    /// pH on the 0–14 scale, one decimal.
    Ph,
    /// Free text, shown verbatim.
    Text,
}

/// One row of the fact table: a [`FactField`] with how the form
/// enters it and the timeline shows it.
#[derive(Debug, Clone, Copy)]
pub struct FactSpec {
    /// The field this row describes.
    pub field: FactField,
    /// How the value is shown.
    pub unit: FactUnit,
    /// The number input's step; empty for text.
    pub step: &'static str,
    /// The number input's lower bound, if any.
    pub min: Option<&'static str>,
}

impl FactSpec {
    /// A number row.
    const fn number(
        field: FactField,
        unit: FactUnit,
        step: &'static str,
        min: Option<&'static str>,
    ) -> Self {
        Self {
            field,
            unit,
            step,
            min,
        }
    }

    /// `value` for display: converted to `units`, with `style`'s
    /// separators and the unit's suffix — the one formatter behind
    /// the timeline and every other fact renderer.
    #[must_use]
    pub fn format(self, value: &FactValue, units: UnitSystem, style: DecimalStyle) -> String {
        match value {
            FactValue::Text(text) => text.clone(),
            FactValue::Number(number) => match self.unit {
                FactUnit::Text => number.to_string(),
                FactUnit::Measure(measure) => measure.format(*number, units, style),
                FactUnit::Percent => ReadingUnit::Percent.format(*number, units, style),
                FactUnit::MicroSiemens => {
                    ReadingUnit::MicrosiemensPerCm.format(*number, units, style)
                }
                FactUnit::Ph => ReadingUnit::Ph.format(*number, units, style),
            },
        }
    }
}

const VOLUME: FactSpec = FactSpec::number(
    FactField::VolumeMl,
    FactUnit::Measure(Measure::Volume),
    "any",
    Some("0"),
);
const INPUT_PH: FactSpec = FactSpec::number(FactField::InputPh, FactUnit::Ph, "0.1", None);
const RUNOFF_PH: FactSpec = FactSpec::number(FactField::RunoffPh, FactUnit::Ph, "0.1", None);
const INPUT_EC: FactSpec =
    FactSpec::number(FactField::InputEcUs, FactUnit::MicroSiemens, "10", None);
const RUNOFF_EC: FactSpec =
    FactSpec::number(FactField::RunoffEcUs, FactUnit::MicroSiemens, "10", None);
const RECIPE: FactSpec = FactSpec {
    field: FactField::Recipe,
    unit: FactUnit::Text,
    step: "",
    min: None,
};
const CANOPY_HEIGHT: FactSpec = FactSpec::number(
    FactField::CanopyHeightCm,
    FactUnit::Measure(Measure::Length),
    "any",
    Some("0"),
);
const PLANT_HEIGHT: FactSpec = FactSpec::number(
    FactField::PlantHeightCm,
    FactUnit::Measure(Measure::Length),
    "any",
    Some("0"),
);
const DIM: FactSpec = FactSpec::number(FactField::DimPct, FactUnit::Percent, "5", None);
const WET_WEIGHT: FactSpec = FactSpec::number(
    FactField::WetWeightG,
    FactUnit::Measure(Measure::Weight),
    "any",
    Some("0"),
);
const CLOUDY: FactSpec = FactSpec::number(FactField::CloudyPct, FactUnit::Percent, "5", None);
const AMBER: FactSpec = FactSpec::number(FactField::AmberPct, FactUnit::Percent, "5", None);

const CAN_FACTS: [FactSpec; 5] = [VOLUME, INPUT_PH, RUNOFF_PH, INPUT_EC, RUNOFF_EC];
const FEED_FACTS: [FactSpec; 6] = [VOLUME, INPUT_PH, RUNOFF_PH, INPUT_EC, RUNOFF_EC, RECIPE];
const LIGHT_FACTS: [FactSpec; 2] = [CANOPY_HEIGHT, DIM];
const TRICHOME_FACTS: [FactSpec; 2] = [CLOUDY, AMBER];

/// A fact's value, as [`ActionDetails::get`] returns it.
#[derive(Debug, Clone, PartialEq)]
pub enum FactValue {
    /// A number in the field's canonical unit (ml, cm, g, µS/cm, %, pH).
    Number(f64),
    /// Free text.
    Text(String),
}

impl FactValue {
    /// The number, `None` for text.
    #[must_use]
    pub const fn number(&self) -> Option<f64> {
        match self {
            Self::Number(value) => Some(*value),
            Self::Text(_) => None,
        }
    }

    /// The text, `None` for a number.
    #[must_use]
    pub fn into_text(self) -> Option<String> {
        match self {
            Self::Number(_) => None,
            Self::Text(text) => Some(text),
        }
    }

    /// Whether anything would show: a number always, text only when
    /// not blank.
    #[must_use]
    pub fn is_set(&self) -> bool {
        match self {
            Self::Number(_) => true,
            Self::Text(text) => !text.trim().is_empty(),
        }
    }
}

/// Rounds an optional form float into a whole-number field.
// f64 -> i64 is the one unavoidable primitive cast; the saturating
// cast plus the checked try_from turn out-of-range values into None
// instead of a panic or a wrap.
#[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)] // see docs/DECISIONS.md
fn round_to<T: TryFrom<i64>>(value: f64) -> Option<T> {
    T::try_from(value.round() as i64).ok()
}

impl ActionDetails {
    /// The value of `field`; `None` when it is not set.
    #[must_use]
    pub fn get(&self, field: FactField) -> Option<FactValue> {
        let number = |value: Option<f64>| value.map(FactValue::Number);
        match field {
            FactField::VolumeMl => number(self.volume_ml),
            FactField::InputPh => number(self.input_ph),
            FactField::RunoffPh => number(self.runoff_ph),
            FactField::InputEcUs => number(self.input_ec_us.map(f64::from)),
            FactField::RunoffEcUs => number(self.runoff_ec_us.map(f64::from)),
            FactField::Recipe => self
                .recipe
                .as_deref()
                .map(|recipe| FactValue::Text(recipe.to_owned())),
            FactField::CanopyHeightCm => number(self.height_cm),
            FactField::PlantHeightCm => number(self.plant_height_cm),
            FactField::DimPct => number(self.dim_pct.map(f64::from)),
            FactField::WetWeightG => number(self.weight_g),
            FactField::CloudyPct => number(self.cloudy_pct.map(f64::from)),
            FactField::AmberPct => number(self.amber_pct.map(f64::from)),
        }
    }

    /// Sets `field` to `value` (`None` clears it). A whole-number
    /// field rounds and drops a value beyond its range; text only
    /// takes text, numbers only numbers.
    pub fn set(&mut self, field: FactField, value: Option<FactValue>) {
        let number = value.as_ref().and_then(FactValue::number);
        match field {
            FactField::VolumeMl => self.volume_ml = number,
            FactField::InputPh => self.input_ph = number,
            FactField::RunoffPh => self.runoff_ph = number,
            FactField::InputEcUs => self.input_ec_us = number.and_then(round_to),
            FactField::RunoffEcUs => self.runoff_ec_us = number.and_then(round_to),
            FactField::Recipe => self.recipe = value.and_then(FactValue::into_text),
            FactField::CanopyHeightCm => self.height_cm = number,
            FactField::PlantHeightCm => self.plant_height_cm = number,
            FactField::DimPct => self.dim_pct = number.and_then(round_to),
            FactField::WetWeightG => self.weight_g = number,
            FactField::CloudyPct => self.cloudy_pct = number.and_then(round_to),
            FactField::AmberPct => self.amber_pct = number.and_then(round_to),
        }
    }

    /// Whether any fact carries something to show — an empty facts
    /// list renders as dead margins, so the timeline omits it.
    #[must_use]
    pub fn has_facts(&self) -> bool {
        FactField::all()
            .into_iter()
            .any(|field| self.get(field).is_some_and(|value| value.is_set()))
    }
}

#[cfg(test)]
mod tests {
    use super::{ActionDetails, ActionGroup, ActionType, FactField, FactUnit, FactValue};
    use crate::format::DecimalStyle;
    use crate::units::UnitSystem;

    fn fields(kind: ActionType) -> Vec<FactField> {
        kind.facts().iter().map(|spec| spec.field).collect()
    }

    #[test]
    fn labels_are_unique_and_stable() {
        let all = ActionType::all();
        let mut labels: Vec<&str> = all.iter().map(|action| action.label()).collect();
        labels.sort_unstable();
        labels.dedup();
        assert_eq!(labels.len(), all.len());
        assert!(labels.contains(&"flip"));
        assert!(labels.contains(&"dry_cure_check"));
    }

    /// D073: a phase pick records a Phase-change event, so the type
    /// must exist with a stable label and a short chip caption.
    #[test]
    fn phase_change_is_a_recordable_type() {
        let phase_change = ActionType::all()
            .into_iter()
            .find(|action| action.label() == "phase_change")
            .expect("phase_change must be one of the action types");
        assert_eq!(phase_change.display(), "Phase change");
        assert_eq!(ActionType::all().len(), 17);
    }

    /// D177: each type's form offers exactly its table rows, in entry
    /// order; types without structured fields have none.
    #[test]
    fn facts_tables_list_each_type_s_fields_in_entry_order() {
        let can = [
            FactField::VolumeMl,
            FactField::InputPh,
            FactField::RunoffPh,
            FactField::InputEcUs,
            FactField::RunoffEcUs,
        ];
        assert_eq!(fields(ActionType::Water), can);
        let mut feed = can.to_vec();
        feed.push(FactField::Recipe);
        assert_eq!(fields(ActionType::Feed), feed);
        assert_eq!(
            fields(ActionType::LightChange),
            [FactField::CanopyHeightCm, FactField::DimPct]
        );
        assert_eq!(fields(ActionType::Measurement), [FactField::PlantHeightCm]);
        assert_eq!(
            fields(ActionType::TrichomeCheck),
            [FactField::CloudyPct, FactField::AmberPct]
        );
        assert_eq!(fields(ActionType::Harvest), [FactField::WetWeightG]);
        assert!(ActionType::Note.facts().is_empty());
        assert_eq!(ActionType::Water.facts()[0].field, FactField::VolumeMl);
        assert_eq!(FactField::VolumeMl.spec().step, "any");
        assert!(matches!(FactField::InputPh.spec().unit, FactUnit::Ph));
        assert_eq!(FactField::DimPct.spec().step, "5");
    }

    /// D177: every field has its table row and a form home, and no
    /// type's table lists a field twice (the can fields belong to
    /// both Water and Feed).
    #[test]
    fn every_fact_field_has_a_row_and_a_form_home() {
        let mut homes = Vec::new();
        for kind in ActionType::all() {
            let table = fields(kind);
            for field in &table {
                assert_eq!(
                    table.iter().filter(|home| *home == field).count(),
                    1,
                    "{kind:?}"
                );
            }
            homes.extend(table);
        }
        for field in FactField::all() {
            assert_eq!(field.spec().field, field);
            assert!(homes.contains(&field), "{field:?}");
        }
        assert_eq!(homes.len(), FactField::all().len() + super::CAN_FACTS.len());
    }

    /// D177: get/set are the one way to read and write a fact.
    #[test]
    fn facts_round_trip_through_get_and_set() {
        let mut details = ActionDetails::default();
        for field in FactField::all() {
            assert_eq!(details.get(field), None, "{field:?}");
        }
        for field in FactField::all()
            .into_iter()
            .filter(|field| *field != FactField::Recipe)
        {
            details.set(field, Some(FactValue::Number(7.4)));
            let whole = matches!(
                field.spec().unit,
                FactUnit::Percent | FactUnit::MicroSiemens
            );
            let expected = if whole { 7.0 } else { 7.4 };
            assert_eq!(
                details.get(field),
                Some(FactValue::Number(expected)),
                "{field:?}"
            );
            details.set(field, None);
            assert_eq!(details.get(field), None, "{field:?} cleared");
        }
        details.set(FactField::DimPct, Some(FactValue::Number(300.0)));
        assert_eq!(details.dim_pct, None);
        details.set(FactField::Recipe, Some(FactValue::Text("Bio Bloom".into())));
        assert_eq!(
            details.get(FactField::Recipe),
            Some(FactValue::Text("Bio Bloom".into()))
        );
        details.set(FactField::Recipe, Some(FactValue::Number(3.0)));
        assert_eq!(details.recipe, None);
        details.set(FactField::VolumeMl, Some(FactValue::Text("250".into())));
        assert_eq!(details.volume_ml, None);
    }

    /// D177: the facts list shows only when a field carries something.
    #[test]
    fn facts_are_present_only_when_something_would_show() {
        let mut details = ActionDetails::default();
        assert!(!details.has_facts());
        details.set(FactField::CloudyPct, Some(FactValue::Number(60.0)));
        assert!(details.has_facts());
        details.set(FactField::Recipe, Some(FactValue::Text("  ".into())));
        details.set(FactField::CloudyPct, None);
        assert!(!details.has_facts());
    }

    /// D177: one formatter, following the row's unit.
    #[test]
    fn facts_format_follows_their_unit() {
        let metric = UnitSystem::Metric;
        let dot = DecimalStyle::Dot;
        let number = |value: f64| FactValue::Number(value);
        assert_eq!(
            FactField::VolumeMl
                .spec()
                .format(&number(500.0), UnitSystem::Imperial, dot),
            "16.91 fl oz"
        );
        assert_eq!(
            FactField::VolumeMl
                .spec()
                .format(&number(500.0), metric, dot),
            "500 ml"
        );
        assert_eq!(
            FactField::InputPh.spec().format(&number(6.3), metric, dot),
            "6.3"
        );
        assert_eq!(
            FactField::InputEcUs
                .spec()
                .format(&number(1_500.0), metric, DecimalStyle::Comma),
            "1.500 µS/cm"
        );
        assert_eq!(
            FactField::CloudyPct
                .spec()
                .format(&number(60.0), metric, dot),
            "60 %"
        );
        assert_eq!(
            FactField::Recipe
                .spec()
                .format(&FactValue::Text("a\nb".into()), metric, dot),
            "a\nb"
        );
    }

    #[test]
    fn the_groups_carry_the_dialog_membership_in_chip_order() {
        // The quick-add dialog's five headings in order, each listing
        // its actions in the chip order; Set phase closes Milestones
        // (D148).
        let membership: [(ActionGroup, &[ActionType]); 5] = [
            (
                ActionGroup::Watering,
                &[ActionType::Water, ActionType::Feed],
            ),
            (
                ActionGroup::PlantCare,
                &[
                    ActionType::TrimDefoliate,
                    ActionType::Train,
                    ActionType::Transplant,
                    ActionType::PestIpm,
                ],
            ),
            (
                ActionGroup::Environment,
                &[
                    ActionType::Lights,
                    ActionType::EnvChange,
                    ActionType::LightChange,
                ],
            ),
            (
                ActionGroup::Observations,
                &[
                    ActionType::Measurement,
                    ActionType::Photo,
                    ActionType::Note,
                    ActionType::TrichomeCheck,
                ],
            ),
            (
                ActionGroup::Milestones,
                &[
                    ActionType::Flip,
                    ActionType::Harvest,
                    ActionType::DryCureCheck,
                    ActionType::PhaseChange,
                ],
            ),
        ];
        assert_eq!(ActionGroup::ALL, membership.map(|(group, _)| group));
        let mut grouped = 0;
        for (group, types) in membership {
            let members: Vec<ActionType> = ActionType::all()
                .into_iter()
                .filter(|kind| kind.group() == group)
                .collect();
            assert_eq!(members, types, "group {}", group.label_key());
            grouped += members.len();
        }
        assert_eq!(grouped, ActionType::all().len());
    }

    #[test]
    fn group_label_keys_name_the_catalogue_keys() {
        assert_eq!(
            ActionGroup::ALL.map(ActionGroup::label_key),
            [
                "watering",
                "plant_care",
                "environment",
                "observations",
                "milestones"
            ]
        );
    }
}
