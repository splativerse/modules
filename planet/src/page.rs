//! Terrain pages share a physical field. Level zero has 65,536 pages
//! along one face. Each page has 64 intervals and shares its border.
use super::*;
pub const SPAN: u32 = 64;

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub struct Address {
    pub face: u8,
    pub x: u32,
    pub z: u32,
    pub level: u8,
}

pub struct Page {
    pub address: Address,
    pub id: String,
    pub height_m: Vec<f32>,
}

impl Recipe {
    // Match the Studies comparison key. The native identity must also
    // distinguish different relief inputs and owners.
    pub fn terrain_id(&self) -> String {
        let mut key = format!(
            "planet-plates-v1/{}/{}/{}/{}/coast",
            self.land_seed, self.radius_km, self.coverage, self.peak_km
        );
        let amounts = [
            self.uplift_pct,
            self.super_uplift_pct,
            self.basin_pct,
            self.margin_pct,
            self.gorge_pct,
        ];
        if amounts.iter().any(|&x| x != 0) {
            key.push_str("/landforms-v1");
            for value in amounts {
                key.push_str(&format!("/{value}"));
            }
            key.push_str(&format!("/0/0/{}", self.feature_seed));
        }
        if self.detail_pct > 0 {
            key.push_str(&format!("/relief-v1/{}", self.detail_pct));
        }
        match self.relief_model {
            Some(ReliefModel::Diffusion) => key.push_str("/diffusion-v1"),
            Some(ReliefModel::Prepared(_)) => key.push_str("/diffusion-v1/fine-v2"),
            Some(ReliefModel::Joined(_)) => key.push_str("/diffusion-v1/fine-v2/joined-v1"),
            Some(ReliefModel::Mosaic(cells)) => {
                key.push_str("/diffusion-v1/fine-v2/mosaic-v1/");
                key.push_str(
                    &cells
                        .iter()
                        .flatten()
                        .map(|cell| cell.index.to_string())
                        .collect::<Vec<_>>()
                        .join(","),
                );
            }
            Some(ReliefModel::Geologic) => key.push_str("/geologic-v1"),
            Some(ReliefModel::Excavated([x, y, z])) => {
                key.push_str(&format!("/excavated-v1/{x}/{y}/{z}"));
            }
            None => {}
        }
        key
    }
}

impl Terrain {
    pub fn page(&self, address: Address) -> Result<Page, Invalid> {
        let Address { face, x, z, level } = address;
        if level > 16 || face >= 6 {
            return Err(Invalid("page level or face"));
        }
        let count = 65536u32 >> level;
        if x >= count || z >= count {
            return Err(Invalid("page coordinates"));
        }
        let mut height_m = Vec::with_capacity(((SPAN + 1) * (SPAN + 1)) as usize);
        for j in 0..=SPAN {
            for i in 0..=SPAN {
                height_m.push(self.vertex(face, x * SPAN + i, z * SPAN + j, count * SPAN)?);
            }
        }
        Ok(Page {
            address,
            id: format!("{}/{}:{face}:{x}:{z}", self.id, level),
            height_m,
        })
    }
}
