//! Roles: the kind of reading a binding provides (GLOSSARY: Role),
//! and the one table of what each role's chart needs.

use serde::{Deserialize, Serialize};

use crate::actions::ActionType;
use crate::chart::ChartGroup;
use crate::units::ReadingUnit;

/// The kind of reading a binding provides, plus the log-detail
/// readings the pH/EC charts pair up.
///
/// The wire labels are the `snake_case` variant names: the keys the
/// store keeps bindings under and the `role` the history endpoint
/// charts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// Air temperature, in °C.
    Temperature,
    /// Relative humidity, in %.
    Humidity,
    /// Vapour-pressure deficit, derived from temperature and
    /// humidity, in kPa.
    Vpd,
    /// CO₂ concentration, in ppm.
    Co2,
    /// The light's on/off state.
    Light,
    /// Substrate moisture, in %.
    SoilMoisture,
    /// The pH chart: log-entry input next to runoff.
    Ph,
    /// The EC chart: log-entry input next to runoff.
    Ec,
    /// A log entry's input pH.
    InputPh,
    /// A log entry's runoff pH.
    RunoffPh,
    /// A log entry's input EC.
    InputEc,
    /// A log entry's runoff EC.
    RunoffEc,
    /// Reservoir pH.
    ReservoirPh,
    /// Reservoir EC, in µS/cm.
    ReservoirEc,
}

impl Role {
    /// Every role, binding rows first.
    pub const ALL: [Self; 14] = [
        Self::Temperature,
        Self::Humidity,
        Self::Co2,
        Self::SoilMoisture,
        Self::Light,
        Self::ReservoirPh,
        Self::ReservoirEc,
        Self::Vpd,
        Self::Ph,
        Self::Ec,
        Self::InputPh,
        Self::RunoffPh,
        Self::InputEc,
        Self::RunoffEc,
    ];

    /// The roles a binding maps an entity to, in the binding form's
    /// row order.
    pub const BINDABLE: [Self; 7] = [
        Self::Temperature,
        Self::Humidity,
        Self::Co2,
        Self::SoilMoisture,
        Self::Light,
        Self::ReservoirPh,
        Self::ReservoirEc,
    ];

    /// Whether a Reference reading (D196) binds to the role: a role
    /// whose own chart reads it, not a pH/EC pair source or Light.
    #[must_use]
    pub const fn takes_reference(self) -> bool {
        matches!(
            self,
            Self::Temperature | Self::Humidity | Self::Co2 | Self::SoilMoisture
        )
    }

    /// The roles the history endpoint charts: every bindable one,
    /// the derived VPD and the pH/EC pairs.
    pub const CHARTABLE: [Self; 10] = [
        Self::Temperature,
        Self::Humidity,
        Self::Co2,
        Self::SoilMoisture,
        Self::Light,
        Self::ReservoirPh,
        Self::ReservoirEc,
        Self::Vpd,
        Self::Ph,
        Self::Ec,
    ];

