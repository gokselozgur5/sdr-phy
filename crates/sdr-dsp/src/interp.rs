use crate::{Iq32, PhyError};

/// A causal integer-factor polyphase FIR interpolator with unscaled taps.
pub struct Interpolator {
    factor: usize,
    taps: Box<[f32]>,
    history: Box<[Iq32]>,
    newest: usize,
}

impl Interpolator {
    /// Copies the taps, with the coefficient for zero delay first.
    pub fn new(taps: &[f32], factor: usize) -> Result<Self, PhyError> {
        if factor == 0 {
            return Err(PhyError::InvalidParameter("factor"));
        }
        if taps.is_empty() || taps.iter().any(|tap| !tap.is_finite()) {
            return Err(PhyError::InvalidParameter("taps"));
        }
        Ok(Self {
            factor,
            taps: taps.into(),
            history: vec![Iq32::default(); taps.len().div_ceil(factor)].into_boxed_slice(),
            newest: 0,
        })
    }

    /// Returns the number of output samples produced by the given input length.
    ///
    /// Returns an error if the count cannot be represented as a `usize`.
    pub fn output_len(&self, input_len: usize) -> Result<usize, PhyError> {
        input_len
            .checked_mul(self.factor)
            .ok_or(PhyError::InvalidParameter("output length"))
    }
}
