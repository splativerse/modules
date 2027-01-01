//! The host selects one explicit body and recipe. Only local operator
//! configuration supplies paths. World descriptions cannot open files.
use planet::{Planet, Recipe, Relief, Source, Terrain};
use serde::Deserialize;
use serde_json::{json, Value};
use splat_provider::{Invalid, Provider};
use std::{
    io::Read,
    sync::{Arc, Mutex},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Query {
    pub recipe: Recipe,
    pub up: [f64; 3],
    pub footprint_m: f64,
}

// Retain at most one survey in the worker. The relief asset is immutable
// for its lifetime, like other resources selected during profile loading.
static CURRENT: Mutex<Option<(u64, Recipe, Arc<Terrain>)>> = Mutex::new(None);
fn resolve(owner: u64, recipe: Recipe) -> Result<Arc<Terrain>, Invalid> {
    let mut current = CURRENT.lock().map_err(|_| Invalid("terrain cache"))?;
    if let Some((id, p, t)) = current.as_ref() {
        if (*id, *p) == (owner, recipe) {
            return Ok(Arc::clone(t));
        }
    }
    let relief = if recipe.detail_pct == 0 {
        None
    } else {
        let path = std::env::var_os("SPLATIVERSE_PLANET_RELIEF")
            .ok_or(Invalid("missing relief sample"))?;
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .and_then(|f| f.take(2 * 1024 * 1024 + 1).read_to_end(&mut bytes))
            .map_err(|_| Invalid("unreadable relief sample"))?;
        Some(Arc::new(Relief::decode(&bytes)?))
    };
    let t = Arc::new(Planet::generate(owner, Source { recipe, relief })?);
    *current = Some((owner, recipe, Arc::clone(&t)));
    Ok(t)
}

pub fn sample(owner: u64, q: Query) -> Result<Value, Invalid> {
    let terrain = resolve(owner, q.recipe)?;
    let observation = terrain.observe(q.up, q.footprint_m)?;
    Ok(
        json!({"value":observation.height_m,"terrain":terrain.id(),"owner":owner.to_string(),
 "revision":Planet::REVISION,"recipe":q.recipe,"observation":observation,
 "wet":observation.height_m<=0.,"footprintM":q.footprint_m,"up":q.up}),
    )
}
