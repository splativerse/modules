//! Wire adapter for the sampler. Domain libraries use ordinary safe Rust types.
mod finish;
mod palette;
mod terrain;
mod window;
use serde::Deserialize;
use serde_json::{json, Value};
use std::ffi::{c_char, CStr, CString};

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "lowercase", deny_unknown_fields)]
enum Request {
    Planet(terrain::Query),
    BindBanks(terrain::contact::Bind),
    Detritus {
        recipe: planet::Recipe,
        terrain: String,
        key: Option<String>,
        up: Vec<[f64; 3]>,
    },
    WaterMask {
        key: String,
        up: Vec<[f64; 3]>,
        pad: f64,
    },
    Preview {
        recipe: planet::Recipe,
    },
    Conditions(terrain::FieldQuery),
    MineralFinish {
        reflectance: [f64; 3],
        profile: finish::Profile,
        side: Option<usize>,
    },
    Spectrum {
        obj: String,
    },
    Palette,
    ForestPalette {
        pieces: bool,
    },
    StandPalette {
        #[serde(default)]
        brush: bool,
        #[serde(default)]
        pieces: bool,
    },
    TallPalette {
        pieces: bool,
        #[serde(default)]
        fitted: bool,
    },
    Tallgrass(plantae::provider::Site),
    #[cfg(feature = "splat-shaders")]
    Shaders,
    Community(botanist::community::Conditions),
    Regional {
        cover: botanist::community::Cover,
        pitch_m: Option<f64>,
        woody_only: bool,
        #[serde(default)]
        tallgrass: bool,
    },
    Sward(botanist::sward::Site),
    Window(window::Window),
    Lithos {
        mineral: f64,
        moisture: f64,
        materials: Option<[u8; 4]>,
        bank: Option<f64>,
    },
    Plantae {
        moisture: f64,
    },
    Botanist {
        density: f64,
        moisture: f64,
        tuft: f64,
        flower: f64,
        obstacles: Vec<[f64; 3]>,
    },
    Materia {
        moisture: f64,
    },
}

// JSON numbers may pass through double precision in Qt or a web inspector.
// Keep all identity fields, including references to rejected competitors, exact.
fn decisions(mut rows: Value) -> Value {
    let mut count = 0;
    for row in rows.as_array_mut().unwrap() {
        count += usize::from(row["admitted"] == true);
        for (_, field) in
            row.as_object_mut().unwrap().iter_mut().filter(|(k, _)| {
                k.as_str() == "id" || k.ends_with("_id") || k.as_str() == "blocked_by"
            })
        {
            if let Some(n) = field.as_u64() {
                *field = json!(n.to_string());
            }
        }
    }
    json!({"value":count, "decisions":rows})
}

