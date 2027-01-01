//! Wind-driven surface transport and the eight-direction swell model.
//! Water reservoirs driven by air temperature or prescribed control bands.
pub mod runoff;
use std::f64::consts::PI;
use weather_grid::*;

// Estimate the fraction of the cell frozen around the fresh water
// freezing point. The two-degree band models unresolved variation.
// Warm and cold water use the same transfer measurements as the control.
fn reservoir(temp_c: f32) -> [f32; 4] {
    let t = ((1. - temp_c) / 2.).clamp(0., 1.);
    let ice = t * t * (3. - 2. * t);
    let k = 273.15 + temp_c.max(0.);
    let blend = ((k - COLD[3]) / (WARM[3] - COLD[3])).clamp(0., 1.);
    let transfer = |i: usize| (1. - ice) * (COLD[i] + blend * (WARM[i] - COLD[i]));
    [ice, transfer(1), transfer(2), k]
}

const WARM: [f32; 4] = [0., 0.21873434, 0.75800323, 300.06055];
const COLD: [f32; 4] = [0., 0.039809965, 0.36309007, 280.33664];

// wet fraction, ice, height km, evaporation kg/m², supply, humid fetch,
// orographic rise km, liquid K, current xyz m/s.
pub fn surface(
    boundary: impl Iterator<Item = (bool, f32)>,
    wind: &Wind,
    dry: bool,
    thermal: bool,
) -> Grid<11> {
    // Prescribed Planet Lab reference reservoir.
    const ICE: [f32; 4] = [0.99201363, 0.00913872, 0.00092420215, 273.15];
    let mut ground: Grid<11> = boundary
        .enumerate()
        .map(|(i, (wet, h))| {
            let mut g = [0.; 11];
            g[2] = h;
            if wet && !dry {
                let lat = point(i).y.abs();
                g[0] = 1.;
                [g[1], g[3], g[4], g[7]] = if thermal {
                    reservoir(wind.daily_c[i])
                } else if lat > 0.84 {
                    ICE
                } else if lat > 0.48 {
                    COLD
                } else {
                    WARM
                };
            }
            g
        })
        .collect();
    if !dry {
        let source = ground.clone();
        for (i, g) in ground.iter_mut().enumerate() {
            if g[0] == 0. || g[1] > 0.5 {
                continue;
            }
            let p = point(i);
            let current = vec3(&wind.daily[i]) * (0.02 * (1. - g[1] as f64));
            let scale = (0.049 / (8. * wind.angular_step() * current.length())).min(1.);
            for j in 1..=8 {
                let t = j as f64 * scale;
                let s = sample(&source, p - current * (wind.angular_step() * t));
                if s[0] < 0.999 || s[1] > 0.5 {
                    break;
                }
                for k in [3, 4, 7] {
                    let open = if thermal && k != 7 {
                        1. - g[1] as f64
                    } else {
                        1.
                    };
                    g[k] = (0.3 * source[i][k] as f64 + 0.7 * open * s[k] / s[0]) as f32;
                }
                g[8..].copy_from_slice(&(current * (t / 8.)).as_vec3().to_array());
            }
        }
    }
    for i in 0..COUNT {
        let mut p = point(i);
        let step = vec3(&wind.air[i]) * wind.angular_step();
        let rise = 0.75 * (sample(&ground, p + step)[2] - sample(&ground, p - step)[2]);
        ground[i][6] = rise.clamp(-2., 2.) as f32;
        if dry {
            continue;
        }
        let (mut sum, mut weights, mut gain) = (0., 0., 1.);
        for _ in 0..=16 {
            sum += gain * sample(&ground, p)[4];
            weights += gain;
            gain *= 0.93;
            let a = sample(&wind.air, p);
            p = (p - V::from_slice(&a) * wind.angular_step()).normalize();
        }
        ground[i][5] = (sum / weights) as f32;
    }
    ground
}

