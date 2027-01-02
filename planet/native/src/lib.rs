//! Immutable signed-height source. No graph, camera, page selection or renderer types.
use planet::{Planet, Recipe, Source, Terrain};
use serde::Deserialize;
use splat_provider::Provider;
use std::{ffi::c_void, panic::catch_unwind, ptr, slice};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Offer {
    revision: u32,
    owner: String,
    recipe: Recipe,
    terrain: String,
    banks: Option<planet::Banks>,
    finish: Option<String>,
}

struct Surface {
    terrain: Terrain,
    banks: Option<planet::BankField>,
    currents: Vec<Sheet>,
}
fn resolve(data: &[u8], radius: f64, sea: f64) -> Option<Surface> {
    let offer: Offer = serde_json::from_slice(data).ok()?;
    if offer.finish.as_deref().is_some_and(|name| {
        name != "regolith-v1" || offer.recipe.relief_model != Some(planet::ReliefModel::Geologic)
    }) || offer.revision != Planet::REVISION
        || !radius.is_finite()
        || (offer.recipe.radius_km * 1000. - radius).abs() > 1e-6
        || f64::from(offer.recipe.coverage) / 100. != sea
    {
        return None;
    }
    let terrain =
        Planet::generate(offer.owner.parse().ok()?, Source::local(offer.recipe).ok()?).ok()?;
    let banks = offer.banks.map(|b| b.compile(&terrain)).transpose().ok()?;
    let revision = banks.as_ref().map_or(terrain.id(), |b| b.revision.as_str());
    (revision == offer.terrain).then_some(Surface {
        terrain,
        banks,
        currents: Vec::new(),
    })
}

#[derive(Deserialize)]
struct Sheet {
    link: u32,
    knots: Vec<[f64; 6]>,
}

/// # Safety
/// Both byte slices must be readable for the supplied lengths. Release
/// the returned handle with splat_height_close_v1 after all readers stop.
#[no_mangle]
pub unsafe extern "C" fn splat_ground_open_v1(
    data: *const u8,
    len: usize,
    radius: f64,
    sea: f64,
    water: *const u8,
    size: usize,
) -> *mut c_void {
    if data.is_null()
        || water.is_null()
        || !(1..=131072).contains(&len)
        || !(2..=262144).contains(&size)
    {
        return ptr::null_mut();
    }
    catch_unwind(|| {
        let source = unsafe { slice::from_raw_parts(data, len) };
        let mut surface = resolve(source, radius, sea)?;
        let offer: Offer = serde_json::from_slice(source).ok()?;
        if offer.finish.as_deref() != Some("regolith-v1") {
            return None;
        }
        surface.currents =
            serde_json::from_slice(unsafe { slice::from_raw_parts(water, size) }).ok()?;
        for sheet in &surface.currents {
            let strip = offer
                .banks
                .as_ref()?
                .strips
                .iter()
                .find(|s| s.from == sheet.link)?;
            if !strip.graded
                || sheet.knots.len() < 2
                || sheet.knots.len() > strip.knots.len()
                || sheet
                    .knots
                    .iter()
                    .zip(&strip.knots)
                    .any(|(a, b)| a[..3] != b[..3] || !a[3].is_finite())
            {
                return None;
            }
        }
        Some(surface)
    })
    .ok()
    .flatten()
    .map_or(ptr::null_mut(), |s| Box::into_raw(Box::new(s)).cast())
}

/// # Safety
/// The handle is live and immutable. Input triples and output rows
/// (metres, linear RGB, roughness) must be disjoint and valid for count.
#[no_mangle]
pub unsafe extern "C" fn splat_ground_sample_v1(
    handle: *const c_void,
    up: *const [f64; 3],
    count: usize,
    out: *mut [f32; 5],
) -> i32 {
    if handle.is_null() || up.is_null() || out.is_null() || !(1..=65536).contains(&count) {
        return 0;
    }
    catch_unwind(|| {
        let s = unsafe { &*handle.cast::<Surface>() };
        for (i, &p) in unsafe { slice::from_raw_parts(up, count) }
            .iter()
            .enumerate()
        {
            let Ok(g) = s.terrain.grains(p, s.banks.as_ref(), |c| {
                let knots = &s.currents.iter().find(|w| w.link == c.deposit.cell)?.knots;
                let k = c.deposit.interval;
                let b = knots.get(k + 1)?[3];
                let a = knots[k][3];
                Some(a + c.t * (b - a))
            }) else {
                return 0;
            };
            let [r, g0, b, q] =
                materia::regolith(g.basalt, g.gravel, g.fines, g.abrasion, g.moisture);
            unsafe { out.add(i).write([g.ground_m, r, g0, b, q]) };
        }
        1
    })
    .unwrap_or(0)
}

