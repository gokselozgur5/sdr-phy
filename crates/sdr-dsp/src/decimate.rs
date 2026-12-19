use crate::{DspBlock, Iq32, PhyError};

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

impl DspBlock for Decimator {
    type In = Iq32;
    type Out = Iq32;

    fn process(&mut self, input: &[Iq32], output: &mut [Iq32]) -> Result<usize, PhyError> {
        let required = self.output_len(input.len());
        if output.len() < required {
            return Err(PhyError::BufferTooSmall {
                required,
                provided: output.len(),
            });
        }

        let mut retained = output[..required].iter_mut();
        for &sample in input {
            self.newest = self.newest.checked_sub(1).unwrap_or(self.history.len() - 1);
            self.history[self.newest] = sample;
            if self.until_output == 0 {
                let (older, newer) = self.history.split_at(self.newest);
                let history = newer.iter().chain(older);
                let phases = (0..self.factor.min(self.history.len()))
                    .flat_map(|phase| history.clone().skip(phase).step_by(self.factor));
                let mut sum = Iq32::default();
                for (&tap, delayed) in self.phase_taps.iter().zip(phases) {
                    sum.re += tap * delayed.re;
                    sum.im += tap * delayed.im;
                }
                *retained.next().expect("output count matches stream phase") = sum;
                self.until_output = self.factor - 1;
            } else {
                self.until_output -= 1;
            }
        }
        Ok(required)
    }

    fn reset(&mut self) {
        self.history.fill(Iq32::default());
        self.newest = 0;
        self.until_output = 0;
    }
}
