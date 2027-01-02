//! The host selects a body and may supply a survey recipe. Only local operator
//! configuration supplies paths. World descriptions cannot open files.
pub mod contact;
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
    contact: Option<String>,
    watershed: Option<Drainage>,
    #[serde(default)]
    channel: bool,
    water: Option<WaterEvent>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Drainage {
    Active(bool),
    Charts(Vec<planet::SurveyCell>),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Approach {
    site: Option<[f64; 2]>,
    #[serde(default)]
    preview: bool,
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

/// A small body-fixed survey with both poles and a periodic longitude.
/// Reuse the surface selected by the graph, including a warm global guide.
pub fn preview(owner: u64, recipe: Recipe) -> Result<Value, Invalid> {
    const WIDTH: usize = 192;
    let terrain = resolve(owner, recipe)?;
    let step = std::f64::consts::TAU / WIDTH as f64;
    let footprint = step * recipe.radius_km * 1000.;
    let mut heights = Vec::with_capacity(WIDTH * (WIDTH / 2 + 1));
    for row in 0..=WIDTH / 2 {
        let (y, r) = (step * row as f64 - std::f64::consts::FRAC_PI_2).sin_cos();
        let r = if row == 0 || row == WIDTH / 2 { 0. } else { r };
        for column in 0..WIDTH {
            let (x, z) = (step * column as f64 - std::f64::consts::PI).sin_cos();
            let h = terrain.observe([r * x, y, r * z], footprint)?.height_m;
            heights.push(h as f32);
        }
    }
    Ok(json!({"value":footprint,"width":WIDTH,"terrain":terrain.id(),"heightM":heights}))
}

pub fn sample(owner: u64, q: Query) -> Result<Value, Invalid> {
    let mut arrival = None;
    let mut preview = false;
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
                preview = target.preview;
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
                    // Planet validates every cell against its immutable chart at load.
                    "joined" => true,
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
    if let Some((mut request, root)) = arrival.filter(|_| !preview) {
        // A new visit can retry a failed job. Keep this token out of graph
        // identity, the cache keys and the immutable scene recipe.
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let visit = format!("{}-{stamp}", std::process::id());
        request["requestId"] = json!(visit);
        terrain.record_selection(&mut request, selected);
        let tmp = root.join(format!("request-{visit}"));
        if let Err(error) = std::fs::write(&tmp, request.to_string())
            .and_then(|_| std::fs::rename(&tmp, root.join("request.json")))
        {
            let _ = std::fs::remove_file(tmp);
            eprintln!("Cannot queue terrain prediction: {error}");
        }
    }
    let mut observation = terrain.observe(q.up, q.footprint_m)?;
    let pinned = q
        .contact
        .as_deref()
        .map(|key| contact::get(owner, key))
        .transpose()?;
    let mut revision = terrain.id();
    let mut level = None;
    if let Some(c) = &pinned {
        if q.watershed.is_some() || q.channel || q.water.is_some() {
            return Err(Invalid("regional routing requires the uncut survey"));
        }
        (observation.height_m, level) = c.observe(&terrain, q.up)?;
        revision = &c.bed.revision;
    }
    let mut answer = json!({"value":observation.height_m,"terrain":revision,"owner":owner.to_string(),
 "revision":Planet::REVISION,"recipe":recipe,"observation":observation,
 "dryMaterials":observation.dry_materials(),
 "wet":observation.height_m<=0.,"footprintM":q.footprint_m,"up":q.up});
    if pinned.is_some() {
        answer["base"] = json!(terrain.id());
        answer["contact"] = json!(q.contact);
        if let Some(z) = level {
            answer["stageM"] = json!(z);
            answer["wet"] = json!(observation.height_m <= z.max(0.));
        }
    }
    if (q.water.is_some() || q.channel)
        && !matches!(
            q.watershed,
            Some(Drainage::Active(true) | Drainage::Charts(_))
        )
    {
        return Err(Invalid("runoff and channel queries need a watershed"));
    }
    match q.watershed {
        Some(Drainage::Active(true)) => {
            let record = terrain.watershed(q.up)?;
            answer["drainageRevision"] = json!(format!("{}/d8-{}-v1", terrain.id(), record.width));
            answer["watershed"] = json!(record);
            if q.channel {
                answer["channel"] = json!(terrain.channel(q.up, None)?);
            }
            if let Some(event) = q.water {
                attach_water(&mut answer, &terrain, None, event, q.up)?;
            }
        }
        Some(Drainage::Charts(mut cells)) => {
            // Keep one immutable catchment across observer moves. Validate
            // active membership even on a hit, before returning any record.
            static MAP: Mutex<Option<planet::WatershedMap>> = Mutex::new(None);
            cells.sort_unstable_by_key(|c| c.index);
            let revision = terrain.watershed_revision(&cells)?;
            let mut map = MAP.lock().map_err(|_| Invalid("watershed cache"))?;
            if map.as_ref().is_none_or(|m| m.revision() != revision) {
                *map = Some(terrain.watershed_map(&cells)?);
            }
            let map = map.as_ref().unwrap();
            answer["watershed"] = json!(map.watershed(q.up)?);
            answer["drainageRevision"] = json!(revision);
            if q.channel {
                answer["channel"] = json!(terrain.channel(q.up, Some((map, &cells)))?);
            }
            if let Some(event) = q.water {
                attach_water(&mut answer, &terrain, Some((map, &cells)), event, q.up)?;
            }
        }
        _ => {}
    }
    if q.footprint_m <= 2. {
        if let Some(shape) = terrain.site_relief_on(q.up, pinned.as_ref().map(|p| &p.bed))? {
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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BankRequest {
    cell: Option<u32>,
    #[serde(default)]
    export: bool,
    station: usize,
    #[serde(rename = "cutM")]
    cut_m: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WaterEvent {
    #[serde(default)]
    course: bool,
    section: Option<BankRequest>,
    #[serde(default)]
    widths: std::collections::BTreeMap<String, f64>,
    forcing: Forcing,
    tick: u32,
    revision: String,
}

fn attach_water(
    answer: &mut Value,
    terrain: &Terrain,
    charts: Option<(&planet::WatershedMap, &[planet::SurveyCell])>,
    event: WaterEvent,
    up: [f64; 3],
) -> Result<(), Invalid> {
    let f = event.forcing;
    let weather = field(terrain, f.climate, f.reservoir, event.tick, f.clear)?;
    if weather.revision != event.revision {
        return Err(Invalid("runoff weather revision mismatch"));
    }
    if event.course {
        if charts.is_some() || !event.widths.is_empty() || event.section.is_some() {
            return Err(Invalid(
                "a generated course requires an unmodified regional survey",
            ));
        }
        let Some(course) = terrain.course(up, &weather)? else {
            return Err(Invalid("no resolved coastal course for this outlet"));
        };
        let field = course.banks.compile(terrain)?;
        let mut record = course.flow.inspect(up)?;
        let mut sheets = Vec::new();
        // A failed bank anywhere leaves the detailed path unresolved.
        // Do not advertise disconnected pieces as a continuous current.
        let supported = course.coverage.iter().all(|r| r.unresolved.is_empty());
        for row in &course.coverage {
            let link = row.cell;
            let stream = course
                .flow
                .current(link)
                .ok_or(Invalid("missing regional current"))?;
            let strip = course
                .banks
                .strips
                .iter()
                .find(|s| s.from == link)
                .ok_or(Invalid("missing bank"))?;
            if !supported {
                continue;
            }
            let knots = stream
                .directions
                .iter()
                .enumerate()
                .map(|(i, &[x, y, z])| {
                    [
                        x,
                        y,
                        z,
                        stream.level_m[i],
                        stream.speed_m_s[i],
                        stream.ice_fraction[i] as f64,
                    ]
                })
                .collect();
            sheets.push(contact::Sheet {
                link,
                half_width_m: strip.width_m * 0.5 + strip.ramp_m,
                knots,
            });
        }
        let offer = json!({"terrain":field.revision,"finish":"regolith-v1","banks":course.banks,"owner":answer["owner"],
            "revision":answer["revision"],"recipe":answer["recipe"]});
        if offer.to_string().len() > 131072 {
            return Err(Invalid("bank offer too large"));
        }
        let stage = contact::level(&sheets, field.radius_m(), up);
        let grains = terrain.grains(up, Some(&field), |_| stage)?;
        let z = f64::from(grains.ground_m);
        let links: Vec<_> = course
            .links
            .iter()
            .map(|&id| course.flow.reach(id))
            .collect();
        record["bank"] = json!({"revision":field.revision,"heightSource":offer,"currents":sheets,
            "links":links,"coverage":course.coverage,"sediment":field.sediment,"grains":grains,
            "contact":{"groundM":z,"stageM":stage,"wet":z<=stage.unwrap_or(0.).max(0.),"terrain":field.revision}});
        record["revision"] = json!(format!(
            "coastal-course-v2/{}/{}",
            field.revision, weather.revision
        ));
        record["weather"] = json!(weather.revision);
        record["tick"] = json!(event.tick);
        answer["runoff"] = record;
        return Ok(());
    }
    if event.widths.len() > 64 {
        return Err(Invalid("too many channel profiles"));
    }
    // The tagged provider request preserves JSON object keys as strings.
    let mut widths = std::collections::BTreeMap::new();
    for (key, &width) in &event.widths {
        let cell = key
            .parse::<u32>()
            .map_err(|_| Invalid("invalid channel cell"))?;
        if key != &cell.to_string() || !width.is_finite() || width <= 0. {
            return Err(Invalid("invalid channel profile"));
        }
        widths.insert(cell, width);
    }
    let mut id = format!(
        "water-event-v2/{}/{}",
        answer["drainageRevision"].as_str().unwrap(),
        weather.revision
    );
    for (cell, width) in &widths {
        use std::fmt::Write;
        write!(&mut id, "/{cell}@{width}").unwrap();
    }
    static EVENT: Mutex<Option<(String, planet::RunoffMap)>> = Mutex::new(None);
    let mut slot = EVENT.lock().map_err(|_| Invalid("runoff cache"))?;
    if slot.as_ref().is_none_or(|(key, _)| key != &id) {
        *slot = Some((
            id.clone(),
            terrain.refined_runoff(&weather, charts, &widths)?,
        ));
    }
    let flow = &slot.as_ref().unwrap().1;
    let mut record = flow.inspect(up)?;
    if let Some(request) = event.section {
        let cell = request.cell.unwrap_or(
            record["reach"]["cell"]
                .as_u64()
                .ok_or(Invalid("missing reach"))? as u32,
        );
        let sections = terrain.bank_sections(flow, charts, cell, request.cut_m)?;
        let section = sections
            .get(request.station)
            .ok_or(Invalid("bank station outside channel"))?;
        let mut revision = format!(
            "bank-v3/{}/{}",
            answer["drainageRevision"].as_str().unwrap(),
            request.cut_m
        );
        for (id, width) in &widths {
            use std::fmt::Write;
            write!(&mut revision, "/{id}@{width}").unwrap();
        }
        let spans: Vec<_> = sections.iter().filter_map(|s| s.span.as_ref()).collect();
        record["bank"] = json!({
            "containedSpans": spans.iter().filter(|s|s.contained).count(),
            "checkedSpans": spans.len(),
            "seaContacts": spans.iter().filter(|s|s.sea_contact).count(),
            "maxSpacingM":spans.iter().map(|s|s.spacing_m).reduce(f64::max),
            "revision": revision, "section": section, "stations": sections.len(),
            "contained": sections.iter().filter(|s|s.contained).count(),
        });
        if request.export {
            let mut strips = Vec::new();
            let mut currents = Vec::new();
            let mut count = 0;
            for &link in widths.keys() {
                let more;
                let rows = if link == cell {
                    &sections
                } else {
                    more = terrain.bank_sections(flow, charts, link, request.cut_m)?;
                    &more
                };
                // The active signed surface may cover fewer surveys than
                // the catchment. Never attach a bed to different relief.
                for row in rows {
                    for k in [4, 16, 28] {
                        let point = &row.points[k];
                        if terrain.ground(point.up)? != point.original_m {
                            return Err(Invalid("active survey differs along channel"));
                        }
                    }
                }
                // Each independent polyline ends at the first unsupported
                // interval. The outer shoulders bound the sheet. Actual
                // contact occurs where the terrain occludes it.
                if let Some(stream) = flow.current(link) {
                    let mut knots = Vec::new();
                    for (i, row) in rows.iter().enumerate() {
                        let wet = row
                            .span
                            .as_ref()
                            .is_some_and(|s| s.contained || s.sea_contact);
                        if wet || !knots.is_empty() {
                            let [x, y, z] = row.points[16].up;
                            knots.push([
                                x,
                                y,
                                z,
                                row.level_m.ok_or(Invalid("missing stage"))?,
                                stream.speed_m_s[i],
                                f64::from(stream.ice_fraction[i]),
                            ]);
                        }
                        if !wet && !knots.is_empty() {
                            count += knots.len() - 1;
                            if count > 1024 {
                                return Err(Invalid("current offer too large"));
                            }
                            currents.push(contact::Sheet {
                                link,
                                half_width_m: row.points[28].offset_m,
                                knots: std::mem::take(&mut knots),
                            });
                        }
                    }
                }
                strips.push(planet::BedStrip::from_sections(rows, request.cut_m)?);
            }
            let banks = planet::Banks {
                base: terrain.id().to_string(),
                strips,
            };
            let field = banks.compile(terrain)?;
            let offer = json!({"terrain":field.revision,"banks":banks,"owner":answer["owner"],
                "revision":answer["revision"],"recipe":answer["recipe"]});
            if offer.to_string().len() > 131072 {
                return Err(Invalid("bank offer too large"));
            }
            let z = field.height(up, terrain.ground(up)?) as f64;
            let stage = contact::level(&currents, field.radius_m(), up);
            record["bank"]["contact"] = json!({"groundM":z,"stageM":stage,"wet":z<=stage.unwrap_or(0.).max(0.),"terrain":field.revision});
            record["bank"]["heightSource"] = offer;
            record["bank"]["currents"] = json!(currents);
        }
    }
    record["revision"] = json!(id);
    record["weather"] = json!(weather.revision);
    record["tick"] = json!(event.tick);
    answer["runoff"] = record;
    Ok(())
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

#[test]
fn portrait_uses_body_axes_and_the_graph_footprint() {
    let recipe = Recipe::from_body(7, 5100., 0.61).unwrap();
    let grid = preview(7, recipe).unwrap();
    let tile = resolve(7, recipe).unwrap();
    assert_eq!(grid["terrain"], tile.id());
    let n = grid["width"].as_u64().unwrap() as usize;
    let heights = grid["heightM"].as_array().unwrap();
    let span = grid["value"].as_f64().unwrap();
    assert_eq!(heights.len(), n * (n / 2 + 1));
    for row in [0, n / 2] {
        assert!(heights[row * n..(row + 1) * n]
            .iter()
            .all(|v| *v == heights[row * n]));
    }
    for (i, up) in [
        (0, [0., -1., 0.]),
        (n * n / 2, [0., 1., 0.]),
        (n * n / 4, [0., 0., -1.]),
        (n * n / 4 + n / 2, [0., 0., 1.]),
        (n * n / 4 + 3 * n / 4, [1., 0., 0.]),
        (n * n / 4 + n / 4, [-1., 0., 0.]),
    ] {
        let h = tile.observe(up, span).unwrap().height_m;
        assert!((heights[i].as_f64().unwrap() - h).abs() < 0.001);
    }
}

#[test]
fn watershed_follows_the_selected_terrain_independently_of_view_scale() {
    let recipe = Recipe::from_body(7, 5100., 0.61).unwrap();
    let mut q = json!({"recipe": recipe, "up": [1.,0.,0.], "footprint_m":0.});
    let ask = |v: &Value| sample(7, serde_json::from_value(v.clone()).unwrap()).unwrap();
    assert!(ask(&q).get("watershed").is_none());
    q["watershed"] = json!(true);
    let point = ask(&q);
    q["footprint_m"] = json!(30000.);
    let distant = ask(&q);
    assert!(point["watershed"]["outlet"].is_u64());
    assert_eq!(point["terrain"], distant["terrain"]);
    assert_eq!(point["watershed"], distant["watershed"]);
}
