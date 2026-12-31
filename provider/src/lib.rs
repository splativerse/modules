//! Native generator contract. The host supplies a stable owner key and
//! resolved observations. No graph, renderer or global random state.
pub trait Provider {
    const NAME: &'static str;
    const REVISION: u32;
    type Input;
    type Output;

    fn generate(owner: u64, input: Self::Input) -> Result<Self::Output, Invalid>;
}

/// A domain error in a supplied value. The graph adapter propagates
/// missing and inapplicable observations before calling a generator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Invalid(pub &'static str);

pub fn fraction(name: &'static str, value: f64) -> Result<f64, Invalid> {
    if (0.0..=1.0).contains(&value) {
        Ok(value)
    } else {
        Err(Invalid(name))
    }
}
pub mod seed;
pub mod spectrum;
