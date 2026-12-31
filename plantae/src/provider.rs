use splat_provider::{fraction, Invalid, Provider};

pub struct Meadow;

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Site {
    pub moisture: f64,
}

impl Provider for Meadow {
    const NAME: &'static str = "plantae.meadow";
    const REVISION: u32 = 1;
    type Input = Site;
    type Output = crate::Growth;

    fn generate(owner: u64, site: Site) -> Result<Self::Output, Invalid> {
        Ok(crate::grow(owner, fraction("moisture", site.moisture)?))
    }
}