    /// The role's wire label: the binding key and the `role` query
    /// value.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Temperature => "temperature",
            Self::Humidity => "humidity",
            Self::Vpd => "vpd",
            Self::Co2 => "co2",
            Self::Light => "light",
            Self::SoilMoisture => "soil_moisture",
            Self::Ph => "ph",
            Self::Ec => "ec",
            Self::InputPh => "input_ph",
            Self::RunoffPh => "runoff_ph",
            Self::InputEc => "input_ec",
            Self::RunoffEc => "runoff_ec",
            Self::ReservoirPh => "reservoir_ph",
            Self::ReservoirEc => "reservoir_ec",
        }
    }

    /// The role a wire label names; `None` for anything else.
    #[must_use]
    pub fn from_label(label: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|role| role.label() == label)
    }

    /// Whether the role charts two series, input next to runoff.
    #[must_use]
    pub const fn is_pair(self) -> bool {
        matches!(self, Self::Ph | Self::Ec)
    }

    /// The roles that carry a chart card on the grow page's
    /// Environment section, in card order: the table's `display_order`,
    /// position 1 first.
    #[must_use]
    pub fn card_order() -> [Self; 7] {
        let mut cards = [Self::Temperature; 7];
        for role in Self::ALL {
            let position = role.spec().display_order;
            if position != 0 {
                cards[usize::from(position - 1)] = role;
            }
        }
        cards
    }

    /// The role's row of the table: what its chart reads and draws.
    #[must_use]
    #[allow(clippy::too_many_lines)] // a role's row reads whole only as one match (D176)
    pub const fn spec(self) -> RoleSpec {
        const AIR_MARKERS: &[ActionType] = &[
            ActionType::Lights,
            ActionType::LightChange,
            ActionType::Flip,
            ActionType::PhaseChange,
        ];
        const ROOT_ZONE_MARKERS: &[ActionType] =
            &[ActionType::Water, ActionType::Feed, ActionType::Transplant];
        match self {
            Self::Temperature => RoleSpec {
                sources: &[Self::Temperature],
                detail_field: None,
                unit: ReadingUnit::Celsius,
                band: BandStrategy::TemperatureTolerance,
                markers: AIR_MARKERS,
                group: ChartGroup::Air,

                display_order: 1,
                chips_when_unbound: true,
            },
            Self::Humidity => RoleSpec {
                sources: &[Self::Humidity, Self::Temperature],
                detail_field: None,
                unit: ReadingUnit::Percent,
                band: BandStrategy::HumidityWindow,
                markers: AIR_MARKERS,
                group: ChartGroup::Air,

                display_order: 2,
                chips_when_unbound: true,
            },
            Self::Vpd => RoleSpec {
                sources: &[Self::Temperature, Self::Humidity],
                detail_field: None,
                unit: ReadingUnit::Kilopascal,
                band: BandStrategy::VpdCorridor,
                markers: AIR_MARKERS,
                group: ChartGroup::Air,

                display_order: 3,
                chips_when_unbound: false,
            },
            Self::Co2 => RoleSpec {
                sources: &[Self::Co2],
                detail_field: None,
                unit: ReadingUnit::PartsPerMillion,
                band: BandStrategy::Bare,
                markers: AIR_MARKERS,
                group: ChartGroup::Air,

                display_order: 4,
                chips_when_unbound: true,
            },
            Self::Light => RoleSpec {
                sources: &[Self::Light],
                detail_field: None,
                unit: ReadingUnit::OnOff,
                band: BandStrategy::Bare,
                markers: &[],
                group: ChartGroup::Untracked,

                display_order: 0,
                chips_when_unbound: false,
            },
            Self::SoilMoisture => RoleSpec {
                sources: &[Self::SoilMoisture],
                detail_field: None,
                unit: ReadingUnit::Percent,
                band: BandStrategy::SoilCorridor,
                markers: ROOT_ZONE_MARKERS,
                group: ChartGroup::RootZone,

                display_order: 5,
                chips_when_unbound: true,
            },
            Self::Ph => RoleSpec {
                sources: &[Self::InputPh, Self::RunoffPh],
                detail_field: None,
                unit: ReadingUnit::Ph,
                band: BandStrategy::Bare,
                markers: ROOT_ZONE_MARKERS,
                group: ChartGroup::RootZone,

                display_order: 6,
                chips_when_unbound: false,
            },
            Self::Ec => RoleSpec {
                sources: &[Self::InputEc, Self::RunoffEc],
                detail_field: None,
                unit: ReadingUnit::MicrosiemensPerCm,
                band: BandStrategy::Bare,
                markers: ROOT_ZONE_MARKERS,
                group: ChartGroup::RootZone,

                display_order: 7,
                chips_when_unbound: false,
            },
            Self::InputPh => RoleSpec {
                sources: &[],
                detail_field: Some("input_ph"),
                unit: ReadingUnit::Ph,
                band: BandStrategy::Bare,
                markers: &[],
                group: ChartGroup::Untracked,

                display_order: 0,
                chips_when_unbound: false,
            },
            Self::RunoffPh => RoleSpec {
                sources: &[],
                detail_field: Some("runoff_ph"),
                unit: ReadingUnit::Ph,
                band: BandStrategy::Bare,
                markers: &[],
                group: ChartGroup::Untracked,

                display_order: 0,
                chips_when_unbound: false,
            },
            Self::InputEc => RoleSpec {
                sources: &[],
                detail_field: Some("input_ec_us"),
                unit: ReadingUnit::MicrosiemensPerCm,
                band: BandStrategy::Bare,
                markers: &[],
                group: ChartGroup::Untracked,

                display_order: 0,
                chips_when_unbound: false,
            },
            Self::RunoffEc => RoleSpec {
                sources: &[],
                detail_field: Some("runoff_ec_us"),
                unit: ReadingUnit::MicrosiemensPerCm,
                band: BandStrategy::Bare,
                markers: &[],
                group: ChartGroup::Untracked,

                display_order: 0,
                chips_when_unbound: false,
            },
            Self::ReservoirPh => RoleSpec {
                sources: &[Self::ReservoirPh],
                detail_field: None,
                unit: ReadingUnit::Ph,
                band: BandStrategy::Bare,
                markers: &[],
                group: ChartGroup::Untracked,

                display_order: 0,
                chips_when_unbound: false,
            },
            Self::ReservoirEc => RoleSpec {
                sources: &[Self::ReservoirEc],
                detail_field: None,
                unit: ReadingUnit::MicrosiemensPerCm,
                band: BandStrategy::Bare,
                markers: &[],
                group: ChartGroup::Untracked,

                display_order: 0,
                chips_when_unbound: false,
            },
        }
    }
}

