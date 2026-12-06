//! The live Home Assistant wire types (D188): one entity's state,
//! its classified reading and the shared snapshot.
//!
//! The backend serializes them and the frontend deserializes the
//! same definitions (D174).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::units;

/// One live entity state (compact view of what we display).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveEntity {
    /// Entity id, for example `sensor.grow_temperature`.
    pub entity_id: String,
    /// Raw state string ("24.3", "on", ...).
    pub state: String,
    /// Attributes worth showing (unit, friendly name).
    pub attributes: BTreeMap<String, Value>,
}

impl LiveEntity {
    /// The raw state, classified.
    #[must_use]
    pub fn reading(&self) -> Reading {
        Reading::parse(&self.state)
    }

    /// The reported `unit_of_measurement`, when the entity has one.
    #[must_use]
    pub fn unit(&self) -> Option<&str> {
        self.attributes
            .get("unit_of_measurement")
            .and_then(Value::as_str)
    }

    /// The reported `device_class`, when the entity has one.
    #[must_use]
    pub fn device_class(&self) -> Option<&str> {
        self.attributes.get("device_class").and_then(Value::as_str)
    }

    /// Reads a temperature sensor in canonical Celsius.
    #[must_use]
    pub fn temperature_c(&self) -> Option<f64> {
        units::sensor_celsius(self.reading().number()?, self.unit())
    }

    /// A dimmable light's level in percent of full output: HA reports
    /// `brightness` on a 0–255 scale and keeps it while the light is
    /// off, so the lamp advice does not flip every night. `None` when
    /// the entity reports no brightness.
    #[must_use]
    pub fn brightness_pct(&self) -> Option<u8> {
        let brightness = self.attributes.get("brightness")?.as_u64()?;
        u8::try_from(brightness.min(255) * 100 / 255).ok()
    }
}

/// A Supervisor state string, classified.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Reading {
    /// HA's `unavailable`: the entity is offline.
    Unavailable,
    /// HA's `unknown`: no value yet.
    Unknown,
    /// A numeric state.
    Number(f64),
    /// `on` or `off`.
    Binary(bool),
    /// A state Leaflog cannot read (another domain's word, `open`).
    Text,
}

impl Reading {
    /// Classifies a raw Supervisor state string.
    #[must_use]
    pub fn parse(state: &str) -> Self {
        match state.trim().to_ascii_lowercase().as_str() {
            "unavailable" => Self::Unavailable,
            "unknown" => Self::Unknown,
            "on" => Self::Binary(true),
            "off" => Self::Binary(false),
            _ => state.trim().parse().map_or(Self::Text, Self::Number),
        }
    }

    /// Whether the entity is a Dead binding (GLOSSARY): HA reports it
    /// `unavailable` or `unknown`.
    #[must_use]
    pub const fn is_dead(self) -> bool {
        matches!(self, Self::Unavailable | Self::Unknown)
    }

    /// The numeric state, when the reading is one.
    #[must_use]
    pub const fn number(self) -> Option<f64> {
        match self {
            Self::Number(value) => Some(value),
            _ => None,
        }
    }

    /// The reading under the grow's dead-light stance (D159): a dead
    /// light reads as off when the grow says so.
    #[must_use]
    pub const fn under_stance(self, dead_light_as_off: bool) -> Self {
        match self {
            Self::Unavailable | Self::Unknown if dead_light_as_off => Self::Binary(false),
            _ => self,
        }
    }

    /// The reading as a light value: `on`/`off` as 1/0, a numeric
    /// state as itself (a dimmer's percentage), a dead light as 0
    /// under the stance; `None` when there is no value to plot.
    #[must_use]
    pub fn light_value(self, dead_light_as_off: bool) -> Option<f64> {
        match self.under_stance(dead_light_as_off) {
            Self::Binary(on) => Some(f64::from(u8::from(on))),
            reading => reading.number(),
        }
    }
}

/// The shared live-state map plus connection status.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveData {
    /// Whether the Supervisor WebSocket is currently connected.
    pub connected: bool,
    /// Entity states from the last `subscribe_entities` events.
    pub entities: BTreeMap<String, LiveEntity>,
}

