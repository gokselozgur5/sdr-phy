/// Linear SNR outcome for one aligned observation interval.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SnrRatio {
    /// Finite ratio of mean signal power to mean residual power.
    Finite(f64),
    /// Residual power is zero and the reference signal is present.
    Infinite,
    /// Mean reference power is zero on the observation interval.
    AbsentReference,
}

/// Mean signal power, residual power, and SNR over one interval.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SampleSnr {
    pub signal_power: f64,
    pub residual_power: f64,
    pub ratio: SnrRatio,
}
