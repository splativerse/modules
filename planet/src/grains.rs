//! Local solid mixture on the same signed surface as contacts and collision.
//! All fractions are model estimates. Present moisture is independent of wear.
use super::*;

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Grains {
    pub basalt: f64,
    pub exposed: f64,
    pub gravel: f64,
    pub fines: f64,
    pub abrasion: f64,
    pub moisture: f64,
    pub ground_m: f32,
}

impl Observation {
    pub fn grains(&self, h: f32, site: Option<&BedContact<'_>>, stage: Option<f64>) -> Grains {
        let g = &self.landforms;
        let mut basalt = g.estimated_basalt();
        let mut fines = self.dry_materials()[2] as f64 / 255.;
        let mut gravel = (1. - fines) * sat(0.08 + 0.36 * g.ridge + 0.18 * g.grain);
        let mut abrasion = 0.;
        if let Some(c) = site {
            fines *= 1. - c.wall;
            gravel *= 1. - c.wall;
            for (amount, stock) in [(c.toe, c.deposit.toe), (c.bar, c.deposit.bar)] {
                let kg = stock.kg();
                if kg <= 0. {
                    continue;
                }
                let travel = stock.travel_kg_m / kg;
                basalt = mix(basalt, stock.basalt_kg / kg, amount);
                gravel = mix(gravel, stock.coarse_kg / kg, amount);
                fines = mix(fines, stock.fines_kg / kg, amount);
                abrasion = mix(abrasion, 1. - (-travel / 4500.).exp(), amount);
            }
        }
        let moisture = 1. - smooth((h as f64 - stage.unwrap_or(0.).max(0.)) / 0.65);
        Grains {
            basalt,
            exposed: (1. - gravel - fines).max(0.),
            gravel,
            fines,
            abrasion,
            moisture,
            ground_m: h,
        }
    }
}

impl Terrain {
    pub fn grains(
        &self,
        up: [f64; 3],
        banks: Option<&BankField>,
        stage: impl FnOnce(&BedContact<'_>) -> Option<f64>,
    ) -> Result<Grains, Invalid> {
        if self.recipe.relief_model != Some(ReliefModel::Geologic) {
            return Err(Invalid("expected generated geology"));
        }
        let base = self.observe(up, 0.)?;
        let h = self.signed(&base, V::from_array(up));
        let (z, site) = banks.map_or((h, None), |b| b.contact(up, h));
        Ok(base.grains(z, site.as_ref(), site.as_ref().and_then(stage)))
    }
}
