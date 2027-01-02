//! Refine one regional link in a bounded strip on the sphere. The two
//! endpoints are shared junctions. No coordinates depend on a camera tile.
use super::*;

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Channel {
    pub from: u32,
    pub to: u32,
    pub spacing_m: f64,
    pub direct_rise_m: f32,
    pub rise_m: f32,
    pub length_m: f64,
    pub directions: Vec<[f64; 3]>,
    pub bed_m: Vec<f32>,
}

// Prefer a longer path around a ridge over a path through it. Charge
// positive climbs only. A step length term resolves flats and loop ties.
fn path(bed: &[f32], width: usize, spacing: f64) -> Vec<usize> {
    let first = width / 2;
    let last = bed.len() - width + first;
    let mut cost = vec![(u64::MAX, u64::MAX); bed.len()];
    let mut prev = vec![usize::MAX; bed.len()];
    cost[first] = (0, 0);
    // Costs are finite and nonnegative, so their bits sort numerically.
    let mut queue = BinaryHeap::from([Reverse((cost[first], first))]);
    while let Some(Reverse((bits, i))) = queue.pop() {
        if i == last {
            break;
        }
        if bits != cost[i] {
            continue;
        }
        for dz in -1isize..=1 {
            for dx in -1isize..=1 {
                let Some(x) = (i % width).checked_add_signed(dx).filter(|x| *x < width) else {
                    continue;
                };
                let Some(row) = (i / width)
                    .checked_add_signed(dz)
                    .filter(|z| *z < bed.len() / width)
                else {
                    continue;
                };
                let j = row * width + x;
                if i == j {
                    continue;
                }
                let step = if dx * dz == 0 {
                    spacing
                } else {
                    spacing * std::f64::consts::SQRT_2
                };
                let trial = (
                    (f64::from_bits(bits.0) + (bed[j] - bed[i]).max(0.) as f64).to_bits(),
                    (f64::from_bits(bits.1) + step).to_bits(),
                );
                if trial < cost[j] {
                    cost[j] = trial;
                    prev[j] = i;
                    queue.push(Reverse((trial, j)));
                }
            }
        }
    }
    let mut result = vec![last];
    while *result.last().unwrap() != first {
        result.push(prev[*result.last().unwrap()]);
    }
    result.reverse();
    result
}

fn rise(samples: impl Iterator<Item = f32>) -> f32 {
    let mut floor = f32::INFINITY;
    let mut high = 0f32;
    for h in samples {
        floor = floor.min(h);
        high = high.max(h - floor);
    }
    high
}

impl Terrain {
    /// A bed trace is a terrain diagnostic. Positive rise flags unresolved
    /// saddles for the water solver. Do not assume every link can spill.
    pub fn channel(
        &self,
        up: [f64; 3],
        charts: Option<(&WatershedMap, &[SurveyCell])>,
    ) -> Result<Option<Channel>, Invalid> {
        let i = cell(up)?;
        let net = if let Some((map, members)) = charts {
            if self.watershed_revision(members)? != map.revision() {
                return Err(Invalid("channel catchment mismatch"));
            }
            &map.network
        } else {
            self.surface_network()?
        };
        let Ok(j) = usize::try_from(net.receiver[i]) else {
            return Ok(None);
        };
        let (a, b) = (center(i), center(j));
        let side = a.cross(b).normalize();
        let radius = self.recipe.radius_km * 1000.;
        let length = radius * a.distance(b);
        let steps = (length / 90.).ceil().clamp(8., 384.) as usize;
        let spacing = length / steps as f64;
        let half = steps / 4;
        let width = half * 2 + 1;
        let mut dirs = Vec::with_capacity((steps + 1) * width);
        for row in 0..=steps {
            let along = a.lerp(b, row as f64 / steps as f64);
            for x in 0..width {
                dirs.push(
                    (along + side * ((x as f64 - half as f64) * spacing / radius)).normalize(),
                );
            }
        }
        dirs[half] = a;
        dirs[steps * width + half] = b;
        let heights = if let Some((_, members)) = charts {
            self.diffusion
                .as_ref()
                .ok_or(Invalid("missing channel surveys"))?
                .drainage_heights(self, members, &dirs, 90.)?
        } else {
            dirs.iter()
                .map(|p| self.observe(p.to_array(), 90.).map(|o| o.height_m as f32))
                .collect::<Result<Vec<_>, _>>()?
        };
        let route = path(&heights, width, spacing);
        let direct_rise_m = rise(heights.iter().skip(half).step_by(width).copied());
        let bed_m: Vec<_> = route.iter().map(|&k| heights[k]).collect();
        let length_m = route
            .windows(2)
            .map(|p| dirs[p[0]].distance(dirs[p[1]]) * radius)
            .sum();
        Ok(Some(Channel {
            from: i as u32,
            to: j as u32,
            direct_rise_m,
            spacing_m: spacing,
            length_m,
            rise_m: rise(bed_m.iter().copied()),
            bed_m,
            directions: route.into_iter().map(|k| dirs[k].to_array()).collect(),
        }))
    }
}

