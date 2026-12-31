//! The historical identity salt and IDs keep existing root keys stable.
use serde::{Deserialize, Serialize};
use splat_provider::{
    seed::{keyed, mixed, unit},
    Invalid, Provider,
};

pub struct Lineages;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct World {
    pub world_id: String,
    pub revision: String,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[repr(u32)]
#[serde(rename_all = "snake_case")]
pub enum Form {
    Tuft,
    Pole,
    Compact,
    Branching,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[repr(C)]
pub struct Traits {
    pub spatial_key: u64,
    pub temperature_k: f64,
    pub moisture: f64,
    pub light_half_w_m2: f64,
    pub potential_height_m: f64,
    pub prevalence: f64,
    pub form: Form,
    pub canopy: bool,
}

#[derive(Serialize)]
pub struct Pool {
    pub id: String,
    pub lineages: Vec<Lineage>,
}

#[derive(Serialize)]
pub struct Lineage {
    pub id: String,
    #[serde(flatten)]
    pub traits: Traits,
}

impl Lineages {
    pub const COUNT: usize = 12;
    pub fn key(owner: u64, world: &[u8], revision: &[u8]) -> Result<u64, Invalid> {
        if world.is_empty() || revision.is_empty() {
            return Err(Invalid("world identity"));
        }
        Ok(keyed(keyed(keyed(owner, b"life.pool/1"), world), revision))
    }

    pub fn traits(key: u64, index: usize) -> Traits {
        let k = mixed(key ^ index as u64);
        let draw = |name: &str| unit(keyed(k, name.as_bytes()));
        let canopy = (6..Self::COUNT).contains(&index);
        let form = if canopy {
            // Correlate shape with the existing thermal niches. Rank the
            // six canopy lineages so every pool retains two of each habit.
            let niche = |i: usize| (keyed(mixed(key ^ i as u64), b"season"), i);
            let here = niche(index);
            let rank = (6..Self::COUNT).filter(|&i| niche(i) < here).count();
            [Form::Pole, Form::Compact, Form::Branching][rank / 2]
        } else {
            Form::Tuft
        };
        Traits {
            spatial_key: keyed(k, b"patch"),
            form,
            canopy,
            temperature_k: 277. + 30. * draw("season"),
            moisture: 0.1 + 0.85 * draw("moisture"),
            light_half_w_m2: 20. + 145. * draw("light"),
            potential_height_m: if canopy {
                4. + 110. * draw("height").powf(3.)
            } else {
                0.04 + 1.3 * draw("height")
            },
            prevalence: 0.15 + 2. * draw("prevalence"),
        }
    }
}

impl Provider for Lineages {
    const NAME: &'static str = "botanist.pool";
    const REVISION: u32 = 2;
    type Input = World;
    type Output = Pool;
    fn generate(owner: u64, world: World) -> Result<Pool, Invalid> {
        let key = Self::key(owner, world.world_id.as_bytes(), world.revision.as_bytes())?;
        let id = format!("life-1-{key}");
        let lineages = (0..Self::COUNT)
            .map(|i| Lineage {
                id: format!("{id}-{i}"),
                traits: Self::traits(key, i),
            })
            .collect();
        Ok(Pool { id, lineages })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn garden_pool() {
        let pool = Lineages::generate(
            42,
            World {
                world_id: "garden".into(),
                revision: "1".into(),
            },
        )
        .unwrap();
        assert_eq!(pool.id, "life-1-14862763889736697544");
        assert_eq!(pool.lineages.len(), 12);
        let mut crowns = pool.lineages[6..]
            .iter()
            .map(|l| l.traits)
            .collect::<Vec<_>>();
        crowns.sort_by(|a, b| a.temperature_k.total_cmp(&b.temperature_k));
        assert_eq!(
            crowns.iter().map(|c| c.form as u32).collect::<Vec<_>>(),
            [1, 1, 2, 2, 3, 3]
        );
        assert!((pool.lineages[0].traits.potential_height_m - 0.05579740148500473).abs() < 1e-15);
    }
}