fn evaluate(seed: u64, request: Request) -> Value {
    match request {
        Request::Detritus {
            recipe,
            terrain,
            key,
            up,
        } => terrain::contact::detritus(seed, recipe, &terrain, key.as_deref(), up)
            .unwrap_or_else(|e| json!({"error":e.0})),
        Request::BindBanks(b) => {
            terrain::contact::bind(seed, b).unwrap_or_else(|e| json!({"error":e.0}))
        }
        Request::WaterMask { key, up, pad } => {
            terrain::contact::mask(seed, key, up, pad).unwrap_or_else(|e| json!({"error":e.0}))
        }
        Request::Planet(query) => {
            terrain::sample(seed, query).unwrap_or_else(|e| json!({"error":e.0}))
        }
        Request::Preview { recipe } => {
            terrain::preview(seed, recipe).unwrap_or_else(|e| json!({"error":e.0}))
        }
        Request::Conditions(query) => {
            terrain::conditions(seed, query).unwrap_or_else(|e| json!({"error":e.0}))
        }
        Request::MineralFinish {
            reflectance,
            profile,
            side,
        } => finish::resolve(seed, reflectance, profile, side).unwrap_or(Value::Null),
        Request::Spectrum { obj } => {
            let gains = palette::spectrum(&obj);
            json!({"value": u8::from(gains.is_some()), "bands": gains})
        }
        Request::ForestPalette { pieces } => {
            palette::palette(seed, palette::Palette::Forest { pieces })
        }
        Request::Palette => palette::palette(seed, palette::Palette::Individuals),
        Request::StandPalette { pieces, brush } => {
            palette::palette(seed, palette::Palette::Stands { pieces, brush })
        }
        Request::TallPalette { pieces, fitted } => {
            palette::palette(seed, palette::Palette::Tall { pieces, fitted })
        }
        Request::Tallgrass(site) => {
            use splat_provider::Provider;
            match plantae::provider::TallMeadow::generate(seed, site) {
                Ok(growth) => {
                    json!({"value":growth.flower_height_m,"growth":growth,"form":plantae::provider::TallMeadow::FORM})
                }
                Err(_) => Value::Null,
            }
        }
        #[cfg(feature = "splat-shaders")]
        Request::Shaders => {
            json!({"value":splat_shaders::STAGES.len(),"catalogue":splat_shaders::catalogue()})
        }
        Request::Community(input) => {
            use splat_provider::Provider;
            let Ok(c) = botanist::community::Community::generate(seed, input) else {
                return Value::Null;
            };
            json!({"value":c.density,"cover":c})
        }
        Request::Regional {
            cover,
            pitch_m,
            woody_only,
            tallgrass,
        } => {
            let height = if woody_only {
                0.
            } else {
                let form = if tallgrass {
                    plantae::provider::TallMeadow::FORM
                } else {
                    plantae::Grass::Perennial
                };
                plantae::grow_grass(seed, cover.vigour, form).height_m
            };
            if cover.canopy > 0. && cover.crown_mix.is_none() {
                return Value::Null;
            }
            let pitch = pitch_m.unwrap_or(16.);
            if !(pitch.is_finite() && pitch > 0.) {
                return Value::Null;
            }
            let rows: Vec<_> = botanist::community::roots_at_pitch(seed, &cover, woody_only, pitch)
                .map(|(id, woody, x, z, turn)| {
                    let variation = 0.8 + 0.4 * (id >> 11) as f64 / 9007199254740992.;
                    let h = if woody {
                        (4. + 12. * cover.vigour) * variation
                    } else if tallgrass {
                        (height * variation).min(2.)
                    } else {
                        height * variation
                    };
                    let form = if woody {
                        cover.crown_mix.map(|mix| mix.form(id))
                    } else {
                        None
                    };
                    json!([id.to_string(), woody, x, z, turn, h, form])
                })
                .collect();
            json!({"value":rows.len(),"roots":rows,"crown_slots":botanist::community::crown_slots(pitch)})
        }
        Request::Sward(site) => {
            use botanist::sward::Sward;
            use splat_provider::Provider;
            match Sward::generate(seed, site) {
                Ok(s) => json!({"value":s.density, "vigour":s.vigour, "revision":Sward::REVISION}),
                Err(_) => Value::Null,
            }
        }
        Request::Window(query) => query.evaluate().unwrap_or(Value::Null),
        Request::Lithos {
            mineral,
            moisture,
            materials,
            bank,
        } => {
            let Ok(share) = lithos::provider::fragment_share(mineral, materials, bank) else {
                return Value::Null;
            };
            let mut result = decisions(json!(lithos::scatter(seed, share, moisture)));
            result["rockShare"] = json!(share);
            result
        }
        Request::Plantae { moisture } => {
            let growth = plantae::grow(seed, moisture);
            json!({"value":growth.flower_height_m, "growth":growth})
        }
        Request::Botanist {
            density,
            moisture,
            tuft,
            flower,
            obstacles,
        } => decisions(json!(botanist::place(
            seed, moisture, density, tuft, flower, &obstacles
        ))),
        Request::Materia { moisture } => {
            use splat_provider::Provider;
            let Ok(finish) = materia::provider::Wetting::generate(
                seed,
                materia::provider::Surface {
                    origin: "ground.non-ice.v1".into(),
                    roughness: 0.94,
                    moisture: Some(moisture),
                    locked: false,
                },
            ) else {
                return Value::Null;
            };
            json!({"value":finish.roughness, "finish":finish})
        }
    }
}

/// # Safety
/// `input` is a live, NUL-terminated JSON request from the sampler. Release
/// a non-null result exactly once with `patch_release` and never modify it.
#[no_mangle]
pub unsafe extern "C" fn patch_evaluate(seed: u64, input: *const c_char) -> *mut c_char {
    if input.is_null() {
        return std::ptr::null_mut();
    }
    std::panic::catch_unwind(|| {
        let bytes = unsafe { CStr::from_ptr(input) }.to_bytes();
        let request = serde_json::from_slice(bytes).ok()?;
        Some(
            CString::new(evaluate(seed, request).to_string())
                .ok()?
                .into_raw(),
        )
    })
    .ok()
    .flatten()
    .unwrap_or(std::ptr::null_mut())
}

/// # Safety
/// Only accepts an unmodified, live pointer returned by `patch_evaluate`.
#[no_mangle]
pub unsafe extern "C" fn patch_release(output: *mut c_char) {
    drop(unsafe { CString::from_raw(output) });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_width_ids_survive_json() {
        let rows = decisions(json!([{"id":u64::MAX,"blocked_by":u64::MAX-1,"admitted":false}]));
        assert_eq!(rows["decisions"][0]["id"], u64::MAX.to_string());
        assert_eq!(
            rows["decisions"][0]["blocked_by"],
            (u64::MAX - 1).to_string()
        );
    }
}