impl LiveData {
    /// The initial (offline, empty) snapshot.
    #[must_use]
    pub const fn offline() -> Self {
        Self {
            connected: false,
            entities: BTreeMap::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use serde_json::json;

    use super::{LiveData, LiveEntity, Reading};

    #[test]
    fn a_live_entity_round_trips_through_json_with_todays_field_names() {
        let mut attributes = BTreeMap::new();
        attributes.insert("unit_of_measurement".to_owned(), json!("°C"));
        attributes.insert("friendly_name".to_owned(), json!("Grow temperature"));
        let entity = LiveEntity {
            entity_id: "sensor.grow_temperature".to_owned(),
            state: "24.3".to_owned(),
            attributes,
        };
        let wire = serde_json::to_value(&entity).expect("serializes");
        assert_eq!(
            wire,
            json!({
                "entity_id": "sensor.grow_temperature",
                "state": "24.3",
                "attributes": {
                    "unit_of_measurement": "°C",
                    "friendly_name": "Grow temperature",
                },
            })
        );
        let back: LiveEntity = serde_json::from_value(wire).expect("deserializes");
        assert_eq!(back, entity);

        let snapshot = LiveData {
            connected: true,
            entities: BTreeMap::from([(entity.entity_id.clone(), entity)]),
        };
        let wire = serde_json::to_value(&snapshot).expect("serializes");
        assert_eq!(wire["connected"], json!(true));
        assert_eq!(
            wire["entities"]["sensor.grow_temperature"]["state"],
            json!("24.3")
        );
        let back: LiveData = serde_json::from_value(wire).expect("deserializes");
        assert_eq!(back, snapshot);
    }

    #[test]
    fn readings_keep_their_wire_shapes() {
        for (reading, wire) in [
            (Reading::Unavailable, json!("Unavailable")),
            (Reading::Unknown, json!("Unknown")),
            (Reading::Number(24.3), json!({ "Number": 24.3 })),
            (Reading::Binary(true), json!({ "Binary": true })),
            (Reading::Text, json!("Text")),
        ] {
            assert_eq!(serde_json::to_value(reading).expect("serializes"), wire);
            let back: Reading = serde_json::from_value(wire).expect("deserializes");
            assert_eq!(back, reading);
        }
    }

    #[test]
    fn brightness_is_reported_while_the_light_is_off() {
        let mut attributes = BTreeMap::new();
        attributes.insert("brightness".to_owned(), json!(128));
        let led = LiveEntity {
            entity_id: "light.grow_led".to_owned(),
            state: "off".to_owned(),
            attributes,
        };
        assert_eq!(led.brightness_pct(), Some(50));

        let plain = LiveEntity {
            entity_id: "light.grow_led".to_owned(),
            state: "on".to_owned(),
            attributes: BTreeMap::new(),
        };
        assert_eq!(plain.brightness_pct(), None);
    }

    #[test]
    fn readings_classify_the_supervisor_state_strings() {
        assert_eq!(Reading::parse("24.3"), Reading::Number(24.3));
        assert_eq!(Reading::parse(" UNAVAILABLE "), Reading::Unavailable);
        assert_eq!(Reading::parse("Unknown"), Reading::Unknown);
        assert_eq!(Reading::parse("on"), Reading::Binary(true));
        assert_eq!(Reading::parse("OFF"), Reading::Binary(false));
        assert_eq!(Reading::parse("open"), Reading::Text);
        assert_eq!(Reading::parse(""), Reading::Text);

        assert!(Reading::Unavailable.is_dead());
        assert!(Reading::Unknown.is_dead());
        assert!(!Reading::parse("0.0").is_dead());
        assert!(!Reading::parse("off").is_dead());

        assert_eq!(Reading::parse("-1.5").number(), Some(-1.5));
        assert_eq!(Reading::Binary(true).number(), None);
        assert_eq!(Reading::Unavailable.number(), None);
        assert_eq!(Reading::Text.number(), None);
    }

    #[test]
    fn a_dead_light_reads_as_off_only_under_the_stance() {
        for dead in [Reading::Unavailable, Reading::Unknown] {
            assert_eq!(dead.under_stance(false), dead);
            assert_eq!(dead.under_stance(true), Reading::Binary(false));
        }
        for live in [
            Reading::Binary(true),
            Reading::Binary(false),
            Reading::Number(42.0),
            Reading::Text,
        ] {
            assert_eq!(live.under_stance(true), live);
        }
        assert_eq!(Reading::parse("on").light_value(true), Some(1.0));
        assert_eq!(Reading::parse("OFF").light_value(false), Some(0.0));
        assert_eq!(Reading::parse("42").light_value(true), Some(42.0));
        assert_eq!(Reading::parse("unavailable").light_value(false), None);
        assert_eq!(Reading::parse("unknown").light_value(true), Some(0.0));
        assert_eq!(Reading::Text.light_value(true), None);
    }

    #[test]
    fn a_live_entity_exposes_its_classified_state_and_attributes() {
        let mut attributes = BTreeMap::new();
        attributes.insert("unit_of_measurement".to_owned(), json!("°F"));
        attributes.insert("device_class".to_owned(), json!("temperature"));
        let sensor = LiveEntity {
            entity_id: "sensor.grow_temperature".to_owned(),
            state: " 77 ".to_owned(),
            attributes,
        };
        assert_eq!(sensor.reading(), Reading::Number(77.0));
        assert_eq!(sensor.unit(), Some("°F"));
        assert_eq!(sensor.device_class(), Some("temperature"));
        assert_eq!(sensor.temperature_c(), Some(25.0));

        let plain = LiveEntity {
            entity_id: "sensor.grow_temperature".to_owned(),
            state: "unavailable".to_owned(),
            attributes: BTreeMap::new(),
        };
        assert!(plain.reading().is_dead());
        assert_eq!(plain.unit(), None);
        assert_eq!(plain.device_class(), None);
        assert_eq!(plain.temperature_c(), None);
    }

    #[test]
    fn offline_snapshot_is_empty() {
        let data = LiveData::offline();
        assert!(!data.connected);
        assert!(data.entities.is_empty());
    }
}

#[cfg(test)]
mod brightness_boundaries {
    use super::LiveEntity;
    use serde_json::json;

    fn entity_with_brightness(value: serde_json::Value) -> LiveEntity {
        let mut attributes = std::collections::BTreeMap::new();
        attributes.insert("brightness".to_owned(), value);
        LiveEntity {
            entity_id: "light.grow".to_owned(),
            state: "on".to_owned(),
            attributes,
        }
    }

    /// Full brightness reads as 100 %, and mid-range values do not
    /// alias with a modulo (200 → 78, whose residue would be 110).
    /// Values past the 8-bit scale fail to parse and read as none.
    #[test]
    fn brightness_pct_is_a_true_scale_not_a_residue() {
        assert_eq!(
            entity_with_brightness(json!(255)).brightness_pct(),
            Some(100)
        );
        assert_eq!(
            entity_with_brightness(json!(200)).brightness_pct(),
            Some(78)
        );
        assert_eq!(entity_with_brightness(json!(0)).brightness_pct(), Some(0));
        assert_eq!(
            entity_with_brightness(json!("300")).brightness_pct(),
            None,
            "non-numeric readings never parse"
        );
        assert_eq!(entity_with_brightness(json!("nope")).brightness_pct(), None);
    }
}
