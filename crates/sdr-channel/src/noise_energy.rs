use sdr_dsp::PhyError;

/// Validated map from sampled waveform energy onto information bits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoiseEnergy {
    bits_per_symbol: usize,
    coding_rate: f32,
    samples_per_symbol: usize,
}

impl NoiseEnergy {
    /// Builds a map from modulation width, coding rate, and oversampling.
    ///
    /// # Errors
    ///
    /// Returns [`PhyError::InvalidParameter`] when the bit width or sample
    /// count is zero, or when `coding_rate` is outside `(0, 1]`.
    pub fn new(
        bits_per_symbol: usize,
        coding_rate: f32,
        samples_per_symbol: usize,
    ) -> Result<Self, PhyError> {
        if bits_per_symbol == 0 {
            return Err(PhyError::InvalidParameter("bits_per_symbol"));
        }
        if !coding_rate.is_finite() || coding_rate <= 0.0 || coding_rate > 1.0 {
            return Err(PhyError::InvalidParameter("coding_rate"));
        }
        if samples_per_symbol == 0 {
            return Err(PhyError::InvalidParameter("samples_per_symbol"));
        }
        Ok(Self {
            bits_per_symbol,
            coding_rate,
            samples_per_symbol,
        })
    }
}
