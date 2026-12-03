//! Localised display labels for core domain enums (loc ticket 02).
//!
//! Pure mapping helpers: a [`Locale`] in, a catalog-backed label out.
//! Call sites read the locale reactively — `i18n.get_locale()` inside
//! a render closure or `td_string!` through the context — so a locale
//! swap re-renders. Native tests pin the mappings via `Locale::en`
//! (which must reproduce the core `display()` spellings) and
//! `Locale::de`.

use crate::i18n::Locale;
use leaflog_core::Phase;
use leaflog_core::actions::{ActionGroup, ActionType, FactField};
use leaflog_core::appearance;
use leaflog_core::feed::FittedPhase;
use leaflog_core::grows::GrowStatus;
use leaflog_core::role::Role;
use leaflog_core::units::{Measure, UnitSystem};
use leptos_i18n::td_string;

/// The display label for a grow phase in the given locale.
#[must_use]
pub fn phase_label(locale: Locale, phase: Phase) -> String {
    match phase {
        Phase::Germination => td_string!(locale, phases.germination).to_owned(),
        Phase::Seedling => td_string!(locale, phases.seedling).to_owned(),
        Phase::Vegetative => td_string!(locale, phases.vegetative).to_owned(),
        Phase::Flower => td_string!(locale, phases.flower).to_owned(),
        Phase::Drying => td_string!(locale, phases.drying).to_owned(),
        Phase::Curing => td_string!(locale, phases.curing).to_owned(),
    }
}

/// The short action caption for the given locale (same wording
/// contract as the core `ActionType::display()` spellings).
#[must_use]
pub fn action_label(locale: Locale, kind: ActionType) -> String {
    match kind {
        ActionType::Lights => td_string!(locale, actions.lights).to_owned(),
        ActionType::Water => td_string!(locale, actions.water).to_owned(),
        ActionType::Feed => td_string!(locale, actions.feed).to_owned(),
        ActionType::TrimDefoliate => td_string!(locale, actions.trim_defoliate).to_owned(),
        ActionType::Train => td_string!(locale, actions.train).to_owned(),
        ActionType::Transplant => td_string!(locale, actions.transplant).to_owned(),
        ActionType::Flip => td_string!(locale, actions.flip).to_owned(),
        ActionType::PhaseChange => td_string!(locale, actions.phase_change).to_owned(),
        ActionType::PestIpm => td_string!(locale, actions.pest_ipm).to_owned(),
        ActionType::EnvChange => td_string!(locale, actions.env_change).to_owned(),
        ActionType::LightChange => td_string!(locale, actions.light_change).to_owned(),
        ActionType::Measurement => td_string!(locale, actions.measurement).to_owned(),
        ActionType::Photo => td_string!(locale, actions.photo).to_owned(),
        ActionType::Note => td_string!(locale, actions.note).to_owned(),
        ActionType::TrichomeCheck => td_string!(locale, actions.trichome_check).to_owned(),
        ActionType::Harvest => td_string!(locale, actions.harvest).to_owned(),
        ActionType::DryCureCheck => td_string!(locale, actions.dry_cure_check).to_owned(),
    }
}

/// The action caption for a stored wire label (e.g. from a timeline
/// entry): the catalog label for known kinds, the raw label for
/// unknown ones.
#[must_use]
pub fn action_label_for_kind(locale: Locale, kind: &str) -> String {
    ActionType::all()
        .iter()
        .find(|known| known.label() == kind)
        .map_or_else(|| kind.to_owned(), |&known| action_label(locale, known))
}

/// The quick-add dialog's heading for one action group, in the given
/// locale.
#[must_use]
pub fn action_group_label(locale: Locale, group: ActionGroup) -> String {
    match group {
        ActionGroup::Watering => td_string!(locale, quick_add.group_watering).to_owned(),
        ActionGroup::PlantCare => td_string!(locale, quick_add.group_plant_care).to_owned(),
        ActionGroup::Environment => td_string!(locale, quick_add.group_environment).to_owned(),
        ActionGroup::Observations => td_string!(locale, quick_add.group_observations).to_owned(),
        ActionGroup::Milestones => td_string!(locale, quick_add.group_milestones).to_owned(),
    }
}

