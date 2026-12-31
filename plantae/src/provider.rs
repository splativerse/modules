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

/// Long-stemmed flowers above a mature bluestem canopy. Keep the disk
/// and root of the flower independent of its stem length.
pub struct TallMeadow;

impl TallMeadow {
    pub const FORM: crate::Grass = crate::Grass::BigBluestem;
}

impl Provider for TallMeadow {
    const NAME: &'static str = "plantae.tallgrass";
    const REVISION: u32 = 1;
    type Input = Site;
    type Output = crate::Growth;

    fn generate(owner: u64, site: Site) -> Result<Self::Output, Invalid> {
        Ok(crate::meadow(
            owner,
            fraction("moisture", site.moisture)?,
            Self::FORM,
            1.55,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stem_length_and_grass_contacts_follow_the_form() {
        for moisture in [0.71, 1.] {
            let tall = TallMeadow::generate(42, Site { moisture }).unwrap();
            let short = Meadow::generate(42, Site { moisture }).unwrap();
            let grass = crate::grow_grass(42, moisture, TallMeadow::FORM);
            assert!((1.0..=2.0).contains(&tall.tuft_height_m));
            assert_eq!(tall.tuft_height_m, grass.height_m);
            assert_eq!(tall.tuft_radius_m, grass.radius_m);
            assert!(tall.flower_height_m > tall.tuft_height_m);
            assert_eq!(tall.flower_radius_m, short.flower_radius_m);
            assert_eq!(tall.bloom_size_m, short.bloom_size_m);
        }
    }
}