/// Reuse one immutable survey for changes of weather and channel width.
/// Keep only the coarse knots plus a bound on the sampled relief between
/// them. Neither the fine traces nor the search grids stay resident.
#[derive(Debug)]
pub(super) struct Bed {
    pub directions: Vec<[f64; 3]>,
    pub heights: Vec<f32>,
    pub clearance: Vec<f64>,
    pub area_m2: f64,
    pub rise_m: f32,
    pub length_m: f64,
    pub samples: usize,
}

impl Terrain {
    pub(super) fn bed(
        &self,
        channel: &Channel,
        field: Option<&BankField>,
        charts: Option<(&WatershedMap, &[SurveyCell])>,
    ) -> Result<Bed, Invalid> {
        let radius = self.recipe.radius_km * 1000.;
        // Uniform subdivision per search step, bounded for large planets.
        let pieces = ((channel.spacing_m * 2f64.sqrt() / 2.).ceil() as usize)
            .clamp(1, 65535 / (channel.directions.len() - 1));
        let mut points = vec![V::from_array(channel.directions[0])];
        for pair in channel.directions.windows(2) {
            let [a, b] = [V::from_array(pair[0]), V::from_array(pair[1])];
            for i in 1..pieces {
                points.push(a.lerp(b, i as f64 / pieces as f64).normalize());
            }
            points.push(b);
        }
        let mut fine = if let Some((_, members)) = charts {
            self.diffusion
                .as_ref()
                .ok_or(Invalid("missing bed surveys"))?
                .drainage_heights(self, members, &points, 0.)?
        } else {
            points
                .iter()
                .map(|p| self.ground(p.to_array()))
                .collect::<Result<Vec<_>, _>>()?
        };
        if let Some(field) = field {
            for (h, p) in fine.iter_mut().zip(&points) {
                *h = field.height(p.to_array(), *h);
            }
        }
        let stations = fine.iter().enumerate().map(|(i, &z)| {
            (
                z as f64,
                points[i].distance(points[i.saturating_sub(1)]) * radius,
            )
        });
        let area_m2 =
            hydros::runoff::channel_capacity(stations, 1.).ok_or(Invalid("channel capacity"))?;
        let heights: Vec<_> = fine.iter().step_by(pieces).copied().collect();
        let mut clearance = vec![0f64; heights.len()];
        for (i, pair) in heights.windows(2).enumerate() {
            let mut excess = 0f64;
            for k in 1..pieces {
                let line = mix(pair[0] as f64, pair[1] as f64, k as f64 / pieces as f64);
                excess = excess.max(fine[i * pieces + k] as f64 - line);
            }
            clearance[i] = clearance[i].max(excess);
            clearance[i + 1] = clearance[i + 1].max(excess);
        }
        Ok(Bed {
            directions: channel.directions.clone(),
            heights,
            clearance,
            area_m2,
            rise_m: rise(fine.iter().copied()),
            length_m: channel.length_m,
            samples: fine.len(),
        })
    }
}

#[test]
fn valley_across_a_ridge() {
    let bed = [4., 3., 3., 4., 30., 3., 3., 30., 2., 3., 1., 2.];
    let route = path(&bed, 3, 90.);
    assert_eq!(route[0], 1);
    assert_eq!(route.last(), Some(&10));
    assert_eq!(rise(route.iter().map(|&k| bed[k])), 0.);
}
