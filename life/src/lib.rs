//! World-scale biosphere occurrence.
//! Geography, community selection, growth and rendering are separate providers.
use serde::{Deserialize, Serialize};
use splat_provider::{fraction, seed::keyed, Invalid, Provider};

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
}
