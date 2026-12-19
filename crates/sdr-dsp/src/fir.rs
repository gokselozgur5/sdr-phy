use crate::{DspBlock, Iq32, PhyError};
/// A causal FIR filter that retains its delay line between calls.
pub struct Fir {
    taps: Box<[f32]>,
    history: Box<[Iq32]>,
    newest: usize,
}
impl Fir {
    /// Copies the taps, with the coefficient for the newest sample first.
    pub fn new(taps: &[f32]) -> Result<Self, PhyError> {
        if taps.is_empty() || taps.iter().any(|tap| !tap.is_finite()) {
            return Err(PhyError::InvalidParameter("taps"));
        }
        Ok(Self {
            taps: taps.into(),
            history: vec![Iq32::default(); taps.len()].into_boxed_slice(),
            newest: 0,
        })
    }
}
impl DspBlock for Fir {
    type In = Iq32;
    type Out = Iq32;
    fn process(&mut self, input: &[Iq32], output: &mut [Iq32]) -> Result<usize, PhyError> {
        if output.len() < input.len() {
            return Err(PhyError::BufferTooSmall {
                required: input.len(),
                provided: output.len(),
            });
        }
        for (&sample, filtered) in input.iter().zip(output) {
            self.newest = (self.newest + self.history.len() - 1) % self.history.len();
            self.history[self.newest] = sample;
            let (older, newer) = self.history.split_at(self.newest);
            let mut sum = Iq32::default();
            for (&tap, sample) in self.taps.iter().zip(newer.iter().chain(older)) {
                sum.re += tap * sample.re;
                sum.im += tap * sample.im;
            }
            *filtered = sum;
        }
        Ok(input.len())
    }
    fn reset(&mut self) {
        self.history.fill(Iq32::default());
    }
}
