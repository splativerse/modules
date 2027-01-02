//! Size bands and mixed sediment from the Lithos river study.
//! Placement is local to a square. All proportions are in [0, 1].

use super::{fragment_id, river_wear, Stream};
use serde::Serialize;
use splat_provider::{fraction, Invalid, Provider};
use std::f64::consts::{PI, TAU};

pub struct RiverBed;

#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Habitat {
    pub side_m: f64,
    /// Total ground available to mineral disks, including the coarse bands.
    pub available_m2: f64,
    pub wet_share: f64,
    pub source_mm: f64,
    /// Requested large, medium and small trials, in priority order.
    pub counts: [usize; 3],
    pub sorting: f64,
    pub form: f64,
    pub basalt_share: f64,
    pub exposure: f64,
    pub transport: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Band {
    Large = 1,
    Medium = 2,
    Small = 3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Material {
    Granite,
    Basalt,
}

#[derive(Debug, PartialEq, Serialize)]
pub enum Decision {
    Admitted,
    Occupied(u64),
    InsufficientArea,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Clast {
    pub id: u64,
    pub band: Band,
    pub x: f64,
    pub y: f64,
    pub radius_m: f64,
    pub burial_m: f64,
    pub material: Material,
    pub form: f64,
    pub yaw_rad: f64,
    pub rounding: f64,
    pub fracture_relief: f64,
    pub decision: Decision,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Population {
    pub material: Material,
    pub count: usize,
    pub occupied_m2: f64,
    /// Contributions to the whole sediment mix, weighted by admitted area.
    pub fines_share: f64,
    pub gravel_share: f64,
}

#[derive(Debug, PartialEq, Serialize)]
pub enum SkippedFines {
    Saturated(usize),
    InsufficientArea(usize),
}

#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Bed {
    pub trials: Vec<Clast>,
    pub skipped_fines: Option<SkippedFines>,
    pub occupied_m2: f64,
    pub sediment: Vec<Population>,
}

// fields.js bands and bandLimits. Preserve the grain floor even when
// both ends of the range collapse to a single diameter.
const BANDS: [(Band, usize); 3] = [(Band::Large, 24), (Band::Medium, 96), (Band::Small, 360)];

fn limits_mm(band: Band, source: f64, sorting: f64) -> [f64; 2] {
    let (low, high, size): (f64, f64, f64) = match band {
        Band::Large => (0.55, 0.98, source),
        Band::Medium => (0.145, 0.41, source),
        Band::Small => (0.022, 0.105, source.min(5600.0)),
    };
    let center = (low * high).sqrt();
    let half = (high / low).ln() * (0.5 - 0.4 * sorting);
    [-half, half].map(|x| (center * x.exp() * size).max(0.0625))
}

impl Provider for RiverBed {
    const NAME: &'static str = "lithos.river-bed";
    const REVISION: u32 = 1;
    type Input = Habitat;
    type Output = Bed;

    fn generate(owner: u64, site: Habitat) -> Result<Bed, Invalid> {
        if !(0.0625..=64000.0).contains(&site.source_mm) {
            return Err(Invalid("source_mm"));
        }
        if site.side_m < site.source_mm / 1000.0 || !site.side_m.powi(2).is_finite() {
            return Err(Invalid("side_m"));
        }
        if !(0.0..=site.side_m.powi(2)).contains(&site.available_m2) {
            return Err(Invalid("available_m2"));
        }
        fraction("wet_share", site.wet_share)?;
        fraction("sorting", site.sorting)?;
        fraction("form", site.form)?;
        fraction("basalt_share", site.basalt_share)?;
        fraction("exposure", site.exposure)?;
        fraction("transport", site.transport)?;

        let mut bed = Bed::default();
        for ((band, limit), count) in BANDS.into_iter().zip(site.counts) {
            if count > limit {
                return Err(Invalid("counts"));
            }
            let [min, max] = limits_mm(band, site.source_mm, site.sorting);
            let mut rng = Stream::band(owner, band as u32);
            for slot in 0..count {
                // No per-slot draws, placement or wear for the skipped suffix.
                if band == Band::Small {
                    let remaining = count - slot;
                    if site.wet_share >= 0.95 {
                        bed.skipped_fines = Some(SkippedFines::Saturated(remaining));
                        break;
                    }
                    if bed.occupied_m2 + PI * (min / 2000.0).powi(2) > site.available_m2 {
                        bed.skipped_fines = Some(SkippedFines::InsufficientArea(remaining));
                        break;
                    }
                }

                bed.try_clast(owner, &site, band, slot, &mut rng, [min, max]);
            }
        }
        bed.compose(site.sorting);
        Ok(bed)
    }
}

impl Bed {
    fn try_clast(
        &mut self,
        owner: u64,
        site: &Habitat,
        band: Band,
        slot: usize,
        rng: &mut Stream,
        [min, max]: [f64; 2],
    ) {
        // field.js non-flow draw order. Placement and burial use a
        // separate stream so refusals cannot shift later specimens.
        let local = rng.next();
        let diameter_mm = min * (max / min).powf(rng.unit());
        let form = (site.form + (rng.unit() - 0.5) * 0.36).clamp(0.0, 1.0);
        let (material, resistance, solubility) = if rng.unit() < site.basalt_share {
            (Material::Basalt, 0.82, 0.07)
        } else {
            (Material::Granite, 0.84, 0.06)
        };
        let yaw_rad = rng.unit() * TAU;
        let (rounding, fracture_relief) = river_wear(
            diameter_mm,
            site.exposure,
            100.0 * site.transport,
            resistance,
            solubility,
        );
        let mut place = Stream::placement(owner, local);
        let radius_m = diameter_mm / 2000.0;
        let span = site.side_m - 2.0 * radius_m;
        let x = radius_m + span * place.unit();
        let y = radius_m + span * place.unit();
        let area = PI * radius_m.powi(2);
        let decision = if self.occupied_m2 + area > site.available_m2 {
            Decision::InsufficientArea
        } else if let Some(other) = self.trials.iter().find(|other| {
            other.decision == Decision::Admitted
                && (x - other.x).hypot(y - other.y) < radius_m + other.radius_m
        }) {
            Decision::Occupied(other.id)
        } else {
            self.occupied_m2 += area;
            Decision::Admitted
        };
        self.trials.push(Clast {
            id: fragment_id(owner, band as u32, slot),
            band,
            x,
            y,
            radius_m,
            burial_m: radius_m * place.unit(),
            material,
            form,
            yaw_rad,
            rounding,
            fracture_relief,
            decision,
        });
    }

    fn compose(&mut self, sorting: f64) {
        // surfaces.js bedSurfaces and sedimentLayers at zero extra fill.
        // The common π/4 cancels when normalizing the diameter² weights.
        let gravel = 0.43 + 0.30 * sorting;
        for material in [Material::Granite, Material::Basalt] {
            let mut count = 0;
            let mut occupied_m2 = 0.0;
            for clast in &self.trials {
                if clast.decision == Decision::Admitted && clast.material == material {
                    count += 1;
                    occupied_m2 += PI * clast.radius_m.powi(2);
                }
            }
            if count > 0 {
                let share = occupied_m2 / self.occupied_m2;
                self.sediment.push(Population {
                    material,
                    count,
                    occupied_m2,
                    fines_share: share * (1.0 - gravel),
                    gravel_share: share * gravel,
                });
            }
        }
    }
}

/// Quantized prototype selection for observed sediment. Placement and
/// clearance remain in the receiving chart. The fine fraction is a stock,
/// not a probability of a new rock in every visible cell.
pub fn clast_scale(gravel: f64, fines: f64, abrasion: f64) -> [f64; 3] {
    let mobile = (gravel + fines).clamp(0., 1.);
    let coarse = if mobile > 0. { gravel / mobile } else { 0. };
    let intact = (1. - 0.60 * abrasion) * (0.5 + 0.5 * coarse);
    let block = 0.46 + 0.84 * intact;
    let chip = 0.050 + 0.13 * intact;
    let buried = if abrasion > 0.4 { 0.40 } else { 0.23 };
    [block, chip, buried]
}

#[test]
fn abrasion_reduces_size_without_a_water_input() {
    let source = clast_scale(0.8, 0.1, 0.);
    let bed = clast_scale(0.8, 0.1, 0.8);
    let silt = clast_scale(0.1, 0.8, 0.8);
    assert!(source[0] > bed[0] && bed[0] > silt[0] && source[2] < bed[2]);
    for d in [source, bed, silt] {
        assert!(d[0] * 0.3f64.sqrt() > 2. * d[1]);
    }
}

#[test]
fn parent_rock_alone_preserves_dry_disk_geometry() {
    let trial = |basalt_share| {
        RiverBed::generate(
            9354,
            Habitat {
                side_m: 8.,
                available_m2: 40.,
                wet_share: 0.25,
                source_mm: 800.,
                counts: [12, 32, 64],
                sorting: 0.5,
                form: 0.6,
                basalt_share,
                exposure: 0.4,
                transport: 0.7,
            },
        )
        .unwrap()
    };
    let light = trial(0.);
    let dark = trial(1.);
    assert_eq!(light.trials.len(), 108);
    assert_eq!(light.occupied_m2, dark.occupied_m2);
    let mut admitted = 0;
    for (a, b) in light.trials.iter().zip(&dark.trials) {
        assert_eq!((a.id, a.x, a.y, a.radius_m), (b.id, b.x, b.y, b.radius_m));
        assert_eq!(a.decision, b.decision);
        assert_eq!(
            (a.material, b.material),
            (Material::Granite, Material::Basalt)
        );
        admitted += usize::from(a.decision == Decision::Admitted);
    }
    assert!(admitted > 0);
    eprintln!("{admitted} admitted disks, granite -> basalt at fixed position and radius");
}
