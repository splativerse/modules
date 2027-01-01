//! The host selects a body and may supply a survey recipe. Only local operator
//! configuration supplies paths. World descriptions cannot open files.
use planet::{Planet, Recipe, Source, Terrain};
use serde::Deserialize;
use serde_json::{json, Value};
use splat_provider::{Invalid, Provider};
use std::sync::{Arc, Mutex};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Query {
    pub recipe: Survey,
    pub up: [f64; 3],
    pub footprint_m: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Approach {
    site: Option<[f64; 2]>,
}

#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum Survey {
    Explicit(Recipe),
    Body {
        radius_km: f64,
        sea: f64,
        relief_model: Option<planet::ReliefModel>,
        approach: Option<Approach>,
    },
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
    let mut arrival = None;
    let mut recipe = match q.recipe {
        Survey::Explicit(recipe) => recipe,
        Survey::Body {
            radius_km,
            sea,
            relief_model,
            approach,
        } => {
            let mut body = Recipe::from_body(owner, radius_km, sea)?;
            if relief_model.is_some() {
                body.relief_model = relief_model;
            } else if let (Some(target), Some(dir)) =
                (approach, std::env::var_os("SPLATIVERSE_TERRAIN_SESSION"))
            {
                arrival = Some((
                    body.approach(owner, target.site),
                    std::path::PathBuf::from(dir),
                ));
            }
            body
        }
    };
    // Select once at scene construction. A replay of the returned recipe
    // always resolves its exact digest, even after a finer field arrives.
    let prepared = arrival.as_ref().and_then(|(request, _)| {
        recipe
            .prepared(request)
            .into_iter()
            .find_map(|(stage, candidate)| {
                let guides =
                    |key: &str| serde_json::from_value::<Vec<[f64; 3]>>(request[key].clone()).ok();
                let t = resolve(owner, candidate).ok()?;
                let valid = match stage {
                    "joined" => t.matches_join(&guides("localGuides")?, &guides("neighborGuides")?),
                    "reversed" => {
                        t.matches_join(&guides("neighborGuides")?, &guides("localGuides")?)
                    }
                    "local" => t.matches_footprint(&guides("localGuides")?),
                    "global" => t.matches_footprint(&[]),
                    _ => false,
                };
                valid.then_some((stage, candidate, t))
            })
    });
    let (selected, terrain) = if let Some((stage, candidate, t)) = prepared {
        recipe = candidate;
        (stage, t)
    } else {
        ("procedural", resolve(owner, recipe)?)
    };
    if let Some((mut request, root)) = arrival {
        // A new visit can retry a failed job. Keep this token out of graph
        // identity, the cache keys and the immutable scene recipe.
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let visit = format!("{}-{stamp}", std::process::id());
        request["requestId"] = json!(visit);
        if matches!(selected, "joined" | "reversed") {
            let (first, second) = terrain.id().rsplit_once('/').unwrap();
            let first = first.rsplit('/').next().unwrap();
            let (local, neighbor) = if selected == "joined" {
                (first, second)
            } else {
                (second, first)
            };
            request["selected"] = json!("joined");
            request["selectedDigest"] = json!(local);
            request["neighborDigest"] = json!(neighbor);
        } else {
            request["selected"] = json!(selected);
            if selected != "procedural" {
                request["selectedDigest"] = json!(terrain.id().rsplit('/').next());
            }
        }
        let tmp = root.join(format!("request-{visit}"));
        if let Err(error) = std::fs::write(&tmp, request.to_string())
            .and_then(|_| std::fs::rename(&tmp, root.join("request.json")))
        {
            let _ = std::fs::remove_file(tmp);
            eprintln!("Cannot queue terrain prediction: {error}");
        }
    }
    let observation = terrain.observe(q.up, q.footprint_m)?;
    let mut answer = json!({"value":observation.height_m,"terrain":terrain.id(),"owner":owner.to_string(),
 "revision":Planet::REVISION,"recipe":recipe,"observation":observation,
 "dryMaterials":observation.dry_materials(),
 "wet":observation.height_m<=0.,"footprintM":q.footprint_m,"up":q.up});
    if q.footprint_m <= 2. {
        if let Some(shape) = terrain.site_relief(q.up)? {
            answer["siteRelief"] = json!(shape);
        }
    }
    Ok(answer)
}

use planet::conditions::{BodyClimate, Climate, Conditions, Reservoir};

