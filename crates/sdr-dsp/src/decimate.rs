use crate::{DspBlock, Iq32, PhyError};

/// A causal polyphase FIR decimator that retains stream indices 0, D, 2D, and so on.
pub struct Decimator {
    factor: usize,
    until_output: usize,
    taps: Box<[f32]>,
    history: Box<[Iq32]>,
    newest: usize,
    #[cfg(test)]
    convolutions: usize,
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
        Ok(Self {
            factor,
            until_output: 0,
            taps: taps.into(),
            history: vec![Iq32::default(); taps.len()].into_boxed_slice(),
            newest: 0,
            #[cfg(test)]
            convolutions: 0,
        })
    }

    /// Returns the exact output count for the next chunk at the current stream phase.
    pub fn output_len(&self, input_len: usize) -> usize {
        match input_len.checked_sub(self.until_output) {
            Some(remaining) => remaining.div_ceil(self.factor),
            None => 0,
        }
    }

    /// Convolves the history with the taps, newest sample first.
    fn convolve(&mut self) -> Iq32 {
        #[cfg(test)]
        {
            self.convolutions += 1;
        }
        let (older, newer) = self.history.split_at(self.newest);
        let (newer_taps, older_taps) = self.taps.split_at(newer.len());
        let mut sum = Iq32::default();
        for (taps, samples) in [(newer_taps, newer), (older_taps, older)] {
            for (&tap, delayed) in taps.iter().zip(samples) {
                sum.re += tap * delayed.re;
                sum.im += tap * delayed.im;
            }
        }
        sum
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
                let sum = self.convolve();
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn convolves_only_for_emitted_samples() {
        let input = [Iq32::default(); 64];
        for (factor, expected) in [(2, 32), (4, 16), (8, 8)] {
            let mut decimator = Decimator::new(&[1.0; 16], factor).unwrap();
            let mut output = [Iq32::default(); 32];
            assert_eq!(decimator.process(&input, &mut output), Ok(expected));
            assert_eq!(decimator.convolutions, expected, "factor {factor}");
        }
    }
}
