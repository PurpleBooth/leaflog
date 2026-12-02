//! The structured values logged last per action type, pre-filled by the
//! entry draft (D167).

use std::collections::BTreeMap;

use crate::storage::{self, StorageKey};
use leaflog_core::actions::{ActionDetails, ActionType, FactField};
use serde_json::Value;

pub fn load(kind: ActionType) -> ActionDetails {
    all().remove(kind.label()).unwrap_or_default()
}

pub fn store(kind: ActionType, details: &ActionDetails) {
    let mut map = all();
    remember(&mut map, kind.label(), details);
    storage::store(StorageKey::QuickAddLast, &map);
}

fn remember(map: &mut BTreeMap<String, ActionDetails>, key: &str, details: &ActionDetails) {
    let entry = map.entry(key.to_owned()).or_default();
    for field in FactField::all() {
        if let Some(value) = details.get(field) {
            entry.set(field, Some(value));
        }
    }
    entry.target_phase = None;
}

fn all() -> BTreeMap<String, ActionDetails> {
    parse(storage::load::<BTreeMap<String, Value>>(
        StorageKey::QuickAddLast,
    ))
}

fn parse(values: BTreeMap<String, Value>) -> BTreeMap<String, ActionDetails> {
    values
        .into_iter()
        .filter_map(|(key, value)| {
            serde_json::from_value::<ActionDetails>(value)
                .ok()
                .map(|details| (key, details))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn full(value: f64) -> ActionDetails {
        ActionDetails {
            volume_ml: Some(value),
            input_ph: Some(value),
            runoff_ph: Some(value),
            input_ec_us: Some(1_200),
            runoff_ec_us: Some(1_400),
            recipe: Some(format!("recipe {value}")),
            height_cm: Some(value),
            plant_height_cm: Some(value),
            dim_pct: Some(80),
            weight_g: Some(value),
            cloudy_pct: Some(20),
            amber_pct: Some(5),
            target_phase: Some(leaflog_core::Phase::Flower),
        }
    }

    fn object(raw: &str) -> BTreeMap<String, Value> {
        serde_json::from_str(raw).expect("an object of raw values")
    }

    #[test]
    fn an_entry_without_a_value_keeps_the_remembered_one() {
        let mut map = BTreeMap::new();
        remember(&mut map, "water", &full(250.0));
        remember(&mut map, "water", &ActionDetails::default());
        let water = &map["water"];
        assert_eq!(water.volume_ml, Some(250.0));
        assert_eq!(water.input_ec_us, Some(1_200));
        assert_eq!(water.recipe.as_deref(), Some("recipe 250"));
    }

    #[test]
    fn a_new_value_replaces_the_remembered_one() {
        let mut map = BTreeMap::new();
        remember(&mut map, "water", &full(250.0));
        let changed = ActionDetails {
            volume_ml: Some(300.0),
            ..ActionDetails::default()
        };
        remember(&mut map, "water", &changed);
        assert_eq!(map["water"].volume_ml, Some(300.0));
        assert_eq!(map["water"].input_ph, Some(250.0));
    }

    #[test]
    fn each_action_remembers_its_own_values() {
        let mut map = BTreeMap::new();
        remember(&mut map, "water", &full(250.0));
        remember(&mut map, "feed", &full(4.0));
        assert_eq!(map["water"].volume_ml, Some(250.0));
        assert_eq!(map["feed"].volume_ml, Some(4.0));
        assert_eq!(map.len(), 2);
    }

    #[test]
    fn target_phase_is_never_remembered() {
        let mut map = BTreeMap::new();
        remember(&mut map, "feed", &full(4.0));
        assert_eq!(map["feed"].target_phase, None);
    }

    #[test]
    fn parse_drops_bad_entries_and_keeps_the_rest() {
        let raw = r#"{"water": {"volume_ml": 250}, "feed": 5, "note": "x", "trim_defoliate": {"weight_g": 12.5}}"#;
        let map = parse(object(raw));
        assert_eq!(map.len(), 2);
        assert_eq!(map["water"].volume_ml, Some(250.0));
        assert_eq!(map["trim_defoliate"].weight_g, Some(12.5));
    }

    #[test]
    fn the_map_round_trips_through_json() {
        let mut map = BTreeMap::new();
        remember(&mut map, "water", &full(250.0));
        let raw = serde_json::to_string(&map).expect("map serializes");
        let back = parse(object(&raw));
        assert_eq!(back["water"].volume_ml, Some(250.0));
        assert_eq!(back["water"].recipe.as_deref(), Some("recipe 250"));
    }
}
