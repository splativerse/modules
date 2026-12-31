//! Latentverse graph key contract. Treat identity text as opaque UTF-8 bytes.
pub fn mixed(x: u64) -> u64 {
    let x = x.wrapping_add(0x9e3779b97f4a7c15);
    let x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    let x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    x ^ (x >> 31)
}

pub fn keyed(seed: u64, name: &[u8]) -> u64 {
    name.iter()
        .fold(mixed(seed), |h, &c| mixed(h ^ u64::from(c)))
}

pub fn unit(bits: u64) -> f64 {
    (bits >> 11) as f64 / (1u64 << 53) as f64
}