/// One role's chart knowledge — a row of the table [`Role::spec`]
/// reads.
#[derive(Debug, Clone, Copy)]
pub struct RoleSpec {
    /// The roles the chart reads, in fetch order: the role itself, or
    /// a derived or pair chart's inputs. Empty for the log-detail
    /// roles, which are sources, never charts.
    pub sources: &'static [Role],
    /// The action-details field a log-detail role reads, when it is
    /// one.
    pub detail_field: Option<&'static str>,
    /// The unit the charted readings carry: the axis label and the
    /// value format.
    pub unit: ReadingUnit,
    /// The Target Band the chart shades.
    pub band: BandStrategy,
    /// The action-log kinds the chart marks; empty for none.
    pub markers: &'static [ActionType],
    /// The environment section group the chart sits in.
    pub group: ChartGroup,
    /// The card's position in the grow page's Environment section,
    /// 1 = first; 0 for a role without a card there.
    pub display_order: u8,
    /// Whether a missing binding chips the role on the not-measured
    /// card: true for the bindable roles that carry a card. False for
    /// VPD (it derives from temperature + humidity, so one of those
    /// chips explains its absence) and for pH/EC (log-detail roles
    /// with their own fallback rules).
    pub chips_when_unbound: bool,
}

/// The Target Band a role's chart shades (GLOSSARY: Target Band).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BandStrategy {
    /// None: CO₂, pH, EC, light.
    Bare,
    /// The grow's flat temperature tolerance band.
    TemperatureTolerance,
    /// The RH window holding the phase's VPD band, solved at each
    /// segment's mean temperature and stepped by light state.
    HumidityWindow,
    /// The phase's VPD corridor, stepped by light state.
    VpdCorridor,
    /// The single user-tunable soil-moisture corridor.
    SoilCorridor,
}

#[cfg(test)]
mod tests {
    use super::{BandStrategy, ChartGroup, ReadingUnit, Role};

    #[test]
    fn from_label_is_the_inverse_of_label() {
        for role in Role::ALL {
            assert_eq!(
                Role::from_label(role.label()),
                Some(role),
                "{}",
                role.label()
            );
        }
        assert_eq!(Role::from_label("mystery"), None);
        assert_eq!(Role::from_label("Temperature"), None);
    }

