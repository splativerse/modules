//! Independent material queries. The caller owns source selection, phase and footprint.

pub mod tiling;

use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct Finish {
    pub origin: String,
    pub source_roughness: f64,
    pub moisture: Option<f64>,
    pub locked: bool,
    pub rule: &'static str,
    pub reason: &'static str,
    pub roughness: f64,
}

/// Apply the study's non-ice ground response to an opted-in source.
/// Roughness and moisture are linear fractions. Missing evidence retains the source.
pub fn resolve(origin: &str, roughness: f64, moisture: Option<f64>, locked: bool) -> Finish {
    let mut finish = Finish {
        origin: origin.to_owned(),
        source_roughness: roughness,
        moisture,
        locked,
        rule: "materia.wetting.v1",
        roughness,
        reason: "",
    };
    finish.reason = match moisture {
        _ if locked => "Source locks its authored finish",
        _ if !(0.0..=1.0).contains(&roughness) => "Skipped wetting, invalid source roughness",
        None => "Skipped wetting, moisture unknown",
        Some(m) if !(0.0..=1.0).contains(&m) => "Skipped wetting, moisture outside [0, 1]",
        Some(0.0) => "Measured dry",
        Some(m) => {
            finish.roughness = wet_roughness(roughness, m);
            "Subtract 0.38 times moisture from source roughness, bounded below by zero"
        }
    };
    finish
}

#[derive(Debug, Serialize)]
pub struct Prediction {
    pub mass_kg: f64,
    pub volume_m3: Option<f64>,
    pub fluid_kg_m3: Option<f64>,
    pub gravity_m_s2: f64,
    pub rule: &'static str,
    pub outcome: &'static str,
    pub reason: &'static str,
    pub weight_n: Option<f64>,
    pub max_buoyant_force_n: Option<f64>,
    pub submerged_fraction: Option<f64>,
}

