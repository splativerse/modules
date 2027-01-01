//! The host selects one explicit body and recipe. Only local operator
//! configuration supplies paths. World descriptions cannot open files.
use planet::{Planet, Recipe, Source, Terrain};
use serde::Deserialize;
use serde_json::{json, Value};
use splat_provider::{Invalid, Provider};
use std::sync::{Arc, Mutex};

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
    let t = Arc::new(Planet::generate(owner, Source::local(recipe)?)?);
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

use planet::conditions::Conditions;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FieldQuery {
    recipe: Recipe,
    up: [f64; 3],
    seconds: f64,
    anchor: Option<[f64; 2]>,
}

// One absolute snapshot per worker, independent of camera and mesh residency.
// Tick progression is external. Rebuilding after a seek does not need history.
static FIELD: Mutex<Option<(String, Arc<Conditions>)>> = Mutex::new(None);
fn field(terrain: &Terrain, tick: u32) -> Result<Arc<Conditions>, Invalid> {
    let mut slot = FIELD.lock().map_err(|_| Invalid("weather cache"))?;
    if let Some((id, c)) = slot.as_ref() {
        if id == terrain.id() && c.tick() == tick {
            return Ok(c.clone());
        }
    }
    let c = Arc::new(Conditions::local(terrain, tick)?);
    *slot = Some((terrain.id().into(), c.clone()));
    Ok(c)
}

pub fn conditions(owner: u64, q: FieldQuery) -> Result<Value, Invalid> {
    if !(0.0..21600.).contains(&q.seconds) {
        return Err(Invalid("Mixed coast needs 0 to <21600 elapsed seconds"));
    }
    let tick = 64 + (q.seconds / 10800.).floor() as u32;
    let terrain = resolve(owner, q.recipe)?;
    let c = field(&terrain, tick)?;
    // Stable observer probe slot. Direction is deliberately independent of
    // the seed, as for Planet Lab's parcelAt(id, direction).
    let probe = c.observe(152, q.up)?;
    let mut result = json!({"value":probe.parcel.tau,"observation":probe,"tick":tick,
        "seed":1729,"terrain":terrain.id(),"revision":c.revision,"up":q.up});
    if let Some(anchor) = q.anchor {
        result["grid"] = json!({"version":1,"revision":c.revision,"tick":tick,"heightPerSqrtEnergy":c.height_per_sqrt_energy(),"swellLengthM":Conditions::WAVELENGTH_M,"surfaceWind":Conditions::SURFACE_WIND,
            "anchor":anchor,"detail":c.detail(anchor)?,"rows":c.rows()});
    }
    Ok(result)
}
