use splat_provider::{fraction, Invalid, Provider};

pub struct Wetting;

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