/// Free body in a still liquid. Supply the volume excluded at full immersion,
/// including sealed cavities and excluding flooded ones. Pass None if uncertain.
/// Only a floating body has a predicted equilibrium waterline.
pub fn buoyancy(
    mass_kg: f64,
    volume_m3: Option<f64>,
    fluid_kg_m3: Option<f64>,
    gravity_m_s2: f64,
) -> Prediction {
    let mut prediction = Prediction {
        mass_kg,
        volume_m3,
        fluid_kg_m3,
        gravity_m_s2,
        rule: "materia.buoyancy.v1",
        outcome: "unknown",
        reason: "",
        weight_n: None,
        max_buoyant_force_n: None,
        submerged_fraction: None,
    };
    let positive = |x: f64| x.is_finite() && x > 0.0;
    let weight = mass_kg * gravity_m_s2;
    if !positive(mass_kg) || !positive(gravity_m_s2) || !positive(weight) {
        prediction.reason = "Requires finite positive mass, gravity and weight";
        return prediction;
    }
    prediction.weight_n = Some(weight);
    let (Some(volume), Some(density)) = (volume_m3, fluid_kg_m3) else {
        prediction.reason = match (volume_m3, fluid_kg_m3) {
            (None, None) => "Unknown effective displacement and fluid density",
            (None, _) => "Unknown effective displacement, check flooding",
            _ => "Unknown fluid density",
        };
        return prediction;
    };
    let displaced_kg = density * volume;
    let force = displaced_kg * gravity_m_s2;
    if !positive(density) || !positive(volume) || !positive(force) {
        prediction.reason = "Requires finite positive density, displacement and force";
        return prediction;
    }
    prediction.max_buoyant_force_n = Some(force);
    // Allow roundoff in the density × volume product at the neutral boundary.
    (prediction.outcome, prediction.reason) =
        if (displaced_kg - mass_kg).abs() <= f64::EPSILON * mass_kg {
            (
                "neutral",
                "Displaced mass equals body mass at full immersion",
            )
        } else if displaced_kg > mass_kg {
            prediction.submerged_fraction = Some(mass_kg / displaced_kg);
            ("floats", "Full immersion displaces more than the body mass")
        } else {
            ("sinks", "Full immersion displaces less than the body mass")
        };
    prediction
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rock_ground_matches_the_study() {
        for (moisture, expected) in [(0.0, 0.94), (0.5, 0.75), (1.0, 0.56)] {
            let finish = resolve("rock", 0.94, Some(moisture), false);
            assert!((finish.roughness - expected).abs() < 1e-12);
            assert_eq!(finish.source_roughness, 0.94);
        }
        assert_eq!(resolve("stone", 0.1, Some(1.0), false).roughness, 0.0);
    }

    #[test]
    fn locks_and_missing_evidence_have_distinct_reasons() {
        let locked = resolve("lens", 0.02, Some(1.0), true);
        assert_eq!(locked.origin, "lens");
        assert_eq!(locked.roughness, 0.02);
        let dry = resolve("stone", 0.79, Some(0.0), false);
        for moisture in [None, Some(-0.1), Some(1.1), Some(f64::NAN)] {
            let skipped = resolve("stone", 0.79, moisture, false);
            assert_eq!(skipped.roughness, dry.roughness);
            assert_ne!(skipped.reason, dry.reason);
            assert_ne!(skipped.reason, locked.reason);
        }
    }

    #[test]
    fn ice_in_two_liquids() {
        let water = buoyancy(917.0, Some(1.0), Some(1000.0), 9.81);
        assert_eq!(water.outcome, "floats");
        assert_eq!(water.submerged_fraction, Some(0.917));
        assert_eq!(water.max_buoyant_force_n, Some(9810.0));
        let methane = buoyancy(917.0, Some(1.0), Some(422.0), 9.81);
        assert_eq!(methane.outcome, "sinks");
        assert_eq!(methane.submerged_fraction, None);
        assert!(methane.max_buoyant_force_n.unwrap() < methane.weight_n.unwrap());
    }

    #[test]
    fn effective_volume_controls_a_hollow_vessel() {
        let vessel = |volume| buoyancy(20.0, volume, Some(1000.0), 1.62);
        assert_eq!(vessel(Some(0.1)).outcome, "floats"); // sealed
        assert_eq!(vessel(Some(0.02)).outcome, "neutral");
        assert_eq!(vessel(Some(0.003)).outcome, "sinks"); // flooded
        assert_eq!(vessel(None).outcome, "unknown");
    }

    #[test]
    fn withhold_unsupported_predictions() {
        for result in [
            buoyancy(1.0, Some(0.1), None, 9.81),
            buoyancy(1.0, None, None, 9.81),
            buoyancy(1.0, Some(0.1), Some(1000.0), 0.0),
            buoyancy(1.0, Some(-0.1), Some(1000.0), 9.81),
            buoyancy(1.0, Some(0.1), Some(f64::NAN), 9.81),
        ] {
            assert_eq!(result.outcome, "unknown");
            assert_eq!(result.max_buoyant_force_n, None);
            assert_eq!(result.submerged_fraction, None);
        }
    }
}

pub mod provider;

/// Linear reflectance and dielectric roughness of a two-parent detrital
/// mixture. Endmembers are estimates. Area shares are independent of
/// current water contact. Wear accumulates during transport.
pub fn regolith(basalt: f64, gravel: f64, fines: f64, abrasion: f64, moisture: f64) -> [f32; 4] {
    let rock = [0.31, 0.262, 0.213];
    let mafic = [0.064, 0.072, 0.086];
    let silt = [0.46, 0.322, 0.172];
    let mut out = [0f32; 4];
    for i in 0..3 {
        let parent = rock[i] + basalt * (mafic[i] - rock[i]);
        let dry = parent * (1. - gravel - fines)
            + gravel * (0.76 + 0.16 * abrasion) * parent
            + fines * (0.65 * silt[i] + 0.35 * parent);
        out[i] = (dry * (1. - 0.56 * moisture)) as f32;
    }
    out[3] = wet_roughness(0.74 + 0.15 * fines - 0.20 * abrasion * gravel, moisture) as f32;
    out
}
fn wet_roughness(base: f64, moisture: f64) -> f64 {
    (base - 0.38 * moisture).max(0.)
}

#[test]
fn independent_wear_and_water() {
    let dry = regolith(0.2, 0.7, 0.1, 0.8, 0.);
    let wet = regolith(0.2, 0.7, 0.1, 0.8, 1.);
    let dark = regolith(0.9, 0.7, 0.1, 0.8, 0.);
    assert!(wet[0] < dry[0] && dark[0] < dry[0]);
    assert_eq!(dry[3], dark[3]);
    assert!((dry[3] - wet[3] - 0.38).abs() < 1e-6);
    assert!(regolith(0.2, 0.7, 0.1, 0., 0.)[3] > dry[3]);
}