#[derive(Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Forcing {
    climate: Climate,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    clear: bool,
    #[serde(default)]
    reservoir: Reservoir,
    epoch_tick: u32,
    #[serde(default)]
    probe_id: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FieldQuery {
    recipe: Recipe,
    up: [f64; 3],
    seconds: f64,
    forcing: ClimateSource,
    anchor: Option<[f64; 2]>,
}

#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum ClimateSource {
    Explicit(Forcing),
    Body {
        body: BodyClimate,
        #[serde(default)]
        clear: bool,
    },
}

// One absolute snapshot per worker, independent of camera and mesh residency.
// Tick progression is external. Rebuilding after a seek does not need history.
static FIELD: Mutex<Option<(String, Climate, Reservoir, Arc<Conditions>)>> = Mutex::new(None);
fn field(
    terrain: &Terrain,
    climate: Climate,
    reservoir: Reservoir,
    tick: u32,
    clear: bool,
) -> Result<Arc<Conditions>, Invalid> {
    let mut slot = FIELD.lock().map_err(|_| Invalid("weather cache"))?;
    if let Some((id, config, model, c)) = slot.as_ref() {
        if id == terrain.id()
            && *config == climate
            && *model == reservoir
            && c.tick() == tick
            && c.clear() == clear
        {
            return Ok(c.clone());
        }
    }
    let conditions = Conditions::with_reservoir(terrain, climate, tick, reservoir)?;
    let c = Arc::new(if clear {
        conditions.without_clouds()
    } else {
        conditions
    });
    *slot = Some((terrain.id().into(), climate, reservoir, c.clone()));
    Ok(c)
}

pub fn conditions(owner: u64, q: FieldQuery) -> Result<Value, Invalid> {
    let (f, body) = match q.forcing {
        ClimateSource::Explicit(f) => (f, None),
        ClimateSource::Body { body, clear } => (
            Forcing {
                clear,
                climate: body
                    .resolve(owner, q.recipe.radius_km)
                    .ok_or(Invalid("invalid body rotation"))?,
                reservoir: Reservoir::AirTemperature,
                epoch_tick: 0,
                probe_id: 0,
            },
            Some(body),
        ),
    };
    let tick = f.epoch_tick as f64 + (q.seconds / planet::conditions::TICK_SECONDS).floor();
    if !(0.0..=u32::MAX as f64).contains(&tick) {
        return Err(Invalid("weather tick outside uint32 range"));
    }
    let tick = tick as u32;
    let terrain = resolve(owner, q.recipe)?;
    let c = field(&terrain, f.climate, f.reservoir, tick, f.clear)?;
    // Stable observer probe slot. Direction is deliberately independent of
    // the seed, as for Planet Lab's parcelAt(id, direction).
    let probe = c.observe(f.probe_id, q.up)?;
    let mut result = json!({"value":probe.parcel.tau,"observation":probe,"tick":tick,
        "seed":f.climate.seed,"forcing":f,"terrain":terrain.id(),"revision":c.revision,"up":q.up});
    if let Some(body) = body {
        result["bodyClimate"] = json!(body);
    }
    if let Some(anchor) = q.anchor {
        result["grid"] = json!({"version":2,"condensates":[planet::conditions::LOWER,planet::conditions::UPPER],"revision":c.revision,"seed":f.climate.seed,"tick":tick,"heightPerSqrtEnergy":c.height_per_sqrt_energy(),"swellLengthM":Conditions::WAVELENGTH_M,"surfaceWind":Conditions::SURFACE_WIND,
            "anchor":anchor,"detail":c.detail(anchor)?,"rows":c.rows()});
        if f.reservoir == Reservoir::AirTemperature {
            result["grid"]["seaIce"] = json!(c.sea_ice());
        }
    }
    Ok(result)
}

#[test]
fn clear_sky_is_part_of_the_cached_weather_identity() {
    let recipe = Recipe::from_body(7, 5100., 0.61).unwrap();
    let query = |clear| {
        let request = json!({
            "recipe": recipe, "up": [0., 0., 1.], "seconds": 0.,
            "forcing": {"body": {"gravity": 9.81, "pressureBar": 1.,
                "warmthK": 293., "dayHours": 24., "tiltDeg": 23.}, "clear": clear}
        });
        conditions(7, serde_json::from_value(request).unwrap()).unwrap()
    };
    let original = query(false);
    let clear = query(true);
    assert_ne!(original["revision"], clear["revision"]);
    assert_eq!(original["terrain"], clear["terrain"]);
    assert_eq!(
        original["observation"]["water"],
        clear["observation"]["water"]
    );
    assert_eq!(clear["observation"]["parcel"]["upper"]["tau"], 0.);
    assert_eq!(query(false), original);
}
