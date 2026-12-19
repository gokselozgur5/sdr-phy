use crate::{DspBlock, Iq32, PhyError};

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

impl DspBlock for Interpolator {
    type In = Iq32;
    type Out = Iq32;

    fn process(&mut self, input: &[Iq32], output: &mut [Iq32]) -> Result<usize, PhyError> {
        let required = self.output_len(input.len())?;
        if output.len() < required {
            return Err(PhyError::BufferTooSmall {
                required,
                provided: output.len(),
            });
        }

        let active_phases = self.factor.min(self.taps.len());
        for (&sample, phases) in input
            .iter()
            .zip(output[..required].chunks_exact_mut(self.factor))
        {
            self.newest = self.newest.checked_sub(1).unwrap_or(self.history.len() - 1);
            self.history[self.newest] = sample;
            let (older, newer) = self.history.split_at(self.newest);
            let history = newer.iter().chain(older);
            let (active, empty) = phases.split_at_mut(active_phases);
            for (phase, out) in active.iter_mut().enumerate() {
                let mut sum = Iq32::default();
                for (&tap, delayed) in self.taps[phase..]
                    .iter()
                    .step_by(self.factor)
                    .zip(history.clone())
                {
                    sum.re += tap * delayed.re;
                    sum.im += tap * delayed.im;
                }
                *out = sum;
            }
            empty.fill(Iq32::default());
        }
        Ok(required)
    }

    fn reset(&mut self) {
        self.history.fill(Iq32::default());
        self.newest = 0;
    }
}
