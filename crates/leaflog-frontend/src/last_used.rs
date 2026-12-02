//! Last-used structured values per action type (D167): the quick-add
//! bar opens the form the way the grower left it last time. Each
//! field keeps its latest non-empty value, so one entry logged
//! without a volume does not wipe the 250 ml logged before it.
//! Stored per browser under `leaflog.quick-add-last`, keyed by the
//! actions' stable `snake_case` wire keys — the recents' encoding
//! (D127). Notes and appearance tags never carry over.

use std::collections::BTreeMap;

use leaflog_core::actions::{ActionDetails, ActionType};
use serde_json::Value;

/// localStorage key holding the remembered details per action key.
const KEY: &str = "leaflog.quick-add-last";

/// The remembered details for `kind`; nothing stored is an empty set.
pub fn load(kind: ActionType) -> ActionDetails {
    all().remove(kind.label()).unwrap_or_default()
}

/// Remembers `details` as the latest values for `kind`, field by
/// field. A locked-down storage area is ignored — the prefill then
/// simply stays empty.
pub fn store(kind: ActionType, details: &ActionDetails) {
    let mut map = all();
    remember(&mut map, kind.label(), details);
    save(&map);
}

/// Folds `details` into the remembered entry for `key`: a field takes
/// the new value when the entry carries one and keeps the remembered
/// value otherwise. `target_phase` is never remembered — the phase
/// pick composes it at save time (D148).
fn remember(map: &mut BTreeMap<String, ActionDetails>, key: &str, details: &ActionDetails) {
    let entry = map.entry(key.to_owned()).or_default();
    macro_rules! keep {
        ($($field:ident),* $(,)?) => {
            $(
                if details.$field.is_some() {
                    entry.$field = details.$field.clone();
                }
            )*
        };
    }
    keep!(
        volume_ml,
        input_ph,
        runoff_ph,
        input_ec_us,
        runoff_ec_us,
        recipe,
        height_cm,
        plant_height_cm,
        dim_pct,
        weight_g,
        cloudy_pct,
        amber_pct,
    );
    entry.target_phase = None;
}

/// The stored map; a missing or locked-down storage area is empty.
fn all() -> BTreeMap<String, ActionDetails> {
    let stored = web_sys::window()
        .and_then(|window| window.local_storage().ok().flatten())
        .and_then(|storage| storage.get_item(KEY).ok().flatten());
    stored.as_deref().map_or_else(BTreeMap::new, parse)
}

/// Persists the map; a locked-down storage area is ignored.
fn save(map: &BTreeMap<String, ActionDetails>) {
    if let Some(storage) =
        web_sys::window().and_then(|window| window.local_storage().ok().flatten())
        && let Ok(raw) = serde_json::to_string(map)
    {
        let _ = storage.set_item(KEY, &raw);
    }
}

/// Reads stored JSON: an entry that is not an [`ActionDetails`] object
/// is dropped on its own, so one bad entry never clears the rest.
fn parse(raw: &str) -> BTreeMap<String, ActionDetails> {
    let Ok(values) = serde_json::from_str::<BTreeMap<String, Value>>(raw) else {
        return BTreeMap::new();
    };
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

    /// A details set carrying every field, for the merge checks.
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

    #[test]
    fn the_storage_key_is_namespaced_to_leaflog() {
        assert_eq!(KEY, "leaflog.quick-add-last");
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
        let map = parse(raw);
        assert_eq!(map.len(), 2);
        assert_eq!(map["water"].volume_ml, Some(250.0));
        assert_eq!(map["trim_defoliate"].weight_g, Some(12.5));
    }

    #[test]
    fn parse_returns_empty_for_non_object_json() {
        assert!(parse("[1, 2]").is_empty());
        assert!(parse("not json").is_empty());
        assert!(parse("").is_empty());
    }

    #[test]
    fn the_map_round_trips_through_json() {
        let mut map = BTreeMap::new();
        remember(&mut map, "water", &full(250.0));
        let raw = serde_json::to_string(&map).expect("map serializes");
        let back = parse(&raw);
        assert_eq!(back["water"].volume_ml, Some(250.0));
        assert_eq!(back["water"].recipe.as_deref(), Some("recipe 250"));
    }
}
