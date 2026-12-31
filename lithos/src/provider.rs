use splat_provider::{fraction, Invalid, Provider};

pub struct FragmentTrials;

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Site {
    pub mineral_share: f64,
    pub wet_share: f64,
}

impl Provider for FragmentTrials {
    const NAME: &'static str = "lithos.trials";
    const REVISION: u32 = 1;
    type Input = Site;
    type Output = Vec<crate::Fragment>;

    fn generate(owner: u64, site: Site) -> Result<Self::Output, Invalid> {
        Ok(crate::trials(
            owner,
            fraction("mineral_share", site.mineral_share)?,
            fraction("wet_share", site.wet_share)?,
        ))
    }
}
