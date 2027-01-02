use splat_provider::{fraction, Invalid, Provider};

pub struct FragmentTrials;

/// The surveyed mineral area bounds the trial supply. Allocate only
/// its exposed rock fraction to clasts. Unselected geology preserves
/// the original mineral survey. Never normalize a malformed sample.
pub fn rock_share(mineral: f64, materials: Option<[u8; 4]>) -> Result<f64, Invalid> {
    let mineral = fraction("mineral", mineral)?;
    let Some([volcanic, basement, sediment, ice]) = materials else {
        return Ok(mineral);
    };
    let exposed = u16::from(volcanic) + u16::from(basement);
    if exposed + u16::from(sediment) + u16::from(ice) != 255 {
        return Err(Invalid("material weights"));
    }
    Ok(mineral * (f64::from(exposed) / 255.))
}

#[test]
fn rock_supply_is_bounded_by_the_survey() {
    assert_eq!(rock_share(0.75, None).unwrap(), 0.75);
    assert_eq!(rock_share(0.75, Some([85, 85, 85, 0])).unwrap(), 0.5);
    assert_eq!(rock_share(0.75, Some([0, 0, 55, 200])).unwrap(), 0.);
    assert!(rock_share(1., Some([255; 4])).is_err());
    assert!(rock_share(1., Some([0; 4])).is_err());
}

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

/// Loose fragments remain bounded by mineral area and exposed substrate.
/// On surveyed, gently settled ground fewer remain exposed than on banks.
pub fn fragment_share(
    mineral: f64,
    materials: Option<[u8; 4]>,
    bank: Option<f64>,
) -> Result<f64, Invalid> {
    let share = rock_share(mineral, materials)?;
    let Some(bank) = bank else { return Ok(share) };
    Ok(share * (0.65 + 0.35 * fraction("bank", bank)?))
}

#[test]
fn banks_preserve_the_mineral_bound() {
    let fraction = |bank| fragment_share(0.75, Some([85, 85, 85, 0]), bank);
    assert!(fraction(Some(0.)).unwrap() < fraction(Some(0.6)).unwrap());
    assert_eq!(fraction(Some(1.)), fraction(None));
    assert_eq!(
        fragment_share(0.8, Some([0, 0, 255, 0]), Some(1.)).unwrap(),
        0.
    );
    assert!(fraction(Some(2.)).is_err());
}
