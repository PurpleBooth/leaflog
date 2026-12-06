//! Property tests for `env`: the vapour-pressure-deficit math stays
//! physical (non-negative, monotone in RH, band-anchored) and the RH
//! window inverts the VPD formula.

mod common;

use common::config;
use leaflog_core::Phase;
use leaflog_core::env::{
    rh_window, rh_window_is_empty, saturation_vp_kpa, vpd_band, vpd_in_band, vpd_kpa,
};
use proptest::prelude::*;

/// Whether two floats agree to within a relative 1e-9 tolerance.
#[must_use]
fn approx(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 + a.abs().max(b.abs()) * 1e-9
}

/// A realistic air temperature, °C.
fn any_air() -> impl Strategy<Value = f64> {
    -5.0f64..45.0
}

/// A realistic leaf offset, °C (negative or zero).
fn any_offset() -> impl Strategy<Value = f64> {
    -5.0f64..0.0
}

/// Any grow phase.
fn any_phase() -> impl Strategy<Value = Phase> {
    prop_oneof![
        Just(Phase::Germination),
        Just(Phase::Seedling),
        Just(Phase::Vegetative),
        Just(Phase::Flower),
        Just(Phase::Drying),
        Just(Phase::Curing),
    ]
}

proptest! {
    #![proptest_config(config())]

    /// VPD never goes negative, whatever the inputs do (the clamp is
    /// the physics guard).
    #[test]
    fn vpd_never_goes_negative(
        air in -20.0f64..60.0,
        rh in 0.0f64..100.0,
        offset in -10.0f64..10.0,
    ) {
        prop_assert!(vpd_kpa(air, rh, offset) >= 0.0);
    }

    /// VPD falls as RH rises, at fixed air temperature.
    #[test]
    fn vpd_falls_as_humidity_rises(
        air in any_air(),
        drier in 0.0f64..99.0,
        spread in 1.0f64..40.0,
        offset in any_offset(),
    ) {
        let wetter = (drier + spread).min(100.0);
        prop_assert!(
            vpd_kpa(air, drier, offset) >= vpd_kpa(air, wetter, offset),
            "vpd({drier} %) below vpd({wetter} %)"
        );
    }

    /// Saturated air (100 % RH, no leaf offset) has zero VPD.
    #[test]
    fn saturated_air_has_zero_vpd(air in -20.0f64..60.0) {
        prop_assert!(approx(vpd_kpa(air, 100.0, 0.0), 0.0));
    }

    /// Saturation vapour pressure rises with temperature.
    #[test]
    fn saturation_pressure_rises_with_temperature(cooler in -20.0f64..59.0) {
        let warmer = cooler + 1.0;
        prop_assert!(saturation_vp_kpa(warmer) > saturation_vp_kpa(cooler));
    }

    /// Every phase's band has its edges in order, and the VPD at the
    /// window's mid-RH sits inside the band.
    #[test]
    fn rh_window_midpoint_lands_in_the_band(
        air in any_air(),
        offset in any_offset(),
        phase in any_phase(),
    ) {
        let band = vpd_band(phase);
        prop_assert!(band.0 < band.1, "band edges in order for {phase:?}");
        let window = rh_window(air, offset, band);
        if !rh_window_is_empty(window) {
            let mid_rh = (window.0 + window.1) / 2.0;
            let vpd = vpd_kpa(air, mid_rh, offset);
            prop_assert!(vpd_in_band(vpd, phase), "vpd {vpd} in {band:?} at rh {mid_rh}");
        }
    }

    /// When the RH window is not clipped by the 0–100 % range, its
    /// edges invert exactly back to the band edges.
    #[test]
    fn unclipped_rh_window_edges_invert_to_the_band(
        air in any_air(),
        offset in any_offset(),
        phase in any_phase(),
    ) {
        let band = vpd_band(phase);
        let window = rh_window(air, offset, band);
        if window.0 > 0.0 && window.1 < 100.0 && !rh_window_is_empty(window) {
            let at_low = vpd_kpa(air, window.0, offset);
            let at_high = vpd_kpa(air, window.1, offset);
            prop_assert!(approx(at_low, band.1), "low edge {at_low} != band max {}", band.1);
            prop_assert!(approx(at_high, band.0), "high edge {at_high} != band min {}", band.0);
        }
    }
}
