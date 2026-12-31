//! Borrow text and contiguous arrays for the duration of one synchronous call.
//! All storage returned to the C++ graph adapter belongs to that caller.
use botanist::cover::{self, Candidate, Site};
use life::{Lineages, Occurrence, Traits};
use std::slice;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Text {
    data: *const u8,
    len: usize,
}
impl Text {
    // SAFETY: the graph adapter supplies a live string for the entire call.
    unsafe fn bytes(&self) -> &[u8] {
        unsafe { slice::from_raw_parts(self.data, self.len) }
    }
}

#[no_mangle]
unsafe extern "C" fn life_draw(key: Text, world: Text) -> f64 {
    unsafe { Occurrence::draw(key.bytes(), world.bytes()).unwrap_or(f64::NAN) }
}

#[no_mangle]
extern "C" fn life_decide(eligible: bool, age: f64, minimum: f64, share: f64, draw: f64) -> u32 {
    Occurrence::decide(eligible, age, minimum, share, draw).map_or(u32::MAX, |v| v as u32)
}

#[no_mangle]
unsafe extern "C" fn life_pool_key(seed: u64, world: Text, revision: Text) -> u64 {
    // Empty keys are rejected by the graph adapter.
    unsafe { Lineages::key(seed, world.bytes(), revision.bytes()).unwrap_or_default() }
}
#[no_mangle]
extern "C" fn life_pool_size() -> usize {
    Lineages::COUNT
}

#[no_mangle]
extern "C" fn life_lineage(key: u64, i: usize) -> Traits {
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
