//! Studies e282acb, plantae/src/forms.js. Keep the reference frond
//! nodes and paired pinnae. The field founder uses thin folded ribbons.
use super::*;
use crate::{cross, fold_seed, unit};

const UP: Vector = [0., 1., 0.];

struct Frond {
    axis: [Vector; 20],
    side: Vector,
    pinnae: Vec<(usize, Vector, f64)>,
}

fn grow(seed: u64, reach: f64, energy: f64) -> Vec<Frond> {
    let mut rng = Stream(fold_seed(seed));
    let phase = rng.draw() * TAU;
    let count = (7. + 8. * energy).round() as usize;
    (0..count)
        .map(|i| {
            let fraction = i as f64 / count as f64;
            let mut axis = [[0.; 3]; 20];
            axis[0] =
                [(fraction - 0.5) * 0.12, -0.025, 0.025 * (i as f64).sin()].map(|n| n * reach);
            let a = i as f64 * 2.39996323 + phase;
            let out = [a.cos(), 0., a.sin()];
            let side = cross(out, UP);
            let length = reach * (0.69 + 0.4 * rng.draw());
            let lean = 0.62 * fraction;
            let mut pinnae = Vec::with_capacity(30);
            for j in 1..=19 {
                let angle = 0.08 + 0.87 * lean + (0.62 + 1.35 * lean) * j as f64 / 19.;
                let tangent: Vector =
                    std::array::from_fn(|k| out[k] * angle.sin() + UP[k] * angle.cos());
                axis[j] = std::array::from_fn(|k| axis[j - 1][k] + length * tangent[k] / 19.);
                if j < 5 {
                    continue;
                }
                let t = (j - 5) as f64 / 14.;
                let len = length * (0.035 + 0.14 * (1. - t * t) * (0.84 + 0.2 * (5. * t).sin()));
                for sign in [-1., 1.] {
                    let lift = 0.08 * rng.draw();
                    let dir = unit(std::array::from_fn(|k| {
                        sign * side[k] + tangent[k] * (0.32 + 0.5 * t) + UP[k] * lift
                    }));
                    pinnae.push((j, dir, len));
                    // The study also draws twist and pigment per leaflet.
                    rng.next();
                    rng.next();
                }
            }
            Frond { axis, side, pinnae }
        })
        .collect()
}

pub fn fern(seed: u64) -> GroupedMesh {
    let mut obj = Obj::default();
    for (i, f) in grow(seed, 0.64, 0.9).into_iter().enumerate() {
        obj.material("leaf");
        obj.grid(19, 1, |t, u| {
            let p = f.axis[(t * 19.).round() as usize];
            std::array::from_fn(|k| p[k] + (u - 0.5) * 0.006 * (1. - 0.73 * t) * f.side[k])
        });
        obj.material(if i % 3 == 0 { "tip" } else { "leaf" });
        for (j, dir, len) in f.pinnae {
            let side = unit(cross(dir, UP));
            let root = f.axis[j];
            obj.grid(2, 1, |t, u| {
                let width = len * (0.055 + 0.17 * 0.61) * (0.06 + (t * PI).sin());
                std::array::from_fn(|k| {
                    root[k] + dir[k] * len * t + side[k] * (2. * u - 1.) * width
                        - UP[k] * 0.14 * len * t * t
                })
            });
        }
    }
    finish(obj)
}

#[test]
fn pinnate_fern_matches_studies_1729() {
    let fronds = grow(1729, 0.6440490825362546, 0.9091705885328808);
    assert_eq!(fronds.len(), 14);
    assert!(fronds.iter().all(|f| f.pinnae.len() == 30));
    let close = |v: Vector, w: Vector| assert!(v.iter().zip(w).all(|(a, b)| (a - b).abs() < 1e-12));
    close(
        fronds[0].axis[19],
        [0.10943481898704828, 0.3997583402972029, 0.1004381176489376],
    );
    close(
        fronds[13].axis[19],
        [0.5655353197402497, 0.13304598972113738, 0.21916748215643905],
    );
    close(
        fronds[0].pinnae[0].1,
        [0.5873397184817652, 0.33454351489393486, -0.7369617980168119],
    );
}
