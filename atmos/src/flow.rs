//! Bounded, absolute-time broad currents from Studies atmos/src/flow.js.
//! Use overlapping histories to avoid integrating from the birth of a planet.
//! Air and swell consume the same velocity at a given tick.
use super::{projection, Stream};
use std::f64::consts::TAU;
use weather_grid::*;

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Climate {
    pub seed: u32,
    pub gravity: f64,
    pub pressure_hpa: f64,
    pub temperature_c: f64,
    pub humidity: f64,
    pub eddies: u32,
    pub projection_pct: f64,
    pub jet: f64,
    pub bands: f64,
    pub spin: f64,
}
/// Resolved properties of an atmosphere over a liquid-water surface.
/// Convert catalogue units at the domain boundary, once per snapshot.
#[derive(Clone, Copy, Debug, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct BodyClimate {
    pub gravity: f64,
    pub pressure_bar: f64,
    pub warmth_k: f64,
    pub day_hours: f64,
    pub tilt_deg: f64,
}

impl BodyClimate {
    pub fn resolve(self, owner: u64, radius_km: f64) -> Option<Climate> {
        if !(self.day_hours > 0. && self.day_hours.is_finite())
            || !(0.0..=180.).contains(&self.tilt_deg)
        {
            return None;
        }
        // A bounded circulation approximation. Faster rotation at the
        // equator narrows the bands. Retrograde worlds reverse the jets.
        let speed = (24. / self.day_hours * (radius_km / 6371.)).sqrt();
        let bands = speed.clamp(0.25, 4.);
        let direction = if self.tilt_deg > 90. { -1. } else { 1. };
        let seed = (owner as u32).rotate_left(17) ^ (owner >> 32) as u32;
        Some(Climate {
            seed,
            gravity: self.gravity,
            pressure_hpa: self.pressure_bar * 1000.,
            temperature_c: self.warmth_k - 273.15,
            // Use the Bodies water parcel humidity assumption before
            // local weather, evaporation and wet fetch are applied.
            humidity: 80.,
            eddies: (14. * bands).round() as u32,
            projection_pct: 7.,
            jet: direction * speed.clamp(0.25, 2.),
            bands,
            spin: direction * speed.clamp(0.25, 2.),
        })
    }
}

