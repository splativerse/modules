//! Camera-independent recipes for shared, root-local prototypes.
//! A habit constrains a recipe without assigning an organism to a site.
use crate::foliage::{self, Name, Profile};
use serde::{Deserialize, Serialize};
use splat_provider::{
    seed::{mixed, unit},
    Invalid, Provider,
};

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub enum Habit {
    Tuft,
    Spire,
    Rounded,
    Spreading,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Default)]
#[repr(C)]
pub struct Recipe {
    pub seed: u32,
    pub height_m: f64,
    pub habit: f64,
    pub forks: f64,
    pub spread: f64,
    pub support: f64,
    pub blade: f64,
    pub wetness: f64,
    pub storage: f64,
    pub foliage: Profile,
}

pub struct Prototype;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub habit: Habit,
    pub variant: u32,
    #[serde(default)]
    pub alternate: bool,
}

impl Provider for Prototype {
    const NAME: &'static str = "plantae.prototype";
    const REVISION: u32 = 2;
    type Input = Request;
    type Output = Recipe;

    fn generate(key: u64, input: Request) -> Result<Recipe, Invalid> {
        recipe(key, input.habit, input.variant, input.alternate).ok_or(Invalid("variant"))
    }
}

/// Percent controls for the native growth library. Limit the recursive
/// branching order on shared meshes. Height is the final placement datum.
pub fn recipe(key: u64, habit: Habit, variant: u32, upright: bool) -> Option<Recipe> {
    use Habit::*;
    if variant >= if habit == Tuft { 4 } else { 3 } {
        return None;
    }
    let draw = |slot| unit(mixed(key ^ mixed(slot)));
    let seed = mixed(key ^ mixed(u64::from(variant))) as u32;
    let height_m = match habit {
        Tuft if variant < 2 => 0.34,
        Tuft => 0.80,
        _ if variant == 0 => 12.,
        _ => 26.,
    };
    let name = foliage::lineage(key, habit);
    // The field compiler limits branching depth on shared meshes. These
    // controls express silhouette differences before grouping the sprays.
    let [dominance, forks, spread, support, blade] = match name {
        Name::Fan | Name::Coconut => [100., 0., 35., 91., 70.],
        Name::Acacia => [77., 45., 94., 87., 39.],
        Name::Baobab => [88., 45., 90., 99., 57.],
        Name::Octopus => [79., 40., 61., 83., 8.],
        Name::Bamboo => [73., 24., 30., 90., 15.],
        Name::Pine => [93., 43., 62., 90., 13.],
        Name::Larch => [94., 40., 55., 87., 20.],
        Name::DouglasFir => [97., 43., 52., 92., 16.],
        Name::Sequoia => [99., 39., 35., 98., 26.],
        Name::Birch => [84., 40., 44., 74., 70.],
        Name::Oak => [78., 44., 70., 91., 74.],
        Name::Laurel => [81., 41., 56., 78., 50.],
        Name::Small => [76., 40., 53., 72., 26.],
        Name::Tropical => [81., 44., if upright { 87. } else { 76. }, 86., 74.],
        Name::Teak => [83., 43., if upright { 84. } else { 64. }, 84., 86.],
        Name::Fir => [96., 43., 40., 90., 19.],
        Name::Broadleaf => [83., 41., 52., 83., 76.],
        Name::Automatic => [
            if variant % 2 == 1 { 31. } else { 56. },
            0.,
            if upright { 12. } else { 42. },
            if upright { 24. } else { 12. },
            if upright { 8. } else { 12. + 14. * draw(8) },
        ],
    };
    Some(Recipe {
        seed,
        height_m,
        habit: f64::min(100., dominance + 5. * (draw(9) - 0.5)),
        forks: forks * (0.91 + 0.18 * draw(10)),
        spread: f64::min(100., spread + 20. * (draw(11) - 0.5)),
        support,
        blade: f64::min(100., blade * (0.82 + 0.35 * draw(12))),
        wetness: 36. + 19. * draw(13),
        storage: if name == Name::Baobab { 78. } else { 0. },
        foliage: name.profile().unwrap_or_default(),
    })
}

#[test]
fn stable_lineage_across_statures() {
    let mut names = std::collections::BTreeSet::new();
    for habit in [Habit::Spire, Habit::Rounded, Habit::Spreading] {
        for key in 0..128 {
            let profile = recipe(key, habit, 0, false).unwrap().foliage;
            assert!(profile.length > 0.);
            assert_eq!(profile, recipe(key, habit, 2, true).unwrap().foliage);
            names.insert(profile.name.label());
        }
    }
    assert_eq!(names.len(), 18);
}

#[test]
fn stable_variants_and_height_contract() {
    for habit in [Habit::Tuft, Habit::Spire, Habit::Rounded, Habit::Spreading] {
        let count = if habit == Habit::Tuft { 4 } else { 3 };
        for variant in 0..count {
            let r = recipe(42, habit, variant, false).unwrap();
            assert_eq!(Some(r), recipe(42, habit, variant, false));
            assert_ne!(Some(r), recipe(43, habit, variant, false));
            assert_eq!(
                r.height_m,
                recipe(42, habit, variant, true).unwrap().height_m
            );
            assert!(r.forks < 59.);
        }
        assert!(recipe(42, habit, count, false).is_none());
    }
}
