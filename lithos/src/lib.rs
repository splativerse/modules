//! Mineral footprints in local metres, with a one-square-metre pilot.

pub mod field;
pub mod mesh;
pub mod surface;

use serde::Serialize;
use std::f64::consts::PI;

#[derive(Debug, Serialize, PartialEq)]
pub struct Fragment {
    pub id: u64,
    pub x: f64,
    pub y: f64,
    pub radius_m: f64,
    pub burial_m: f64,
    pub exposure: f64,
    pub rounding: f64,
    pub fracture_relief: f64,
    pub mineral_draw: f64,
    pub admitted: bool,
    pub reason: &'static str,
    pub blocked_by: Option<u64>,
}

// Lithos model.js stream. Keep the study's 32-bit wrapping arithmetic.
struct Stream(u32);

impl Stream {
    fn band(seed: u64, band: u32) -> Self {
        Self(seed as u32 ^ (band * 0x3ab2391))
    }

    fn placement(seed: u64, local: u32) -> Self {
        Self(local ^ 0x5f4a9 ^ (seed >> 32) as u32)
    }

    fn next(&mut self) -> u32 {
        self.0 = self.0.wrapping_add(0x9e3779b9);
        let mut n = self.0;
        n = (n ^ (n >> 16)).wrapping_mul(0x21f0aaad);
        n = (n ^ (n >> 15)).wrapping_mul(0x735a2d97);
        n ^ (n >> 15)
    }

    fn unit(&mut self) -> f64 {
        f64::from(self.next()) / 4294967296.0
    }
}

fn fragment_id(seed: u64, band: u32, slot: usize) -> u64 {
    seed.rotate_left(32) ^ (u64::from(band) << 16) ^ slot as u64
}

// model.js derive for Earth river granite at the default jointing and
// transport settings. Exposure represents history, independent of wetness now.
fn granite(diameter_mm: f64, exposure: f64) -> (f64, f64) {
    river_wear(diameter_mm, exposure, 98.0, 0.84, 0.06)
}

fn river_wear(
    diameter_mm: f64,
    exposure: f64,
    transport_percent: f64,
    resistance: f64,
    solubility: f64,
) -> (f64, f64) {
    let size = ((diameter_mm * 16.0).log2() / 20.0).clamp(0.0, 1.0);
    let wear = exposure * (1.22 - 0.41 * resistance);
    let roll = (wear * transport_percent / 78.0 * (1.2 - 0.46 * size)).min(1.0);
    let cut = wear * 0.07 * 85.0 / 100.0;
    let cracks = wear * 0.22 * 54.0 / 90.0;
    let dissolve = wear * solubility * 77.0 / 100.0;
    let scars = wear * 0.08 * 55.0 / 100.0;
    let joint = 0.74;
    let rounding =
        (0.055 + 0.32 * (1.0 - joint) + 0.93 * roll + 0.19 * dissolve + 0.075 * cut).min(1.0);
    let relief = (0.038 + 0.125 * joint + 0.07 * cracks + 0.055 * scars) * (1.0 - 0.94 * rounding);
    (rounding, relief)
}

/// Return every decision in coarse-to-fine priority order. Only admitted
/// disks occupy ground. Both observed fractions must be in [0, 1].
pub fn scatter(seed: u64, mineral: f64, moisture: f64) -> Vec<Fragment> {
    generate(seed, mineral, moisture, true)
}

/// Unclipped trials for a continuous field. Supply and saturation gates
/// apply here. The caller resolves disk conflicts across owner boundaries.
pub fn trials(seed: u64, mineral: f64, moisture: f64) -> Vec<Fragment> {
    generate(seed, mineral, moisture, false)
}

const BANDS: [(usize, f64, f64); 3] = [(4, 110.0, 196.0), (8, 29.0, 82.0), (12, 4.4, 21.0)];
pub fn trial_count() -> usize {
    BANDS.iter().map(|b| b.0).sum()
}

