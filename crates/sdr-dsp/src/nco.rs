use crate::{DspBlock, Iq32, PhyError};
use core::f64::consts::TAU;
pub struct NcoMixer {
    phase: f64,
    step: f64,
}
impl NcoMixer {
    pub fn new(sample_rate: f64, frequency: f64) -> Result<Self, PhyError> {
        if !sample_rate.is_finite() || sample_rate <= 0.0 {
            return Err(PhyError::InvalidParameter("sample_rate"));
        }
        if !frequency.is_finite() {
            return Err(PhyError::InvalidParameter("frequency"));
        }
        Ok(Self {
            phase: 0.0,
            step: (frequency % sample_rate) / sample_rate,
        })
    }
}

impl DspBlock for NcoMixer {
    type In = Iq32;
    type Out = Iq32;

    fn process(&mut self, input: &[Iq32], output: &mut [Iq32]) -> Result<usize, PhyError> {
        if output.len() < input.len() {
            return Err(PhyError::BufferTooSmall {
                required: input.len(),
                provided: output.len(),
            });
        }
        for (&sample, translated) in input.iter().zip(output) {
            let (sin, cos) = (self.phase * TAU).sin_cos();
            *translated = sample
                * Iq32 {
                    re: cos as f32,
                    im: sin as f32,
                };
            self.phase = (self.phase + self.step) % 1.0;
        }
        Ok(input.len())
    }

    fn reset(&mut self) {
        self.phase = 0.0;
    }
}
