//! Camera-independent recipes for shared, root-local prototypes.
//! A habit constrains a recipe without assigning an organism to a site.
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
    const REVISION: u32 = 1;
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
    let [dominance, forks, spread, support, blade] = match habit {
        Tuft => [
            if variant % 2 == 1 { 31. } else { 56. },
            0.,
            if upright { 12. } else { 42. },
            if upright { 24. } else { 12. },
            if upright { 8. } else { 12. + 14. * draw(8) },
        ],
        Spire => [96., 43., 40., 90., 19.],
        Rounded => [83., 41., 52., 83., 76.],
        Spreading => [81., 44., if upright { 87. } else { 66. }, 87., 57.],
    };
    Some(Recipe {
        seed,
        height_m,
        habit: dominance + 5. * (draw(9) - 0.5),
        forks: forks * (0.91 + 0.18 * draw(10)),
        spread: spread + 20. * (draw(11) - 0.5),
        support,
        blade: blade * (0.82 + 0.35 * draw(12)),
        wetness: 36. + 19. * draw(13),
    })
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