    #[test]
    fn labels_are_the_wire_labels() {
        for (role, label) in [
            (Role::Temperature, "temperature"),
            (Role::Humidity, "humidity"),
            (Role::Vpd, "vpd"),
            (Role::Co2, "co2"),
            (Role::Light, "light"),
            (Role::SoilMoisture, "soil_moisture"),
            (Role::Ph, "ph"),
            (Role::Ec, "ec"),
            (Role::InputPh, "input_ph"),
            (Role::RunoffPh, "runoff_ph"),
            (Role::InputEc, "input_ec"),
            (Role::RunoffEc, "runoff_ec"),
            (Role::ReservoirPh, "reservoir_ph"),
            (Role::ReservoirEc, "reservoir_ec"),
        ] {
            assert_eq!(
                serde_json::to_string(&role).unwrap(),
                format!("\"{label}\""),
                "{label}"
            );
            assert_eq!(
                serde_json::from_str::<Role>(&format!("\"{label}\"")).unwrap(),
                role,
                "{label}"
            );
        }
    }

    #[test]
    fn bindable_roles_mirror_the_binding_form_and_chartable_adds_the_derived_charts() {
        assert_eq!(Role::BINDABLE.len(), 7);
        assert_eq!(Role::CHARTABLE.len(), 10);
        for role in Role::CHARTABLE {
            assert!(!role.spec().sources.is_empty(), "{}", role.label());
        }
        for role in Role::ALL {
            let charted =
                Role::BINDABLE.contains(&role) || role.spec().group != ChartGroup::Untracked;
            assert_eq!(Role::CHARTABLE.contains(&role), charted, "{}", role.label());
        }
    }

    #[test]
    fn every_source_is_a_role_the_store_loads() {
        for role in Role::CHARTABLE {
            for source in role.spec().sources {
                assert!(
                    Role::BINDABLE.contains(source) || source.spec().detail_field.is_some(),
                    "{} <- {}",
                    role.label(),
                    source.label()
                );
            }
        }
    }

    #[test]
    fn the_pairs_chart_their_log_details_and_the_rest_chart_themselves() {
        for (role, sources) in [
            (Role::Vpd, [Role::Temperature, Role::Humidity].as_slice()),
            (
                Role::Humidity,
                [Role::Humidity, Role::Temperature].as_slice(),
            ),
            (Role::Ph, [Role::InputPh, Role::RunoffPh].as_slice()),
            (Role::Ec, [Role::InputEc, Role::RunoffEc].as_slice()),
            (Role::Temperature, [Role::Temperature].as_slice()),
            (Role::Light, [Role::Light].as_slice()),
        ] {
            assert_eq!(role.spec().sources, sources, "{}", role.label());
        }
        for role in [Role::InputPh, Role::RunoffPh, Role::InputEc, Role::RunoffEc] {
            assert_eq!(role.spec().sources, []);
            assert!(role.spec().detail_field.is_some());
        }
        for role in Role::BINDABLE {
            assert_eq!(role.spec().sources.first(), Some(&role), "{}", role.label());
            assert_eq!(
                role.spec().sources.len(),
                if role == Role::Humidity { 2 } else { 1 }
            );
        }
        assert!(Role::Ph.is_pair() && Role::Ec.is_pair());
        assert!(!Role::Vpd.is_pair() && !Role::Humidity.is_pair());
    }

    #[test]
    fn chart_groups_split_the_section_roles_and_decide_the_markers() {
        for (role, group) in [
            (Role::Temperature, ChartGroup::Air),
            (Role::Humidity, ChartGroup::Air),
            (Role::Vpd, ChartGroup::Air),
            (Role::Co2, ChartGroup::Air),
            (Role::SoilMoisture, ChartGroup::RootZone),
            (Role::Ph, ChartGroup::RootZone),
            (Role::Ec, ChartGroup::RootZone),
            (Role::Light, ChartGroup::Untracked),
            (Role::ReservoirPh, ChartGroup::Untracked),
            (Role::ReservoirEc, ChartGroup::Untracked),
            (Role::InputPh, ChartGroup::Untracked),
        ] {
            assert_eq!(role.spec().group, group, "{}", role.label());
            assert_eq!(
                !role.spec().markers.is_empty(),
                group != ChartGroup::Untracked,
                "{}",
                role.label()
            );
        }
    }

