//! Borrow text and contiguous arrays for the duration of one synchronous call.
//! All storage returned to the C++ graph adapter belongs to that caller.
use crate::text::Text;
use life::Occurrence;

#[no_mangle]
unsafe extern "C" fn life_draw(key: Text, world: Text) -> f64 {
    unsafe { Occurrence::draw(key.bytes(), world.bytes()).unwrap_or(f64::NAN) }
}

#[no_mangle]
extern "C" fn life_decide(eligible: bool, age: f64, minimum: f64, share: f64, draw: f64) -> u32 {
    Occurrence::decide(eligible, age, minimum, share, draw).map_or(u32::MAX, |v| v as u32)
}
