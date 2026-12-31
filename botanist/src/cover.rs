//! Local selection among supplied lineages. World identity belongs to the
//! lineage supplier. The footprint filters population noise independently
//! of the coarser environmental measurements.
use serde::{Deserialize, Serialize};
use splat_provider::{
    fraction,
    seed::{mixed, unit},
    Invalid, Provider,
};
use std::collections::HashSet;

pub struct Cover;

#[derive(Debug, Copy, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
#[repr(C)]
pub struct Site {
    pub metres: [f64; 3],
    pub width_m: f64,
    pub temperature_k: f64,
    pub moisture: f64,
    pub light_w_m2: f64,
    pub rooting: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Species {
    pub id: String,
    pub spatial_key: String,
    pub canopy: bool,
    pub temperature_k: f64,
    pub moisture: f64,
    pub light_half_w_m2: f64,
    pub prevalence: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    pub site: Site,
    pub species: Vec<Species>,
}

#[derive(Clone, Copy)]
pub struct Candidate<'a> {
    pub id: &'a str,
    pub spatial_key: u64,
    pub canopy: bool,
    pub temperature_k: f64,
    pub moisture: f64,
    pub light_half_w_m2: f64,
    pub prevalence: f64,
}

#[derive(Debug, PartialEq, Serialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
#[repr(u32)]
pub enum Reason {
    Present,
    Temperature,
    Moisture,
    Region,
    ZeroWeight,
    NoLight,
    NoWater,
    NoRoots,
}

#[derive(Serialize)]
pub struct Member {
    pub index: usize,
    pub fraction: f64,
    pub reason: Reason,
}
#[derive(Serialize)]
pub struct Community {
    pub ground: f64,
    pub canopy: f64,
    /// Indices into the original pool. Eligible members precede exclusions.
    pub members: Vec<Member>,
    pub limit: Option<Reason>,
}

fn patch(key: u64, p: &Site, scale: f64) -> f64 {
    let mut base = [0u64; 3];
    let mut part = [0.; 3];
    for i in 0..3 {
        let u = p.metres[i] / scale;
        base[i] = u.floor() as i64 as u64;
        let x = u - u.floor();
        part[i] = x * x * (3. - 2. * x);
    }
    let mut value = 0.;
    for corner in 0..8 {
        let mut h = key;
        let mut weight = 1.;
        for i in 0..3 {
            let upper = corner & (1 << i) != 0;
            h = mixed(h ^ base[i].wrapping_add(u64::from(upper)));
            weight *= if upper { part[i] } else { 1. - part[i] };
        }
        value += weight * unit(h);
    }
    let ratio = p.width_m / scale;
    0.5 + (value - 0.5) / (1. + ratio * ratio)
}

pub fn resolve(p: &Site, pool: &[Candidate<'_>]) -> Result<Community, Invalid> {
    let positive = |x: f64| x.is_finite() && x > 0.;
    if p.metres.iter().any(|v| !v.is_finite() || v.abs() > 1e15)
        || !p.width_m.is_finite()
        || p.width_m < 0.
    {
        return Err(Invalid("footprint"));
    }
    fraction("moisture", p.moisture)?;
    fraction("rooting", p.rooting)?;
    if !p.temperature_k.is_finite()
        || p.temperature_k < 0.
        || !p.light_w_m2.is_finite()
        || p.light_w_m2 < 0.
    {
        return Err(Invalid("site"));
    }
    if pool.is_empty() {
        return Err(Invalid("empty pool"));
    }
    let mut ids = HashSet::with_capacity(pool.len());
    for s in pool {
        if s.id.is_empty() || !ids.insert(s.id) {
            return Err(Invalid("identity"));
        }
        if !positive(s.temperature_k) || !positive(s.light_half_w_m2) || !positive(s.prevalence) {
            return Err(Invalid("traits"));
        }
        fraction("lineage moisture", s.moisture)?;
    }
    let limit = if p.light_w_m2 == 0. {
        Some(Reason::NoLight)
    } else if p.moisture == 0. {
        Some(Reason::NoWater)
    } else if p.rooting == 0. {
        Some(Reason::NoRoots)
    } else {
        None
    };
    let mut members = vec![];
    if limit.is_some() {
        return Ok(Community {
            ground: 0.,
            canopy: 0.,
            members,
            limit,
        });
    }
    let mut totals = [0., 0.];
    let mut excluded = vec![];
    for (index, s) in pool.iter().enumerate() {
        let warmth = (1. - (p.temperature_k - s.temperature_k).abs() / 21.).clamp(0., 1.);
        let water = (1. - (p.moisture - s.moisture).abs() / 0.65).clamp(0., 1.);
        let reach = ((patch(s.spatial_key, p, 25000.) - 0.18) / 0.50).clamp(0., 1.);
        let cluster = patch(mixed(s.spatial_key), p, if s.canopy { 64. } else { 8. });
        let fit = warmth * water * p.light_w_m2 / (p.light_w_m2 + s.light_half_w_m2);
        let weight = s.prevalence * reach * (0.1 + 3. * cluster * cluster) * fit * fit;
        let reason = if warmth == 0. {
            Reason::Temperature
        } else if water == 0. {
            Reason::Moisture
        } else if reach == 0. {
            Reason::Region
        } else if weight == 0. {
            Reason::ZeroWeight
        } else {
            Reason::Present
        };
        if reason != Reason::Present {
            excluded.push(Member {
                index,
                fraction: 0.,
                reason,
            });
            continue;
        }
        let total = &mut totals[s.canopy as usize];
        *total += weight;
        if !total.is_finite() {
            return Err(Invalid("abundance"));
        }
        members.push(Member {
            index,
            fraction: weight,
            reason,
        });
    }
    for m in &mut members {
        let canopy = pool[m.index].canopy;
        let capacity = p.rooting * (p.moisture / if canopy { 0.45 } else { 0.22 }).min(1.);
        m.fraction *= capacity / (totals[canopy as usize] + 0.25);
    }
    members.sort_unstable_by(|a, b| {
        b.fraction
            .total_cmp(&a.fraction)
            .then_with(|| pool[a.index].id.cmp(pool[b.index].id))
    });
    totals = [0., 0.];
    for m in &members {
        totals[pool[m.index].canopy as usize] += m.fraction;
    }
    members.extend(excluded);
    Ok(Community {
        ground: totals[0],
        canopy: totals[1],
        members,
        limit,
    })
}

impl Provider for Cover {
    const NAME: &'static str = "botanist.cover";
    const REVISION: u32 = 2;
    type Input = Input;
    type Output = Community;
    fn generate(_owner: u64, input: Input) -> Result<Community, Invalid> {
        let pool = input
            .species
            .iter()
            .map(|s| {
                Ok(Candidate {
                    id: &s.id,
                    spatial_key: s.spatial_key.parse().map_err(|_| Invalid("spatial_key"))?,
                    temperature_k: s.temperature_k,
                    moisture: s.moisture,
                    light_half_w_m2: s.light_half_w_m2,
                    prevalence: s.prevalence,
                    canopy: s.canopy,
                })
            })
            .collect::<Result<Vec<_>, Invalid>>()?;
        resolve(&input.site, &pool)
    }
}