    #[test]
    fn units_and_bands_follow_the_phase_corridor_roles() {
        let unit = |role: Role| role.spec().unit;
        assert_eq!(unit(Role::Temperature), ReadingUnit::Celsius);
        assert_eq!(unit(Role::Humidity), ReadingUnit::Percent);
        assert_eq!(unit(Role::Vpd), ReadingUnit::Kilopascal);
        assert_eq!(unit(Role::Co2), ReadingUnit::PartsPerMillion);
        assert_eq!(unit(Role::Light), ReadingUnit::OnOff);
        assert_eq!(unit(Role::SoilMoisture), ReadingUnit::Percent);
        assert_eq!(unit(Role::Ph), ReadingUnit::Ph);
        assert_eq!(unit(Role::Ec), ReadingUnit::MicrosiemensPerCm);
        for role in [
            Role::Temperature,
            Role::Humidity,
            Role::Vpd,
            Role::SoilMoisture,
        ] {
            assert_ne!(role.spec().band, BandStrategy::Bare, "{}", role.label());
        }
        for role in Role::ALL {
            let bare = matches!(
                role,
                Role::Co2
                    | Role::Light
                    | Role::Ph
                    | Role::Ec
                    | Role::InputPh
                    | Role::RunoffPh
                    | Role::InputEc
                    | Role::RunoffEc
                    | Role::ReservoirPh
                    | Role::ReservoirEc
            );
            assert_eq!(
                role.spec().band == BandStrategy::Bare,
                bare,
                "{}",
                role.label()
            );
        }
    }

    #[test]
    fn reference_readings_bind_to_the_charted_roles_alone() {
        let taken: Vec<Role> = Role::BINDABLE
            .into_iter()
            .filter(|role| role.takes_reference())
            .collect();
        assert_eq!(
            taken,
            vec![
                Role::Temperature,
                Role::Humidity,
                Role::Co2,
                Role::SoilMoisture
            ]
        );
    }

    #[test]
    fn the_card_order_is_the_tables_display_order() {
        // The grow page's Environment section: Air (temperature,
        // humidity, VPD, CO₂) then Root zone (soil moisture, pH, EC).
        assert_eq!(
            Role::card_order(),
            [
                Role::Temperature,
                Role::Humidity,
                Role::Vpd,
                Role::Co2,
                Role::SoilMoisture,
                Role::Ph,
                Role::Ec,
            ]
        );
    }

    #[test]
    fn a_card_position_belongs_to_a_charted_role_alone() {
        // 0 means no card; every other position is used exactly once,
        // and only a role in a charted group carries one.
        let mut positions: Vec<u8> = Role::ALL
            .iter()
            .map(|role| role.spec().display_order)
            .filter(|order| *order != 0)
            .collect();
        positions.sort_unstable();
        assert_eq!(positions, (1_u8..=7).collect::<Vec<u8>>());
        for role in Role::ALL {
            let card = role.spec().display_order != 0;
            assert_eq!(
                card,
                role.spec().group != ChartGroup::Untracked,
                "role {}",
                role.label()
            );
        }
    }

    #[test]
    fn only_bindable_card_roles_chip_when_unbound() {
        // A missing binding can only hide the card of a role a
        // binding feeds; VPD and the pH/EC pairs derive theirs.
        let chipping: Vec<Role> = Role::card_order()
            .into_iter()
            .filter(|role| role.spec().chips_when_unbound)
            .collect();
        assert_eq!(
            chipping,
            [
                Role::Temperature,
                Role::Humidity,
                Role::Co2,
                Role::SoilMoisture
            ]
        );
        for role in Role::ALL {
            assert_eq!(
                role.spec().chips_when_unbound,
                role.spec().display_order != 0 && Role::BINDABLE.contains(&role),
                "role {}",
                role.label()
            );
        }
    }
}
