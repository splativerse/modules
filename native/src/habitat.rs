use crate::text::Text;
use botanist::cover::{self, Candidate, Site};
use botanist::lineage::{Lineages, Traits};
use std::slice;

#[no_mangle]
unsafe extern "C" fn botanist_pool_key(seed: u64, world: Text, revision: Text) -> u64 {
    // Empty keys are rejected by the graph adapter.
    unsafe { Lineages::key(seed, world.bytes(), revision.bytes()).unwrap_or_default() }
}
#[no_mangle]
extern "C" fn botanist_pool_size() -> usize {
    Lineages::COUNT
}

#[no_mangle]
extern "C" fn botanist_lineage(key: u64, i: usize) -> Traits {
    Lineages::traits(key, i)
}

#[repr(C)]
struct Species {
    id: Text,
    spatial_key: u64,
    temperature_k: f64,
    moisture: f64,
    light_half_w_m2: f64,
    prevalence: f64,
    canopy: bool,
}
#[repr(C)]
struct Member {
    index: usize,
    fraction: f64,
    reason: u32,
}
#[repr(C)]
struct ResultRow {
    ground: f64,
    canopy: f64,
    limit: u32,
}

#[no_mangle]
unsafe extern "C" fn botanist_cover(
    site: Site,
    input: *const Species,
    count: usize,
    output: *mut Member,
) -> ResultRow {
    let result = std::panic::catch_unwind(|| {
        // Input and output span count records and never alias. Write only
        // on success. A site-wide limit leaves the output array untouched.
        let rows = unsafe { slice::from_raw_parts(input, count) };
        let pool = rows
            .iter()
            .map(|s| {
                Some(Candidate {
                    id: std::str::from_utf8(unsafe { s.id.bytes() }).ok()?,
                    spatial_key: s.spatial_key,
                    canopy: s.canopy,
                    temperature_k: s.temperature_k,
                    moisture: s.moisture,
                    light_half_w_m2: s.light_half_w_m2,
                    prevalence: s.prevalence,
                })
            })
            .collect::<Option<Vec<_>>>()?;
        let answer = cover::resolve(&site, &pool).ok()?;
        for (i, m) in answer.members.iter().enumerate() {
            unsafe {
                output.add(i).write(Member {
                    index: m.index,
                    fraction: m.fraction,
                    reason: m.reason as u32,
                })
            };
        }
        Some(ResultRow {
            ground: answer.ground,
            canopy: answer.canopy,
            limit: answer.limit.map_or(0, |r| r as u32),
        })
    });
    result.ok().flatten().unwrap_or(ResultRow {
        ground: 0.,
        canopy: 0.,
        limit: u32::MAX,
    })
}

/// No pointers across this boundary. A zero height rejects an invalid request.
#[no_mangle]
extern "C" fn plantae_recipe(
    key: u64,
    form: u32,
    variant: u32,
    alternate: bool,
) -> plantae::prototype::Recipe {
    use plantae::prototype::{recipe, Habit};
    [Habit::Tuft, Habit::Spire, Habit::Rounded, Habit::Spreading]
        .get(form as usize)
        .and_then(|&habit| recipe(key, habit, variant, alternate))
        .unwrap_or_default()
}

/// Borrowed static label for inspecting a shared lineage in the manifest.
#[no_mangle]
extern "C" fn plantae_foliage_name(key: u64, form: u32) -> *const std::ffi::c_char {
    plantae_recipe(key, form, 0, false)
        .foliage
        .name
        .label()
        .as_ptr()
}
