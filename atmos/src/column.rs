//! Water-only Atmos parcel at local launch pressure. SI units, 25 m vertical steps.
//! Accumulate the condensate path as we ascend. Once the top is known,
//! there is no need to retain the rest of a sounding in the worker.
use super::Local;
const RD: f64 = 287.05;
const CP: f64 = 1004.67;
const LV: f64 = 2.501e6;
const EPS: f64 = 0.622;
const DZ: f64 = 25.;
fn saturation(t: f64) -> f64 {
    611.2 * (17.67 * (t - 273.15) / (t - 29.65)).exp()
}
fn ratio(p: f64, e: f64) -> f64 {
    EPS * e / (p - e)
}
fn virtual_t(t: f64, r: f64) -> f64 {
    t * (1. + r / EPS) / (1. + r)
}
fn slope(t: f64, p: f64) -> f64 {
    let r = ratio(p, saturation(t));
    (RD * t + LV * r) / (p * (CP + LV * LV * r * EPS / (RD * t * t)))
}
fn moist(t: f64, p: f64, next: f64) -> f64 {
    let dp = next - p;
    let a = slope(t, p);
    let b = slope(t + a * dp / 2., p + dp / 2.);
    let c = slope(t + b * dp / 2., p + dp / 2.);
    let d = slope(t + c * dp, next);
    t + dp * (a + 2. * b + 2. * c + d) / 6.
}
/// Unlit water column. Heights are relative to parcel launch. Moments and
/// the freely rising fraction are normalized by the length of the column.
#[derive(Clone, Copy, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Column {
    pub kind: &'static str,
    pub base_m: f64,
    pub top_m: f64,
    pub tau: f64,
    pub fraction: f64,
    pub center: f64,
    pub free: f64,
    pub spread: f64,
}

pub const LOWER: &str = "drops";
pub const UPPER: &str = "ice";

/// The transported veil in Studies is dimensionless. This water-air
/// closure assigns an ice layer near the cold cap. Its ice path in kg/m²
/// is conditional on coverage, so the veil is applied only once.
#[derive(Clone, Copy, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Veil {
    pub base_m: f64,
    pub depth_m: f64,
    pub tau: f64,
}
impl Veil {
    pub fn from_local(w: &Local, loft: f64) -> Self {
        let cold_km = ((w.temp + 38.) / w.lapse).clamp(5., 14.);
        let base_m = (w.ground_m + 1000. * cold_km.max(w.cap)).min(18_000.);
        let depth_m = 450. + 1100. * loft;
        let ice_path = 0.005 + 0.012 * loft;
        Self {
            base_m,
            depth_m,
            tau: 3. * ice_path / (2. * 917. * 30e-6),
        }
    }
}
pub fn cloud(w: &Local, wind: &weather_grid::Wind, loft: f64, veil: f64) -> Option<Column> {
    sounding(w, wind.pressure_hpa, wind.gravity, loft, veil)
}

