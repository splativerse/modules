use splat_provider::{fraction, Invalid, Provider};

pub struct RootTrials;

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Site {
    pub moisture: f64,
    pub density: f64,
    pub tuft_radius_m: f64,
    pub flower_radius_m: f64,
}

impl Provider for RootTrials {
    const NAME: &'static str = "botanist.trials";
    const REVISION: u32 = 1;
    type Input = Site;
    type Output = Vec<crate::Decision>;

    fn generate(owner: u64, site: Site) -> Result<Self::Output, Invalid> {
        for r in [site.tuft_radius_m, site.flower_radius_m] {
            if !r.is_finite() || r <= 0.0 {
                return Err(Invalid("root radius"));
            }
        }
        Ok(crate::trials(
            owner,
            fraction("moisture", site.moisture)?,
            fraction("density", site.density)?,
            site.tuft_radius_m,
            site.flower_radius_m,
        ))
    }
}
