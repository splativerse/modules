//! Single-step resource competition for a mature upright grass stand.
//! The nine-root pattern is the Studies test plot, independent of world queries.
use super::prairie::stream;
#[derive(Clone, Copy)]
pub struct Root {
    pub seed: u32,
    pub x: f64,
    pub z: f64,
}

pub fn stand_roots(seed: u32, spacing: f64) -> [Root; 9] {
    let mut draw = stream(seed);
    std::array::from_fn(|i| {
        let angle = (i as f64 - 1.) * std::f64::consts::FRAC_PI_4;
        let distance = if i == 0 {
            0.
        } else {
            spacing * (0.89 + 0.32 * draw())
        };
        Root {
            seed: if i == 0 {
                seed
            } else {
                (draw() * 4294967296.) as u32
            },
            x: distance * angle.cos(),
            z: distance * angle.sin(),
        }
    })
}

/// Crown tuples are (height, radius, opacity). Returns (water, light).
/// All plants observe the same original crowns before any are regrown.
pub fn competition<const N: usize>(
    roots: &[Root; N],
    crowns: &[(f64, f64, f64); N],
    spacing: f64,
    water: f64,
) -> [(f64, f64); N] {
    let mut order: [usize; N] = std::array::from_fn(|i| i);
    order.sort_by(|&a, &b| crowns[b].0.total_cmp(&crowns[a].0));
    let mut hits = [0_u32; N];
    let mut shade = [0.; N];
    let mut overlap = [0.; N];
    // Disjoint crowns cannot intercept each other's light. Root
    // competition still operates over the larger uptake distance.
    let intersect = (0..N).any(|i| {
        (0..i).any(|j| {
            (roots[i].x - roots[j].x).hypot(roots[i].z - roots[j].z) < crowns[i].1 + crowns[j].1
        })
    });
    if intersect {
        let coord = |i| 3. * spacing * ((i as f64 + 0.5) / 48. - 0.5);
        for x in (0..48).map(coord) {
            for z in (0..48).map(coord) {
                let stack = order
                    .into_iter()
                    .filter(|&i| (x - roots[i].x).hypot(z - roots[i].z) < crowns[i].1);
                let mut through = 1.;
                for i in stack.clone() {
                    hits[i] += 1;
                    shade[i] += 1. - through;
                    through *= 1. - crowns[i].2;
                }
                for i in stack.clone() {
                    let others = if crowns[i].2 == 1. {
                        stack
                            .clone()
                            .filter(|&j| i != j)
                            .map(|j| 1. - crowns[j].2)
                            .product()
                    } else {
                        through / (1. - crowns[i].2)
                    };
                    overlap[i] += 1. - others;
                }
            }
        }
    }
    std::array::from_fn(|i| {
        let a = roots[i];
        let n = hits[i].max(1) as f64;
        let draw = roots
            .iter()
            .enumerate()
            .filter(|&(j, _)| i != j)
            .map(|(_, b)| (1. - (a.x - b.x).hypot(a.z - b.z) / (spacing * 1.65)).max(0.))
            .sum::<f64>();
        let delta = 0.51 * (overlap[i] / n) * (1. - water) - 0.086 * draw * water;
        ((water + delta).clamp(0., 1.), 1. - shade[i] / n)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn opaque_upper_crown_shades_lower_neighbour() {
        let r = Root {
            seed: 1,
            x: 0.,
            z: 0.,
        };
        let resources = competition(&[r, r], &[(0.2, 0.4, 0.5), (1., 0.4, 1.)], 1., 0.5);
        assert_eq!(resources[0].1, 0.);
        assert_eq!(resources[1].1, 1.);
        assert!(resources[0].0 > resources[1].0 && resources[1].0 > 0.5);
    }
}
