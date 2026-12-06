//! Property tests for `units`: unit conversions round-trip and the
//! wire labels stay pinned to their serde forms.

mod common;

use common::config;
use leaflog_core::units::{
    Measure, UnitSystem, cm_to_inches, inches_to_cm, sensor_celsius, temperature_value,
};
use proptest::prelude::*;

/// Whether two floats agree to within a relative 1e-9 tolerance.
#[must_use]
fn approx(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 + a.abs().max(b.abs()) * 1e-9
}

/// Either unit system.
fn any_system() -> impl Strategy<Value = UnitSystem> {
    prop_oneof![Just(UnitSystem::Metric), Just(UnitSystem::Imperial),]
}

/// Every measure kind.
const MEASURES: [Measure; 3] = [Measure::Length, Measure::Volume, Measure::Weight];

proptest! {
    #![proptest_config(config())]

    /// A °C temperature converts to °F and back through the sensor
    /// path (`°F` readings enter as display values).
    #[test]
    fn fahrenheit_sensor_round_trips(celsius in -40.0f64..60.0) {
        let fahrenheit = temperature_value(celsius, UnitSystem::Imperial);
        let back = sensor_celsius(fahrenheit, Some("°F"));
        prop_assert!(back.is_some(), "a finite °F reading always converts");
        prop_assert!(approx(back.expect("checked above"), celsius));
    }

    /// A °C temperature converts to kelvin and back through the
    /// sensor path.
    #[test]
    fn kelvin_sensor_round_trips(celsius in -40.0f64..60.0) {
        let kelvin = celsius + 273.15;
        let back = sensor_celsius(kelvin, Some("K"));
        prop_assert!(back.is_some(), "a finite K reading always converts");
        prop_assert!(approx(back.expect("checked above"), celsius));
    }

    /// °C and unitless readings pass straight through.
    #[test]
    fn celsius_and_unitless_readings_pass_through(value in -40.0f64..60.0) {
        prop_assert_eq!(sensor_celsius(value, Some("°C")), Some(value));
        prop_assert_eq!(sensor_celsius(value, None), Some(value));
    }

    /// Unknown unit labels and non-finite values never convert.
    #[test]
    fn unknown_units_and_non_finite_values_never_convert(
        value in -40.0f64..60.0,
        junk in "[a-zA-Z°]{1,4}",
    ) {
        let unit: String = format!("{junk}X");
        prop_assert_eq!(sensor_celsius(value, Some(&unit)), None, "unknown unit {:?}", unit);
        prop_assert_eq!(sensor_celsius(f64::NAN, Some("°C")), None);
        prop_assert_eq!(sensor_celsius(f64::INFINITY, Some("°F")), None);
        prop_assert_eq!(sensor_celsius(f64::NEG_INFINITY, None), None);
    }

    /// Canonicalising a display value and displaying it again returns
    /// the same number, for every measure and system.
    #[test]
    fn canonical_and_display_value_invert_each_other(
        value in -1000.0f64..1000.0,
        system in any_system(),
    ) {
        for measure in MEASURES {
            let round_trip = measure.display_value(measure.canonical(value, system), system);
            prop_assert!(approx(round_trip, value), "{measure:?} {system:?}: {round_trip} != {value}");
        }
    }

    /// Imperial lengths flip exactly between the two unit systems.
    #[test]
    fn inches_and_centimetres_invert_each_other(value in 0.0f64..10_000.0) {
        prop_assert!(approx(cm_to_inches(inches_to_cm(value)), value));
        prop_assert!(approx(inches_to_cm(cm_to_inches(value)), value));
    }

    /// The `label()` of a unit system is exactly its serde wire form.
    #[test]
    fn wire_label_matches_serde(system in any_system()) {
        let wire = serde_json::to_string(&system).expect("unit systems always serialize");
        prop_assert_eq!(wire, format!("\"{}\"", system.label()));
    }
}
