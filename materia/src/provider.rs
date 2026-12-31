use splat_provider::{fraction, Invalid, Provider};

pub struct Wetting;

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Surface {
    pub origin: String,
    pub roughness: f64,
    pub moisture: Option<f64>,
    pub locked: bool,
}

impl Provider for Wetting {
    const NAME: &'static str = "materia.wetting";
    const REVISION: u32 = 1;
    type Input = Surface;
    type Output = crate::Finish;

    fn generate(_owner: u64, surface: Surface) -> Result<Self::Output, Invalid> {
        if surface.origin.is_empty() {
            return Err(Invalid("origin"));
        }
        Ok(crate::resolve(
            &surface.origin,
            fraction("roughness", surface.roughness)?,
            surface
                .moisture
                .map(|m| fraction("moisture", m))
                .transpose()?,
            surface.locked,
        ))
    }
}

pub struct Tiles;

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Coordinates {
    pub x_m: f64,
    pub z_m: f64,
    pub tile_m: f64,
    pub world: bool,
    #[serde(default = "original_sampler")]
    pub world_sampler: u8,
}

fn original_sampler() -> u8 {
    1
}

impl Provider for Tiles {
    const NAME: &'static str = "materia.tiles";
    const REVISION: u32 = 2;
    type Input = Coordinates;
    type Output = Vec<crate::tiling::Tap>;

    fn generate(owner: u64, site: Coordinates) -> Result<Self::Output, Invalid> {
        let seed = u32::try_from(owner).map_err(|_| Invalid("seed"))?;
        let sample = match site.world_sampler {
            1 => crate::tiling::patch_samples,
            2 => crate::tiling::rotated_samples,
            _ => return Err(Invalid("world_sampler")),
        };
        let patch = sample(site.x_m, site.z_m, site.tile_m, seed, site.world)
            .ok_or(Invalid("coordinates"))?;
        Ok(patch.taps().to_vec())
    }
}