/// # Safety
/// The caller supplies len readable bytes and releases each non-null result once.
#[no_mangle]
pub unsafe extern "C" fn splat_height_open_v1(
    data: *const u8,
    len: usize,
    radius: f64,
    sea: f64,
) -> *mut c_void {
    if data.is_null() || !(1..=131072).contains(&len) {
        return ptr::null_mut();
    }
    catch_unwind(|| resolve(unsafe { slice::from_raw_parts(data, len) }, radius, sea))
        .ok()
        .flatten()
        .map_or(ptr::null_mut(), |t| Box::into_raw(Box::new(t)).cast())
}

/// # Safety
/// The handle stays live until every concurrent call returns. The arrays
/// must be aligned, disjoint and valid for count triples and count metres.
#[no_mangle]
pub unsafe extern "C" fn splat_height_sample_v1(
    handle: *const c_void,
    up: *const [f64; 3],
    count: usize,
    out: *mut f32,
) -> i32 {
    if handle.is_null() || up.is_null() || out.is_null() || !(1..=65536).contains(&count) {
        return 0;
    }
    catch_unwind(|| {
        let surface = unsafe { &*handle.cast::<Surface>() };
        let inputs = unsafe { slice::from_raw_parts(up, count) };
        for (i, &p) in inputs.iter().enumerate() {
            let Ok(h) = surface.terrain.ground(p) else {
                return 0;
            };
            let h = surface.banks.as_ref().map_or(h, |b| b.height(p, h));
            if !h.is_finite() {
                return 0;
            }
            unsafe { out.add(i).write(h) };
        }
        1
    })
    .unwrap_or(0)
}

/// # Safety
/// handle is null or uniquely owned and returned by splat_height_open_v1.
#[no_mangle]
pub unsafe extern "C" fn splat_height_close_v1(handle: *mut c_void) {
    if !handle.is_null() {
        drop(unsafe { Box::from_raw(handle.cast::<Surface>()) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn offer() -> Value {
        let recipe = json!({"landSeed":12,"featureSeed":0,"coverage":61,"radiusKm":6371,
            "peakKm":4,"upliftPct":28,"superUpliftPct":46,"basinPct":38,"marginPct":50,
            "gorgePct":65,"detailPct":0});
        let p = serde_json::from_value(recipe.clone()).unwrap();
        let id = Planet::generate(7, Source::local(p).unwrap())
            .unwrap()
            .id()
            .to_owned();
        json!({"owner":"7","revision":Planet::REVISION,"recipe":recipe,"terrain":id})
    }

    #[test]
    fn immutable_survey_checks_host_and_identity() {
        let mut description = offer();
        let bytes = description.to_string();
        assert!(resolve(bytes.as_bytes(), 6371000., 0.60).is_none());
        assert!(resolve(bytes.as_bytes(), 6371001., 0.61).is_none());
        for (key, change) in [
            ("revision", json!(2)),
            ("owner", json!("8")),
            ("terrain", json!("other")),
            ("path", json!("unused")),
        ] {
            let old = description.clone();
            description[key] = change;
            assert!(resolve(description.to_string().as_bytes(), 6371000., 0.61).is_none());
            description = old;
        }
        unsafe {
            let h = splat_height_open_v1(bytes.as_ptr(), bytes.len(), 6371000., 0.61);
            assert!(!h.is_null());
            let up = [[0., 0., 1.], [0., 1., 0.], [0., 0., 1.]];
            let mut out = [f32::NAN; 3];
            assert_eq!(
                splat_height_sample_v1(h, up.as_ptr(), 3, out.as_mut_ptr()),
                1
            );
            assert!(out.iter().all(|v| v.is_finite()));
            assert_eq!(out[0], out[2]);
            assert_eq!(
                splat_height_sample_v1(h, up.as_ptr(), 0, out.as_mut_ptr()),
                0
            );
            assert_eq!(
                splat_height_sample_v1(h, [[0.; 3]].as_ptr(), 1, out.as_mut_ptr()),
                0
            );
            splat_height_close_v1(h);
        }
    }
}
