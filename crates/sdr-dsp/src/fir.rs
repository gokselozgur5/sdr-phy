use crate::vector::{convolve_history, FIR_VECTOR_WIDTH};
use crate::{DspBlock, Iq32, PhyError};
/// A causal FIR filter that retains its delay line between calls.
pub struct Fir {
    taps: Box<[f32]>,
    history: Box<[Iq32]>,
    newest: usize,
    undrained: bool,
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
            undrained: false,
        })
    }

    /// Ends a finite recording by writing the `taps - 1` samples that explicit
    /// zero input would produce, then resets the filter for a new recording.
    ///
    /// Writes nothing and returns zero if no input has arrived since creation,
    /// the last drain or the last reset. A short output keeps the history.
    pub fn drain(&mut self, output: &mut [Iq32]) -> Result<usize, PhyError> {
        let required = if self.undrained {
            self.taps.len() - 1
        } else {
            0
        };
        if output.len() < required {
            return Err(PhyError::BufferTooSmall {
                required,
                provided: output.len(),
            });
        }
        for filtered in output[..required].chunks_mut(1) {
            self.process(&[Iq32::default()], filtered)?;
        }
        self.reset();
        Ok(required)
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
            *filtered = convolve_history(&self.taps, &self.history, self.newest, FIR_VECTOR_WIDTH);
        }
        self.undrained |= !input.is_empty();
        Ok(input.len())
    }
    fn reset(&mut self) {
        self.history.fill(Iq32::default());
        self.undrained = false;
    }
}
