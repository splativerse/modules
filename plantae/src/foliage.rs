//! Terminal shoot traits from Studies dbd6db7, plantae/src/foliage.js.
//! The standalone sampler uses physical units. Shared field meshes group
//! multiple leaves into a bounded number of surfaces at shoot attachments.
use serde::{Deserialize, Serialize};
use splat_provider::{fraction, seed::mixed, Invalid, Provider};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Default)]
#[serde(rename_all = "lowercase")]
#[repr(u32)]
pub enum Kind {
    #[default]
    Broad,
    Needle,
    Palmate,
    Fan,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Default)]
#[repr(C)]
pub struct Profile {
    pub name: Name,
    pub kind: Kind,
    pub length: f64,
    pub width: f64,
    pub twig: f64,
    pub branches: u32,
    pub leaves: u32,
}

// Keep the names, serialized values and dimensions in one table.
macro_rules! catalogue {
    ($($name:ident, $text:literal, $kind:ident, $cm:expr, $width:expr, $twig:expr, $arms:expr, $leaves:expr;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Default)]
        #[repr(u32)]
        pub enum Name {
            #[default]
            Automatic,
            $(#[serde(rename = $text)] $name,)*
        }
        impl Name {
            pub fn label(self) -> &'static std::ffi::CStr {
                match self {
                    Self::Automatic => c"Automatic",
                    $(Self::$name => std::ffi::CStr::from_bytes_with_nul(
                        concat!($text,"\0").as_bytes()
                    ).unwrap(),)*
                }
            }

            pub fn profile(self) -> Option<Profile> {
                match self {
                    Self::Automatic => None,
                    $(Self::$name => Some(Profile {
                        name:self, kind:Kind::$kind, length:$cm / 100., width:$width,
                        twig:$twig, branches:$arms, leaves:$leaves
                    }),)*
                }
            }
        }
    }
}
catalogue! {
    Broadleaf, "Broadleaf", Broad, 8., 0.58, 0.59, 5, 6;
    Birch, "Birch", Broad, 5., 0.72, 0.46, 6, 8;
    Oak, "Oak", Broad, 5.2, 0.43, 0.43, 6, 9;
    Laurel, "Laurel", Broad, 8., 0.38, 0.62, 6, 7;
    Tropical, "Tropical", Broad, 18., 0.48, 1.1, 7, 6;
    Teak, "Teak", Broad, 28., 0.59, 1.04, 5, 4;
    Acacia, "Acacia", Broad, 3.5, 0.42, 0.38, 7, 10;
    Baobab, "Baobab", Palmate, 9., 0.26, 0.76, 5, 7;
    Octopus, "Octopus tree", Broad, 7., 0.055, 0.16, 3, 12;
    Bamboo, "Bamboo", Broad, 10., 0.13, 0.42, 4, 6;
    Fan, "Fan palm", Fan, 110., 1.86, 0., 0, 0;
    Fir, "Fir", Needle, 3.5, 0.06, 0.94, 12, 5;
    Pine, "Pine", Needle, 17., 0.012, 0.86, 9, 9;
    Larch, "Larch", Needle, 2.7, 0.05, 0.55, 10, 6;
    Sequoia, "Sequoia", Needle, 0.45, 0.26, 2.9, 15, 4;
    DouglasFir, "Douglas fir", Needle, 2.5, 0.06, 1.65, 13, 5;
    Small, "Small leaf", Broad, 2., 0.32, 0.1, 3, 6;
    Coconut, "Coconut palm", Fan, 440., 0.28, 0., 0, 0;
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Site {
    pub foliage: Name,
    pub extension: String,
    pub support: f64,
    pub stature: f64,
    pub blade: f64,
    pub habit: f64,
    pub submerged: f64,
    pub water: f64,
    pub reach: f64,
}
pub struct Foliage;
impl Provider for Foliage {
    const NAME: &'static str = "plantae.foliage";
    const REVISION: u32 = 1;
    type Input = Site;
    type Output = Option<Profile>;
    fn generate(_: u64, p: Site) -> Result<Self::Output, Invalid> {
        fraction("water", p.water)?;
        fraction("submerged", p.submerged)?;
        if ![p.support, p.blade, p.habit]
            .iter()
            .all(|x| (0.0..=100.).contains(x))
            || !p.stature.is_finite()
            || p.stature <= 0.
            || !p.reach.is_finite()
            || p.reach < 0.
        {
            return Err(Invalid("shoot traits"));
        }
        let upright = match p.extension.as_str() {
            "Basal rosette" | "Pinnate fern" | "Cushion" | "Kelp" => return Ok(None),
            "Upright" => true,
            "Rhizome" | "Runner" | "Twining" | "Rock outcrop" | "Tree bark" => false,
            _ => return Err(Invalid("extension")),
        };
        if p.blade == 0. || p.submerged > 0.5 {
            return Ok(None);
        }
        let name = match p.foliage {
            Name::Automatic if !upright || p.support < 55. || p.stature < 1. => return Ok(None),
            Name::Automatic if p.blade >= 30. => Name::Broadleaf,
            Name::Automatic if p.habit >= 75. => Name::Fir,
            Name::Automatic => Name::Small,
            other => other,
        };
        let Some(mut f) = name.profile() else {
            return Ok(None);
        };
        if f.kind == Kind::Fan && !upright {
            return Ok(None);
        }
        f.length *= 0.87 + 0.13 * p.water;
        f.twig = f.twig.min(0.09 * p.reach);
        Ok(Some(f))
    }
}

// Select once per lineage. A height variant or camera change cannot
// exchange a pine for a fir. Palm and succulent forms are less common.
pub fn lineage(key: u64, habit: crate::prototype::Habit) -> Name {
    use crate::prototype::Habit::*;
    use Name::*;
    let choices: &[Name] = match habit {
        Tuft => return Automatic,
        Spire => &[Fir, Pine, Larch, Sequoia, DouglasFir],
        Rounded => &[Broadleaf, Birch, Oak, Laurel, Small, Bamboo],
        Spreading => &[
            Tropical, Teak, Acacia, Baobab, Octopus, Fan, Coconut, Tropical, Teak, Acacia,
            Tropical, Teak,
        ],
    };
    choices[(mixed(key ^ 0xb7c31) % choices.len() as u64) as usize]
}
