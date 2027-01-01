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

/// A bounded living cohort for the existing live crown palette. Development
/// is normalized as in Studies plantae/src/lifecycle.js, never elapsed years.
pub struct Shedding;

#[derive(Debug, Copy, Clone)]
pub struct Cohort {
    pub development: f64,
    pub stage: &'static str,
    pub damage: f64,
    pub needle: bool,
}

impl Provider for Shedding {
    const NAME: &'static str = "plantae.shedding";
    const REVISION: u32 = 1;
    type Input = crate::foliage::Name;
    type Output = Cohort;

    fn generate(seed: u64, name: Self::Input) -> Result<Cohort, Invalid> {
        use splat_provider::seed::{keyed, unit};
        let profile = name.profile().ok_or(Invalid("parent foliage"))?;
        // Until terminal forms have regional contacts, only established
        // live trees supply these surface deposits.
        let development = 48. + 45. * unit(keyed(seed, Self::NAME.as_bytes()));
        Ok(Cohort {
            development,
            stage: if development < 57. {
                "Mature"
            } else {
                "Decline"
            },
            damage: ((development - 57.) / 36.).clamp(0., 1.),
            needle: profile.kind == crate::foliage::Kind::Needle,
        })
    }
}

/// Metres at the contact and top of a shared founder. The radius of a
/// shrub describes its base. Detached material must fit the entire disk.
pub struct GroundForm {
    pub kind: &'static str,
    pub radius: f64,
    pub height: f64,
    pub variant: u8,
}

impl GroundForm {
    pub fn shrub(seed: u64) -> Self {
        use splat_provider::seed::{mixed, unit};
        Self {
            kind: "shrub",
            radius: 0.075,
            height: 0.32 + 0.39 * unit(mixed(seed)),
            variant: (mixed(seed ^ 1) & 1) as u8,
        }
    }
    /// The same founder can reach into the tall stratum in a sheltered
    /// opening. Keep its berry variant and a bounded stem contact.
    pub fn sheltered_shrub(seed: u64, shelter: f64, canopy: f64) -> Self {
        let mut form = Self::shrub(seed);
        let opening = shelter.clamp(0., 1.) * (1. - canopy.clamp(0., 1.));
        form.height += opening * (0.38 + form.height);
        form.radius += opening * 0.025;
        form
    }

    pub fn fern(seed: u64) -> Self {
        use splat_provider::seed::{mixed, unit};
        Self {
            kind: "fern",
            radius: 0.055,
            height: 0.21 + 0.27 * unit(mixed(seed)),
            variant: (mixed(seed ^ 1) & 1) as u8,
        }
    }
    pub fn stick(seed: u64) -> Self {
        use splat_provider::seed::{mixed, unit};
        Self {
            kind: "deadwood",
            radius: 0.1,
            height: 0.024 + 0.016 * unit(mixed(seed)),
            variant: (mixed(seed ^ 1) & 1) as u8,
        }
    }
    pub fn litter(seed: u64, parent: Cohort) -> Self {
        use splat_provider::seed::{mixed, unit};
        Self {
            kind: "litter",
            radius: 0.075,
            height: 0.011 + 0.006 * unit(mixed(seed)),
            variant: parent.needle as u8,
        }
    }
}
