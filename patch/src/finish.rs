//! Compose a dry source with an optional interaction. Inspection and baking
//! resolve the same inputs, and only a delivery request allocates pixels.
use lithos::surface::{Granite, Source};
use materia::provider::{Surface, Wetting};
use serde::Deserialize;
use serde_json::{json, Value};
use splat_provider::{fraction, Invalid, Provider};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    #[serde(default)]
    wetting: bool,
    #[serde(default)]
    locked: bool,
    moisture: Option<f64>,
    exposure: Option<f64>,
}

pub fn resolve(
    seed: u64,
    reflectance: [f64; 3],
    profile: Profile,
    side: Option<usize>,
) -> Result<Value, Invalid> {
    if let Some(m) = profile.moisture {
        fraction("moisture", m)?;
    }
    let source = Granite::generate(
        seed,
        Source {
            reflectance,
            exposure: profile.exposure.unwrap_or(0.3),
        },
    )?;
    let finish = if profile.wetting {
        Some(Wetting::generate(
            seed,
            Surface {
                origin: source.owner.to_owned(),
                roughness: source.dry_roughness,
                moisture: profile.moisture,
                locked: profile.locked,
            },
        )?)
    } else {
        None
    };
    let roughness = finish
        .as_ref()
        .map_or(source.dry_roughness, |f| f.roughness);
    let mut answer = json!({"value":roughness,"offer":source,"finish":finish});
    if let Some(size) = side {
        answer["maps"] = json!(source.bake(size, roughness)?);
    }
    Ok(answer)
}
