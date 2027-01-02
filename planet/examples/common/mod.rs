use planet::conditions::Conditions;
use planet::{Planet, Source, Terrain};
use serde_json::Value;
use splat_provider::Provider;
pub fn graph() -> Result<(Terrain, Conditions, [f64; 3], f64), Box<dyn std::error::Error>> {
    let input: Value = serde_json::from_reader(std::io::stdin())?;
    let site = &input["planet.surface"]["patch"];
    let air = &input["planet.conditions"]["patch"];
    let source = Source::local(serde_json::from_value(site["recipe"].clone())?).map_err(|e| e.0)?;
    let radius = source.recipe.radius_km;
    let terrain = Planet::generate(
        site["owner"].as_str().ok_or("missing owner")?.parse()?,
        source,
    )
    .map_err(|e| e.0)?;
    let mut weather = Conditions::with_reservoir(
        &terrain,
        serde_json::from_value(air["forcing"]["climate"].clone())?,
        serde_json::from_value(air["tick"].clone())?,
        serde_json::from_value(air["forcing"]["reservoir"].clone())?,
    )
    .map_err(|e| e.0)?;
    if air["forcing"]["clear"] == true {
        weather = weather.without_clouds();
    }
    if site["terrain"] != terrain.id() || air["revision"] != weather.revision {
        return Err("graph and survey revisions disagree".into());
    }
    Ok((
        terrain,
        weather,
        serde_json::from_value(site["up"].clone())?,
        radius,
    ))
}