/// The caption of one fact field, shared by the form that captures
/// it and the timeline that shows it; measure captions name the
/// unit system's symbol (D177).
#[must_use]
pub fn fact_label(locale: Locale, field: FactField, units: UnitSystem) -> String {
    match field {
        FactField::VolumeMl => {
            td_string!(locale, fact.volume, unit = Measure::Volume.symbol(units))
        }
        FactField::InputPh => td_string!(locale, fact.input_ph).to_owned(),
        FactField::RunoffPh => td_string!(locale, fact.runoff_ph).to_owned(),
        FactField::InputEcUs => td_string!(locale, fact.input_ec).to_owned(),
        FactField::RunoffEcUs => td_string!(locale, fact.runoff_ec).to_owned(),
        FactField::Recipe => td_string!(locale, fact.recipe).to_owned(),
        FactField::CanopyHeightCm => td_string!(
            locale,
            fact.canopy_height,
            unit = Measure::Length.symbol(units)
        ),
        FactField::PlantHeightCm => td_string!(
            locale,
            fact.plant_height,
            unit = Measure::Length.symbol(units)
        ),
        FactField::DimPct => td_string!(locale, fact.dim_pct).to_owned(),
        FactField::WetWeightG => td_string!(
            locale,
            fact.wet_weight,
            unit = Measure::Weight.symbol(units)
        ),
        FactField::CloudyPct => td_string!(locale, fact.cloudy_pct).to_owned(),
        FactField::AmberPct => td_string!(locale, fact.amber_pct).to_owned(),
    }
}

/// How an appearance tag renders in the given locale: the catalog
/// label for canonical tags (old spellings under the merged entry's
/// label) and the raw string for unknown free-form tags.
#[must_use]
pub fn appearance_label(locale: Locale, tag: &str) -> String {
    match appearance::canonical_tag(tag) {
        "healthy" => td_string!(locale, appearance.healthy).to_owned(),
        "praying" => td_string!(locale, appearance.praying).to_owned(),
        "dark_green" => td_string!(locale, appearance.dark_green).to_owned(),
        "light_green" => td_string!(locale, appearance.light_green).to_owned(),
        "yellowing" => td_string!(locale, appearance.yellowing).to_owned(),
        "purple_stems" => td_string!(locale, appearance.purple_stems).to_owned(),
        "canoeing" => td_string!(locale, appearance.canoeing).to_owned(),
        "bleaching" => td_string!(locale, appearance.bleaching).to_owned(),
        "droop" => td_string!(locale, appearance.droop).to_owned(),
        "tip_burn" => td_string!(locale, appearance.tip_burn).to_owned(),
        "nutrient_burn" => td_string!(locale, appearance.nutrient_burn).to_owned(),
        "fox_tailing" => td_string!(locale, appearance.fox_tailing).to_owned(),
        "stretchy" => td_string!(locale, appearance.stretchy).to_owned(),
        "short" => td_string!(locale, appearance.short).to_owned(),
        other => other.to_owned(),
    }
}

/// The grow status caption for the given locale.
#[must_use]
pub fn status_label(locale: Locale, status: GrowStatus) -> String {
    match status {
        GrowStatus::Active => td_string!(locale, status.active).to_owned(),
        GrowStatus::Archived => td_string!(locale, status.archived).to_owned(),
    }
}

/// The grow medium display label for the given locale; the three
/// known substrates map to catalog strings, a user-defined value
/// echoes through verbatim (matching the header glyph: an unknown
/// value must never render as something it is not).
#[must_use]
pub fn substrate_label(locale: Locale, substrate: &str) -> String {
    match substrate {
        "soil" => td_string!(locale, form.substrate_soil).to_owned(),
        "coco" => td_string!(locale, form.substrate_coco).to_owned(),
        "hydro" => td_string!(locale, form.substrate_hydro).to_owned(),
        other => other.to_owned(),
    }
}

