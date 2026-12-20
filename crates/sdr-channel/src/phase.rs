use crate::random::RandomSource;
use sdr_dsp::{DspBlock, Iq32, PhyError};
use std::f64::consts::TAU;

fn open_unit(word: u64) -> f64 {
    ((word >> 12) as f64 + 0.5) / (1_u64 << 52) as f64
}

fn gaussian(rng: &mut RandomSource) -> f64 {
    let radius = (-2.0 * open_unit(rng.next_u64()).ln()).sqrt();
    radius * (TAU * open_unit(rng.next_u64())).cos()
}

/// Seeded carrier offset and Wiener oscillator phase noise.
pub struct PhaseNoise {
    seed: u64,
    step: f64,
    phase_std: f32,
    phase: f64,
    rng: RandomSource,
}

impl PhaseNoise {
    /// Builds a seeded phase channel starting at phase zero.
    ///
    /// # Errors
    ///
    /// Returns [`PhyError::InvalidParameter`] for a non-positive sample rate,
    /// a non-finite CFO, or a negative or non-finite `phase_std`.
    pub fn new(seed: u64, sample_rate: f64, cfo_hz: f64, phase_std: f32) -> Result<Self, PhyError> {
        if !sample_rate.is_finite() || sample_rate <= 0.0 {
            return Err(PhyError::InvalidParameter("sample_rate"));
        }
        if !cfo_hz.is_finite() {
            return Err(PhyError::InvalidParameter("cfo"));
        }
        if !phase_std.is_finite() || phase_std < 0.0 {
            return Err(PhyError::InvalidParameter("phase std"));
        }
        Ok(Self {
            seed,
            step: (cfo_hz % sample_rate) / sample_rate,
            phase_std,
            phase: 0.0,
            rng: RandomSource::new(seed),
        })
    }

    /// Restarts phase at zero and the random stream at its original seed.
    pub fn reset(&mut self) {
        self.phase = 0.0;
        self.rng = RandomSource::new(self.seed);
    }
}

impl DspBlock for PhaseNoise {
    type In = Iq32;
    type Out = Iq32;

    fn process(&mut self, input: &[Iq32], output: &mut [Iq32]) -> Result<usize, PhyError> {
        let required = input.len();
        let provided = output.len();
        let output = output
            .get_mut(..required)
            .ok_or(PhyError::BufferTooSmall { required, provided })?;
        let sigma = f64::from(self.phase_std);
        for (&sample, rotated) in input.iter().zip(output.iter_mut()) {
            let (sin, cos) = (self.phase * TAU).sin_cos();
            *rotated = sample
                * Iq32 {
                    re: cos as f32,
                    im: sin as f32,
                };
            let mut next = self.phase + self.step;
            if sigma > 0.0 {
                next += sigma * gaussian(&mut self.rng) / TAU;
            }
            self.phase = next.rem_euclid(1.0);
        }
        Ok(required)
    }

    fn reset(&mut self) {
        PhaseNoise::reset(self);
    }
}