fn generate(seed: u64, mineral: f64, moisture: f64, isolated: bool) -> Vec<Fragment> {
    assert!((0.0..=1.0).contains(&mineral));
    assert!((0.0..=1.0).contains(&moisture));

    // fields.js bandLimits for a 200 mm reference and zero sorting.
    let mut decisions: Vec<Fragment> = Vec::with_capacity(trial_count());
    for (index, (count, min, max)) in BANDS.into_iter().enumerate() {
        let band = index as u32 + 1;
        let mut rng = Stream::band(seed, band);
        for slot in 0..count {
            let local = rng.next();
            let diameter_mm = min * (max / min).powf(rng.unit());
            let radius_m = diameter_mm / 2000.0;
            let exposure = rng.unit();
            let burial_m = radius_m * rng.unit();
            let mineral_draw = rng.unit();
            let (rounding, fracture_relief) = granite(diameter_mm, exposure);

            // One proposal per slot. Rejections never advance a later slot.
            let mut place = Stream::placement(seed, local);
            let inset = if isolated { radius_m } else { 0.0 };
            let x = inset + (1.0 - 2.0 * inset) * place.unit();
            let y = inset + (1.0 - 2.0 * inset) * place.unit();
            let mut blocked_by = None;
            let reason = if band == 3 && moisture >= 0.95 {
                "saturated_fines"
            } else if mineral_draw >= mineral {
                "mineral_supply"
            } else if !isolated {
                "admitted"
            } else if let Some(other) = decisions.iter().find(|other| {
                other.admitted
                    && (x - other.x).powi(2) + (y - other.y).powi(2)
                        < (radius_m + other.radius_m).powi(2)
            }) {
                blocked_by = Some(other.id);
                "occupied"
            } else {
                "admitted"
            };
            decisions.push(Fragment {
                id: fragment_id(seed, band, slot),
                x,
                y,
                radius_m,
                burial_m,
                exposure,
                rounding,
                fracture_relief,
                mineral_draw,
                admitted: reason == "admitted",
                reason,
                blocked_by,
            });
        }
    }
    decisions
}

/// Compact sphere mass (kg) and full-immersion displacement (m³).
pub fn ice_boulder(radius_m: f64, density_kg_m3: f64) -> (f64, f64) {
    assert!(radius_m.is_finite() && radius_m > 0.0);
    assert!(density_kg_m3.is_finite() && density_kg_m3 > 0.0);
    let volume = (4.0 / 3.0) * PI * radius_m.powi(3);
    let mass = density_kg_m3 * volume;
    assert!(mass.is_finite() && mass > 0.0);
    (mass, volume)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn study_controls() {
        // Captured from studies 6e16e25 and aa54ea8 before translation.
        for (exposure, rounding, relief) in [
            (0.0, 0.1382, 0.113547006),
            (0.48, 0.6015549909877128, 0.05883672947418705),
            (1.0, 1.0, 0.008442569760000008),
        ] {
            let (r, h) = granite(200.0, exposure);
            assert!((r - rounding).abs() < 1e-12 && (h - relief).abs() < 1e-12);
        }
        let patch = scatter(1729, 1.0, 0.0);
        for (i, diameter_mm) in [
            (0, 112.17177340212753),
            (4, 67.39719461067688),
            (12, 11.01014785505852),
        ] {
            assert!((patch[i].radius_m * 2000.0 - diameter_mm).abs() < 1e-12);
        }
    }

    #[test]
    fn replay_and_saturation() {
        let dry = scatter(1729, 1.0, 0.0);
        assert_eq!(dry, scatter(1729, 1.0, 0.0));
        let wet = scatter(1729, 1.0, 0.95);
        assert_eq!(&wet[..12], &dry[..12]);
        assert!(dry[12..].iter().any(|f| f.admitted));
        assert!(wet[12..]
            .iter()
            .all(|f| !f.admitted && f.reason == "saturated_fines"));
        assert!(scatter(1729, 0.0, 0.0).iter().all(|f| !f.admitted));
    }

    #[test]
    fn bounded_non_overlapping_footprints() {
        let mut conflicts = 0;
        for seed in [0, 7, 199, 1729, u64::MAX] {
            let patch = scatter(seed, 1.0, 0.0);
            assert_eq!(patch.len(), 24);
            for (i, f) in patch.iter().enumerate() {
                for c in [f.x, f.y] {
                    assert!(c >= f.radius_m && c + f.radius_m < 1.0);
                }
                assert!(patch[..i].iter().all(|other| other.id != f.id));
                let overlap = patch[..i].iter().find(|other| {
                    other.admitted
                        && (f.x - other.x).hypot(f.y - other.y) < f.radius_m + other.radius_m
                });
                assert_eq!(f.admitted, overlap.is_none());
                assert_eq!(f.blocked_by, overlap.map(|other| other.id));
                conflicts += usize::from(overlap.is_some());
            }
        }
        assert!(conflicts > 0);
    }

    #[test]
    fn compact_ice() {
        let (kg, m3) = ice_boulder(0.5, 917.0);
        assert!((m3 - PI / 6.0).abs() < 1e-15);
        assert!((kg - 917.0 * PI / 6.0).abs() < 1e-12);
    }
}

pub mod provider;
