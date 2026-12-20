use crate::random::RandomSource;
use sdr_dsp::PhyError;

/// Seeded additive white Gaussian noise for offline IQ streams.
///
/// `noise_power` is the configured complex sample power `E[|n|^2]`.
/// Each real component is calibrated to variance `noise_power / 2`.
/// Zero power is the identity and consumes no random draws.
pub struct AwgnChannel {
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
            power: noise_power,
            rng: RandomSource::new(seed),
        })
    }

    /// Restarts the random stream at its original seed.
    pub fn reset(&mut self) {
        self.rng.reset();
    }
}
