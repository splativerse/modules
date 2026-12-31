//! Bounded prairie establishment on one square metre. Inputs describe
//! open ground and circular obstacles. Canopy, shade and neighbouring
//! patches require additional observations.

use serde::Serialize;
pub mod lineage;
pub mod prairie;
pub mod stand;

#[derive(Debug, Serialize, PartialEq)]
pub struct Decision {
    pub id: u64,
    /// Seed source shared by related candidates, independent of admission.
    pub clump_id: u64,
    pub x: f64,
    pub y: f64,
    pub radius_m: f64,
    pub flower: bool,
    pub draw: f64,
    pub probability: f64,
    pub admitted: bool,
    pub reason: &'static str,
    pub blocked_by: Option<u64>,
    pub obstacle: Option<[f64; 3]>,
}

// SplitMix64 finalizer. Key each decision separately so filtering or
// adding a new draw cannot advance another candidate's random stream.
fn mix(mut n: u64) -> u64 {
    n = (n ^ (n >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    n = (n ^ (n >> 27)).wrapping_mul(0x94d049bb133111eb);
    n ^ (n >> 31)
}

fn draw(id: u64, channel: u64) -> f64 {
    (mix(id.wrapping_add(channel.wrapping_mul(0x9e3779b97f4a7c15))) >> 11) as f64
        / 9007199254740992.0
}

// Studies aa54ea8 botanist/src/space.js compatible(): tangency also blocks.
fn touches(x: f64, y: f64, r: f64, [u, v, s]: [f64; 3]) -> bool {
    (x - u).powi(2) + (y - v).powi(2) <= (r + s).powi(2)
}

/// Enumerate trials in priority order. Density and moisture are in [0,1].
/// Coordinates and obstacle triples [x, y, radius] are in local metres.
/// Callers resolve substrate suitability before requesting this stand.
pub fn place(
    seed: u64,
    moisture: f64,
    density: f64,
    tuft_radius_m: f64,
    flower_radius_m: f64,
    obstacles: &[[f64; 3]],
) -> Vec<Decision> {
    generate(
        seed,
        moisture,
        density,
        tuft_radius_m,
        flower_radius_m,
        Some(obstacles),
    )
}

/// Return potential roots including edge crossings. Admission here records
/// only establishment. The field resolves competing footprints together.
pub fn trials(seed: u64, moisture: f64, density: f64, tuft: f64, flower: f64) -> Vec<Decision> {
    generate(seed, moisture, density, tuft, flower, None)
}

/// Trial count is available without constructing the candidate grid.
pub fn trial_count(density: f64) -> usize {
    (density * 64.).round() as usize
}

fn generate(
    seed: u64,
    moisture: f64,
    density: f64,
    tuft_radius_m: f64,
    flower_radius_m: f64,
    isolated: Option<&[[f64; 3]]>,
) -> Vec<Decision> {
    let obstacles = isolated.unwrap_or_default();
    assert!((0.0..=1.0).contains(&moisture) && (0.0..=1.0).contains(&density));
    assert!([tuft_radius_m, flower_radius_m]
        .iter()
        .all(|&r| r.is_finite() && r > 0.0));
    assert!(obstacles
        .iter()
        .all(|o| o.iter().all(|v| v.is_finite()) && o[2] >= 0.0));

    // Four seed sources, with the flower in a seeded quadrant.
    let seed = mix(seed ^ 0x626f74616e697374);
    let flowering_source = (seed % 4) as usize;
    let sources = [0, 1, 2, 3].map(|i| {
        let id = mix(seed ^ (0x100 + i));
        let x = 0.15 + 0.5 * (i % 2) as f64 + 0.2 * draw(id, 1);
        let y = 0.15 + 0.5 * (i / 2) as f64 + 0.2 * draw(id, 2);
        (id, x, y)
    });
    // Fixed grid and seeded order replace study sliders and lazy shuffle.
    let mut cells = std::array::from_fn::<_, 64, _>(|i| i as u64);
    cells.sort_unstable_by_key(|&i| mix(seed ^ (0x200 + i)));
    let count = trial_count(density);
    let mut decisions: Vec<Decision> = Vec::with_capacity(count);
    for i in cells.into_iter().take(count) {
        let id = mix(seed ^ (0x300 + i));
        let x = ((i % 8) as f64 + draw(id, 1)) / 8.0;
        let y = ((i / 8) as f64 + draw(id, 2)) / 8.0;
        // plantae/src/prairie.js grassPatch: jitter ancestry separately
        // from location. Colonies have irregular margins and shared gaps.
        let u = x + (draw(id, 3) - 0.5) * 0.16;
        let v = y + (draw(id, 4) - 0.5) * 0.16;
        let distance = |&(_, a, b): &(u64, f64, f64)| (u - a).powi(2) + (v - b).powi(2);
        let clump_id = sources
            .iter()
            .min_by(|a, b| distance(a).total_cmp(&distance(b)))
            .unwrap()
            .0;
        let flower = clump_id == sources[flowering_source].0;
        let radius_m = if flower {
            flower_radius_m
        } else {
            tuft_radius_m
        };
        let openness = 0.78 + 0.22 * (17. * x + (18. * y).sin()).cos() * (12. * y).sin();
        let probability = (2.8 * moisture).min(1.) * openness;
        let draw = draw(id, 5);
        let mut blocked_by = None;
        let mut obstacle = None;
        let reason = if draw >= probability {
            "establishment"
        } else if isolated.is_none() {
            "admitted"
        } else if x.min(y).min(1. - x).min(1. - y) < radius_m {
            "patch_edge"
        } else if let Some(o) = obstacles
            .iter()
            .filter(|&&o| touches(x, y, radius_m, o))
            .min_by(|a, b| a.partial_cmp(b).unwrap())
        {
            obstacle = Some(*o);
            "obstacle"
        } else if let Some(other) = decisions
            .iter()
            .find(|p| p.admitted && touches(x, y, radius_m, [p.x, p.y, p.radius_m]))
        {
            blocked_by = Some(other.id);
            "protected_base"
        } else {
            "admitted"
        };
        decisions.push(Decision {
            id,
            clump_id,
            x,
            y,
            radius_m,
            flower,
            draw,
            probability,
            admitted: reason == "admitted",
            reason,
            blocked_by,
            obstacle,
        });
    }
    decisions
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn denser_replays_preserve_the_entire_prefix() {
        let run = |density| place(1729, 0.5, density, 0.028, 0.045, &[]);
        let all = run(1.);
        assert_eq!(all.len(), 64);
        assert!(run(0.).is_empty());
        assert_eq!(run(0.5), all[..32]);
        assert!(all.iter().any(|p| p.admitted && p.flower));
        assert!(all.iter().any(|p| p.admitted && !p.flower));
        assert!(place(1729, 0., 1., 0.028, 0.045, &[])
            .iter()
            .all(|p| p.reason == "establishment"));
    }

    #[test]
    fn protect_bases_across_forms_and_report_the_blocker() {
        // Studies compatible(), 2 and 3 cm bases.
        for distance in [0.04, 0.05, 0.06] {
            assert_eq!(
                touches(0., 0., 0.02, [distance, 0., 0.03]),
                distance <= 0.05
            );
        }
        let a = [0.5, 0.5, 0.22];
        let b = [0.4, 0.5, 0.22];
        let run = |rocks: &[_]| place(34, 0.8, 1., 0.07, 0.08, rocks);
        let all = run(&[a, b]);
        assert_eq!(all, run(&[b, a]));
        assert!(all.iter().any(|p| p.obstacle.is_some()));
        assert!(all.iter().any(|p| p.blocked_by.is_some()));
        for (i, p) in all.iter().enumerate() {
            let hit = |[x, y, r]: [f64; 3]| (p.x - x).hypot(p.y - y) <= p.radius_m + r;
            let prior = all[..i]
                .iter()
                .find(|q| q.admitted && hit([q.x, q.y, q.radius_m]));
            if p.admitted {
                assert!(!hit(a) && !hit(b) && prior.is_none());
            }
            if let Some(id) = p.blocked_by {
                assert_eq!(prior.unwrap().id, id);
            }
            if let Some(obstacle) = p.obstacle {
                assert!(hit(obstacle));
            }
        }
    }
}

pub mod cover;
pub mod provider;
pub mod sward;
pub mod understory;
pub mod community;
