use crate::random::RandomSource;
use sdr_dsp::{DspBlock, Iq32, PhyError};
use std::f64::consts::TAU;

fn open_unit(word: u64) -> f64 {
    ((word >> 12) as f64 + 0.5) / (1_u64 << 52) as f64
}

fn gaussian_pair(rng: &mut RandomSource) -> (f64, f64) {
    let radius = (-2.0 * open_unit(rng.next_u64()).ln()).sqrt();
    let (sin, cos) = (TAU * open_unit(rng.next_u64())).sin_cos();
    (radius * cos, radius * sin)
}

/// Saved position of an [`AwgnChannel`].
#[derive(Clone)]
pub struct AwgnChannelState {
    seed: u64,
    power: f32,
    rng: RandomSource,
}

/// Seeded additive white Gaussian noise for offline IQ streams.
///
/// `noise_power` is the configured complex sample power `E[|n|^2]`.
/// Each real component is calibrated to variance `noise_power / 2`.
/// Zero power is the identity and consumes no random draws.
pub struct AwgnChannel {
    seed: u64,
    power: f32,
    rng: RandomSource,
}

impl AwgnChannel {
    /// Creates a channel from an explicit seed and complex noise power.
    ///
    /// # Errors
    ///
    /// Returns [`PhyError::InvalidParameter`] when `noise_power` is negative
    /// or non-finite. Rejection does not consume random draws.
    pub fn new(seed: u64, noise_power: f32) -> Result<Self, PhyError> {
        if !noise_power.is_finite() || noise_power < 0.0 {
            return Err(PhyError::InvalidParameter("noise power"));
        }
        Ok(Self {
            seed,
            power: noise_power,
            rng: RandomSource::new(seed),
        })
    }

    /// Saves the random stream position.
    pub fn checkpoint(&self) -> AwgnChannelState {
        AwgnChannelState {
            seed: self.seed,
            power: self.power,
            rng: self.rng.clone(),
        }
    }

    /// Continues from a checkpoint of a channel with the same settings.
    ///
    /// # Errors
    ///
    /// Returns [`PhyError::InvalidParameter`] and changes nothing if the seed
    /// or noise power differ.
    pub fn restore(&mut self, state: &AwgnChannelState) -> Result<(), PhyError> {
        if (state.seed, state.power) != (self.seed, self.power) {
            return Err(PhyError::InvalidParameter("checkpoint"));
        }
        self.rng = state.rng.clone();
        Ok(())
    }

    /// Restarts the random stream at its original seed.
    pub fn reset(&mut self) {
        self.rng.reset();
    }
}

impl DspBlock for AwgnChannel {
    type In = Iq32;
    type Out = Iq32;

    fn process(&mut self, input: &[Iq32], output: &mut [Iq32]) -> Result<usize, PhyError> {
        let required = input.len();
        let provided = output.len();
        let output = output
            .get_mut(..required)
            .ok_or(PhyError::BufferTooSmall { required, provided })?;
        if self.power == 0.0 {
            output.copy_from_slice(input);
            return Ok(required);
        }
        let scale = (0.5 * f64::from(self.power)).sqrt();
        for (sample, noisy) in input.iter().zip(output.iter_mut()) {
            let (noise_i, noise_q) = gaussian_pair(&mut self.rng);
            *noisy = Iq32 {
                re: (f64::from(sample.re) + scale * noise_i) as f32,
                im: (f64::from(sample.im) + scale * noise_q) as f32,
            };
        }
        Ok(required)
    }

    fn reset(&mut self) {
        AwgnChannel::reset(self);
    }
}
