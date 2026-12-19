use crate::{Iq32, PhyError};

/// A causal polyphase FIR decimator that retains stream indices 0, D, 2D, and so on.
pub struct Decimator {
    factor: usize,
    until_output: usize,
    phase_taps: Box<[f32]>,
    history: Box<[Iq32]>,
    newest: usize,
}

impl Decimator {
    /// Copies the taps, with the coefficient for the newest sample first.
    pub fn new(taps: &[f32], factor: usize) -> Result<Self, PhyError> {
        if factor == 0 {
            return Err(PhyError::InvalidParameter("factor"));
        }
        if taps.is_empty() || taps.iter().any(|tap| !tap.is_finite()) {
            return Err(PhyError::InvalidParameter("taps"));
        }
        let phase_taps = (0..factor.min(taps.len()))
            .flat_map(|phase| taps[phase..].iter().step_by(factor).copied())
            .collect();
        Ok(Self {
            factor,
            until_output: 0,
            phase_taps,
            history: vec![Iq32::default(); taps.len()].into_boxed_slice(),
            newest: 0,
        })
    }

    /// Returns the exact output count for the next chunk at the current stream phase.
    pub fn output_len(&self, input_len: usize) -> usize {
        match input_len.checked_sub(self.until_output) {
            Some(remaining) => remaining.div_ceil(self.factor),
            None => 0,
        }
    }
}
