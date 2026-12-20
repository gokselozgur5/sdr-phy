use sdr_dsp::{Iq32, PhyError, PowerSum};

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

    /// Mean information-bit energy of a complete sampled waveform.
    ///
    /// Symbol count is `samples.len() / samples_per_symbol`. Information bits
    /// equal that count times `bits_per_symbol` times `coding_rate`, each once.
    pub fn bit_energy(&self, samples: &[Iq32]) -> Result<f64, PhyError> {
        if samples.is_empty() || !samples.len().is_multiple_of(self.samples_per_symbol) {
            return Err(PhyError::InvalidParameter("waveform"));
        }
        let symbols = samples.len() / self.samples_per_symbol;
        let info_bits = symbols as f64 * self.bits_per_symbol as f64 * f64::from(self.coding_rate);
        let mut sum = PowerSum::new();
        sum.accumulate(samples)?;
        Ok(sum.total() / info_bits)
    }

    /// Complex sample noise power for one Eb/N0 point.
    ///
    /// Unit-energy matched filtering keeps sample noise power equal to `N0`.
    /// Coding rate and samples per symbol belong in [`Self::bit_energy`].
    pub fn sample_noise_power(&self, bit_energy: f64, ebn0_db: f64) -> Result<f32, PhyError> {
        if !bit_energy.is_finite() || bit_energy < 0.0 {
            return Err(PhyError::InvalidParameter("bit energy"));
        }
        if !ebn0_db.is_finite() {
            return Err(PhyError::InvalidParameter("ebn0"));
        }
        let power = bit_energy / 10.0_f64.powf(ebn0_db / 10.0);
        if !power.is_finite() || power > f64::from(f32::MAX) {
            return Err(PhyError::InvalidParameter("noise power"));
        }
        Ok(power as f32)
    }
}
