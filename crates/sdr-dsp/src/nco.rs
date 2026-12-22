use crate::{DspBlock, Iq32, PhyError};
use core::f64::consts::TAU;

/// A frequency translator that preserves oscillator phase between calls.
pub struct NcoMixer {
    sample_rate: f64,
    phase: f64,
    step: f64,
}

impl NcoMixer {
    /// Starts at phase zero. Both arguments are in hertz.
    pub fn new(sample_rate: f64, frequency: f64) -> Result<Self, PhyError> {
        if !sample_rate.is_finite() || sample_rate <= 0.0 {
            return Err(PhyError::InvalidParameter("sample_rate"));
        }
        Ok(Self {
            sample_rate,
            phase: 0.0,
            step: Self::phase_step(sample_rate, frequency)?,
        })
    }

    /// Changes frequency in hertz while preserving the next sample's phase.
    pub fn set_frequency(&mut self, frequency: f64) -> Result<(), PhyError> {
        self.step = Self::phase_step(self.sample_rate, frequency)?;
        Ok(())
    }

    /// Advances phase by a gap of `samples` without reading or writing a buffer.
    ///
    /// Uses at most one iteration per bit in the sample count.
    pub fn advance(&mut self, mut samples: usize) {
        let mut step = self.step;
        while samples != 0 {
            if samples & 1 != 0 {
                self.phase = (self.phase + step) % 1.0;
            }
            step = (step * 2.0) % 1.0;
            samples >>= 1;
        }
    }

    fn phase_step(sample_rate: f64, frequency: f64) -> Result<f64, PhyError> {
        if !frequency.is_finite() {
            return Err(PhyError::InvalidParameter("frequency"));
        }
        // Whole turns per sample do not affect the sampled oscillator.
        Ok((frequency % sample_rate) / sample_rate)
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

    /// Returns phase to zero while retaining the current frequency.
    fn reset(&mut self) {
        self.phase = 0.0;
    }
}