/// The appearance category heading for the given locale (the group
/// caption above one set of trait checkboxes).
#[must_use]
pub fn appearance_category_label(locale: Locale, category: appearance::Category) -> String {
    match category {
        appearance::Category::OverallHealth => {
            td_string!(locale, form.cat_overall_health).to_owned()
        }
        appearance::Category::Colour => td_string!(locale, form.cat_colour).to_owned(),
        appearance::Category::LightStress => td_string!(locale, form.cat_light_stress).to_owned(),
        appearance::Category::NutrientAndWater => {
            td_string!(locale, form.cat_nutrient_water).to_owned()
        }
        appearance::Category::GrowthShape => td_string!(locale, form.cat_growth_shape).to_owned(),
    }
}

/// The fitted-plan phase name for a `FittedPhase`; the four known
/// phases map to catalog strings (no echo arm needed — the enum is
/// closed).
#[must_use]
pub fn fitted_phase_label(locale: Locale, phase: FittedPhase) -> String {
    match phase {
        FittedPhase::Propagation => td_string!(locale, schedules.phase_propagation).to_owned(),
        FittedPhase::Veg => td_string!(locale, schedules.phase_veg).to_owned(),
        FittedPhase::Flower => td_string!(locale, schedules.phase_flower).to_owned(),
        FittedPhase::Water => td_string!(locale, schedules.phase_water).to_owned(),
    }
}

/// The display label for a binding role in the given locale; the
/// seven bindable roles map to catalog strings, every other role
/// echoes its wire label (matching the entity map's tolerant
/// rendering).
#[must_use]
pub fn binding_role_label(locale: Locale, role: Role) -> String {
    match role {
        Role::Temperature => td_string!(locale, binding.role_temperature).to_owned(),
        Role::Humidity => td_string!(locale, binding.role_humidity).to_owned(),
        Role::Co2 => td_string!(locale, binding.role_co2).to_owned(),
        Role::SoilMoisture => td_string!(locale, binding.role_soil_moisture).to_owned(),
        Role::Vpd => td_string!(locale, binding.role_vpd).to_owned(),
        Role::Light => td_string!(locale, binding.role_light).to_owned(),
        Role::ReservoirPh => td_string!(locale, binding.role_reservoir_ph).to_owned(),
        Role::ReservoirEc => td_string!(locale, binding.role_reservoir_ec).to_owned(),
        other => other.label().to_owned(),
    }
}

