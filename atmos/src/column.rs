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
pub fn cloud(w: &Local, wind: &weather_grid::Wind) -> Option<(&'static str, f64, f64, f64)> {
    let p0 = wind.pressure_hpa * 100.;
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
            p *= (-wind.gravity * DZ * density / p).exp();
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
        buoy = wind.gravity * (virtual_t(t, vapor) / air(z, p) - 1.);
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
            path += (b - a) * (prev_water + f * (water - prev_water));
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
            return Some((kind, base, top, 3. * path / (2. * 1000. * 12e-6)));
        }
    }
    None
}