/// Evaluate a prescribed parcel without constructing a planetary wind history.
/// The lower pressure is in hPa and the local acceleration is in m/s².
pub fn sounding(
    w: &Local,
    pressure_hpa: f64,
    gravity: f64,
    loft: f64,
    veil: f64,
) -> Option<Column> {
    let mut moment = 0.;
    let p0 = pressure_hpa * 100.;
    if w.rh < 35. {
        return None;
    }
    let t0 = 273.15 + w.temp;
    let rh = w.rh / 100.;
    let e = rh * saturation(t0);
    let r0 = ratio(p0, e);
    let dry = |p: f64| t0 * (p / p0).powf(RD / CP);
    let (mut lo, mut hi) = (0.25 * p0, p0);
    for _ in 0..50 {
        let p = (lo + hi) / 2.;
        if saturation(dry(p)) > e * p / p0 {
            hi = p
        } else {
            lo = p
        }
    }
    let lcl = if rh == 1. { p0 } else { (lo + hi) / 2. };
    let air = |z: f64, p: f64| {
        let h = z / 1000.;
        let t = (t0 - w.lapse * w.cap.min(h) + 4. * ((h - w.cap) * 2.).clamp(0., 1.)).max(193.);
        virtual_t(t, ratio(p, (0.95 * p).min(rh * saturation(t))))
    };
    let forced = w.lift * 1000.;
    let (mut p, mut t, mut buoy, mut water, mut path) = (p0, t0, 0., 0., 0.);
    let mut base = if lcl == p0 { 0. } else { f64::INFINITY };
    for step in 0..=560 {
        let z = step as f64 * DZ;
        let (old, prev, prev_b, prev_water) = (p, t, buoy, water);
        if step > 0 {
            let density = p / (RD * air(z - DZ / 2., p));
            p *= (-gravity * DZ * density / p).exp();
            t = if p >= lcl {
                dry(p)
            } else if old >= lcl {
                base = z - DZ + DZ * (lcl / old).ln() / (p / old).ln();
                moist(dry(lcl), lcl, p)
            } else {
                moist(t, old, p)
            };
        }
        let vapor = r0.min(ratio(p, saturation(t)));
        buoy = gravity * (virtual_t(t, vapor) / air(z, p) - 1.);
        let top = if t <= 235.15 {
            z - DZ * (235.15 - t) / (prev - t)
        } else if z >= forced && buoy <= 1e-7 {
            if prev_b > 0. {
                forced.max(z - DZ + DZ * prev_b / (prev_b - buoy))
            } else {
                forced
            }
        } else if step == 560 {
            z
        } else {
            f64::INFINITY
        };
        water = (r0 - vapor).max(0.) * (p - saturation(t)) / (RD * t) * 0.24;
        let (a, b) = ((z - DZ).max(base), z.min(top));
        if b > a {
            let f = (0.5 * (a + b) - (z - DZ)) / DZ;
            let mass = (b - a) * (prev_water + f * (water - prev_water));
            path += mass;
            moment += mass * 0.5 * (a + b);
        }
        if top.is_finite() {
            if top <= base {
                return None;
            }
            let depth = top - base;
            let free = (top - base.max(forced)).max(0.) / depth;
            let kind = if depth < 350. {
                "Shallow layer"
            } else if free > 0.68 {
                "Buoyant tower"
            } else if free > 0.15 {
                "Convective cloud"
            } else {
                "Forced layer"
            };
            // Planet Lab ventus.shapeCloud. Outflow redistributes the same
            // optical mass, independent of which representation gets chosen.
            let spread = (0.55 * loft + 0.45 * veil).clamp(0., 1.) * (0.4 + 0.6 * w.tower);
            let center = if path > 0. {
                ((moment / path - base) / depth).clamp(0., 1.)
            } else {
                0.5
            };
            return Some(Column {
                kind,
                base_m: base,
                top_m: top,
                tau: 3. * path / (2. * 1000. * 12e-6),
                fraction: w.cover,
                center,
                free,
                spread,
            });
        }
    }
    None
}

/// Unattenuated fraction, altitude and depth in metres, optical depth,
/// and normalized shape moments. Apply transmission once before filtering.
pub fn lower_row(column: Option<Column>, ground_m: f64) -> [f32; 7] {
    match column {
        Some(c) => [
            c.fraction,
            ground_m + c.base_m,
            c.top_m - c.base_m,
            c.tau,
            c.center,
            c.free,
            c.spread,
        ]
        .map(|x| x as f32),
        None => [0.; 7],
    }
}

/// Atmospheric part of a layered survey, with wind vectors in body axes.
/// The liquid provider inserts its nine channels after the lower wind.
pub fn cloud_row(
    lower: [f32; 7],
    wind: [f32; 3],
    veil: f32,
    upper: Veil,
    transport: [f32; 3],
) -> [f32; 17] {
    let [cover, base, depth, tau, center, free, spread] = lower;
    let [x, y, z] = wind;
    let [ux, uy, uz] = transport;
    [
        cover,
        base,
        depth,
        veil,
        x,
        y,
        z,
        tau,
        center,
        free,
        spread,
        upper.base_m as f32,
        upper.depth_m as f32,
        upper.tau as f32,
        ux,
        uy,
        uz,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sounding_keeps_the_two_winds_and_optical_depth() {
        let mut local = Local {
            wind: weather_grid::V::ZERO,
            temp: 19.,
            rh: 57.,
            lapse: 5.8,
            lift: 1.95,
            cap: 3.4,
            cover: 0.29,
            tower: 0.35,
            ground_m: 225.,
        };
        let cloud = sounding(&local, 1013.25, 9.81, 0.24, 0.23).unwrap();
        let row = cloud_row(
            lower_row(Some(cloud), local.ground_m),
            [1., 2., 3.],
            0.23,
            Veil::from_local(&local, 0.24),
            [-4., 5., 6.],
        );
        assert_eq!(row[0], 0.29);
        assert_eq!(row[1], (225. + cloud.base_m) as f32);
        assert_eq!(row[7], cloud.tau as f32);
        assert_eq!(&row[4..7], &[1., 2., 3.]);
        assert_eq!(&row[14..], &[-4., 5., 6.]);
        let other = sounding(&local, 910., 7.1, 0.24, 0.23).unwrap();
        assert_ne!(other.base_m, cloud.base_m);
        assert_ne!(other.tau, cloud.tau);
        local.rh = 20.;
        assert!(sounding(&local, 1013.25, 9.81, 0.24, 0.23).is_none());
        assert_eq!(lower_row(None, local.ground_m), [0.; 7]);
    }
}