const PRIME: i64 = 16;
const OVERLAP: i64 = 8;
const PERIOD: i64 = PRIME + OVERLAP;
struct Flow {
    config: Climate,
    phase: f64,
    points: Vec<V>,
    sources: Vec<[f64; 6]>,
}
impl Flow {
    fn new(config: Climate) -> Self {
        let mut rng = Stream(config.seed);
        let phase = rng.next() * TAU;
        let sources = (0..config.eddies)
            .map(|i| {
                let y = if i % 2 == 0 { 1. } else { -1. } * (0.28 + 0.53 * rng.next());
                [
                    y,
                    phase + i as f64 * 2.39996 + 0.55 * rng.next(),
                    0.008 + 0.009 * rng.next(),
                    0.43 + 0.36 * rng.next(),
                    if i % 3 == 0 { -1. } else { 1. } * y.signum() * (0.42 + 0.21 * rng.next()),
                    TAU * rng.next(),
                ]
            })
            .collect();
        Self {
            config,
            phase,
            sources,
            points: (0..COUNT).map(point).collect(),
        }
    }
    fn storms(&self, t: f64) -> Vec<[f64; 6]> {
        self.sources
            .iter()
            .map(|&[y, lon, drift, scale, spin, phase]| {
                let (s, c) = (lon + t * drift).sin_cos();
                let r = (1. - y * y).sqrt();
                [
                    c * r,
                    y,
                    s * r,
                    scale,
                    spin,
                    0.8 + 0.2 * (phase + 0.048 * t).sin(),
                ]
            })
            .collect()
    }
    fn forcing(&self, t: f64) -> Grid<5> {
        let (s, c) = (self.phase + t * 0.011).sin_cos();
        let storms = self.storms(t);
        self.points
            .iter()
            .map(|&p| {
                let [x, y, z] = p.to_array();
                let (u, v) = (c * x + s * z, c * z - s * x);
                let lat = y * self.config.bands;
                let jet = self.config.jet
                    * (0.009 - 0.027 * (5.6 * lat).cos() + 0.012 * (11. * lat + 4. * u).sin());
                let mut velocity = V::new(-jet * z, 0., jet * x);
                let mut wet = 0.;
                for &[a, b, d, scale, spin, strength] in &storms {
                    let axis = V::new(a, b, d);
                    let dot = p.dot(axis);
                    let w = 1. - 2. * (1. - dot) / (scale * scale);
                    if w <= 0. {
                        continue;
                    }
                    let gain = w * w * strength;
                    velocity += gain * spin * self.config.spin * axis.cross(p)
                        + 0.067 * gain * (axis - dot * p);
                    wet += gain;
                }
                let lat = y
                    + 0.105 * (5. * u + 2. * v).sin()
                    + 0.075 * (7. * v - 3. * u + t * 0.019).cos()
                    + 0.04 * (11. * u + 8. * v).sin();
                let moisture = 0.52 * (6. * v + 3. * u + 8. * y).sin()
                    + 0.31 * (10. * u - 7. * v + 4. * y).cos()
                    + 0.21 * (17. * y + 9. * v).sin()
                    + 0.65 * wet;
                [
                    velocity.x,
                    velocity.y,
                    velocity.z,
                    ((0.51 - lat.abs()) * 8.).tanh(),
                    moisture,
                ]
                .map(|x| x as f32)
            })
            .collect()
    }
    fn advance(&self, old: &Grid<5>, next: &mut Grid<5>) {
        for (i, item) in next.iter_mut().enumerate() {
            let p = self.points[i];
            let a = sample(old, p - vec3(&old[i]));
            let v = V::from_slice(&a);
            let velocity = 0.54 * (v - p * v.dot(p)) + 0.46 * vec3(item);
            *item = [
                velocity.x,
                velocity.y,
                velocity.z,
                0.979 * a[3] + 0.021 * item[3] as f64,
                0.96 * a[4] + 0.04 * item[4] as f64,
            ]
            .map(|x| x as f32);
        }
        projection::apply(next, self.config.projection_pct / 100.);
    }
    // History spans at most 18 consecutive ticks. Reuse the two or three
    // windows intersecting this range without retaining a global timeline.
    fn snapshots(&self, tick: i64) -> Vec<Grid<5>> {
        let first = (tick / 2 * 2 - 16).max(0);
        let mut frames: Vec<Grid<5>> = (first..=tick).map(|_| Vec::new()).collect();
        let mut start = first / PERIOD * PERIOD - PERIOD;
        while start <= tick {
            let end = tick.min(start + PERIOD + OVERLAP - 1);
            if end >= first {
                let mut raw = self.forcing((start - PRIME) as f64);
                projection::apply(&mut raw, self.config.projection_pct / 100.);
                for t in start - PRIME + 1..=end {
                    let mut next = self.forcing(t as f64);
                    self.advance(&raw, &mut next);
                    raw = next;
                    if t < first || t < start || (t != tick && t % 2 != 0) {
                        continue;
                    }
                    let out = &mut frames[(t - first) as usize];
                    if t - start < OVERLAP {
                        let f = (t - start) as f64 / OVERLAP as f64;
                        let w = f * f * (3. - 2. * f);
                        for (a, b) in out.iter_mut().zip(&raw) {
                            for k in 0..5 {
                                a[k] = (a[k] as f64 * (1. - w) + b[k] as f64 * w) as f32;
                            }
                        }
                    } else {
                        out.clone_from(&raw);
                    }
                }
            }
            start += PERIOD;
        }
        frames
    }
    fn temperature(&self, p: V, heat: f64) -> f64 {
        (self.config.temperature_c + heat * 7. - 16. * p.y * p.y).clamp(-5., 38.)
    }
    fn diagnose(&self, raw: &Grid<5>, speed: f64) -> Grid<9> {
        self.points
            .iter()
            .enumerate()
            .map(|(i, &p)| {
                let r = (p.x * p.x + p.z * p.z).sqrt();
                let e = if r > 0. {
                    V::new(-p.z / r, 0., p.x / r)
                } else {
                    V::X
                };
                let mut div = 0.;
                let mut gradient = 0.;
                for dir in [e, V::new(-p.y * e.z, r, p.y * e.x)] {
                    let a = sample(raw, p + dir * STEP);
                    let b = sample(raw, p - dir * STEP);
                    div += (V::from_slice(&a) - V::from_slice(&b)).dot(dir) / (2. * STEP);
                    gradient += (a[3] - b[3]).powi(2);
                }
                let [x, y, z, heat, moisture] = raw[i].map(f64::from);
                let front = (gradient.sqrt() * 1.35).min(1.) * (-12. * heat * heat).exp();
                let convergence = (-div * 8.).clamp(-1., 1.);
                let shear = (0.35 + 4.1 * front + V::new(x, y, z).length() * 35.).min(8.);
                let temp = self.temperature(p, heat);
                let rh = (self.config.humidity
                    * (0.85 + 0.25 * moisture + 0.14 * front + 0.055 * convergence))
                    .clamp(0., 100.);
                let lift = (0.24
                    + 1.39 * front
                    + 0.78 * convergence
                    + 0.47 * moisture
                    + 0.37 * heat.max(0.))
                .clamp(0., 4.);
                [
                    x * speed,
                    y * speed,
                    z * speed,
                    temp,
                    rh,
                    -div / SECONDS,
                    lift,
                    shear,
                    front,
                ]
                .map(|v| v as f32)
            })
            .collect()
    }
}
impl Climate {
    pub fn identity(self) -> Vec<u8> {
        let mut bytes = self.seed.to_le_bytes().to_vec();
        bytes.extend(self.eddies.to_le_bytes());
        for f in [
            self.gravity,
            self.pressure_hpa,
            self.temperature_c,
            self.humidity,
            self.projection_pct,
            self.jet,
            self.bands,
            self.spin,
        ] {
            bytes.extend(f.to_le_bytes());
        }
        bytes
    }
    pub fn generate(self, radius_m: f64, tick: u32) -> Option<Wind> {
        if !(1000.0..=1e8).contains(&radius_m)
            || !(1.0..=30.).contains(&self.gravity)
            || !(300.0..=2000.).contains(&self.pressure_hpa)
            || !(-5.0..=38.).contains(&self.temperature_c)
            || !(0.0..=100.).contains(&self.humidity)
            || !(0.0..=100.).contains(&self.projection_pct)
            || self.eddies > 64
            || !(-3.0..=3.).contains(&self.jet)
            || !(0.1..=10.).contains(&self.bands)
            || !(-3.0..=3.).contains(&self.spin)
        {
            return None;
        }
        let flow = Flow::new(self);
        let t = tick as i64;
        let frames = flow.snapshots(t);
        let speed = radius_m / SECONDS;
        let air = flow.diagnose(frames.last()?, speed);
        // Six-hour snapshots plus the requested instant, which may be
        // between them. Integrate the actual time spans, including the
        // partial first interval. No state from the last seek is needed.
        let mut daily_c = vec![0.; COUNT];
        let mut previous = frames.len() - 1;
        let mut span = 0;
        for j in (0..previous).rev() {
            if frames[j].is_empty() {
                continue;
            }
            let dt = (previous - j).min(8 - span);
            let f = dt as f64 / (previous - j) as f64;
            for (i, sum) in daily_c.iter_mut().enumerate() {
                let now = flow.temperature(flow.points[i], frames[previous][i][3] as f64);
                let then = flow.temperature(flow.points[i], frames[j][i][3] as f64);
                *sum += (dt as f64 * (now + 0.5 * f * (then - now))) as f32;
            }
            span += dt;
            if span == 8 {
                break;
            }
            previous = j;
        }
        for (i, sum) in daily_c.iter_mut().enumerate() {
            *sum = if span == 0 {
                air[i][3]
            } else {
                *sum / span as f32
            };
        }
        let mix = |a: &Grid<5>, b: &Grid<5>, f: f64| -> Grid<3> {
            a.iter()
                .zip(b)
                .map(|(u, v)| {
                    std::array::from_fn(|k| {
                        let x = (u[k] as f64 * speed) as f32 as f64;
                        let y = (v[k] as f64 * speed) as f32 as f64;
                        (x + (y - x) * f) as f32
                    })
                })
                .collect()
        };
        let day = t / 8 * 8;
        let daily = mix(
            &flow.forcing((day - 8).max(0) as f64),
            &flow.forcing(day as f64),
            (t - day) as f64 / 8.,
        );
        let history = std::array::from_fn(|i| {
            let lag = 2 * (i + 1) + tick as usize % 2;
            if lag >= frames.len() {
                return vec![[0.; 3]; COUNT];
            }
            let j = frames.len() - 1 - lag;
            mix(&frames[j], &frames[j + 2], (tick % 2) as f64 / 2.)
        });
        let mut storms = flow.storms(t as f64);
        for s in &mut storms {
            s[4] *= self.spin;
        }
        Some(Wind {
            air,
            daily,
            daily_c,
            history,
            storms,
            tick,
            radius_m,
            gravity: self.gravity,
            pressure_hpa: self.pressure_hpa,
            seed: self.seed,
            humidity: self.humidity,
        })
    }
}