/// The chart card title for a history role in the given locale; the
/// titles double as the not-measured card's chip labels, so both go
/// through this one mapping. Roles without a card echo their wire
/// label.
#[must_use]
pub fn chart_title(locale: Locale, role: Role) -> String {
    match role {
        Role::Temperature => td_string!(locale, env.chart_temperature).to_owned(),
        Role::Humidity => td_string!(locale, env.chart_humidity).to_owned(),
        Role::Vpd => td_string!(locale, env.chart_vpd).to_owned(),
        Role::Co2 => td_string!(locale, env.chart_co2).to_owned(),
        Role::SoilMoisture => td_string!(locale, env.chart_soil_moisture).to_owned(),
        Role::Ph => td_string!(locale, env.chart_ph).to_owned(),
        Role::Ec => td_string!(locale, env.chart_ec).to_owned(),
        other => other.label().to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Locale, action_group_label, action_label, action_label_for_kind, appearance_category_label,
        appearance_label, binding_role_label, chart_title, fact_label, fitted_phase_label,
        phase_label, status_label, substrate_label,
    };
    use leaflog_core::Phase;
    use leaflog_core::actions::{ActionGroup, ActionType, FactField};
    use leaflog_core::feed::FittedPhase;
    use leaflog_core::grows::GrowStatus;
    use leaflog_core::role::Role;
    use leaflog_core::units::UnitSystem;

    /// English reproduces the core spellings one-to-one: the charts,
    /// timeline and pickers showed these exact strings before keying.
    #[test]
    fn english_matches_the_core_spellings() {
        for phase in Phase::all() {
            assert_eq!(
                phase_label(Locale::en, phase),
                crate::phase_pick::phase_display(phase)
            );
        }
        for kind in ActionType::all() {
            assert_eq!(action_label(Locale::en, kind), kind.display());
        }
        assert_eq!(status_label(Locale::en, GrowStatus::Active), "Active");
        assert_eq!(status_label(Locale::en, GrowStatus::Archived), "Archived");
    }

    /// A fact caption names the unit system's symbol when the field
    /// is a measure, and the form and the timeline read the same text.
    #[test]
    fn fact_labels_carry_the_unit_symbol() {
        assert_eq!(
            fact_label(Locale::en, FactField::VolumeMl, UnitSystem::Metric),
            "Volume (ml)"
        );
        assert_eq!(
            fact_label(Locale::en, FactField::VolumeMl, UnitSystem::Imperial),
            "Volume (fl oz)"
        );
        assert_eq!(
            fact_label(Locale::en, FactField::CanopyHeightCm, UnitSystem::Metric),
            "Height above canopy (cm)"
        );
        assert_eq!(
            fact_label(Locale::en, FactField::InputEcUs, UnitSystem::Metric),
            "EC in (µS/cm)"
        );
        assert_eq!(
            fact_label(Locale::de, FactField::WetWeightG, UnitSystem::Metric),
            "Nassgewicht (g)"
        );
        assert_eq!(
            fact_label(Locale::de, FactField::CloudyPct, UnitSystem::Metric),
            "Trüb (%)"
        );
    }

    /// The German catalog is reachable through the same helpers.
    #[test]
    fn german_labels_render() {
        assert_eq!(phase_label(Locale::de, Phase::Flower), "Blüte");
        assert_eq!(phase_label(Locale::de, Phase::Drying), "Trocknung");
        assert_eq!(phase_label(Locale::de, Phase::Curing), "Aushärten");
        assert_eq!(action_label(Locale::de, ActionType::Water), "Gießen");
        assert_eq!(
            action_label(Locale::de, ActionType::TrichomeCheck),
            "Trichome"
        );
        assert_eq!(status_label(Locale::de, GrowStatus::Active), "Aktiv");
        assert_eq!(substrate_label(Locale::de, "soil"), "Erde");
    }

    /// The three known media map to catalog strings; a user-defined
    /// medium echoes through unchanged (no catalogue left to leak in).
    #[test]
    fn substrate_labels_map_and_echo() {
        assert_eq!(substrate_label(Locale::en, "soil"), "Soil");
        assert_eq!(substrate_label(Locale::en, "coco"), "Coco");
        assert_eq!(substrate_label(Locale::en, "hydro"), "Hydro");
        assert_eq!(substrate_label(Locale::de, "hydro"), "Hydro");
        assert_eq!(substrate_label(Locale::en, "peat/perlite"), "peat/perlite");
        assert_eq!(substrate_label(Locale::de, ""), "");
    }

    /// Old appearance spellings render under the merged entry; free
    /// form tags echo through in both locales.
    #[test]
    fn appearance_tags_map_and_echo() {
        assert_eq!(appearance_label(Locale::en, "canoe"), "Canoeing");
        assert_eq!(appearance_label(Locale::de, "canoeing"), "Kahnblätter");
        assert_eq!(appearance_label(Locale::de, "praying"), "Aufgerichtet");
        assert_eq!(appearance_label(Locale::en, "frost bite"), "frost bite");
        assert_eq!(appearance_label(Locale::de, "frost bite"), "frost bite");
    }

    /// Chart titles spell the card headings (and chip labels); roles
    /// without a card echo their wire label.
    #[test]
    fn chart_titles_cover_every_role() {
        assert_eq!(chart_title(Locale::en, Role::Temperature), "Temperature");
        assert_eq!(
            chart_title(Locale::de, Role::SoilMoisture),
            "Substratfeuchte"
        );
        assert_eq!(chart_title(Locale::en, Role::Light), "light");
    }

    /// Stored action labels render localised; unknown ones echo.
    #[test]
    fn action_kind_labels_map_and_echo() {
        assert_eq!(action_label_for_kind(Locale::en, "trim_defoliate"), "Trim");
        assert_eq!(action_label_for_kind(Locale::de, "flip"), "Flip 12/12");
        assert_eq!(
            action_label_for_kind(Locale::en, "seeds popped"),
            "seeds popped"
        );
    }

    /// The dialog's five headings read in group order, in both
    /// catalogues (the e2e dialog oracle spells these).
    #[test]
    fn action_group_headings_map_in_dialog_order() {
        let headings: Vec<String> = ActionGroup::ALL
            .into_iter()
            .map(|group| action_group_label(Locale::en, group))
            .collect();
        assert_eq!(
            headings,
            [
                "Watering & feeding",
                "Plant care",
                "Environment",
                "Observations",
                "Milestones"
            ]
        );
        let headings: Vec<String> = ActionGroup::ALL
            .into_iter()
            .map(|group| action_group_label(Locale::de, group))
            .collect();
        assert_eq!(
            headings,
            [
                "Gießen & Düngen",
                "Pflanzenpflege",
                "Umwelt",
                "Beobachtungen",
                "Meilensteine"
            ]
        );
    }

    /// The appearance category headings spell out in both locales.
    /// Fitted-plan phase names render for both locales.
    #[test]
    fn fitted_phase_labels_map() {
        assert_eq!(
            fitted_phase_label(Locale::en, FittedPhase::Propagation),
            "Propagation"
        );
        assert_eq!(fitted_phase_label(Locale::en, FittedPhase::Veg), "Veg");
        assert_eq!(
            fitted_phase_label(Locale::en, FittedPhase::Flower),
            "Flower"
        );
        assert_eq!(fitted_phase_label(Locale::en, FittedPhase::Water), "Water");
        assert_eq!(
            fitted_phase_label(Locale::de, FittedPhase::Propagation),
            "Vermehrung"
        );
        assert_eq!(
            fitted_phase_label(Locale::de, FittedPhase::Veg),
            "Vegetativ"
        );
        assert_eq!(fitted_phase_label(Locale::de, FittedPhase::Flower), "Blüte");
        assert_eq!(fitted_phase_label(Locale::de, FittedPhase::Water), "Wasser");
    }

    #[test]
    fn appearance_categories_map() {
        use leaflog_core::appearance::Category;
        assert_eq!(
            appearance_category_label(Locale::en, Category::OverallHealth),
            "Overall health"
        );
        assert_eq!(
            appearance_category_label(Locale::de, Category::NutrientAndWater),
            "Düngung & Wasser"
        );
    }

    /// Binding role labels: English matches the canonical role
    /// spellings used before keying; German renders the du-form terms
    /// shared with the wizard and the edit page; unknown roles echo
    /// through.
    #[test]
    fn binding_role_labels_map_and_echo() {
        assert_eq!(
            binding_role_label(Locale::en, Role::Temperature),
            "Temperature"
        );
        assert_eq!(
            binding_role_label(Locale::en, Role::ReservoirPh),
            "Reservoir pH"
        );
        assert_eq!(
            binding_role_label(Locale::de, Role::SoilMoisture),
            "Substratfeuchte"
        );
        assert_eq!(binding_role_label(Locale::de, Role::ReservoirEc), "Tank-EC");
        assert_eq!(binding_role_label(Locale::en, Role::Vpd), "VPD");
    }
}