pub const WAVELENGTH: f64 = 120.;
pub const SURFACE_WIND: f64 = 0.3;
pub fn stiffness(wind: &Wind) -> f64 {
    998. * wind.gravity
}
pub const DEPTH: f64 = 60.;
// Local sea and incoming swell J/m², tangent energy flux xyz W/m,
// open-water fetch m, depth m and surface wind m/s.
pub fn waves(ground: &Grid<11>, wind: &Wind) -> Grid<8> {
    let group_speed = 6.991463051996954 * (wind.gravity / 9.81).sqrt();
    let drag = 0.0013 * 1.2149899311924222 * (wind.pressure_hpa / 1000.);
    const LAG: f64 = 2. * SECONDS;

    let decay =
        (-LAG * (1. / (36. * 3600.) + 4. * 0.001 / 998. * (2. * PI / WAVELENGTH).powi(2))).exp();
    let limit = stiffness(wind) * ((0.65 * DEPTH).min(0.07 * WAVELENGTH) / 4.).powi(2);
    let mask: Grid<2> = ground.iter().map(|g| [g[0], g[1]]).collect();
    let mut result = vec![[0.; 8]; COUNT];
    for (i, g) in ground.iter().enumerate() {
        if g[0] == 0. {
            continue;
        }
        let open = 1. - g[1] as f64;
        let p = point(i);
        let east = V::new(-p.z, 0., p.x).try_normalize().unwrap_or(V::Z);
        let south = p.cross(east);
        let current = vec3(&g[8..]);
        let local = vec3(&wind.air[i]);
        let u = (SURFACE_WIND * local.length()).min(36.);
        let relative = (u - local.normalize_or_zero().dot(current)).max(0.);
        let bearing = (local.dot(south).atan2(local.dot(east)) * 4. / PI).rem_euclid(8.);
        let (mut swell, mut flux, mut fetch) = (0., V::ZERO, 0.);
        for a in 0..8 {
            let (s, c) = (PI * a as f64 / 4.).sin_cos();
            let dir = east * c + south * s;
            let travel = group_speed + current.dot(dir);
            if travel <= 0. {
                continue;
            }
            let angle = travel * LAG / wind.radius_m;
            let steps = (angle / (PI / 128.)).ceil() as usize;
            let (mut transmission, mut energy, mut reach) = (open, 0., 0.);
            'path: for (h, history) in wind.history.iter().enumerate() {
                for q in 1..=steps {
                    let arc = angle * (h as f64 + q as f64 / steps as f64);
                    if arc >= PI {
                        break 'path;
                    }
                    let (sin, cos) = arc.sin_cos();
                    let up = p * cos - dir * sin;
                    let [wet, ice] = sample(&mask, up);
                    if wet < 0.5 || ice >= 0.5 * wet {
                        break 'path;
                    }
                    transmission *= (1. - ice / wet).powf(1. / steps as f64);
                    reach = arc * wind.radius_m;
                    if q == steps {
                        transmission *= decay;
                        let projected = V::from_array(sample(history, up)).dot(dir * cos + p * sin);
                        let speed = (projected * SURFACE_WIND).clamp(0., 36.);
                        energy += transmission * drag * speed.powi(3) * 0.006 * LAG / 8.;
                    }
                }
            }
            let diff = (bearing - a as f64).abs();
            fetch += reach * (1. - diff.min(8. - diff)).max(0.);
            swell += energy;
            flux += dir * (energy * travel);
        }
        let sea =
            open * drag * relative.powi(3) * 0.006 * SECONDS.min(fetch / (0.4 * relative).max(1.));
        let retain = (limit / swell.max(1e-20)).min(1.);
        flux *= retain;
        result[i] = [
            sea.min((limit - swell).max(0.)),
            swell * retain,
            flux.x,
            flux.y,
            flux.z,
            fetch,
            DEPTH,
            u,
        ]
        .map(|v| v as f32);
    }
    result
}
