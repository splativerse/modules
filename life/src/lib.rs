//! World-scale biosphere occurrence and inherited lineage traits.
//! Geography, community selection, growth and rendering are separate providers.
use serde::{Deserialize, Serialize};
use splat_provider::{
    fraction,
    seed::{keyed, mixed, unit},
    Invalid, Provider,
};

pub struct Occurrence;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scenario {
    pub world_id: String,
    /// An explicit graph binding may use opaque text in place of a numeric key.
    pub generator_key: Option<String>,
    pub eligible: bool,
    pub age_gyr: f64,
    pub minimum_age_gyr: f64,
    pub fraction: f64,
    /// A graph may state the draw independently of the generated value.
    pub draw: Option<f64>,
}

#[derive(Debug, PartialEq, Serialize, Clone, Copy)]
#[repr(u32)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Excluded,
    Young,
    Outside,
    Established,
}

#[derive(Debug, Serialize)]
pub struct Decision {
    pub draw: f64,
    pub outcome: Outcome,
}

impl Occurrence {
    pub fn draw(key: &[u8], world: &[u8]) -> Result<f64, Invalid> {
        if key.is_empty() || world.is_empty() {
            return Err(Invalid("world identity"));
        }
        let stream = keyed(u64::from(Self::REVISION), Self::NAME.as_bytes());
        Ok((keyed(keyed(stream, key), world) % 1_000_000) as f64 / 1_000_000.)
    }

    pub fn decide(
        eligible: bool,
        age: f64,
        minimum: f64,
        share: f64,
        draw: f64,
    ) -> Result<Outcome, Invalid> {
        fraction("fraction", share)?;
        if !(0.0..1.0).contains(&draw) {
            return Err(Invalid("draw"));
        }
        if !age.is_finite() || age < 0. || !minimum.is_finite() || minimum < 0. {
            return Err(Invalid("age"));
        }
        Ok(if !eligible {
            Outcome::Excluded
        } else if age < minimum {
            Outcome::Young
        } else if draw >= share {
            Outcome::Outside
        } else {
            Outcome::Established
        })
    }
}

impl Provider for Occurrence {
    const NAME: &'static str = "life.occurrence";
    const REVISION: u32 = 1;
    type Input = Scenario;
    type Output = Decision;
    fn generate(owner: u64, s: Scenario) -> Result<Decision, Invalid> {
        let key = s.generator_key.unwrap_or_else(|| owner.to_string());
        let draw = s
            .draw
            .unwrap_or(Self::draw(key.as_bytes(), s.world_id.as_bytes())?);
        Ok(Decision {
            draw,
            outcome: Self::decide(s.eligible, s.age_gyr, s.minimum_age_gyr, s.fraction, draw)?,
        })
    }
}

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
        let canopy = index >= 6;
        let form = if canopy {
            [Form::Pole, Form::Compact, Form::Branching][index % 3]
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
    const NAME: &'static str = "life.pool";
    const REVISION: u32 = 1;
    type Input = World;
    type Output = Pool;
    fn generate(owner: u64, world: World) -> Result<Pool, Invalid> {
        let key = Self::key(owner, world.world_id.as_bytes(), world.revision.as_bytes())?;
        let id = format!("life-{}-{key}", Self::REVISION);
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
    fn draw_and_thresholds() {
        let decide = Occurrence::decide;
        assert_eq!(decide(false, 0., 1., 1., 0.), Ok(Outcome::Excluded));
        assert_eq!(decide(true, 0., 1., 1., 0.), Ok(Outcome::Young));
        assert_eq!(decide(true, 1., 1., 0.5, 0.5), Ok(Outcome::Outside));
        assert_eq!(decide(true, 1., 1., 1., 0.999999), Ok(Outcome::Established));
        assert!(decide(true, 1., 1., 1., 1.).is_err());
        assert!(Occurrence::draw(b"", b"a").is_err());
    }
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
        assert!((pool.lineages[0].traits.potential_height_m - 0.05579740148500473).abs() < 1e-15);
    }
}
